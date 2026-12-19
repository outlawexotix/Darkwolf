//! Text-only OpenAI Responses API codec. No tool calls are executed or exposed.
use crate::{frame, Capabilities, Error, Event, Message, Provider, Role, State};
use serde_json::{json, Value};

#[derive(Default)]
pub struct OpenAiResponses {
    state: State,
    streamed_text: String,
}

fn valid_item(item: &Value) -> Result<(), Error> {
    match item.get("type").and_then(Value::as_str) {
        Some("reasoning") => Ok(()),
        Some("message") if item.get("role").and_then(Value::as_str) == Some("assistant") => {
            let parts = item
                .get("content")
                .and_then(Value::as_array)
                .ok_or(Error::Malformed)?;
            for part in parts {
                if part.get("type").and_then(Value::as_str) != Some("output_text") {
                    return Err(Error::Unsupported);
                }
                if part.get("text").and_then(Value::as_str).is_none() {
                    return Err(Error::Malformed);
                }
            }
            Ok(())
        }
        Some(_) => Err(Error::Unsupported),
        None => Err(Error::Malformed),
    }
}

impl Provider for OpenAiResponses {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            streaming: true,
            tool_calls: false,
        }
    }

    fn encode_request(&self, model: &str, prompt: &str) -> Result<Value, Error> {
        self.encode_messages(
            model,
            None,
            &[Message {
                role: Role::User,
                content: prompt.to_owned(),
            }],
        )
    }

    fn encode_messages(
        &self,
        model: &str,
        system: Option<&str>,
        messages: &[Message],
    ) -> Result<Value, Error> {
        self.state.check()?;
        if model.trim().is_empty()
            || messages.is_empty()
            || messages.iter().any(|message| message.content.is_empty())
        {
            return Err(Error::Malformed);
        }
        let input: Vec<_> = messages
            .iter()
            .map(|message| {
                let role = match message.role {
                    Role::User => "user",
                    Role::Assistant => "assistant",
                };
                json!({"role": role, "content": message.content})
            })
            .collect();
        let mut body = json!({"model": model, "input": input, "stream": true, "store": false});
        if let Some(system) = system.filter(|s| !s.trim().is_empty()) {
            body["instructions"] = json!(system);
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
            if name.is_some_and(|name| name != kind) {
                return Err(Error::Malformed);
            }
            match kind {
                "response.output_text.delta" => {
                    let delta = value
                        .get("delta")
                        .and_then(Value::as_str)
                        .ok_or(Error::Malformed)?;
                    if self
                        .streamed_text
                        .len()
                        .checked_add(delta.len())
                        .is_none_or(|n| n > 1024 * 1024)
                    {
                        return Err(Error::Malformed);
                    }
                    self.streamed_text.push_str(delta);
                    Ok(Some(Event::Text(delta.to_owned())))
                }
                "response.output_item.added" | "response.output_item.done" => {
                    valid_item(value.get("item").ok_or(Error::Malformed)?)?;
                    Ok(None)
                }
                "response.content_part.added" | "response.content_part.done" => {
                    let part = value.get("part").ok_or(Error::Malformed)?;
                    match part.get("type").and_then(Value::as_str) {
                        Some("output_text") | Some("reasoning_text") => Ok(None),
                        Some(_) => Err(Error::Unsupported),
                        None => Err(Error::Malformed),
                    }
                }
                "response.completed" => {
                    let response = value.get("response").ok_or(Error::Malformed)?;
                    if response.get("status").and_then(Value::as_str) != Some("completed")
                        || response.get("error").is_some_and(|v| !v.is_null())
                        || response
                            .get("incomplete_details")
                            .is_some_and(|v| !v.is_null())
                    {
                        return Err(Error::Failed);
                    }
                    let items = response
                        .get("output")
                        .and_then(Value::as_array)
                        .ok_or(Error::Malformed)?;
                    let mut final_text = String::new();
                    for item in items {
                        valid_item(item)?;
                        if item.get("type").and_then(Value::as_str) == Some("message") {
                            for part in item["content"].as_array().ok_or(Error::Malformed)? {
                                final_text.push_str(part["text"].as_str().ok_or(Error::Malformed)?);
                            }
                        }
                    }
                    if final_text != self.streamed_text {
                        return Err(Error::Malformed);
                    }
                    self.state.finish();
                    Ok(Some(Event::Done))
                }
                // Lifecycle and reasoning metadata never become visible output.
                "response.created"
                | "response.queued"
                | "response.in_progress"
                | "response.output_text.done"
                | "response.output_text.annotation.added"
                | "response.reasoning_summary_part.added"
                | "response.reasoning_summary_part.done"
                | "response.reasoning_summary_text.delta"
                | "response.reasoning_summary_text.done"
                | "response.reasoning_text.delta"
                | "response.reasoning_text.done" => Ok(None),
                "error" | "response.error" | "response.failed" | "response.incomplete" => {
                    Err(Error::Failed)
                }
                _ => Err(Error::Unsupported),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SseStream;

    fn frame(kind: &str, fields: Value) -> String {
        let mut value = fields;
        value["type"] = json!(kind);
        format!("event: {kind}\r\ndata: {value}\r\n\r\n")
    }

    fn completed(text: &str) -> String {
        frame(
            "response.completed",
            json!({"response": {
                "status": "completed", "error": null, "incomplete_details": null,
                "output": [{"type": "message", "role": "assistant", "content": [
                    {"type": "output_text", "text": text}
                ]}]
            }}),
        )
    }

    #[test]
    fn encodes_text_conversation_without_storage() {
        let messages = [
            Message {
                role: Role::User,
                content: "hello".into(),
            },
            Message {
                role: Role::Assistant,
                content: "hi".into(),
            },
            Message {
                role: Role::User,
                content: "again".into(),
            },
        ];
        let body = OpenAiResponses::default()
            .encode_messages("model", Some("rules"), &messages)
            .unwrap();
        assert_eq!(
            body,
            json!({"model":"model", "instructions":"rules", "input":[
            {"role":"user", "content":"hello"}, {"role":"assistant", "content":"hi"},
            {"role":"user", "content":"again"}], "stream":true, "store":false})
        );
        assert!(OpenAiResponses::default()
            .encode_messages("", None, &messages)
            .is_err());
        assert!(OpenAiResponses::default()
            .encode_messages("model", None, &[])
            .is_err());
    }

    #[test]
    fn streams_text_across_byte_and_utf8_boundaries() {
        let data = [
            frame(
                "response.created",
                json!({"response":{"status":"in_progress"}}),
            ),
            frame(
                "response.output_item.added",
                json!({"item":{"type":"reasoning"}}),
            ),
            frame(
                "response.reasoning_summary_text.delta",
                json!({"delta":"private"}),
            ),
            frame(
                "response.output_item.added",
                json!({"item":{
                "type":"message", "role":"assistant", "content":[]}}),
            ),
            frame(
                "response.content_part.added",
                json!({"part":{"type":"output_text", "text":""}}),
            ),
            frame("response.output_text.delta", json!({"delta":"hé"})),
            frame("response.output_text.delta", json!({"delta":"llo"})),
            frame("response.output_text.done", json!({"text":"héllo"})),
            completed("héllo"),
        ]
        .concat();
        let mut stream = SseStream::new(OpenAiResponses::default());
        let mut text = String::new();
        let mut done = 0;
        for byte in data.as_bytes() {
            for event in stream.push(&[*byte]).unwrap() {
                match event {
                    Event::Text(piece) => text.push_str(&piece),
                    Event::Done => done += 1,
                }
            }
        }
        assert_eq!(text, "héllo");
        assert_eq!(done, 1);
        assert!(stream.finish().is_ok());
        assert!(stream.push(b"extra").is_err());
    }

    #[test]
    fn rejects_errors_tools_refusals_and_mismatched_completion() {
        let invalid = [
            frame("response.failed", json!({"response":{"status":"failed"}})),
            frame("response.incomplete", json!({})),
            frame("response.output_item.added", json!({"item":{"type":"function_call"}})),
            frame("response.function_call_arguments.delta", json!({"delta":"x"})),
            frame("response.refusal.delta", json!({"delta":"no"})),
            frame("response.content_part.done", json!({"part":{"type":"refusal"}})),
            frame("response.completed", json!({"response":{"status":"incomplete", "output":[]}})),
            frame("response.completed", json!({"response":{"status":"completed", "output":[{"type":"function_call"}]}})),
            completed("different"),
            "event: response.failed\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"x\"}\n\n".into(),
            frame("response.output_text.delta", json!({"delta":42})),
            "data: not-json\n\n".into(),
        ];
        for bad in invalid {
            let mut stream = SseStream::new(OpenAiResponses::default());
            let delta = frame("response.output_text.delta", json!({"delta":"hello"}));
            assert!(stream.push(delta.as_bytes()).is_ok());
            assert!(stream.push(bad.as_bytes()).is_err(), "{bad}");
            assert!(stream.finish().is_err());
        }
    }

    #[test]
    fn requires_complete_terminal_frame() {
        let mut stream = SseStream::new(OpenAiResponses::default());
        let delta = frame("response.output_text.delta", json!({"delta":"hello"}));
        stream.push(delta.as_bytes()).unwrap();
        assert!(stream.finish().is_err());
        let mut stream = SseStream::new(OpenAiResponses::default());
        stream.push(delta.as_bytes()).unwrap();
        let complete = completed("hello");
        stream
            .push(&complete.as_bytes()[..complete.len() - 2])
            .unwrap();
        assert!(stream.finish().is_err());
    }
}
