use crate::{frame, request, Capabilities, Error, Event, Message, Provider, Role, State};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Anthropic {
    state: State,
    started: bool,
    block: bool,
    block_done: bool,
    reason_seen: bool,
}
impl Provider for Anthropic {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            streaming: true,
            tool_calls: false,
        }
    }
    fn encode_request(&self, model: &str, prompt: &str) -> Result<Value, Error> {
        self.state.check()?;
        let mut value = request(model, prompt)?;
        value["max_tokens"] = 1024.into();
        Ok(value)
    }
    fn encode_messages(
        &self,
        model: &str,
        system: Option<&str>,
        messages: &[Message],
    ) -> Result<Value, Error> {
        self.state.check()?;
        if model.trim().is_empty() || messages.is_empty() {
            return Err(Error::Malformed);
        }
        let mut wire = Vec::with_capacity(messages.len());
        for msg in messages {
            if msg.content.is_empty() {
                return Err(Error::Malformed);
            }
            let role = match msg.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            wire.push(json!({"role": role, "content": msg.content}));
        }
        let mut body = json!({
            "model": model,
            "max_tokens": 1024,
            "messages": wire,
            "stream": true
        });
        if let Some(sys) = system.filter(|s| !s.trim().is_empty()) {
            body["system"] = json!(sys);
        }
        Ok(body)
    }
    fn event(&mut self, input: &str) -> Result<Option<Event>, Error> {
        self.state.check()?;
        let result = (|| {
            let Some((name, data)) = frame(input)? else {
                return Ok(None);
            };
            let value: Value = serde_json::from_str(&data).map_err(|_| Error::Malformed)?;
            let kind = value
                .get("type")
                .and_then(Value::as_str)
                .ok_or(Error::Malformed)?;
            if name != Some(kind) {
                return Err(Error::Malformed);
            }
            match kind {
                "ping" => Ok(None),
                "message_start" if !self.started => {
                    if value.pointer("/message/role").and_then(Value::as_str) != Some("assistant")
                        || value
                            .pointer("/message/content")
                            .and_then(Value::as_array)
                            .map(|v| v.is_empty())
                            != Some(true)
                    {
                        return Err(Error::Malformed);
                    }
                    self.started = true;
                    Ok(None)
                }
                "content_block_start" if self.started && !self.block && !self.block_done => {
                    if value.get("index").and_then(Value::as_u64) != Some(0)
                        || value.pointer("/content_block/type").and_then(Value::as_str)
                            != Some("text")
                        || value.pointer("/content_block/text").and_then(Value::as_str) != Some("")
                    {
                        return Err(Error::Unsupported);
                    }
                    self.block = true;
                    Ok(None)
                }
                "content_block_delta" if self.block => {
                    if value.get("index").and_then(Value::as_u64) != Some(0)
                        || value.pointer("/delta/type").and_then(Value::as_str)
                            != Some("text_delta")
                    {
                        return Err(Error::Unsupported);
                    }
                    let text = value
                        .pointer("/delta/text")
                        .and_then(Value::as_str)
                        .ok_or(Error::Malformed)?;
                    Ok(Some(Event::Text(text.to_owned())))
                }
                "content_block_stop"
                    if self.block && value.get("index").and_then(Value::as_u64) == Some(0) =>
                {
                    self.block = false;
                    self.block_done = true;
                    Ok(None)
                }
                "message_delta" if self.started && self.block_done && !self.reason_seen => {
                    if value.pointer("/delta/stop_reason").and_then(Value::as_str)
                        != Some("end_turn")
                    {
                        return Err(Error::Unsupported);
                    }
                    self.reason_seen = true;
                    Ok(None)
                }
                "message_stop" if self.started && self.block_done && self.reason_seen => {
                    self.state.finish();
                    Ok(Some(Event::Done))
                }
                _ => Err(Error::Malformed),
            }
        })();
        if result.is_err() {
            self.state.fail();
        }
        result
    }
    fn cancel(&mut self) {
        self.state.cancel();
    }
}
