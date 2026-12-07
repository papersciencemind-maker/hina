//! Plugins: folders in `<app_data>/plugins/<id>/` with a `plugin.json`.
//!
//! ```json
//! { "id": "web-search", "name": "Web search", "description": "…", "version": "1.0",
//!   "prompt": "SKILL.md",                                   // optional: extra instructions
//!   "mcp": { "command": "npx", "args": ["-y", "some-mcp-server"], "env": {} } }  // optional: tools
//! ```
//!
//! Plugins are disabled until the user enables them in Settings → Plugins.
//! Plugin tools run outside Hina's file sandbox, so every call asks the user
//! unless they ticked "auto-approve" for that plugin.

use crate::mcp::{McpClient, McpSpec, exposed_name};
use crate::skins::is_plain_file_name;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const MANIFEST: &str = "plugin.json";
const MAX_PROMPT_CHARS: usize = 4000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<McpSpec>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub manifest: PluginManifest,
    pub dir: String,
    pub enabled: bool,
    pub auto_approve: bool,
    /// "off" | "running" | "error: …" | "skill" (prompt-only)
    pub status: String,
    pub tools: Vec<String>,
}

pub fn read_manifest(dir: &Path) -> Result<PluginManifest, String> {
    let text = std::fs::read_to_string(dir.join(MANIFEST)).map_err(|e| e.to_string())?;
    let m: PluginManifest = serde_json::from_str(&text).map_err(|e| format!("plugin.json: {e}"))?;
    if !is_plain_file_name(&m.id) || dir.file_name().and_then(|f| f.to_str()) != Some(m.id.as_str()) {
        return Err("id must match the folder name".into());
    }
    if let Some(p) = &m.prompt
        && !is_plain_file_name(p)
    {
        return Err("prompt must be a file name inside the plugin folder".into());
    }
    if m.prompt.is_none() && m.mcp.is_none() {
        return Err("plugin needs a prompt and/or an mcp server".into());
    }
    Ok(m)
}

pub fn discover(root: &Path) -> Vec<(PluginManifest, PathBuf)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else { return out };
    for e in entries.flatten() {
        let dir = e.path();
        if !dir.join(MANIFEST).is_file() {
            continue;
        }
        match read_manifest(&dir) {
            Ok(m) => out.push((m, dir)),
            Err(err) => eprintln!("[plugins] skip {}: {err}", dir.display()),
        }
    }
    out.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    out
}

pub fn skill_prompt(m: &PluginManifest, dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(m.prompt.as_ref()?)).ok()?;
    Some(text.chars().take(MAX_PROMPT_CHARS).collect())
}

/// Running MCP servers, keyed by plugin id.
#[derive(Default)]
pub struct PluginHost {
    pub running: HashMap<String, Arc<McpClient>>,
    pub errors: HashMap<String, String>,
}

impl PluginHost {
    /// Map an exposed tool name back to (plugin id, client, tool name).
    pub fn resolve(&self, exposed: &str) -> Option<(String, Arc<McpClient>, String)> {
        self.running.iter().find_map(|(id, c)| {
            c.tools.iter().find(|t| exposed_name(id, &t.name) == exposed).map(|t| (id.clone(), c.clone(), t.name.clone()))
        })
    }
}

/// Write a plugin folder for an MCP server the user added in Settings.
/// `env` values go in plugin.json; `secret_env` only names variables kept in the keyring.
pub fn create_mcp_plugin(
    root: &Path,
    name: &str,
    command: &str,
    args: Vec<String>,
    env: std::collections::BTreeMap<String, String>,
    secret_env: Vec<String>,
    description: Option<String>,
) -> Result<PluginManifest, String> {
    let mut id: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    if id.is_empty() {
        id = "mcp-server".into();
    }
    let mut final_id = id.clone();
    let mut n = 2;
    while root.join(&final_id).exists() {
        final_id = format!("{id}-{n}");
        n += 1;
    }
    if command.trim().is_empty() {
        return Err("command is required".into());
    }
    let m = PluginManifest {
        id: final_id.clone(),
        name: name.trim().to_string(),
        description: description.filter(|d| !d.trim().is_empty()).unwrap_or_else(|| format!("MCP server: {command} {}", args.join(" "))),
        version: "1.0".into(),
        prompt: None,
        mcp: Some(McpSpec { command: command.trim().into(), args, env, secret_env }),
    };
    let dir = root.join(&final_id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(MANIFEST), serde_json::to_string_pretty(&m).unwrap() + "\n").map_err(|e| e.to_string())?;
    Ok(m)
}

