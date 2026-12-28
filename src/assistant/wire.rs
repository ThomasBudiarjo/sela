//! The two chat protocols: request bodies from [`Turn`]s, and replies from
//! their server-sent event streams.
use super::{
    Reply, Tool, ToolCall, Turn,
    provider::{Endpoint, Protocol},
};
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader, Read};

/// What the operator sees while a reply arrives.
#[derive(Debug, PartialEq)]
pub enum Delta<'a> {
    Text(&'a str),
    Thinking,
    /// The provider itself is searching the web.
    Searching,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stop {
    Done,
    Tools,
    /// The provider paused a long turn: send the conversation again.
    Pause,
    Length,
    Refused(String),
}

const MAX_LINE: u64 = 16 << 20;
const MAX_TOKENS: u32 = 32_000;

pub fn request(endpoint: &Endpoint, system: &str, tools: &[Tool], turns: &[Turn]) -> Value {
    match endpoint.protocol {
        Protocol::Anthropic => anthropic_request(endpoint, system, tools, turns),
        Protocol::OpenAi => openai_request(endpoint, system, tools, turns),
    }
}

fn arguments(call: &ToolCall) -> Value {
    call.input.clone().unwrap_or_else(|_| json!({}))
}

fn anthropic_request(endpoint: &Endpoint, system: &str, tools: &[Tool], turns: &[Turn]) -> Value {
    let origin = endpoint.origin();
    let messages: Vec<Value> = turns
        .iter()
        .map(|turn| match turn {
            Turn::User(text) => json!({ "role": "user", "content": text }),
            Turn::Assistant(reply) if reply.origin == origin => {
                json!({ "role": "assistant", "content": reply.raw })
            }
            Turn::Assistant(reply) => {
                let mut content = Vec::new();
                if !reply.text.trim().is_empty() {
                    content.push(json!({ "type": "text", "text": reply.text }));
                }
                content.extend(reply.calls.iter().map(|call| {
                    json!({ "type": "tool_use", "id": call.id, "name": call.name,
                            "input": arguments(call) })
                }));
                json!({ "role": "assistant", "content": content })
            }
            Turn::Results(results) => {
                let content: Vec<Value> = results
                    .iter()
                    .map(|r| {
                        json!({ "type": "tool_result", "tool_use_id": r.id,
                                "content": r.output, "is_error": r.failed })
                    })
                    .collect();
                json!({ "role": "user", "content": content })
            }
        })
        .collect();
    let mut list: Vec<Value> = tools
        .iter()
        .map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.schema }))
        .collect();
    // Claude's own search needs no second key. A Brave key replaces it with
    // the `web_search` tool every provider gets (see `web::tools`).
    if endpoint.first_party && !tools.iter().any(|t| t.name == "web_search") {
        list.push(json!({ "type": "web_search_20250305", "name": "web_search", "max_uses": 8 }));
    }
    json!({
        "model": endpoint.model,
        "max_tokens": MAX_TOKENS,
        "system": system,
        "messages": messages,
        "tools": list,
        "cache_control": { "type": "ephemeral" },
        "stream": true,
    })
}

fn openai_request(endpoint: &Endpoint, system: &str, tools: &[Tool], turns: &[Turn]) -> Value {
    let origin = endpoint.origin();
    let mut messages = vec![json!({ "role": "system", "content": system })];
    for turn in turns {
        match turn {
            Turn::User(text) => messages.push(json!({ "role": "user", "content": text })),
            Turn::Assistant(reply) if reply.origin == origin => messages.push(reply.raw.clone()),
            Turn::Assistant(reply) => {
                let mut message = json!({ "role": "assistant", "content": reply.text });
                if !reply.calls.is_empty() {
                    message["tool_calls"] = reply
                        .calls
                        .iter()
                        .map(|call| {
                            json!({ "id": call.id, "type": "function", "function": {
                                "name": call.name, "arguments": arguments(call).to_string() } })
                        })
                        .collect();
                }
                messages.push(message);
            }
            Turn::Results(results) => messages.extend(
                results
                    .iter()
                    .map(|r| json!({ "role": "tool", "tool_call_id": r.id, "content": r.output })),
            ),
        }
    }
    let list: Vec<Value> = tools
        .iter()
        .map(|t| {
            json!({ "type": "function", "function": {
                "name": t.name, "description": t.description, "parameters": t.schema } })
        })
        .collect();
    let mut body = json!({ "model": endpoint.model, "messages": messages, "stream": true });
    if !list.is_empty() {
        // Some services refuse an empty list.
        body["tools"] = list.into();
    }
    body
}

