//! The Sela assistant (M6-01): a chat agent that runs on the operator's own
//! API key and can do anything the operator can. Framework-independent: the
//! provider protocols, the agent loop, the library and web tools. Tools that
//! need the operator window are sent to it as [`agent::Event::Screen`].
//! Design, privacy and limits: docs/assistant.md.
pub mod agent;
pub mod http;
pub mod library;
pub mod provider;
pub mod threads;
pub mod web;
pub mod wire;

use serde_json::Value;

/// One step of a conversation, in no provider's own shape.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    User(String),
    Assistant(Reply),
    Results(Vec<ToolResult>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<ToolCall>,
    /// The provider's own message, replayed as it was to the same provider:
    /// reasoning and signatures in it cannot be rebuilt.
    pub raw: Value,
    /// Which provider, protocol and address wrote `raw`.
    pub origin: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// `Err` holds arguments that were not a JSON object.
    pub input: Result<Value, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolResult {
    pub id: String,
    pub output: String,
    pub failed: bool,
}

/// A tool as every provider needs it: name, description, JSON Schema.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: &'static str,
    pub description: String,
    pub schema: Value,
}

/// Longest tool output sent back; longer ones say that they were cut.
pub const MAX_OUTPUT: usize = 60_000;

/// `text` cut to `max` bytes on a character boundary, with a note.
pub fn clip(mut text: String, max: usize) -> String {
    if text.len() > max {
        let mut end = max;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("\n[cut: the output was longer]");
    }
    text
}
