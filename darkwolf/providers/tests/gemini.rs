use darkwolf_providers::{
    gemini::{valid_model, Gemini},
    Error, Event, Provider, SseStream,
};

const STREAM: &str = concat!(
    "data: {\"modelVersion\":\"test\"}\n\n",
    "data: {\"candidates\":[{\"content\":{\"role\":\"model\",\"parts\":[{\"text\":\"private\",\"thought\":true},{\"text\":\"Hi 🐺\"}]}}]}\n\n",
    "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\" there\",\"thoughtSignature\":\"abc\"}]},\"finishReason\":\"STOP\"}]}\n\n",
    "data: {\"usageMetadata\":{\"totalTokenCount\":10}}\n\n",
);

#[test]
fn request_uses_gemini_contents_and_validates_model() {
    let p = Gemini::default();
    assert!(valid_model("gemini-2.5-flash"));
    for model in ["", "../other", "x?key=y", "a/b", "é"] {
        assert_eq!(p.encode_request(model, "hello"), Err(Error::Malformed));
    }
    assert_eq!(
        p.encode_request("gemini-2.5-flash", "hello").unwrap(),
        serde_json::json!({"contents":[{"role":"user","parts":[{"text":"hello"}]}]})
    );
}

#[test]
fn handles_all_splits_and_finishes_at_eof() {
    for split in 0..=STREAM.len() {
        let mut stream = SseStream::new(Gemini::default());
        let mut events = stream.push(&STREAM.as_bytes()[..split]).unwrap();
        events.extend(stream.push(&STREAM.as_bytes()[split..]).unwrap());
        stream.finish().unwrap();
        assert_eq!(
            events,
            vec![Event::Text("Hi 🐺".into()), Event::Text(" there".into())]
        );
    }
}

#[test]
fn rejects_incomplete_blocked_and_tool_responses() {
    for frame in [
        r#"data: {"promptFeedback":{"blockReason":"SAFETY"}}"#,
        r#"data: {"candidates":[{"finishReason":"MAX_TOKENS"}]}"#,
        r#"data: {"candidates":[{"content":{"parts":[{"functionCall":{}}]}}]}"#,
        r#"data: {"error":{"code":400}}"#,
        r#"data: {"candidates":[{},{}]}"#,
    ] {
        let mut p = Gemini::default();
        assert!(p.event(frame).is_err());
        assert_eq!(p.event("data: {}"), Err(Error::Failed));
    }
    let mut incomplete = SseStream::new(Gemini::default());
    incomplete
        .push(b"data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"partial\"}]}}]}\n\n")
        .unwrap();
    assert_eq!(incomplete.finish(), Err(Error::Malformed));
    let mut cancelled = Gemini::default();
    cancelled.cancel();
    assert_eq!(cancelled.finish(), Err(Error::Cancelled));
}
