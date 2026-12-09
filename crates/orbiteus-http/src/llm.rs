//! OpenAI-compatible and Anthropic Messages adapters (T41). No extra SDK.

use serde_json::{Value, json};

/// Tenant BYOK material (plaintext key never logged).
#[derive(Clone)]
pub struct LlmCred {
    /// F9 provider id.
    pub provider: String,
    /// Trimmed base URL.
    pub base_url: String,
    /// Optional API key (Ollama may be empty).
    pub api_key: Option<String>,
    /// Model id.
    pub model: String,
    /// `local` | `private` | `cloud`.
    pub egress_class: String,
    /// Strip `sensitive` field values from tool results.
    pub redact_sensitive: bool,
    /// Truncate tool JSON before the lab HTTP body.
    pub max_tool_result_bytes: i32,
}

/// One chat / tool message.
#[derive(Clone, Debug)]
pub struct ChatMessage {
    /// `system` | `user` | `assistant` | `tool`.
    pub role: String,
    /// Text body.
    pub content: Option<String>,
    /// Assistant tool calls.
    pub tool_calls: Vec<ToolCall>,
    /// Tool result id.
    pub tool_call_id: Option<String>,
    /// Tool name (OpenAI tool role).
    pub name: Option<String>,
}

/// Model-requested tool invocation.
#[derive(Clone, Debug)]
pub struct ToolCall {
    /// Provider call id.
    pub id: String,
    /// MCP / action tool name.
    pub name: String,
    /// JSON arguments as string.
    pub arguments: String,
}

/// JSON Schema tool offered to the model.
#[derive(Clone, Debug)]
pub struct ToolSpec {
    /// Tool name.
    pub name: String,
    /// Human description.
    pub description: String,
    /// JSON Schema object.
    pub parameters: Value,
}

/// One completion step.
#[derive(Clone, Debug)]
pub struct Completion {
    /// Assistant text.
    pub content: Option<String>,
    /// Tool calls (possibly empty).
    pub tool_calls: Vec<ToolCall>,
    /// Prompt tokens.
    pub tokens_in: i32,
    /// Completion tokens.
    pub tokens_out: i32,
}

/// Default provider base when the credential omits `base_url`.
pub fn default_base(provider: &str) -> &'static str {
    match provider {
        "anthropic" => "https://api.anthropic.com",
        "openai" => "https://api.openai.com",
        "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai",
        "ollama" => "http://127.0.0.1:11434",
        _ => "",
    }
}

fn chat_completions_url(base: &str) -> String {
    let b = base.trim_end_matches('/');
    if b.ends_with("/v1") {
        format!("{b}/chat/completions")
    } else {
        format!("{b}/v1/chat/completions")
    }
}

fn anthropic_url(base: &str) -> String {
    let b = base.trim_end_matches('/');
    if b.ends_with("/v1") {
        format!("{b}/messages")
    } else {
        format!("{b}/v1/messages")
    }
}

/// Call the provider. `provider == mock` is not used here.
pub async fn complete(
    http: &reqwest::Client,
    cred: &LlmCred,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<Completion, String> {
    if cred.provider == "anthropic" {
        complete_anthropic(http, cred, messages, tools).await
    } else {
        complete_openai(http, cred, messages, tools).await
    }
}

async fn complete_openai(
    http: &reqwest::Client,
    cred: &LlmCred,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<Completion, String> {
    let url = chat_completions_url(&cred.base_url);
    let mut body = json!({
        "model": cred.model,
        "messages": openai_messages(messages),
    });
    if !tools.is_empty() {
        body["tools"] = json!(
            tools
                .iter()
                .map(|t| json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters,
                    }
                }))
                .collect::<Vec<_>>()
        );
        body["tool_choice"] = json!("auto");
    }
    let mut req = http.post(&url).json(&body);
    if let Some(k) = cred.api_key.as_deref().filter(|s| !s.is_empty()) {
        req = req.bearer_auth(k);
    }
    let res = req.send().await.map_err(|e| e.to_string())?;
    let status = res.status();
    let v: Value = res.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "llm.http: {status} {}",
            v.get("error")
                .cloned()
                .unwrap_or_else(|| json!(v.to_string()))
        ));
    }
    parse_openai_completion(&v)
}

async fn complete_anthropic(
    http: &reqwest::Client,
    cred: &LlmCred,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<Completion, String> {
    let url = anthropic_url(&cred.base_url);
    let (system, rest) = split_system(messages);
    let mut body = json!({
        "model": cred.model,
        "max_tokens": 4096,
        "messages": anthropic_messages(&rest),
    });
    if let Some(s) = system {
        body["system"] = json!(s);
    }
    if !tools.is_empty() {
        body["tools"] = json!(
            tools
                .iter()
                .map(|t| json!({
                    "name": t.name,
                    "description": t.description,
                    "input_schema": t.parameters,
                }))
                .collect::<Vec<_>>()
        );
    }
    let mut req = http
        .post(&url)
        .header("anthropic-version", "2023-06-01")
        .json(&body);
    if let Some(k) = cred.api_key.as_deref().filter(|s| !s.is_empty()) {
        req = req.header("x-api-key", k);
    }
    let res = req.send().await.map_err(|e| e.to_string())?;
    let status = res.status();
    let v: Value = res.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("llm.http: {status} {v}"));
    }
    parse_anthropic_completion(&v)
}

fn split_system(messages: &[ChatMessage]) -> (Option<String>, Vec<ChatMessage>) {
    let mut sys = Vec::new();
    let mut rest = Vec::new();
    for m in messages {
        if m.role == "system" {
            if let Some(c) = &m.content {
                sys.push(c.clone());
            }
        } else {
            rest.push(m.clone());
        }
    }
    let joined = if sys.is_empty() {
        None
    } else {
        Some(sys.join("\n\n"))
    };
    (joined, rest)
}

