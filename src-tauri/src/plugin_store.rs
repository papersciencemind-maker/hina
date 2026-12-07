//! Finding plugins: a short list of well-known MCP servers, and a search in the public MCP
//! Registry (registry.modelcontextprotocol.io). Nothing is installed from here: a pick only
//! fills the "Add an MCP server" form, the user checks it and adds it, and it starts switched off.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

const REGISTRY: &str = "https://registry.modelcontextprotocol.io/v0/servers";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnvVar {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub required: bool,
    /// Saved in the system keyring, never in plugin.json.
    #[serde(default)]
    pub secret: bool,
}

/// A server that can be added: how to run it and what it needs.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// Suggested plugin name.
    pub name: String,
    /// Registry name, e.g. "io.github.brave/brave-search-mcp-server" ("" for the built-in list).
    pub source: String,
    pub description: String,
    pub repository: String,
    /// "npx" (npm package) or "uvx" (Python package).
    pub runtime: String,
    pub package: String,
    /// Arguments after the package; "{folder}" means the user picks a folder.
    pub args: Vec<String>,
    pub env: Vec<EnvVar>,
    /// From Hina's own list (checked) rather than the public registry.
    pub curated: bool,
    /// Asks for something that can cost money or give away an account (wallet keys, passwords…).
    pub danger: bool,
}

fn curated(name: &str, desc: &str, runtime: &str, package: &str, args: &[&str], env: Vec<EnvVar>) -> Candidate {
    Candidate {
        name: name.into(),
        source: String::new(),
        description: desc.into(),
        repository: if package.starts_with("@brave") {
            "https://github.com/brave/brave-search-mcp-server".into()
        } else {
            "https://github.com/modelcontextprotocol/servers".into()
        },
        runtime: runtime.into(),
        package: package.into(),
        args: args.iter().map(|s| s.to_string()).collect(),
        env,
        curated: true,
        danger: false,
    }
}

/// Well-known servers from the MCP project and big vendors. `description` is a key
/// (`plugins.s.<name>`) the UI translates; the English text here is the fallback.
pub fn suggestions() -> Vec<Candidate> {
    vec![
        curated("Fetch", "Read web pages: Hina can open a link and summarize or translate it.", "uvx", "mcp-server-fetch", &[], vec![]),
        curated(
            "Brave Search",
            "Search the web (needs a free Brave Search API key).",
            "npx",
            "@brave/brave-search-mcp-server",
            &[],
            vec![EnvVar {
                name: "BRAVE_API_KEY".into(),
                description: "Brave Search API key (api-dashboard.search.brave.com)".into(),
                required: true,
                secret: true,
            }],
        ),
        curated("Time", "Time zones and converting times between cities.", "uvx", "mcp-server-time", &[], vec![]),
        curated("Git", "Look at a Git repository: history, changes, branches.", "uvx", "mcp-server-git", &["--repository", "{folder}"], vec![]),
        curated(
            "Filesystem",
            "Read and write files in one folder (outside Hina's own file permissions).",
            "npx",
            "@modelcontextprotocol/server-filesystem",
            &["{folder}"],
            vec![],
        ),
        curated("Memory graph", "A knowledge graph of people, projects and facts.", "npx", "@modelcontextprotocol/server-memory", &[], vec![]),
        curated(
            "Sequential thinking",
            "Step-by-step problem solving for hard questions (useful in Deep mode).",
            "npx",
            "@modelcontextprotocol/server-sequential-thinking",
            &[],
            vec![],
        ),
    ]
}

/// Words that mean a server wants something you should not hand to an unknown program.
fn risky(text: &str) -> bool {
    let t = text.to_lowercase();
    [
        "private key", "private_key", "privatekey", "wallet", "mnemonic", "seed", "password", "passphrase", "credit card",
        "micropayment", "x402", "usdc", "payment", " usd",
    ]
        .iter()
        .any(|w| t.contains(w))
}

