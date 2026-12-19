//! Offline protocol codecs. This crate performs no I/O and grants no authority.
use serde_json::{json, Value};

pub mod anthropic;
pub mod gemini;
pub mod openai;
pub mod responses;
mod stream;
pub use stream::SseStream;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Malformed,
    Unsupported,
    Cancelled,
    Finished,
    Failed,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Text(String),
    Done,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub streaming: bool,
    pub tool_calls: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

/// A codec instance belongs to a single request and must not be reused.
pub trait Provider {
    fn capabilities(&self) -> Capabilities;
    fn encode_request(&self, model: &str, prompt: &str) -> Result<Value, Error>;
    fn encode_messages(
        &self,
        model: &str,
        system: Option<&str>,
        messages: &[Message],
    ) -> Result<Value, Error> {
        let _ = (model, system, messages);
        Err(Error::Unsupported)
    }
    /// Decode one complete SSE frame; framing and UTF-8 validation belong to the caller.
    fn event(&mut self, frame: &str) -> Result<Option<Event>, Error>;
    /// Some protocols signal completion with a final frame followed by EOF.
    fn finish(&mut self) -> Result<(), Error> {
        Err(Error::Malformed)
    }
    fn cancel(&mut self);
}

#[derive(Default)]
pub(crate) struct State {
    cancelled: bool,
    finished: bool,
    failed: bool,
}
impl State {
    pub fn check(&self) -> Result<(), Error> {
        if self.cancelled {
            Err(Error::Cancelled)
        } else if self.failed {
            Err(Error::Failed)
        } else if self.finished {
            Err(Error::Finished)
        } else {
            Ok(())
        }
    }
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }
    pub fn fail(&mut self) {
        self.failed = true;
    }
    pub fn finish(&mut self) {
        self.finished = true;
    }
}

pub(crate) fn frame(input: &str) -> Result<Option<(Option<&str>, String)>, Error> {
    let mut event = None;
    let mut data = Vec::new();
    for line in input.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() || line.starts_with(':') {
            continue;
        }
        let (key, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match key {
            "event" => event = Some(value),
            "data" => data.push(value),
            _ => {}
        }
    }
    if data.is_empty() {
        return Ok(None);
    }
    Ok(Some((
        event.filter(|name| !name.is_empty()),
        data.join("\n"),
    )))
}
pub(crate) fn request(model: &str, prompt: &str) -> Result<Value, Error> {
    if model.trim().is_empty() {
        return Err(Error::Malformed);
    }
    Ok(json!({"model":model,"messages":[{"role":"user","content":prompt}],"stream":true}))
}
