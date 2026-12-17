use darkwolf_providers::{anthropic::Anthropic, openai::OpenAi, Error, Event, Provider};

#[test]
fn synthetic_comparison_streams() {
    let mut open = OpenAi::default();
    let mut anth = Anthropic::default();
    for provider in [
        &mut open as &mut dyn Provider,
        &mut anth as &mut dyn Provider,
    ] {
        let request = provider
            .encode_request("mock-model", "Compare page A and page B")
            .unwrap();
        assert_eq!(
            request["messages"][0]["content"],
            "Compare page A and page B"
        );
        assert_eq!(request["stream"], true);
        assert!(!provider.capabilities().tool_calls);
    }
    let o = [
        r#"data: {"choices":[{"index":0,"delta":{"content":"A is red; "},"finish_reason":null}]}"#,
        r#"data: {"choices":[{"index":0,"delta":{"content":"B is blue."},"finish_reason":null}]}"#,
        r#"data: {"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#,
        "data: [DONE]",
    ];
    let a = [
        r#"event: message_start
data: {"type":"message_start","message":{"role":"assistant","content":[]}}"#,
        r#"event: content_block_start
data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        r#"event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"A is red; "}}"#,
        r#"event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"B is blue."}}"#,
        r#"event: content_block_stop
data: {"type":"content_block_stop","index":0}"#,
        r#"event: message_delta
data: {"type":"message_delta","delta":{"stop_reason":"end_turn"}}"#,
        r#"event: message_stop
data: {"type":"message_stop"}"#,
    ];
    fn collect(provider: &mut dyn Provider, frames: &[&str]) -> String {
        let mut result = String::new();
        for frame in frames {
            if let Some(Event::Text(s)) = provider.event(frame).unwrap() {
                result.push_str(&s);
            }
        }
        result
    }
    assert_eq!(collect(&mut open, &o), "A is red; B is blue.");
    assert_eq!(collect(&mut anth, &a), "A is red; B is blue.");
    assert_eq!(open.event(o[0]), Err(Error::Finished));
    assert_eq!(anth.event(a[0]), Err(Error::Finished));
}

#[test]
fn malformed_unsupported_and_cancelled_fail_closed() {
    let mut p = OpenAi::default();
    assert_eq!(p.event("data: broken"), Err(Error::Malformed));
    let mut p = OpenAi::default();
    assert_eq!(
        p.event(r#"data: {"choices":[{"index":0,"delta":{"tool_calls":[]}}]}"#),
        Err(Error::Unsupported)
    );
    let mut p = OpenAi::default();
    assert_eq!(
        p.event(r#"data: {"choices":[{"index":0,"delta":{}},{"index":1,"delta":{}}]}"#),
        Err(Error::Malformed)
    );
    p.cancel();
    assert_eq!(p.event("data: [DONE]"), Err(Error::Cancelled));
    assert_eq!(p.encode_request("mock", "test"), Err(Error::Cancelled));
    let mut a = Anthropic::default();
    assert_eq!(
        a.event("event: message_stop\ndata: {\"type\":\"message_stop\"}"),
        Err(Error::Malformed)
    );
    a.cancel();
    assert_eq!(
        a.event("event: message_start\ndata: {\"type\":\"message_start\"}"),
        Err(Error::Cancelled)
    );
}

#[test]
fn errors_are_terminal_and_keepalives_are_accepted() {
    let mut open = OpenAi::default();
    assert_eq!(open.event(": keepalive\n\nid: abc\nretry: 1000"), Ok(None));
    assert_eq!(
        open.event(
            r#"data: {"choices":[{"index":0,"delta":{"content":42},"finish_reason":"stop"}]}"#
        ),
        Err(Error::Malformed)
    );
    assert_eq!(open.event("data: [DONE]"), Err(Error::Failed));
    let mut open = OpenAi::default();
    assert_eq!(
        open.event(r#"data: {"choices":[{"index":0,"delta":{"tool_calls":[]}}]}"#),
        Err(Error::Unsupported)
    );
    assert_eq!(open.event("data: [DONE]"), Err(Error::Failed));
    let mut anth = Anthropic::default();
    assert_eq!(anth.event(": keepalive"), Ok(None));
    assert_eq!(
        anth.event("event: ping\ndata: {\"type\":\"ping\"}"),
        Ok(None)
    );
    assert_eq!(
        anth.event(
            r#"event: message_start
data: {"type":"message_start","message":{"role":"assistant","content":[{"type":"tool_use"}]}}"#
        ),
        Err(Error::Malformed)
    );
    assert_eq!(
        anth.event("event: message_stop\ndata: {\"type\":\"message_stop\"}"),
        Err(Error::Failed)
    );
    let mut anth = Anthropic::default();
    assert_eq!(
        anth.event("event: message_start\ndata: {\"type\":\"message_start\"}"),
        Err(Error::Malformed)
    );
}
