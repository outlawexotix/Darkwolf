use crate::{frame, request, Capabilities, Error, Event, Message, Provider, Role, State};
use serde_json::{json, Value};

#[derive(Default)]
pub struct OpenAi {
    state: State,
    stop_seen: bool,
}
impl Provider for OpenAi {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            streaming: true,
            tool_calls: false,
        }
    }
    fn encode_request(&self, model: &str, prompt: &str) -> Result<Value, Error> {
        self.state.check()?;
        request(model, prompt)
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
        let mut wire = Vec::with_capacity(messages.len() + usize::from(system.is_some()));
        if let Some(sys) = system.filter(|s| !s.trim().is_empty()) {
            wire.push(json!({"role": "system", "content": sys}));
        }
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
        Ok(json!({"model": model, "messages": wire, "stream": true}))
    }
    fn event(&mut self, input: &str) -> Result<Option<Event>, Error> {
        self.state.check()?;
        let result = (|| {
            let Some((name, data)) = frame(input)? else {
                return Ok(None);
            };
            if name.is_some() {
                return Err(Error::Malformed);
            }
            if data == "[DONE]" {
                if !self.stop_seen {
                    return Err(Error::Malformed);
                }
                self.state.finish();
                return Ok(Some(Event::Done));
            }
            if self.stop_seen {
                return Err(Error::Malformed);
            }
            let value: Value = serde_json::from_str(&data).map_err(|_| Error::Malformed)?;
            let choices = value
                .get("choices")
                .and_then(Value::as_array)
                .ok_or(Error::Malformed)?;
            if choices.len() != 1 {
                return Err(Error::Malformed);
            }
            let choice = &choices[0];
            if choice.get("index").and_then(Value::as_u64) != Some(0) {
                return Err(Error::Malformed);
            }
            let delta = choice
                .get("delta")
                .and_then(Value::as_object)
                .ok_or(Error::Malformed)?;
            if delta.keys().any(|k| k != "role" && k != "content") {
                return Err(Error::Unsupported);
            }
            if let Some(role) = delta.get("role") {
                if role.as_str() != Some("assistant") {
                    return Err(Error::Malformed);
                }
            }
            if let Some(reason) = choice.get("finish_reason") {
                if !reason.is_null() && reason.as_str() != Some("stop") {
                    return Err(Error::Unsupported);
                }
            }
            let event = match delta.get("content") {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => Some(Event::Text(s.clone())),
                _ => return Err(Error::Malformed),
            };
            if choice.get("finish_reason").and_then(Value::as_str) == Some("stop") {
                self.stop_seen = true;
            }
            Ok(event)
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
