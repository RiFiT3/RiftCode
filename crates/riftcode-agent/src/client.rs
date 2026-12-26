use std::collections::BTreeMap;

use futures::StreamExt;
use reqwest::Client;
use riftcode_core::{
    ChatMessage, MessageRole, ProviderConfig, ProviderProtocol, ReasoningEffort, tool_definitions,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::sse::SseParser;

/// Parsed tool call emitted after a single LLM turn finishes streaming.
#[derive(Debug, Clone)]
pub struct RequestedToolCall {
    pub id: String,
    pub name: String,
    pub arguments_json: String,
}

/// Output produced by one streaming model completion.
#[derive(Debug, Default, Clone)]
pub struct TurnResponse {
    pub text: String,
    pub reasoning: String,
    pub tool_calls: Vec<RequestedToolCall>,
}

/// Incremental callbacks sent during a single LLM HTTP stream.
#[derive(Debug, Clone)]
pub enum StreamChunk {
    Text(String),
    Reasoning(String),
}

/// Bundled parameters for a single streaming model completion.
pub struct CompletionRequest<'a> {
    pub client: &'a Client,
    pub provider: &'a ProviderConfig,
    pub api_key: Option<&'a str>,
    pub model_id: &'a str,
    pub system_prompt: &'a str,
    pub history: &'a [ChatMessage],
    pub effort: ReasoningEffort,
}

pub fn build_http_client() -> Result<Client, String> {
    Client::builder()
        .user_agent(concat!("RiftCode/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))
}

pub async fn stream_completion(
    req: CompletionRequest<'_>,
    tx: mpsc::UnboundedSender<StreamChunk>,
) -> Result<TurnResponse, String> {
    match req.provider.protocol {
        ProviderProtocol::OpenAiCompat => stream_openai_compat(req, tx).await,
        ProviderProtocol::Anthropic => stream_anthropic(req, tx).await,
        ProviderProtocol::Gemini => stream_gemini(req, tx).await,
        ProviderProtocol::CliHarness => {
            Err("CLI harness providers use harness::run_cli_harness".to_string())
        }
    }
}

async fn stream_openai_compat(
    req_in: CompletionRequest<'_>,
    tx: mpsc::UnboundedSender<StreamChunk>,
) -> Result<TurnResponse, String> {
    let client = req_in.client;
    let provider = req_in.provider;
    let api_key = req_in.api_key;
    let model_id = req_in.model_id;
    let system_prompt = req_in.system_prompt;
    let history = req_in.history;
    let effort = req_in.effort;
    let base = provider.base_url.trim_end_matches('/');
    let url = format!("{base}/chat/completions");

    let mut messages = vec![json!({
        "role": "system",
        "content": system_prompt,
    })];
    for msg in history {
        match msg.role {
            MessageRole::System => {
                messages.push(json!({"role": "system", "content": msg.content}));
            }
            MessageRole::User => {
                messages.push(json!({"role": "user", "content": msg.content}));
            }
            MessageRole::Assistant => {
                let mut obj = json!({"role": "assistant", "content": msg.content});
                if !msg.tool_calls.is_empty() {
                    let calls: Vec<Value> = msg
                        .tool_calls
                        .iter()
                        .map(|tc| {
                            json!({
                                "id": tc.id,
                                "type": "function",
                                "function": {
                                    "name": tc.name,
                                    "arguments": tc.arguments_json,
                                }
                            })
                        })
                        .collect();
                    obj["tool_calls"] = Value::Array(calls);
                }
                messages.push(obj);
            }
            MessageRole::Tool => {
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": msg.tool_call_id.clone().unwrap_or_default(),
                    "content": msg.content,
                }));
            }
        }
    }

    let mut body = json!({
        "model": model_id,
        "messages": messages,
        "tools": tool_definitions(),
        "stream": true,
    });

    if model_id.starts_with("o3") || model_id.starts_with("o4") || model_id.contains("reasoner") {
        body["reasoning_effort"] = json!(effort.as_api_value());
    }

    let mut req = client.post(&url).json(&body);
    if let Some(key) = api_key {
        req = req.bearer_auth(key);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("request to {} failed: {e}", provider.name))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("{} returned HTTP {status}: {text}", provider.name));
    }

    let mut response = TurnResponse::default();
    let mut tool_acc: BTreeMap<usize, (String, String, String)> = BTreeMap::new();
    let mut parser = SseParser::new();
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let bytes = chunk_res.map_err(|e| format!("stream read error: {e}"))?;
        let text = String::from_utf8_lossy(&bytes);
        for ev in parser.push(&text) {
            if ev.data == "[DONE]" {
                break;
            }
            let Ok(v) = serde_json::from_str::<Value>(&ev.data) else {
                continue;
            };
            if let Some(err) = v
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
            {
                return Err(format!("{} error: {err}", provider.name));
            }
            let Some(delta) = v
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("delta"))
            else {
                continue;
            };

            if let Some(r) = delta
                .get("reasoning_content")
                .or_else(|| delta.get("reasoning"))
                .and_then(Value::as_str)
                && !r.is_empty()
            {
                response.reasoning.push_str(r);
                let _ = tx.send(StreamChunk::Reasoning(r.to_string()));
            }
            if let Some(c) = delta.get("content").and_then(Value::as_str)
                && !c.is_empty()
            {
                response.text.push_str(c);
                let _ = tx.send(StreamChunk::Text(c.to_string()));
            }
            if let Some(tcs) = delta.get("tool_calls").and_then(Value::as_array) {
                for tc in tcs {
                    let idx = tc.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let entry = tool_acc.entry(idx).or_default();
                    if let Some(id) = tc.get("id").and_then(Value::as_str) {
                        entry.0 = id.to_string();
                    }
                    if let Some(func) = tc.get("function") {
                        if let Some(n) = func.get("name").and_then(Value::as_str) {
                            entry.1.push_str(n);
                        }
                        if let Some(a) = func.get("arguments").and_then(Value::as_str) {
                            entry.2.push_str(a);
                        }
                    }
                }
            }
        }
    }

    for (_, (id, name, args)) in tool_acc {
        if !name.is_empty() {
            response.tool_calls.push(RequestedToolCall {
                id: if id.is_empty() {
                    format!("call_{}", uuid::Uuid::new_v4().simple())
                } else {
                    id
                },
                name,
                arguments_json: if args.is_empty() {
                    "{}".to_string()
                } else {
                    args
                },
            });
        }
    }

    Ok(response)
}

