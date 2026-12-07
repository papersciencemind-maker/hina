//! Provider-agnostic LLM calls (spec §5.1).
//!
//! Two wire formats cover every supported backend:
//! * `openai`    — OpenAI-compatible `/chat/completions`: Ollama, LM Studio,
//!   llama.cpp, Gemini (OpenAI endpoint), OpenAI, DeepSeek.
//! * `anthropic` — Anthropic Messages API.
//!
//! Requests are non-streaming; the UI reveals the reply progressively.

use crate::settings::ProviderConfig;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Most tokens a reply may use when the caller doesn't say.
pub const DEFAULT_MAX_TOKENS: u32 = 2048;

/// The system prompt, in two parts. `stable` (persona, rules, memory) rarely changes and goes first,
/// so providers can reuse their prompt cache (automatic for OpenAI, DeepSeek and Gemini; marked for
/// Anthropic). `context` (clock, permissions) changes often and goes last.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub stable: String,
    pub context: String,
    /// Reply length limit (sent to Anthropic, which requires one).
    pub max_tokens: u32,
}

impl Prompt {
    pub fn plain(text: &str) -> Self {
        Self { stable: text.into(), context: String::new(), max_tokens: DEFAULT_MAX_TOKENS }
    }

    fn joined(&self) -> String {
        if self.context.is_empty() { self.stable.clone() } else { format!("{}\n\n{}", self.stable, self.context) }
    }

    fn anthropic_blocks(&self) -> Value {
        let mut blocks = vec![json!({"type": "text", "text": self.stable, "cache_control": {"type": "ephemeral"}})];
        if !self.context.is_empty() {
            blocks.push(json!({"type": "text", "text": self.context}));
        }
        json!(blocks)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Msg {
    /// "user" | "assistant" | "tool"
    pub role: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// What the chat shows instead of `content` (e.g. file names instead of the files' full text).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
}

impl Msg {
    pub fn user(t: impl Into<String>) -> Self {
        Self { role: "user".into(), content: t.into(), tool_calls: vec![], tool_call_id: None, display: None }
    }
    pub fn assistant(t: impl Into<String>) -> Self {
        Self { role: "assistant".into(), content: t.into(), tool_calls: vec![], tool_call_id: None, display: None }
    }
    pub fn tool(id: &str, t: impl Into<String>) -> Self {
        Self { role: "tool".into(), content: t.into(), tool_calls: vec![], tool_call_id: Some(id.into()), display: None }
    }
}

#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("no AI provider is configured")]
    NotConfigured,
    #[error("API key missing for {0}")]
    MissingKey(String),
    #[error("no model selected for {0}: press \"Fetch models\" and pick one")]
    NoModel(String),
    #[error("cannot reach {0}")]
    Offline(String),
    #[error("the provider rejected the API key ({0})")]
    Auth(u16),
    #[error("provider error {status}: {body}")]
    Http { status: u16, body: String },
    #[error("unexpected response: {0}")]
    Parse(String),
}

impl LlmError {
    pub fn kind(&self) -> &'static str {
        match self {
            LlmError::NotConfigured | LlmError::MissingKey(_) | LlmError::NoModel(_) => "config",
            LlmError::Offline(_) => "offline",
            LlmError::Auth(_) => "auth",
            _ => "other",
        }
    }
}

fn base(p: &ProviderConfig) -> String {
    p.base_url.trim_end_matches('/').to_string()
}

fn truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

async fn send(req: reqwest::RequestBuilder, who: &str) -> Result<Value, LlmError> {
    let resp = req.send().await.map_err(|e| {
        if e.is_connect() || e.is_timeout() || e.is_request() {
            LlmError::Offline(who.to_string())
        } else {
            LlmError::Parse(e.to_string())
        }
    })?;
    let status = resp.status().as_u16();
    let text = resp.text().await.map_err(|_| LlmError::Offline(who.to_string()))?;
    if status == 401 || status == 403 {
        return Err(LlmError::Auth(status));
    }
    if status >= 400 {
        return Err(LlmError::Http { status, body: truncate(&text, 400) });
    }
    serde_json::from_str(&text).map_err(|_| LlmError::Parse(truncate(&text, 200)))
}