/// Reads one streamed reply. `on` sees it arrive and returns false to stop.
/// `None` is a reply with nothing in it to keep.
pub fn read(
    endpoint: &Endpoint,
    body: impl Read,
    on: &mut dyn FnMut(Delta) -> bool,
) -> Result<(Option<Reply>, Stop), String> {
    let mut reader = BufReader::new(body);
    let mut anthropic = Anthropic::default();
    let mut openai = OpenAi::default();
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = (&mut reader)
            .take(MAX_LINE)
            .read_until(b'\n', &mut line)
            .map_err(|e| format!("the connection broke: {e}"))?;
        if read as u64 == MAX_LINE {
            return Err("the provider sent an oversized message".into());
        }
        if read == 0 {
            break;
        }
        // Event names repeat the `type` inside the data, so data is enough.
        let Some(data) = line.strip_prefix(b"data:") else {
            continue;
        };
        let data = data.trim_ascii();
        if data == b"[DONE]" {
            openai.ended = true;
            break;
        }
        let event: Value = serde_json::from_slice(data)
            .map_err(|_| "the provider sent a message Sela cannot read".to_owned())?;
        if let Some(error) = event.get("error").filter(|e| !e.is_null()) {
            let message = error["message"].as_str().or(error.as_str());
            return Err(message.unwrap_or("the provider reported an error").into());
        }
        let go_on = match endpoint.protocol {
            Protocol::Anthropic => anthropic.event(event, on),
            Protocol::OpenAi => openai.event(&event, on),
        };
        if !go_on {
            return Err(STOPPED.into());
        }
        if anthropic.ended {
            break;
        }
    }
    match endpoint.protocol {
        Protocol::Anthropic => anthropic.finish(endpoint.origin()),
        Protocol::OpenAi => openai.finish(endpoint.origin()),
    }
}

/// The error of a reply the operator stopped.
pub const STOPPED: &str = "stopped";
const CUT: &str = "the connection ended before the reply did";

fn call(id: &str, name: &str, json: &str) -> ToolCall {
    let text = if json.trim().is_empty() { "{}" } else { json };
    let input = match serde_json::from_str::<Value>(text) {
        Ok(value) if value.is_object() => Ok(value),
        _ => Err("the arguments were not a JSON object".into()),
    };
    ToolCall {
        id: id.into(),
        name: name.into(),
        input,
    }
}

fn append(target: &mut Value, text: &str) {
    match target {
        Value::String(s) => s.push_str(text),
        other => *other = text.into(),
    }
}

#[derive(Default)]
struct Anthropic {
    blocks: Vec<Value>,
    /// Tool arguments still arriving, per block.
    partial: Vec<String>,
    stop: Option<String>,
    refusal: String,
    ended: bool,
}