// ---------- runtime (needs the app) ----------

use crate::llm::ToolSpec;
use crate::state::AppState;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

const CONFIRM_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

fn find(st: &AppState, id: &str) -> Option<(PluginManifest, PathBuf)> {
    discover(&st.plugins_dir()).into_iter().find(|(m, _)| m.id == id)
}

/// Start (or restart) one plugin's MCP server.
pub async fn start(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    stop(app, id).await;
    let Some((m, dir)) = find(&st, id) else { return };
    let Some(mut spec) = m.mcp.clone() else { return };
    for var in &spec.secret_env {
        match crate::secrets::get(&crate::plugin_store::secret_key(id, var)) {
            Some(v) => {
                spec.env.insert(var.clone(), v);
            }
            None => eprintln!("[plugins] {id}: {var} is not set"),
        }
    }
    let result = McpClient::start(&spec, &dir).await;
    let mut host = st.plugins.lock().await;
    match result {
        Ok(c) => {
            host.errors.remove(id);
            host.running.insert(id.to_string(), Arc::new(c));
        }
        Err(e) => {
            eprintln!("[plugins] {id}: {e}");
            host.errors.insert(id.to_string(), e);
        }
    }
    drop(host);
    let _ = app.emit("plugins://changed", ());
}

pub async fn stop(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    let mut host = st.plugins.lock().await;
    if let Some(c) = host.running.remove(id) {
        c.stop();
    }
    host.errors.remove(id);
}

pub async fn start_enabled(app: AppHandle) {
    let ids = app.state::<AppState>().settings().enabled_plugins;
    for id in ids {
        start(&app, &id).await;
    }
}

pub async fn list(app: &AppHandle) -> Vec<PluginInfo> {
    let st = app.state::<AppState>();
    let s = st.settings();
    let host = st.plugins.lock().await;
    discover(&st.plugins_dir())
        .into_iter()
        .map(|(m, dir)| {
            let enabled = s.enabled_plugins.contains(&m.id);
            let (status, tools) = match (host.running.get(&m.id), host.errors.get(&m.id)) {
                (Some(c), _) => ("running".to_string(), c.tools.iter().map(|t| t.name.clone()).collect()),
                (None, Some(e)) => (format!("error: {e}"), vec![]),
                _ if m.mcp.is_none() => ((if enabled { "skill" } else { "off" }).to_string(), vec![]),
                _ => ((if enabled { "starting" } else { "off" }).to_string(), vec![]),
            };
            PluginInfo {
                auto_approve: s.auto_approve_plugins.contains(&m.id),
                dir: dir.display().to_string(),
                manifest: m,
                enabled,
                status,
                tools,
            }
        })
        .collect()
}