// ---------- OpenAI-compatible ----------

fn openai_messages(system: &str, msgs: &[Msg]) -> Vec<Value> {
    let mut out = vec![json!({"role": "system", "content": system})];
    for m in msgs {
        match m.role.as_str() {
            "assistant" if !m.tool_calls.is_empty() => out.push(json!({
                "role": "assistant",
                "content": if m.content.is_empty() { Value::Null } else { json!(m.content) },
                "tool_calls": m.tool_calls.iter().map(|c| json!({
                    "id": c.id, "type": "function",
                    "function": {"name": c.name, "arguments": c.arguments.to_string()}
                })).collect::<Vec<_>>()
            })),
            "tool" => out.push(json!({"role": "tool", "tool_call_id": m.tool_call_id, "content": m.content})),
            role => out.push(json!({"role": role, "content": m.content})),
        }
    }
    out
}

fn parse_openai(v: &Value) -> Result<Reply, LlmError> {
    let msg = v
        .pointer("/choices/0/message")
        .ok_or_else(|| LlmError::Parse(truncate(&v.to_string(), 200)))?;
    let text = msg.get("content").and_then(Value::as_str).unwrap_or("").to_string();
    let tool_calls = msg
        .get("tool_calls")
        .and_then(Value::as_array)
        .map(|calls| {
            calls
                .iter()
                .enumerate()
                .filter_map(|(i, c)| {
                    let f = c.get("function")?;
                    let name = f.get("name")?.as_str()?.to_string();
                    let arguments = match f.get("arguments") {
                        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(json!({})),
                        Some(v @ Value::Object(_)) => v.clone(),
                        _ => json!({}),
                    };
                    let id = c.get("id").and_then(Value::as_str).map(String::from).unwrap_or(format!("call_{i}"));
                    Some(ToolCall { id, name, arguments })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Reply { text, tool_calls })
}

async fn openai(
    http: &reqwest::Client,
    p: &ProviderConfig,
    key: Option<&str>,
    system: &Prompt,
    msgs: &[Msg],
    tools: &[ToolSpec],
) -> Result<Reply, LlmError> {
    let url = format!("{}/chat/completions", base(p));
    let mut body = json!({"model": p.model, "messages": openai_messages(&system.joined(), msgs)});
    if !tools.is_empty() {
        body["tools"] = json!(tools
            .iter()
            .map(|t| json!({"type": "function", "function": {
                "name": t.name, "description": t.description, "parameters": t.parameters}}))
            .collect::<Vec<_>>());
    }
    let build = |body: &Value| {
        let mut r = http.post(&url).json(body);
        if let Some(k) = key {
            r = r.bearer_auth(k);
        }
        r
    };
    match send(build(&body), &p.name).await {
        // Many local models don't support tools: retry plain.
        Err(LlmError::Http { status: 400, body: b }) if !tools.is_empty() && b.to_lowercase().contains("tool") => {
            body.as_object_mut().unwrap().remove("tools");
            parse_openai(&send(build(&body), &p.name).await?)
        }
        r => parse_openai(&r?),
    }
}

// ---------- Anthropic ----------

fn anthropic_messages(msgs: &[Msg]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for m in msgs {
        match m.role.as_str() {
            "assistant" => {
                let mut blocks = Vec::new();
                if !m.content.is_empty() {
                    blocks.push(json!({"type": "text", "text": m.content}));
                }
                for c in &m.tool_calls {
                    blocks.push(json!({"type": "tool_use", "id": c.id, "name": c.name, "input": c.arguments}));
                }
                out.push(json!({"role": "assistant", "content": blocks}));
            }
            "tool" => {
                let block = json!({"type": "tool_result", "tool_use_id": m.tool_call_id, "content": m.content});
                // Consecutive tool results share one user turn.
                match out.last_mut() {
                    Some(last)
                        if last["role"] == "user"
                            && last["content"].as_array().is_some_and(|a| a.iter().all(|b| b["type"] == "tool_result")) =>
                    {
                        last["content"].as_array_mut().unwrap().push(block)
                    }
                    _ => out.push(json!({"role": "user", "content": [block]})),
                }
            }
            _ => out.push(json!({"role": "user", "content": m.content})),
        }
    }
    out
}

fn parse_anthropic(v: &Value) -> Result<Reply, LlmError> {
    let blocks = v
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| LlmError::Parse(truncate(&v.to_string(), 200)))?;
    let mut r = Reply::default();
    for b in blocks {
        match b["type"].as_str() {
            Some("text") => r.text.push_str(b["text"].as_str().unwrap_or("")),
            Some("tool_use") => r.tool_calls.push(ToolCall {
                id: b["id"].as_str().unwrap_or("").into(),
                name: b["name"].as_str().unwrap_or("").into(),
                arguments: b["input"].clone(),
            }),
            _ => {}
        }
    }
    Ok(r)
}

async fn anthropic(
    http: &reqwest::Client,
    p: &ProviderConfig,
    key: Option<&str>,
    system: &Prompt,
    msgs: &[Msg],
    tools: &[ToolSpec],
) -> Result<Reply, LlmError> {
    let key = key.ok_or_else(|| LlmError::MissingKey(p.name.clone()))?;
    let mut body = json!({
        "model": p.model, "max_tokens": system.max_tokens, "system": system.anthropic_blocks(),
        "messages": anthropic_messages(msgs)
    });
    if !tools.is_empty() {
        body["tools"] = json!(tools
            .iter()
            .map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.parameters}))
            .collect::<Vec<_>>());
    }
    let req = http
        .post(format!("{}/v1/messages", base(p)))
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .json(&body);
    parse_anthropic(&send(req, &p.name).await?)
}