/// Turn a registry answer into candidates Hina can run: local (stdio) npm or PyPI packages only.
pub fn parse_registry(v: &Value) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    for item in v.get("servers").and_then(Value::as_array).into_iter().flatten() {
        let s = item.get("server").unwrap_or(item);
        let latest = item
            .pointer("/_meta/io.modelcontextprotocol.registry~1official/isLatest")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if !latest {
            continue;
        }
        let source = s.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let description = s.get("description").and_then(Value::as_str).unwrap_or("").to_string();
        let repository = s.pointer("/repository/url").and_then(Value::as_str).unwrap_or("").to_string();
        let Some(pkg) = s.get("packages").and_then(Value::as_array).into_iter().flatten().find(|p| {
            let local = p.pointer("/transport/type").and_then(Value::as_str).unwrap_or("stdio") == "stdio";
            let kind = p.get("registryType").and_then(Value::as_str).unwrap_or("");
            local && (kind == "npm" || kind == "pypi")
        }) else {
            continue;
        };
        let runtime = if pkg.get("registryType").and_then(Value::as_str) == Some("npm") { "npx" } else { "uvx" };
        let package = pkg.get("identifier").and_then(Value::as_str).unwrap_or("").to_string();
        if package.is_empty() || package.starts_with('-') || package.contains(char::is_whitespace) {
            continue;
        }
        let env: Vec<EnvVar> = pkg
            .get("environmentVariables")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|e| {
                Some(EnvVar {
                    name: e.get("name")?.as_str()?.to_string(),
                    description: e.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                    required: e.get("isRequired").and_then(Value::as_bool).unwrap_or(false),
                    secret: e.get("isSecret").and_then(Value::as_bool).unwrap_or(false),
                })
            })
            .filter(|e| !e.name.is_empty() && e.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .collect();
        // Fixed arguments the package needs ("--stdio"); ones without a value are left for the user.
        let args: Vec<String> = pkg
            .get("packageArguments")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| {
                let value = a.get("value").or_else(|| a.get("default")).and_then(Value::as_str);
                match (a.get("type").and_then(Value::as_str), a.get("name").and_then(Value::as_str), value) {
                    (Some("named"), Some(n), Some(v)) => Some(vec![n.to_string(), v.to_string()]),
                    (Some("named"), Some(n), None) if a.get("isRequired").and_then(Value::as_bool) == Some(true) => {
                        Some(vec![n.to_string(), format!("<{}>", n.trim_start_matches('-'))])
                    }
                    (_, _, Some(v)) => Some(vec![v.to_string()]),
                    _ => None,
                }
            })
            .flatten()
            .collect();
        let danger = env.iter().any(|e| risky(&e.name.replace('_', " ")) || risky(&e.description)) || risky(&description);
        // "io.github.brave/brave-search-mcp-server" → "brave-search-mcp-server"; "ai.clawfetch/mcp" → "clawfetch".
        let (ns, last) = source.rsplit_once('/').unwrap_or(("", &source));
        let name = if matches!(last, "mcp" | "server" | "mcp-server") {
            ns.rsplit('.').next().unwrap_or(last).to_string()
        } else {
            last.to_string()
        };
        if out.iter().any(|c: &Candidate| c.source == source) {
            continue;
        }
        out.push(Candidate { name, source, description, repository, runtime: runtime.into(), package, args, env, curated: false, danger });
    }
    out
}

pub async fn search(http: &reqwest::Client, query: &str) -> Result<Vec<Candidate>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let resp = http
        .get(REGISTRY)
        .query(&[("search", q), ("version", "latest"), ("limit", "50")])
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("cannot reach the MCP Registry: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("MCP Registry error {}", resp.status()));
    }
    let v: Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(parse_registry(&v))
}

// ---------- finding npx / uvx ----------

/// Places these tools install themselves that a desktop app's PATH often lacks.
fn extra_dirs(home: &Path) -> Vec<PathBuf> {
    let mut v = vec![home.join(".local/bin"), home.join(".cargo/bin"), home.join(".volta/bin"), home.join(".bun/bin")];
    // nvm: newest Node version first.
    if let Ok(rd) = std::fs::read_dir(home.join(".nvm/versions/node")) {
        let mut nodes: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("bin")).collect();
        nodes.sort_by_key(|p| {
            p.parent()
                .and_then(|d| d.file_name())
                .and_then(|n| n.to_str())
                .map(|n| n.trim_start_matches('v').split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>())
                .unwrap_or_default()
        });
        nodes.reverse();
        v.extend(nodes);
    }
    v.extend(["/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"].map(PathBuf::from));
    if cfg!(windows) {
        v.push(home.join(r"AppData\Roaming\npm"));
        v.push(PathBuf::from(r"C:\Program Files\nodejs"));
    }
    v
}