impl Anthropic {
    fn event(&mut self, mut event: Value, on: &mut dyn FnMut(Delta) -> bool) -> bool {
        let index = event["index"].as_u64().unwrap_or(0) as usize;
        match event["type"].as_str().unwrap_or("") {
            "content_block_start" if index == self.blocks.len() => {
                let block = event["content_block"].take();
                let kind = block["type"].as_str().unwrap_or("").to_owned();
                let text = block["text"].as_str().unwrap_or("").to_owned();
                self.blocks.push(block);
                self.partial.push(String::new());
                return match kind.as_str() {
                    "text" if !text.is_empty() => on(Delta::Text(&text)),
                    "thinking" => on(Delta::Thinking),
                    "server_tool_use" => on(Delta::Searching),
                    _ => true,
                };
            }
            "content_block_delta" => {
                let Some(block) = self.blocks.get_mut(index) else {
                    return true;
                };
                let delta = &event["delta"];
                let text = |name: &str| delta[name].as_str().unwrap_or("");
                match delta["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        append(&mut block["text"], text("text"));
                        return on(Delta::Text(text("text")));
                    }
                    "thinking_delta" => {
                        append(&mut block["thinking"], text("thinking"));
                        return on(Delta::Thinking);
                    }
                    "signature_delta" => block["signature"] = text("signature").into(),
                    "input_json_delta" => self.partial[index].push_str(text("partial_json")),
                    "citations_delta" => {
                        if !block["citations"].is_array() {
                            block["citations"] = json!([]);
                        }
                        if let Some(list) = block["citations"].as_array_mut() {
                            list.push(delta["citation"].clone());
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                if let Some(json) = self.partial.get(index).filter(|json| !json.is_empty())
                    && let Ok(input) = serde_json::from_str::<Value>(json)
                {
                    self.blocks[index]["input"] = input;
                }
            }
            "message_delta" => {
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    self.stop = Some(reason.into());
                }
                if let Some(why) = event["delta"]["stop_details"]["explanation"].as_str() {
                    self.refusal = why.into();
                }
            }
            "message_stop" => self.ended = true,
            _ => {}
        }
        // Pings also give the operator's Stop a chance.
        on(Delta::Text(""))
    }

    fn finish(self, origin: String) -> Result<(Option<Reply>, Stop), String> {
        let stop = match self.stop.as_deref() {
            None => return Err(CUT.into()),
            Some("tool_use") => Stop::Tools,
            Some("pause_turn") => Stop::Pause,
            Some("max_tokens" | "model_context_window_exceeded") => Stop::Length,
            Some("refusal") => return Ok((None, Stop::Refused(self.refusal))),
            Some("schema_enforcement_failed") => {
                return Err("the model's tool call did not match its schema; try again".into());
            }
            Some(_) => Stop::Done,
        };
        let mut calls = Vec::new();
        let mut content = Vec::new();
        for (block, json) in self.blocks.into_iter().zip(&self.partial) {
            match block["type"].as_str().unwrap_or("") {
                // Only a finished turn's calls are whole.
                "tool_use" if stop != Stop::Tools => continue,
                "tool_use" => {
                    let field = |name: &str| block[name].as_str().unwrap_or("").to_owned();
                    let mut made = call(&field("id"), &field("name"), json);
                    if json.is_empty() && block["input"].is_object() {
                        made.input = Ok(block["input"].clone());
                    }
                    calls.push(made);
                }
                // The service refuses empty text when it is sent back.
                "text" if block["text"].as_str().is_none_or(str::is_empty) => continue,
                _ => {}
            }
            content.push(block);
        }
        // A cut-off turn may end in reasoning alone, which cannot be replayed.
        if stop == Stop::Length {
            while content
                .last()
                .is_some_and(|b| b["type"] != "text" && b["type"] != "web_search_tool_result")
            {
                content.pop();
            }
        }
        let text = content
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect();
        let reply = (!content.is_empty()).then(|| Reply {
            text,
            calls,
            raw: content.into(),
            origin,
        });
        Ok((reply, stop))
    }
}

#[derive(Default)]
struct OpenAi {
    text: String,
    /// `reasoning_content`, `reasoning_details`: some services want their own
    /// reasoning back with the tool results.
    extra: Map<String, Value>,
    calls: Vec<Value>,
    finish: Option<String>,
    ended: bool,
}

impl OpenAi {
    fn event(&mut self, event: &Value, on: &mut dyn FnMut(Delta) -> bool) -> bool {
        let choice = &event["choices"][0];
        if let Some(reason) = choice["finish_reason"].as_str() {
            self.finish = Some(reason.into());
        }
        // A service that ignores `stream` sends the whole message at once.
        let delta = match choice.get("delta") {
            Some(delta) => delta,
            None => &choice["message"],
        };
        let mut go_on = true;
        match &delta["content"] {
            Value::String(text) => {
                self.text.push_str(text);
                go_on &= on(Delta::Text(text));
            }
            Value::Array(parts) => {
                for text in parts.iter().filter_map(|part| part["text"].as_str()) {
                    self.text.push_str(text);
                    go_on &= on(Delta::Text(text));
                }
            }
            _ => {}
        }
        if let Some(text) = delta["reasoning_content"].as_str() {
            let kept = self.extra.entry("reasoning_content");
            append(kept.or_insert_with(|| "".into()), text);
            go_on &= on(Delta::Thinking);
        }
        if let Some(details) = delta["reasoning_details"].as_array() {
            let kept = self.extra.entry("reasoning_details");
            if let Some(list) = kept.or_insert_with(|| json!([])).as_array_mut() {
                list.extend(details.iter().cloned());
            }
            go_on &= on(Delta::Thinking);
        }
        for part in delta["tool_calls"].as_array().into_iter().flatten() {
            self.tool_part(part);
        }
        go_on && on(Delta::Text(""))
    }

