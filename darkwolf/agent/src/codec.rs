//! Stateless boundary for the existing offline provider codecs.
use darkwolf_providers::{
    anthropic::Anthropic, gemini::Gemini, openai::OpenAi, Event, Provider, SseStream,
};

const MAX_TEXT: usize = 1024 * 1024;
const MAX_BODY: usize = 2 * MAX_TEXT;

fn encode(provider: impl Provider, model: &str, prompt: &str) -> Option<String> {
    if model.len() > 256 || prompt.len() > MAX_TEXT {
        return None;
    }
    serde_json::to_string(&provider.encode_request(model, prompt).ok()?).ok()
}

/// An empty string indicates an unsupported provider or invalid request.
pub fn encode_request(provider: &str, model: &str, prompt: &str) -> String {
    match provider {
        "openai" => encode(OpenAi::default(), model, prompt),
        "anthropic" => encode(Anthropic::default(), model, prompt),
        "gemini" => encode(Gemini::default(), model, prompt),
        _ => None,
    }
    .unwrap_or_default()
}

fn decode(provider: impl Provider, body: &str) -> Option<String> {
    if body.len() > MAX_BODY {
        return None;
    }
    let mut stream = SseStream::new(provider);
    let mut text = String::new();
    for chunk in body.as_bytes().chunks(64 * 1024) {
        for event in stream.push(chunk).ok()? {
            if let Event::Text(piece) = event {
                if text.len().checked_add(piece.len())? > MAX_TEXT {
                    return None;
                }
                text.push_str(&piece);
            }
        }
    }
    stream.finish().ok()?;
    Some(text)
}

/// Rejects partial or malformed SSE, including errors after text was received.
/// An empty result signals failure or an empty response.
pub fn decode_response(provider: &str, body: &str) -> String {
    match provider {
        "openai" => decode(OpenAi::default(), body),
        "anthropic" => decode(Anthropic::default(), body),
        "gemini" => decode(Gemini::default(), body),
        _ => None,
    }
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_only_supported_bounded_requests() {
        let value: serde_json::Value =
            serde_json::from_str(&encode_request("anthropic", "m", "hi")).unwrap();
        assert_eq!(value["max_tokens"], 1024);
        assert_eq!(value["stream"], true);
        assert!(encode_request("other", "m", "hi").is_empty());
        assert!(encode_request("openai", "", "hi").is_empty());
        assert!(encode_request("openai", "m", &"x".repeat(MAX_TEXT + 1)).is_empty());
    }

    #[test]
    fn requires_a_complete_valid_stream() {
        let data = "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"hello\"},\"finish_reason\":null}]}\n\ndata: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
        assert_eq!(decode_response("openai", data), "hello");
        assert!(decode_response("openai", data.trim_end_matches("data: [DONE]\n\n")).is_empty());
        assert!(decode_response("openai", &(data.to_owned() + "garbage")).is_empty());
        assert!(decode_response("other", data).is_empty());
    }
}