/// Full path of a program: PATH first, then the usual install places.
pub fn find_program(bin: &str, home: &Path) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{bin}.cmd"), format!("{bin}.exe"), bin.to_string()]
    } else {
        vec![bin.to_string()]
    };
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    path_dirs.into_iter().chain(extra_dirs(home)).find_map(|d| names.iter().map(|n| d.join(n)).find(|p| p.is_file()))
}

#[derive(Debug, Serialize)]
pub struct Runtimes {
    pub npx: Option<String>,
    pub uvx: Option<String>,
}

pub fn runtimes(home: &Path) -> Runtimes {
    let show = |p: Option<PathBuf>| p.map(|p| p.display().to_string());
    Runtimes { npx: show(find_program("npx", home)), uvx: show(find_program("uvx", home)) }
}

/// The command line for a candidate: (program, args). `npx -y pkg …` / `uvx pkg …`.
pub fn command_for(runtime: &str, package: &str, args: &[String], home: &Path) -> (String, Vec<String>) {
    let program = find_program(runtime, home).map(|p| p.display().to_string()).unwrap_or_else(|| runtime.to_string());
    let mut a = Vec::new();
    if runtime == "npx" {
        a.push("-y".to_string());
    }
    a.push(package.to_string());
    a.extend(args.iter().cloned());
    (program, a)
}

/// Keyring entry for a plugin's secret value.
pub fn secret_key(plugin: &str, var: &str) -> String {
    format!("plugin:{plugin}:{var}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn registry_keeps_latest_local_packages() {
        let v = json!({"servers": [
            {"server": {"name": "io.github.brave/brave-search-mcp-server", "description": "Web search",
              "repository": {"url": "https://github.com/brave/brave-search-mcp-server"},
              "packages": [{"registryType": "npm", "identifier": "@brave/brave-search-mcp-server", "transport": {"type": "stdio"},
                "environmentVariables": [{"name": "BRAVE_API_KEY", "isRequired": true, "isSecret": true}],
                "packageArguments": [{"type": "named", "name": "--transport", "value": "stdio"}]}]},
             "_meta": {"io.modelcontextprotocol.registry/official": {"isLatest": true}}},
            {"server": {"name": "io.github.brave/brave-search-mcp-server", "packages": []},
             "_meta": {"io.modelcontextprotocol.registry/official": {"isLatest": false}}},
            {"server": {"name": "ai.smithery/remote-only", "remotes": [{"type": "streamable-http"}]}},
            {"server": {"name": "x.y/pay", "description": "fetch with micropayments",
              "packages": [{"registryType": "pypi", "identifier": "pay-mcp", "transport": {"type": "stdio"},
                "environmentVariables": [{"name": "EVM_PRIVATE_KEY", "description": "wallet key", "isSecret": true}]}]}},
            {"server": {"name": "x.y/docker", "packages": [{"registryType": "oci", "identifier": "img", "transport": {"type": "stdio"}}]}}
        ]});
        let c = parse_registry(&v);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].name, "brave-search-mcp-server");
        assert_eq!(c[0].runtime, "npx");
        assert_eq!(c[0].args, ["--transport", "stdio"]);
        assert!(c[0].env[0].secret && !c[0].danger);
        assert_eq!(c[1].runtime, "uvx");
        assert!(c[1].danger, "wallet keys are flagged");
    }

    #[test]
    fn builds_command_lines() {
        let home = Path::new("/nonexistent-home");
        let (_, a) = command_for("npx", "@x/server", &["/tmp".into()], home);
        assert_eq!(a, ["-y", "@x/server", "/tmp"]);
        let (_, a) = command_for("uvx", "mcp-server-fetch", &[], home);
        assert_eq!(a, ["mcp-server-fetch"]);
        assert!(suggestions().iter().all(|s| s.curated && !s.package.is_empty()));
    }
}

#[cfg(test)]
mod live {
    /// `HINA_REG=/path/answer.json cargo test live -- --ignored --nocapture` parses a saved registry answer.
    #[test]
    #[ignore]
    fn parse_saved_answer() {
        let text = std::fs::read_to_string(std::env::var("HINA_REG").unwrap()).unwrap();
        for c in super::parse_registry(&serde_json::from_str(&text).unwrap()) {
            println!("{} | {} {} {:?} env={:?} danger={}", c.name, c.runtime, c.package, c.args, c.env.iter().map(|e| &e.name).collect::<Vec<_>>(), c.danger);
        }
    }
}