pub async fn complete(
    http: &reqwest::Client,
    p: &ProviderConfig,
    key: Option<&str>,
    system: &Prompt,
    msgs: &[Msg],
    tools: &[ToolSpec],
) -> Result<Reply, LlmError> {
    if p.needs_key && key.is_none() {
        return Err(LlmError::MissingKey(p.name.clone()));
    }
    if p.model.trim().is_empty() {
        return Err(LlmError::NoModel(p.name.clone()));
    }
    match p.kind.as_str() {
        "anthropic" => anthropic(http, p, key, system, msgs, tools).await,
        _ => openai(http, p, key, system, msgs, tools).await,
    }
}

/// Gemini's native model list says which models can chat (generateContent),
/// unlike its OpenAI-compatible `/models`.
async fn list_gemini_models(http: &reqwest::Client, p: &ProviderConfig, key: Option<&str>) -> Result<Vec<String>, LlmError> {
    let key = key.ok_or_else(|| LlmError::MissingKey(p.name.clone()))?;
    let mut out = Vec::new();
    let mut page: Option<String> = None;
    for _ in 0..10 {
        let mut req = http
            .get("https://generativelanguage.googleapis.com/v1beta/models")
            .query(&[("pageSize", "1000")])
            .header("x-goog-api-key", key);
        if let Some(t) = &page {
            req = req.query(&[("pageToken", t.as_str())]);
        }
        let v = send(req, &p.name).await?;
        for m in v["models"].as_array().into_iter().flatten() {
            let can_chat = m["supportedGenerationMethods"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == "generateContent"));
            if let (true, Some(name)) = (can_chat, m["name"].as_str()) {
                out.push(name.trim_start_matches("models/").to_string());
            }
        }
        match v["nextPageToken"].as_str() {
            Some(t) if !t.is_empty() => page = Some(t.to_string()),
            _ => break,
        }
    }
    let mut ids = crate::settings::chat_models(&out);
    ids.sort();
    ids.dedup();
    Ok(ids)
}

