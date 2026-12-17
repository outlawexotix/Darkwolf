use darkwolf_agent::{decode_response, encode_request, new_coordinator};
use serde_json::{json, Value};

fn scope() -> Value {
    json!({
        "run": "0123456789abcdef0123456789abcdef",
        "profile": 1,
        "recipient": "openai:https://example.test/v1/chat/completions",
        "pages": [
            {"tab":1,"document":10,"origin":"https://one.test","private":false},
            {"tab":2,"document":20,"origin":"https://two.test","private":false}
        ],
        "operations": ["read_page","send","navigate"]
    })
}

fn event_result(
    coordinator: &mut darkwolf_agent::AgentCoordinator,
    event: Value,
    time: u64,
) -> Value {
    serde_json::from_str(&coordinator.transition(&event.to_string(), time)).unwrap()
}

fn action(scope: &Value, id: u64, generation: u64, tool: Value) -> Value {
    json!({"id":id,"generation":generation,"scope":scope,"tool":tool})
}

#[test]
fn reads_then_requires_exact_approval_for_outbound_data() {
    let scope = scope();
    let mut coordinator = new_coordinator(&scope.to_string(), 100);
    let read = action(
        &scope,
        1,
        0,
        json!({"name":"read_page","page":scope["pages"][0]}),
    );
    assert_eq!(coordinator.generation(), 0);
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"propose","action":read}),
            101
        )["decision"],
        "dispatch"
    );
    assert_eq!(coordinator.generation(), u64::MAX);
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"complete","run":scope["run"],"id":1,"result":"page"}),
            102
        )["decision"],
        "recorded"
    );
    assert_eq!(coordinator.generation(), 1);

    let send = action(
        &scope,
        2,
        1,
        json!({"name":"send","payload":"review this exact text"}),
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"propose","action":send}),
            103
        )["decision"],
        "review"
    );
    let mut altered = send.clone();
    altered["tool"]["payload"] = json!("different text");
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"approve","action":altered}),
            104
        )["denial"],
        "mismatch"
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"approve","action":send}),
            105
        )["denial"],
        "unexpected"
    );

    let send = action(
        &scope,
        3,
        2,
        json!({"name":"send","payload":"review this exact text"}),
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"propose","action":send}),
            106
        )["decision"],
        "review"
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"approve","action":send}),
            107
        )["decision"],
        "dispatch"
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"complete","run":scope["run"],"id":3,"result":"ok"}),
            108
        )["decision"],
        "recorded"
    );
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"finish"}), 109)["decision"],
        "finished"
    );
}

#[test]
fn malformed_or_untrusted_events_clear_pending_approval() {
    let scope = scope();
    let mut coordinator = new_coordinator(&scope.to_string(), 0);
    let send = action(&scope, 1, 0, json!({"name":"send","payload":"x"}));
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"propose","action":send}), 1)["decision"],
        "review"
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"approve","action":send,"extra":true}),
            2
        )["denial"],
        "malformed"
    );
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"approve","action":send}), 3)["denial"],
        "ended"
    );

    let mut coordinator = new_coordinator(&scope.to_string(), 0);
    assert_eq!(
        serde_json::from_str::<Value>(&coordinator.transition(r#"{"type":"stop","extra":1}"#, 1))
            .unwrap()["denial"],
        "malformed"
    );
    assert_eq!(coordinator.generation(), u64::MAX);
}

#[test]
fn excluded_documents_private_scopes_and_late_callbacks_are_denied() {
    let scope = scope();
    let mut coordinator = new_coordinator(&scope.to_string(), 0);
    let excluded = json!({"tab":3,"document":30,"origin":"https://three.test","private":false});
    let read = action(&scope, 1, 0, json!({"name":"read_page","page":excluded}));
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"propose","action":read}), 1)["denial"],
        "forbidden"
    );
    let read = action(
        &scope,
        2,
        1,
        json!({"name":"read_page","page":scope["pages"][0]}),
    );
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"propose","action":read}), 2)["decision"],
        "dispatch"
    );
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"stop"}), 3)["decision"],
        "stopped"
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"complete","run":scope["run"],"id":2,"result":"late"}),
            4
        )["denial"],
        "ended"
    );

    let mut private = scope;
    private["pages"][0]["private"] = json!(true);
    let mut coordinator = new_coordinator(&private.to_string(), 0);
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"finish"}), 1)["denial"],
        "forbidden"
    );
}

#[test]
fn stale_generation_clock_expiry_and_unknown_tools_fail_closed() {
    let scope = scope();
    let mut coordinator = new_coordinator(&scope.to_string(), 10);
    let read = action(
        &scope,
        1,
        0,
        json!({"name":"read_page","page":scope["pages"][0]}),
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"propose","action":read}),
            11
        )["decision"],
        "dispatch"
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"complete","run":scope["run"],"id":1,"result":"ok"}),
            12
        )["decision"],
        "recorded"
    );
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"propose","action":read}),
            13
        )["denial"],
        "mismatch"
    );
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"finish"}), 9)["denial"],
        "clock"
    );
    let mut coordinator = new_coordinator(&scope.to_string(), 10);
    assert_eq!(
        event_result(&mut coordinator, json!({"type":"timeout"}), 300010)["denial"],
        "expired"
    );
    let mut coordinator = new_coordinator(&scope.to_string(), 0);
    let unknown = action(&scope, 1, 0, json!({"name":"shell","command":"anything"}));
    assert_eq!(
        event_result(
            &mut coordinator,
            json!({"type":"propose","action":unknown}),
            1
        )["denial"],
        "malformed"
    );
}

#[test]
fn provider_codecs_reject_unfinished_streams() {
    assert!(encode_request("openai", "model", "hello").contains("\"stream\":true"));
    assert!(encode_request("unknown", "model", "hello").is_empty());
    assert!(decode_response("openai", "data: {}\n\n").is_empty());
}

#[test]
fn ipv6_origins_are_accepted_only_as_valid_bracketed_addresses() {
    for origin in ["http://[::1]", "https://[2001:db8::1]:8443"] {
        let mut scoped = scope();
        scoped["pages"][0]["origin"] = json!(origin);
        let coordinator = new_coordinator(&scoped.to_string(), 0);
        assert_eq!(coordinator.generation(), 0, "{origin}");
    }
    for origin in [
        "http://[::1]@evil.test",
        "http://[::1%25zone]",
        "http://[not-ipv6]",
        "http://[::1]:65536",
        "http://[::1]:",
        "http://::1",
    ] {
        let mut scoped = scope();
        scoped["pages"][0]["origin"] = json!(origin);
        let coordinator = new_coordinator(&scoped.to_string(), 0);
        assert_eq!(coordinator.generation(), u64::MAX, "{origin}");
    }
}
