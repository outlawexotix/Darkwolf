//! Gemini Developer API text streaming. Model selection is carried in the URL.
use crate::{frame, Capabilities, Error, Event, Message, Provider, Role, State};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Gemini {
    state: State,
    stopped: bool,
}

pub fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 200
        && model.as_bytes()[0].is_ascii_alphanumeric()
        && model
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

impl Provider for Gemini {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            streaming: true,
            tool_calls: false,
        }
    }

    fn encode_request(&self, model: &str, prompt: &str) -> Result<Value, Error> {
        self.state.check()?;
        if !valid_model(model) {
            return Err(Error::Malformed);
        }
        Ok(json!({"contents":[{"role":"user","parts":[{"text":prompt}]}]}))
    }

    fn encode_messages(
        &self,
        model: &str,
        system: Option<&str>,
        messages: &[Message],
    ) -> Result<Value, Error> {
        self.state.check()?;
        if !valid_model(model) || messages.is_empty() {
            return Err(Error::Malformed);
        }
        let mut contents = Vec::with_capacity(messages.len());
        for msg in messages {
            if msg.content.is_empty() {
                return Err(Error::Malformed);
            }
            let role = match msg.role {
                Role::User => "user",
                Role::Assistant => "model",
            };
            contents.push(json!({"role": role, "parts": [{"text": msg.content}]}));
        }
        let mut body = json!({"contents": contents});
        if let Some(sys) = system.filter(|s| !s.trim().is_empty()) {
            body["systemInstruction"] = json!({"parts": [{"text": sys}]});
        }
        Ok(body)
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
            let value: Value = serde_json::from_str(&data).map_err(|_| Error::Malformed)?;
            if value.get("error").is_some() {
                return Err(Error::Failed);
            }
            if let Some(reason) = value
                .pointer("/promptFeedback/blockReason")
                .and_then(Value::as_str)
            {
                if reason != "BLOCK_REASON_UNSPECIFIED" {
                    return Err(Error::Unsupported);
                }
            }
            let Some(candidates) = value.get("candidates") else {
                return if value.get("usageMetadata").is_some()
                    || value.get("modelVersion").is_some()
                    || value.get("responseId").is_some()
                    || value.get("promptFeedback").is_some()
                {
                    Ok(None)
                } else {
                    Err(Error::Malformed)
                };
            };
            let candidates = candidates.as_array().ok_or(Error::Malformed)?;
            if candidates.len() != 1 || self.stopped {
                return Err(Error::Malformed);
            }
            let candidate = &candidates[0];
            if candidate
                .get("index")
                .is_some_and(|v| v.as_u64() != Some(0))
            {
                return Err(Error::Unsupported);
            }
            let mut text = String::new();
            if let Some(content) = candidate.get("content") {
                if content
                    .get("role")
                    .is_some_and(|v| v.as_str() != Some("model"))
                {
                    return Err(Error::Malformed);
                }
                let parts = content
                    .get("parts")
                    .and_then(Value::as_array)
                    .ok_or(Error::Malformed)?;
                for part in parts {
                    let fields = part.as_object().ok_or(Error::Malformed)?;
                    if fields
                        .keys()
                        .any(|k| !matches!(k.as_str(), "text" | "thought" | "thoughtSignature"))
                    {
                        return Err(Error::Unsupported);
                    }
                    if fields.get("thought").is_some_and(|v| !v.is_boolean()) {
                        return Err(Error::Malformed);
                    }
                    if let Some(piece) = fields.get("text") {
                        let piece = piece.as_str().ok_or(Error::Malformed)?;
                        if fields.get("thought").and_then(Value::as_bool) != Some(true) {
                            text.push_str(piece);
                        }
                    } else if !fields.contains_key("thoughtSignature") {
                        return Err(Error::Malformed);
                    }
                }
            }
            if let Some(reason) = candidate.get("finishReason") {
                match reason.as_str() {
                    Some("STOP") => self.stopped = true,
                    None if reason.is_null() => {}
                    Some("FINISH_REASON_UNSPECIFIED") => {}
                    _ => return Err(Error::Unsupported),
                }
            }
            Ok((!text.is_empty()).then_some(Event::Text(text)))
        })();
        if result.is_err() {
            self.state.fail();
        }
        result
    }

    fn finish(&mut self) -> Result<(), Error> {
        self.state.check()?;
        if !self.stopped {
            self.state.fail();
            return Err(Error::Malformed);
        }
        self.state.finish();
        Ok(())
    }

    fn cancel(&mut self) {
        self.state.cancel();
    }
}