    fn tool_part(&mut self, part: &Value) {
        let id = part["id"].as_str().filter(|id| !id.is_empty());
        // Services that send calls whole may leave the index out or at zero.
        let index = match part["index"].as_u64().map(|i| i as usize) {
            Some(i) if id.is_none_or(|id| self.calls.get(i).is_none_or(|c| c["id"] == *id)) => i,
            _ if id.is_some() => self.calls.len(),
            _ => self.calls.len().saturating_sub(1),
        };
        if index >= self.calls.len() {
            self.calls
                .push(json!({ "id": id.unwrap_or(""), "type": "function",
                "function": { "name": "", "arguments": "" } }));
        }
        let at = index.min(self.calls.len() - 1);
        let kept = &mut self.calls[at];
        for name in ["name", "arguments"] {
            match &part["function"][name] {
                Value::String(text) => append(&mut kept["function"][name], text),
                Value::Null => {}
                other => append(&mut kept["function"][name], &other.to_string()),
            }
        }
        // Gemini signs its calls here and wants the signature back.
        if let Some(extra) = part.get("extra_content") {
            kept["extra_content"] = extra.clone();
        }
    }

    fn finish(mut self, origin: String) -> Result<(Option<Reply>, Stop), String> {
        if self.finish.is_none() && !self.ended {
            return Err(CUT.into());
        }
        let length = self.finish.as_deref() == Some("length");
        if self.finish.as_deref() == Some("content_filter") {
            return Ok((None, Stop::Refused(String::new())));
        }
        if length {
            self.calls.clear();
        }
        for (n, call) in self.calls.iter_mut().enumerate() {
            if call["id"] == "" {
                call["id"] = format!("call_{n}_{}", self.text.len()).into();
            }
        }
        let calls: Vec<ToolCall> = self
            .calls
            .iter()
            .map(|c| {
                let field = |value: &Value| value.as_str().unwrap_or("").to_owned();
                call(
                    &field(&c["id"]),
                    &field(&c["function"]["name"]),
                    &field(&c["function"]["arguments"]),
                )
            })
            .collect();
        // Arguments the service itself cannot parse would fail every later
        // request; the error result already tells the model.
        for (kept, made) in self.calls.iter_mut().zip(&calls) {
            if made.input.is_err() || kept["function"]["arguments"] == "" {
                kept["function"]["arguments"] = "{}".into();
            }
        }
        let stop = if !calls.is_empty() {
            Stop::Tools
        } else if length {
            Stop::Length
        } else {
            Stop::Done
        };
        if self.text.is_empty() && calls.is_empty() {
            return Ok((None, stop));
        }
        let mut raw = self.extra;
        raw.insert("role".into(), "assistant".into());
        raw.insert("content".into(), self.text.clone().into());
        if !self.calls.is_empty() {
            raw.insert("tool_calls".into(), self.calls.into());
        }
        let reply = Reply {
            text: self.text,
            calls,
            raw: raw.into(),
            origin,
        };
        Ok((Some(reply), stop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::{ToolResult, provider::Settings};

    fn endpoint(provider: &str) -> Endpoint {
        let mut settings = Settings {
            provider: provider.into(),
            ..Default::default()
        };
        settings.choice().model = "test-model".into();
        settings.endpoint(Some("key".into()))
    }

    fn stream(events: &[Value]) -> Vec<u8> {
        events
            .iter()
            .flat_map(|e| format!("event: x\ndata: {e}\n\n").into_bytes())
            .collect()
    }

    fn read_all(e: &Endpoint, body: &[u8]) -> (Result<(Option<Reply>, Stop), String>, String) {
        let mut seen = String::new();
        let result = read(e, body, &mut |delta| {
            if let Delta::Text(text) = delta {
                seen.push_str(text);
            }
            true
        });
        (result, seen)
    }

    fn claude_turn() -> Vec<Value> {
        vec![
            json!({"type":"message_start","message":{}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig"}}),
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"ping"}),
            json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Look"}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"ing"}}),
            json!({"type":"content_block_stop","index":1}),
            json!({"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"t1","name":"search_songs","input":{}}}),
            json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"query\":"}}),
            json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"\"har\"}"}}),
            json!({"type":"content_block_stop","index":2}),
        ]
    }

