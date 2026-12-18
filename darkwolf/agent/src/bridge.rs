use crate::{
    count_pii, decode_response, encode_conversation, encode_request, new_coordinator,
    new_stream_decoder, redact_pii, AgentCoordinator, StreamDecoder,
};

#[cxx::bridge(namespace = "darkwolf::agent")]
mod ffi {
    extern "Rust" {
        type AgentCoordinator;
        fn new_coordinator(scope_json: &str, now_ms: u64) -> Box<AgentCoordinator>;
        fn transition(self: &mut AgentCoordinator, event_json: &str, now_ms: u64) -> String;
        fn generation(self: &AgentCoordinator) -> u64;

        type StreamDecoder;
        fn new_stream_decoder(provider: &str) -> Box<StreamDecoder>;
        fn push(self: &mut StreamDecoder, bytes: &[u8]) -> String;
        fn finish(self: &mut StreamDecoder) -> bool;
        fn failed(self: &StreamDecoder) -> bool;
        fn output(self: &StreamDecoder) -> String;
        fn cancel(self: &mut StreamDecoder);

        fn encode_request(provider: &str, model: &str, prompt: &str) -> String;
        fn encode_conversation(
            provider: &str,
            model: &str,
            system: &str,
            messages_json: &str,
        ) -> String;
        fn decode_response(provider: &str, body: &str) -> String;

        fn count_pii(input: &str) -> usize;
        fn redact_pii(input: &str) -> String;
    }
}
