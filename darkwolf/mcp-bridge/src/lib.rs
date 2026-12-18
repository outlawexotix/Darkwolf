//! Opt-in local transport. The browser owns scope, proposal validation, review
//! and dispatch. This crate never reads tabs, credentials or browser state.

#[cfg(feature = "cxx-bridge")]
mod bridge;
#[cfg_attr(not(windows), allow(dead_code))]
mod gate;
#[cfg(windows)]
mod windows_pipe;

pub use gate::{start_pipe, PipeBridge};

use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pairing {
    version: u32,
    pipe: String,
    token: String,
}

#[derive(Serialize)]
struct Packet<'a> {
    token: &'a str,
    id: &'a str,
    request: Request<'a>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Request<'a> {
    ProposeComparison { prompt: &'a str },
    ProposeResearchSession { prompt: &'a str, urls: &'a [String] },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    status: String,
}

fn send_request(pairing: &str, request: Request<'_>) -> bool {
    if pairing.len() > 1024 {
        return false;
    }
    let Ok(pairing) = serde_json::from_str::<Pairing>(pairing) else {
        return false;
    };
    let Some(suffix) = pairing.pipe.strip_prefix(r"\\.\pipe\darkwolf-") else {
        return false;
    };
    if pairing.version != 1 || !gate::valid_hex(suffix, 32) || !gate::valid_hex(&pairing.token, 64)
    {
        return false;
    }
    #[cfg(windows)]
    {
        let Some(id) = windows_pipe::random_hex(16) else {
            return false;
        };
        let packet = Packet {
            token: &pairing.token,
            id: &id,
            request,
        };
        let Ok(bytes) = serde_json::to_vec(&packet) else {
            return false;
        };
        let Some(response) = windows_pipe::exchange(&pairing.pipe, &bytes) else {
            return false;
        };
        matches!(serde_json::from_slice::<Reply>(&response), Ok(reply) if reply.status == "queued")
    }
    #[cfg(not(windows))]
    {
        let _ = request;
        false
    }
}

/// The helper receives only a queue acknowledgement, never page data or results.
pub fn propose_comparison(pairing: &str, prompt: &str) -> bool {
    if !gate::valid_prompt(prompt) {
        return false;
    }
    send_request(pairing, Request::ProposeComparison { prompt })
}

/// Propose a research session with up to 5 HTTP(S) URLs and a prompt for local review.
pub fn propose_research_session(pairing: &str, prompt: &str, urls: &[String]) -> bool {
    if !gate::valid_prompt(prompt) || !gate::valid_urls(urls) {
        return false;
    }
    send_request(pairing, Request::ProposeResearchSession { prompt, urls })
}