    #[test]
    fn claude_streams_become_a_reply_that_replays_unchanged() {
        let e = endpoint("anthropic");
        let mut events = claude_turn();
        events.push(json!({"type":"message_delta","delta":{"stop_reason":"tool_use"}}));
        events.push(json!({"type":"message_stop"}));
        let (result, seen) = read_all(&e, &stream(&events));
        let (reply, stop) = result.unwrap();
        let reply = reply.unwrap();
        assert_eq!((seen.as_str(), stop), ("Looking", Stop::Tools));
        assert_eq!(reply.calls[0].input, Ok(json!({"query":"har"})));
        let turns = [
            Turn::User("hi".into()),
            Turn::Assistant(reply),
            Turn::Results(vec![ToolResult {
                id: "t1".into(),
                output: "none".into(),
                failed: false,
            }]),
        ];
        let body = request(&e, "sys", &[], &turns);
        assert_eq!(body["messages"][1]["content"][0]["signature"], "sig");
        assert_eq!(body["messages"][1]["content"][2]["input"]["query"], "har");
        assert_eq!(body["messages"][2]["content"][0]["tool_use_id"], "t1");
        assert_eq!(body["tools"][0]["type"], "web_search_20250305");

        // Another provider gets the text and the call, not Claude's blocks.
        let other = request(&endpoint("openai"), "sys", &[], &turns);
        assert_eq!(other["messages"][2]["content"], "Looking");
        assert_eq!(
            other["messages"][2]["tool_calls"][0]["function"]["arguments"],
            r#"{"query":"har"}"#
        );
        assert_eq!(other["messages"][3]["tool_call_id"], "t1");
        assert!(!other.to_string().contains("sig"));
    }

    #[test]
    fn a_cut_off_claude_turn_runs_and_replays_no_half_call() {
        let e = endpoint("anthropic");
        let mut events = claude_turn();
        assert_eq!(read_all(&e, &stream(&events)).0, Err(CUT.into()));
        events.push(json!({"type":"message_delta","delta":{"stop_reason":"max_tokens"}}));
        events.push(json!({"type":"message_stop"}));
        let (reply, stop) = read_all(&e, &stream(&events)).0.unwrap();
        let reply = reply.unwrap();
        assert_eq!(stop, Stop::Length);
        assert!(reply.calls.is_empty());
        assert_eq!(reply.raw.as_array().unwrap().len(), 2, "no tool_use");
    }

    #[test]
    fn openai_calls_arrive_in_parts_or_whole() {
        let e = endpoint("openai");
        let part = |delta: Value| json!({"choices":[{"delta":delta}]});
        let mut body = stream(&[
            part(json!({"role":"assistant","content":null,"reasoning_content":"hm"})),
            part(
                json!({"tool_calls":[{"index":0,"id":"a","function":{"name":"one","arguments":""}}]}),
            ),
            part(json!({"tool_calls":[{"index":0,"function":{"arguments":"{\"x\":"}}]})),
            part(json!({"tool_calls":[{"index":0,"function":{"arguments":"1}"}}]})),
            part(
                json!({"tool_calls":[{"index":1,"id":"b","function":{"name":"two","arguments":"nope"}}]}),
            ),
            json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}]}),
        ]);
        body.extend(b"data: [DONE]\n\n");
        let (reply, stop) = read_all(&e, &body).0.unwrap();
        let reply = reply.unwrap();
        assert_eq!(stop, Stop::Tools);
        assert_eq!(reply.calls[0].input, Ok(json!({"x":1})));
        assert!(reply.calls[1].input.is_err());
        assert_eq!(reply.raw["reasoning_content"], "hm");
        assert_eq!(reply.raw["tool_calls"][1]["function"]["arguments"], "{}");

        // Gemini and Ollama: whole calls, index zero or none, "stop".
        let whole = stream(&[
            part(json!({"tool_calls":[
                {"index":0,"id":"a","function":{"name":"one","arguments":"{}"},"extra_content":{"google":{"thought_signature":"s"}}},
                {"index":0,"id":"b","function":{"name":"two","arguments":{"y":2}}}]})),
            json!({"choices":[{"delta":{"content":""},"finish_reason":"stop"}]}),
        ]);
        let (reply, stop) = read_all(&e, &whole).0.unwrap();
        let reply = reply.unwrap();
        assert_eq!((stop, reply.calls.len()), (Stop::Tools, 2));
        assert_eq!(reply.calls[1].input, Ok(json!({"y":2})));
        assert!(reply.raw["tool_calls"][0]["extra_content"].is_object());
    }

    #[test]
    fn errors_inside_a_stream_and_a_stop_are_reported() {
        let e = endpoint("openai");
        let body = stream(&[json!({"error":{"message":"quota"}})]);
        assert_eq!(read_all(&e, &body).0, Err("quota".into()));
        let body = stream(&[json!({"choices":[{"delta":{"content":"a"}}]})]);
        assert_eq!(read(&e, &body[..], &mut |_| false), Err(STOPPED.into()));
        assert_eq!(read_all(&e, &body).0, Err(CUT.into()));
        let refused = stream(&[
            json!({"type":"message_delta","delta":{"stop_reason":"refusal","stop_details":{"explanation":"no"}}}),
        ]);
        let result = read_all(&endpoint("anthropic"), &refused).0;
        assert_eq!(result, Ok((None, Stop::Refused("no".into()))));
    }
}