fn openai_messages(messages: &[ChatMessage]) -> Vec<Value> {
    messages
        .iter()
        .map(|m| {
            let mut o = json!({ "role": m.role });
            if m.role == "tool" {
                o["content"] = json!(m.content.clone().unwrap_or_default());
                if let Some(id) = &m.tool_call_id {
                    o["tool_call_id"] = json!(id);
                }
                if let Some(n) = &m.name {
                    o["name"] = json!(n);
                }
            } else if !m.tool_calls.is_empty() {
                o["content"] = json!(m.content.clone().unwrap_or_default());
                o["tool_calls"] = json!(
                    m.tool_calls
                        .iter()
                        .map(|t| json!({
                            "id": t.id,
                            "type": "function",
                            "function": { "name": t.name, "arguments": t.arguments }
                        }))
                        .collect::<Vec<_>>()
                );
            } else {
                o["content"] = json!(m.content.clone().unwrap_or_default());
            }
            o
        })
        .collect()
}

fn anthropic_messages(messages: &[ChatMessage]) -> Vec<Value> {
    let mut out = Vec::new();
    for m in messages {
        if m.role == "tool" {
            out.push(json!({
                "role": "user",
                "content": [{
                    "type": "tool_result",
                    "tool_use_id": m.tool_call_id,
                    "content": m.content.clone().unwrap_or_default(),
                }]
            }));
            continue;
        }
        if m.role == "assistant" && !m.tool_calls.is_empty() {
            let mut content = Vec::new();
            if let Some(t) = m.content.as_deref().filter(|s| !s.is_empty()) {
                content.push(json!({ "type": "text", "text": t }));
            }
            for t in &m.tool_calls {
                let input: Value = serde_json::from_str(&t.arguments).unwrap_or(json!({}));
                content.push(json!({
                    "type": "tool_use",
                    "id": t.id,
                    "name": t.name,
                    "input": input,
                }));
            }
            out.push(json!({ "role": "assistant", "content": content }));
            continue;
        }
        out.push(json!({
            "role": if m.role == "assistant" { "assistant" } else { "user" },
            "content": m.content.clone().unwrap_or_default(),
        }));
    }
    out
}

/// Parse an OpenAI-style chat completion JSON.
pub fn parse_openai_completion(v: &Value) -> Result<Completion, String> {
    let choice = v
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .ok_or_else(|| "llm.parse: no choices".to_string())?;
    let msg = choice
        .get("message")
        .ok_or_else(|| "llm.parse: no message".to_string())?;
    let content = msg
        .get("content")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty());
    let mut tool_calls = Vec::new();
    if let Some(arr) = msg.get("tool_calls").and_then(Value::as_array) {
        for t in arr {
            let id = t
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("call")
                .to_string();
            let name = t
                .pointer("/function/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let arguments = t
                .pointer("/function/arguments")
                .and_then(Value::as_str)
                .unwrap_or("{}")
                .to_string();
            if !name.is_empty() {
                tool_calls.push(ToolCall {
                    id,
                    name,
                    arguments,
                });
            }
        }
    }
    let usage = v.get("usage");
    Ok(Completion {
        content,
        tool_calls,
        tokens_in: usage
            .and_then(|u| u.get("prompt_tokens"))
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32,
        tokens_out: usage
            .and_then(|u| u.get("completion_tokens"))
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32,
    })
}

/// Parse Anthropic Messages JSON.
pub fn parse_anthropic_completion(v: &Value) -> Result<Completion, String> {
    let mut text = String::new();
    let mut tool_calls = Vec::new();
    if let Some(arr) = v.get("content").and_then(Value::as_array) {
        for block in arr {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(t) = block.get("text").and_then(Value::as_str) {
                        text.push_str(t);
                    }
                }
                Some("tool_use") => {
                    let id = block
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("call")
                        .to_string();
                    let name = block
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let input = block.get("input").cloned().unwrap_or(json!({}));
                    if !name.is_empty() {
                        tool_calls.push(ToolCall {
                            id,
                            name,
                            arguments: input.to_string(),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    let usage = v.get("usage");
    Ok(Completion {
        content: if text.is_empty() { None } else { Some(text) },
        tool_calls,
        tokens_in: usage
            .and_then(|u| u.get("input_tokens"))
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32,
        tokens_out: usage
            .and_then(|u| u.get("output_tokens"))
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_tool_call_parse() {
        let v = json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": "c1",
                        "type": "function",
                        "function": {
                            "name": "orbiteus__list_objects",
                            "arguments": "{}"
                        }
                    }]
                }
            }],
            "usage": { "prompt_tokens": 12, "completion_tokens": 8 }
        });
        let c = parse_openai_completion(&v).expect("parse");
        assert_eq!(c.tool_calls.len(), 1);
        assert_eq!(c.tool_calls[0].name, "orbiteus__list_objects");
        assert_eq!(c.tokens_in, 12);
    }

    #[test]
    fn anthropic_text_parse() {
        let v = json!({
            "content": [{ "type": "text", "text": "hello" }],
            "usage": { "input_tokens": 3, "output_tokens": 1 }
        });
        let c = parse_anthropic_completion(&v).expect("parse");
        assert_eq!(c.content.as_deref(), Some("hello"));
        assert_eq!(c.tokens_out, 1);
    }

    #[test]
    fn chat_url_avoids_double_v1() {
        assert_eq!(
            chat_completions_url("http://x/v1"),
            "http://x/v1/chat/completions"
        );
        assert_eq!(
            chat_completions_url("http://x"),
            "http://x/v1/chat/completions"
        );
    }
}