async fn stream_anthropic(
    req_in: CompletionRequest<'_>,
    tx: mpsc::UnboundedSender<StreamChunk>,
) -> Result<TurnResponse, String> {
    let client = req_in.client;
    let provider = req_in.provider;
    let api_key = req_in.api_key;
    let model_id = req_in.model_id;
    let system_prompt = req_in.system_prompt;
    let history = req_in.history;
    let effort = req_in.effort;
    let key = api_key.ok_or_else(|| {
        format!(
            "Missing API key for {}. Add it in Settings or set ANTHROPIC_API_KEY.",
            provider.name
        )
    })?;
    let base = provider.base_url.trim_end_matches('/');
    let url = format!("{base}/v1/messages");

    let mut messages = Vec::new();
    for msg in history {
        match msg.role {
            MessageRole::System => {}
            MessageRole::User => {
                messages.push(json!({"role": "user", "content": msg.content}));
            }
            MessageRole::Assistant => {
                let mut blocks = Vec::new();
                if !msg.content.is_empty() {
                    blocks.push(json!({"type": "text", "text": msg.content}));
                }
                for tc in &msg.tool_calls {
                    let input: Value =
                        serde_json::from_str(&tc.arguments_json).unwrap_or(json!({}));
                    blocks.push(json!({
                        "type": "tool_use",
                        "id": tc.id,
                        "name": tc.name,
                        "input": input,
                    }));
                }
                if !blocks.is_empty() {
                    messages.push(json!({"role": "assistant", "content": blocks}));
                }
            }
            MessageRole::Tool => {
                messages.push(json!({
                    "role": "user",
                    "content": [{
                        "type": "tool_result",
                        "tool_use_id": msg.tool_call_id.clone().unwrap_or_default(),
                        "content": msg.content,
                    }]
                }));
            }
        }
    }

    let tools: Vec<Value> = tool_definitions()
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|t| {
            let f = t.get("function")?;
            Some(json!({
                "name": f.get("name")?,
                "description": f.get("description")?,
                "input_schema": f.get("parameters")?,
            }))
        })
        .collect();

    let max_tokens = match effort {
        ReasoningEffort::Low => 4096,
        ReasoningEffort::Medium => 8192,
        ReasoningEffort::High => 16384,
    };

    let body = json!({
        "model": model_id,
        "max_tokens": max_tokens,
        "system": system_prompt,
        "messages": messages,
        "tools": tools,
        "stream": true,
    });

    let resp = client
        .post(&url)
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("request to {} failed: {e}", provider.name))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("{} returned HTTP {status}: {text}", provider.name));
    }

    let mut response = TurnResponse::default();
    let mut tool_acc: BTreeMap<usize, (String, String, String)> = BTreeMap::new();
    let mut parser = SseParser::new();
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let bytes = chunk_res.map_err(|e| format!("stream read error: {e}"))?;
        let text = String::from_utf8_lossy(&bytes);
        for ev in parser.push(&text) {
            let Ok(v) = serde_json::from_str::<Value>(&ev.data) else {
                continue;
            };
            let kind = ev
                .event
                .as_deref()
                .or_else(|| v.get("type").and_then(Value::as_str))
                .unwrap_or("");
            match kind {
                "error" => {
                    let msg = v
                        .get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(Value::as_str)
                        .unwrap_or("unknown error");
                    return Err(format!("{} error: {msg}", provider.name));
                }
                "content_block_start" => {
                    let idx = v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                    if let Some(block) = v.get("content_block")
                        && block.get("type").and_then(Value::as_str) == Some("tool_use")
                    {
                        let id = block
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let name = block
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        tool_acc.insert(idx, (id, name, String::new()));
                    }
                }
                "content_block_delta" => {
                    let idx = v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let Some(delta) = v.get("delta") else {
                        continue;
                    };
                    match delta.get("type").and_then(Value::as_str).unwrap_or("") {
                        "text_delta" => {
                            if let Some(t) = delta.get("text").and_then(Value::as_str) {
                                response.text.push_str(t);
                                let _ = tx.send(StreamChunk::Text(t.to_string()));
                            }
                        }
                        "thinking_delta" => {
                            if let Some(t) = delta.get("thinking").and_then(Value::as_str) {
                                response.reasoning.push_str(t);
                                let _ = tx.send(StreamChunk::Reasoning(t.to_string()));
                            }
                        }
                        "input_json_delta" => {
                            if let Some(pj) = delta.get("partial_json").and_then(Value::as_str)
                                && let Some(entry) = tool_acc.get_mut(&idx)
                            {
                                entry.2.push_str(pj);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    for (_, (id, name, args)) in tool_acc {
        if !name.is_empty() {
            response.tool_calls.push(RequestedToolCall {
                id: if id.is_empty() {
                    format!("call_{}", uuid::Uuid::new_v4().simple())
                } else {
                    id
                },
                name,
                arguments_json: if args.is_empty() {
                    "{}".to_string()
                } else {
                    args
                },
            });
        }
    }

    Ok(response)
}

async fn stream_gemini(
    req_in: CompletionRequest<'_>,
    tx: mpsc::UnboundedSender<StreamChunk>,
) -> Result<TurnResponse, String> {
    let client = req_in.client;
    let provider = req_in.provider;
    let api_key = req_in.api_key;
    let model_id = req_in.model_id;
    let system_prompt = req_in.system_prompt;
    let history = req_in.history;
    let _effort = req_in.effort;
    let key = api_key.ok_or_else(|| {
        format!(
            "Missing API key for {}. Add it in Settings or set GEMINI_API_KEY.",
            provider.name
        )
    })?;
    let base = provider.base_url.trim_end_matches('/');
    let url = format!("{base}/v1beta/models/{model_id}:streamGenerateContent?alt=sse");

    let mut contents = Vec::new();
    for msg in history {
        match msg.role {
            MessageRole::System => {}
            MessageRole::User => {
                contents.push(json!({"role": "user", "parts": [{"text": msg.content}]}));
            }
            MessageRole::Assistant => {
                let mut parts = Vec::new();
                if !msg.content.is_empty() {
                    parts.push(json!({"text": msg.content}));
                }
                for tc in &msg.tool_calls {
                    let args: Value = serde_json::from_str(&tc.arguments_json).unwrap_or(json!({}));
                    parts.push(json!({
                        "functionCall": {
                            "name": tc.name,
                            "args": args,
                        }
                    }));
                }
                if !parts.is_empty() {
                    contents.push(json!({"role": "model", "parts": parts}));
                }
            }
            MessageRole::Tool => {
                contents.push(json!({
                    "role": "user",
                    "parts": [{
                        "functionResponse": {
                            "name": msg.tool_call_id.clone().unwrap_or_else(|| "tool".to_string()),
                            "response": { "output": msg.content }
                        }
                    }]
                }));
            }
        }
    }

    let decls: Vec<Value> = tool_definitions()
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|t| {
            let f = t.get("function")?;
            Some(json!({
                "name": f.get("name")?,
                "description": f.get("description")?,
                "parameters": f.get("parameters")?,
            }))
        })
        .collect();

    let body = json!({
        "systemInstruction": { "parts": [{"text": system_prompt}] },
        "contents": contents,
        "tools": [{ "functionDeclarations": decls }],
    });

    let resp = client
        .post(&url)
        .header("x-goog-api-key", key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("request to {} failed: {e}", provider.name))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("{} returned HTTP {status}: {text}", provider.name));
    }

    let mut response = TurnResponse::default();
    let mut parser = SseParser::new();
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let bytes = chunk_res.map_err(|e| format!("stream read error: {e}"))?;
        let text = String::from_utf8_lossy(&bytes);
        for ev in parser.push(&text) {
            let Ok(v) = serde_json::from_str::<Value>(&ev.data) else {
                continue;
            };
            let Some(parts) = v
                .get("candidates")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("content"))
                .and_then(|c| c.get("parts"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            for part in parts {
                if let Some(t) = part.get("text").and_then(Value::as_str) {
                    if part
                        .get("thought")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    {
                        response.reasoning.push_str(t);
                        let _ = tx.send(StreamChunk::Reasoning(t.to_string()));
                    } else {
                        response.text.push_str(t);
                        let _ = tx.send(StreamChunk::Text(t.to_string()));
                    }
                }
                if let Some(fc) = part.get("functionCall")
                    && let Some(name) = fc.get("name").and_then(Value::as_str)
                {
                    let args = fc.get("args").cloned().unwrap_or(json!({}));
                    response.tool_calls.push(RequestedToolCall {
                        id: name.to_string(),
                        name: name.to_string(),
                        arguments_json: serde_json::to_string(&args)
                            .unwrap_or_else(|_| "{}".to_string()),
                    });
                }
            }
        }
    }

    Ok(response)
}
