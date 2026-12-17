use crate::{decode_response, encode_request, new_coordinator, AgentCoordinator};

#[cxx::bridge(namespace = "darkwolf::agent")]
mod ffi {
    extern "Rust" {
        type AgentCoordinator;
        fn new_coordinator(scope_json: &str, now_ms: u64) -> Box<AgentCoordinator>;
        fn transition(self: &mut AgentCoordinator, event_json: &str, now_ms: u64) -> String;
        fn generation(self: &AgentCoordinator) -> u64;
        fn encode_request(provider: &str, model: &str, prompt: &str) -> String;
        fn decode_response(provider: &str, body: &str) -> String;
    }
}