/// Tool specs from every running plugin, named `<plugin>__<tool>`.
pub async fn tool_specs(app: &AppHandle) -> Vec<ToolSpec> {
    let st = app.state::<AppState>();
    let host = st.plugins.lock().await;
    let mut out = Vec::new();
    for (id, c) in &host.running {
        for t in &c.tools {
            out.push(ToolSpec {
                name: exposed_name(id, &t.name),
                description: format!("[plugin {id}] {}", t.description),
                parameters: clean_schema(t.input_schema.clone()),
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Drop JSON-schema keywords some providers (Gemini) reject in tool definitions.
pub fn clean_schema(mut v: Value) -> Value {
    fn walk(v: &mut Value) {
        match v {
            Value::Object(o) => {
                for k in ["$schema", "$id", "additionalProperties", "examples", "default", "$comment"] {
                    o.remove(k);
                }
                o.values_mut().for_each(walk);
            }
            Value::Array(a) => a.iter_mut().for_each(walk),
            _ => {}
        }
    }
    walk(&mut v);
    if v.get("type").is_none() {
        v["type"] = Value::String("object".into());
    }
    v
}

/// Extra system-prompt sections from enabled skill plugins.
pub fn skills_prompt(st: &AppState) -> String {
    let enabled = st.settings().enabled_plugins;
    discover(&st.plugins_dir())
        .into_iter()
        .filter(|(m, _)| enabled.contains(&m.id))
        .filter_map(|(m, dir)| skill_prompt(&m, &dir).map(|p| format!("## Skill: {}\n{}\n", m.name, p)))
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmRequest {
    pub token: String,
    pub plugin: String,
    pub tool: String,
    pub args: Value,
}

/// Run a plugin tool, asking the user first unless the plugin is auto-approved.
pub async fn call_tool(app: &AppHandle, exposed: &str, args: Value) -> Option<Result<String, String>> {
    let st = app.state::<AppState>();
    let (plugin, client, tool) = st.plugins.lock().await.resolve(exposed)?;
    if !st.settings().auto_approve_plugins.contains(&plugin) {
        let token = crate::files::new_id("confirm");
        let (tx, rx) = tokio::sync::oneshot::channel();
        st.confirms.lock().unwrap().insert(token.clone(), tx);
        let _ = app.emit(
            "tools://confirm",
            ConfirmRequest { token: token.clone(), plugin: plugin.clone(), tool: tool.clone(), args: args.clone() },
        );
        let allowed = matches!(tokio::time::timeout(CONFIRM_TIMEOUT, rx).await, Ok(Ok(true)));
        st.confirms.lock().unwrap().remove(&token);
        if !allowed {
            return Some(Err("The user declined this tool call.".into()));
        }
    }
    Some(client.call(&tool, args).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_validation() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("notes-skill");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST), r#"{"id":"notes-skill","name":"N","prompt":"SKILL.md"}"#).unwrap();
        std::fs::write(dir.join("SKILL.md"), "Always answer in haiku.").unwrap();
        let m = read_manifest(&dir).unwrap();
        assert_eq!(skill_prompt(&m, &dir).unwrap(), "Always answer in haiku.");

        std::fs::write(dir.join(MANIFEST), r#"{"id":"notes-skill","name":"N","prompt":"../x"}"#).unwrap();
        assert!(read_manifest(&dir).is_err());
        std::fs::write(dir.join(MANIFEST), r#"{"id":"other","name":"N","prompt":"SKILL.md"}"#).unwrap();
        assert!(read_manifest(&dir).is_err());
        std::fs::write(dir.join(MANIFEST), r#"{"id":"notes-skill","name":"N"}"#).unwrap();
        assert!(read_manifest(&dir).is_err());
    }

    #[test]
    fn clean_schema_strips_unsupported_keywords() {
        let v = clean_schema(serde_json::json!({"$schema":"x","type":"object","additionalProperties":false,
            "properties":{"q":{"type":"string","default":"a"}}}));
        assert_eq!(v, serde_json::json!({"type":"object","properties":{"q":{"type":"string"}}}));
    }

    #[test]
    fn create_mcp_plugin_dedupes_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let a = create_mcp_plugin(tmp.path(), "Web Search!", "npx", vec!["-y".into(), "x".into()], Default::default(), vec!["KEY".into()], None)
            .unwrap();
        let b = create_mcp_plugin(tmp.path(), "Web Search!", "npx", vec![], Default::default(), vec![], Some("Search".into())).unwrap();
        assert_eq!(b.description, "Search");
        let text = std::fs::read_to_string(tmp.path().join("web-search").join(MANIFEST)).unwrap();
        assert!(text.contains("\"secretEnv\": [\n      \"KEY\"\n    ]"), "{text}");
        assert_eq!(a.id, "web-search");
        assert_eq!(b.id, "web-search-2");
        assert_eq!(discover(tmp.path()).len(), 2);
    }
}
