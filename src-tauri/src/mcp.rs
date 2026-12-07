//! Minimal Model Context Protocol client (JSON-RPC 2.0 over stdio).
//! Enough for tool servers: initialize → tools/list → tools/call.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::oneshot;

const PROTOCOL_VERSION: &str = "2025-06-18";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpSpec {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Variables whose values are in the system keyring (see `plugin_store::secret_key`).
    #[serde(default, rename = "secretEnv", skip_serializing_if = "Vec::is_empty")]
    pub secret_env: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

type Pending = Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>;

pub struct McpClient {
    stdin: tokio::sync::Mutex<ChildStdin>,
    pending: std::sync::Arc<Pending>,
    next_id: AtomicU64,
    child: Mutex<Option<Child>>,
    pub tools: Vec<McpTool>,
}

impl McpClient {
    pub async fn start(spec: &McpSpec, cwd: &Path) -> Result<Self, String> {
        let mut cmd = Command::new(&spec.command);
        // `npx` is a Node script: let it find the `node` installed next to it (nvm, ~/.local/bin…).
        if let Some(dir) = Path::new(&spec.command).parent().filter(|d| d.is_absolute()) {
            let mut paths = vec![dir.to_path_buf()];
            paths.extend(std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default());
            if let Ok(joined) = std::env::join_paths(paths) {
                cmd.env("PATH", joined);
            }
        }
        let mut child = cmd
            .args(&spec.args)
            .envs(&spec.env)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("cannot start '{}': {e}", spec.command))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let pending: std::sync::Arc<Pending> = Default::default();

        let reader_pending = pending.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
                let Some(id) = msg.get("id").and_then(Value::as_u64) else { continue };
                if msg.get("method").is_some() {
                    continue; // server→client requests (sampling etc.) are not supported
                }
                let result = match msg.get("error") {
                    Some(e) => Err(e.get("message").and_then(Value::as_str).unwrap_or("error").to_string()),
                    None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                };
                if let Some(tx) = reader_pending.lock().unwrap().remove(&id) {
                    let _ = tx.send(result);
                }
            }
            // Process ended: fail everything still waiting.
            for (_, tx) in reader_pending.lock().unwrap().drain() {
                let _ = tx.send(Err("plugin process exited".into()));
            }
        });

        let mut client = Self {
            stdin: tokio::sync::Mutex::new(stdin),
            pending,
            next_id: AtomicU64::new(1),
            child: Mutex::new(Some(child)),
            tools: Vec::new(),
        };
        client
            .request(
                "initialize",
                json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                       "clientInfo": {"name": "hina", "version": env!("CARGO_PKG_VERSION")}}),
            )
            .await?;
        client.notify("notifications/initialized", json!({})).await?;
        client.tools = client.list_tools().await?;
        Ok(client)
    }

    async fn write(&self, msg: Value) -> Result<(), String> {
        let mut line = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
        line.push(b'\n');
        let mut stdin = self.stdin.lock().await;
        stdin.write_all(&line).await.map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        self.write(json!({"jsonrpc": "2.0", "method": method, "params": params})).await
    }

    pub async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        self.write(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).await?;
        match tokio::time::timeout(REQUEST_TIMEOUT, rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err("plugin closed the connection".into()),
            Err(_) => {
                self.pending.lock().unwrap().remove(&id);
                Err(format!("{method} timed out"))
            }
        }
    }

    async fn list_tools(&self) -> Result<Vec<McpTool>, String> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..20 {
            let params = cursor.as_ref().map(|c| json!({"cursor": c})).unwrap_or(json!({}));
            let r = self.request("tools/list", params).await?;
            for t in r["tools"].as_array().cloned().unwrap_or_default() {
                let Some(name) = t["name"].as_str() else { continue };
                tools.push(McpTool {
                    name: name.to_string(),
                    description: t["description"].as_str().unwrap_or("").chars().take(1000).collect(),
                    input_schema: if t["inputSchema"].is_object() {
                        t["inputSchema"].clone()
                    } else {
                        json!({"type": "object", "properties": {}})
                    },
                });
            }
            cursor = r["nextCursor"].as_str().map(String::from);
            if cursor.is_none() {
                break;
            }
        }
        Ok(tools)
    }

    /// Call a tool; returns its text content (or an error string the LLM can read).
    pub async fn call(&self, tool: &str, args: Value) -> Result<String, String> {
        let r = self.request("tools/call", json!({"name": tool, "arguments": args})).await?;
        let text: Vec<String> = r["content"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|c| match c["type"].as_str() {
                        Some("text") => c["text"].as_str().unwrap_or("").to_string(),
                        Some(other) => format!("[{other} content]"),
                        None => c.to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let joined: String = text.join("\n").chars().take(20_000).collect();
        if r["isError"].as_bool() == Some(true) { Err(joined) } else { Ok(joined) }
    }

    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().unwrap().take() {
            let _ = c.start_kill();
        }
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Tool name exposed to the LLM: `<plugin>__<tool>`, limited to [A-Za-z0-9_-], ≤ 64 chars.
pub fn exposed_name(plugin: &str, tool: &str) -> String {
    let clean = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect::<String>();
    let mut n = format!("{}__{}", clean(plugin), clean(tool));
    n.truncate(64);
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposed_names_are_safe() {
        assert_eq!(exposed_name("web.search", "get page"), "web_search__get_page");
        assert!(exposed_name(&"x".repeat(80), "t").len() <= 64);
    }

    /// Spins up a tiny MCP server written in Python and exercises the full handshake.
    #[tokio::test]
    async fn talks_to_a_stdio_server() {
        let server = r#"
import sys, json
for line in sys.stdin:
    m = json.loads(line)
    if "id" not in m: continue
    if m["method"] == "initialize": r = {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "t"}}
    elif m["method"] == "tools/list": r = {"tools": [{"name": "echo", "description": "Echo", "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}}}]}
    elif m["method"] == "tools/call": r = {"content": [{"type": "text", "text": "echo: " + m["params"]["arguments"]["text"]}]}
    else: r = {}
    print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "result": r}), flush=True)
"#;
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("server.py"), server).unwrap();
        let spec = McpSpec { command: "python3".into(), args: vec!["server.py".into()], env: Default::default(), secret_env: vec![] };
        let c = McpClient::start(&spec, tmp.path()).await.unwrap();
        assert_eq!(c.tools[0].name, "echo");
        assert_eq!(c.call("echo", json!({"text": "hi"})).await.unwrap(), "echo: hi");
    }
}
