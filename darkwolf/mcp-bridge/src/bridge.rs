use crate::{start_pipe, PipeBridge};

#[cxx::bridge(namespace = "darkwolf::mcp")]
mod ffi {
    extern "Rust" {
        type PipeBridge;
        fn start_pipe() -> Box<PipeBridge>;
        fn descriptor(self: &PipeBridge) -> String;
        fn try_receive(self: &PipeBridge) -> String;
        fn respond(self: &PipeBridge, id: &str, accepted: bool) -> bool;
        fn stop(self: &mut PipeBridge);
    }
}
