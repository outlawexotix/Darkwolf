use darkwolf_agent::{decode_response, encode_request};

#[test]
fn gemini_bridge_encodes_and_requires_a_complete_response() {
    let body = encode_request("gemini", "gemini-test", "Compare.");
    let value: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(value["contents"][0]["parts"][0]["text"], "Compare.");
    assert!(encode_request("gemini", "../bad", "Compare.").is_empty());
    let stream = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Result\"}]},\"finishReason\":\"STOP\"}]}\n\n";
    assert_eq!(decode_response("gemini", stream), "Result");
    assert!(decode_response("gemini", &stream[..stream.len() - 1]).is_empty());
}