pub async fn list_models(http: &reqwest::Client, p: &ProviderConfig, key: Option<&str>) -> Result<Vec<String>, LlmError> {
    if p.base_url.contains("generativelanguage.googleapis.com") {
        return list_gemini_models(http, p, key).await;
    }
    let mut req = match p.kind.as_str() {
        "anthropic" => http
            .get(format!("{}/v1/models", base(p)))
            .header("x-api-key", key.unwrap_or(""))
            .header("anthropic-version", "2023-06-01"),
        _ => http.get(format!("{}/models", base(p))),
    };
    if p.kind != "anthropic"
        && let Some(k) = key
    {
        req = req.bearer_auth(k);
    }
    let v = send(req, &p.name).await?;
    let mut ids: Vec<String> = v["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| m["id"].as_str().map(|s| s.trim_start_matches("models/").to_string()))
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_tool_call_parsing() {
        let v = json!({"choices":[{"message":{"content":null,"tool_calls":[
            {"id":"c1","type":"function","function":{"name":"quick_note","arguments":"{\"text\":\"hi\"}"}}]}}]});
        let r = parse_openai(&v).unwrap();
        assert_eq!(r.text, "");
        assert_eq!(r.tool_calls[0].name, "quick_note");
        assert_eq!(r.tool_calls[0].arguments["text"], "hi");
    }

    #[test]
    fn anthropic_groups_tool_results() {
        let mut a = Msg::assistant("");
        a.tool_calls = vec![
            ToolCall { id: "t1".into(), name: "x".into(), arguments: json!({}) },
            ToolCall { id: "t2".into(), name: "y".into(), arguments: json!({}) },
        ];
        let m = anthropic_messages(&[Msg::user("hi"), a, Msg::tool("t1", "r1"), Msg::tool("t2", "r2")]);
        assert_eq!(m.len(), 3);
        assert_eq!(m[2]["content"].as_array().unwrap().len(), 2);
        assert_eq!(m[1]["content"].as_array().unwrap().len(), 2, "empty text block omitted");
    }

    #[test]
    fn prompt_puts_the_changing_context_last() {
        let p = Prompt { stable: "persona".into(), context: "Now: 10:00".into(), max_tokens: 100 };
        assert_eq!(p.joined(), "persona\n\nNow: 10:00");
        let b = p.anthropic_blocks();
        assert_eq!(b[0]["text"], "persona");
        assert_eq!(b[0]["cache_control"]["type"], "ephemeral");
        assert_eq!(b[1]["text"], "Now: 10:00");
        assert_eq!(Prompt::plain("x").anthropic_blocks().as_array().unwrap().len(), 1);
    }

    #[test]
    fn openai_messages_shape() {
        let mut a = Msg::assistant("");
        a.tool_calls = vec![ToolCall { id: "c".into(), name: "n".into(), arguments: json!({"a":1}) }];
        let m = openai_messages("sys", &[Msg::user("u"), a, Msg::tool("c", "ok")]);
        assert_eq!(m[0]["role"], "system");
        assert_eq!(m[2]["tool_calls"][0]["function"]["arguments"], "{\"a\":1}");
        assert_eq!(m[3]["tool_call_id"], "c");
    }

    /// Live check against a local Ollama: `cargo test -- --ignored ollama`.
    #[tokio::test]
    #[ignore]
    async fn ollama_live_chat_and_tools() {
        let p = crate::settings::default_providers().into_iter().find(|p| p.id == "ollama").unwrap();
        let http = reqwest::Client::new();
        let r = complete(&http, &p, None, &Prompt::plain("You are terse."), &[Msg::user("Say hi in 3 words.")], &[]).await.unwrap();
        assert!(!r.text.is_empty());
        let tools = crate::chat::tool_specs();
        let r = complete(
            &http,
            &p,
            None,
            &Prompt::plain("You are an assistant. Use the quick_note tool to save notes."),
            &[Msg::user("Note: meeting at 3 PM today")],
            &tools,
        )
        .await
        .unwrap();
        println!("tool calls: {:?} text: {}", r.tool_calls, r.text);
        assert!(r.tool_calls.iter().any(|c| c.name == "quick_note") || !r.text.is_empty());
    }
}
