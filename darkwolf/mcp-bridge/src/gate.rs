use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub(crate) const MAX_FRAME: usize = 8192;
const MAX_PROMPT: usize = 4000;
const MAX_URLS: usize = 5;
const MAX_URL_LEN: usize = 2048;
const MAX_REQUESTS: usize = 64;
const REVIEW_WAIT: Duration = Duration::from_secs(60);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Packet {
    token: String,
    id: String,
    request: Proposal,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Proposal {
    ProposeComparison { prompt: String },
    ProposeResearchSession { prompt: String, urls: Vec<String> },
}

#[derive(Serialize)]
struct Incoming<'a> {
    id: &'a str,
    prompt: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    urls: &'a Vec<String>,
}

struct Pending {
    id: String,
    prompt: String,
    urls: Vec<String>,
    deadline: Instant,
    delivered: bool,
    response: Option<bool>,
}

#[derive(Default)]
struct State {
    stopped: bool,
    seen: HashSet<String>,
    pending: Option<Pending>,
}

pub(crate) struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn valid_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn same_token(expected: &str, provided: &str) -> bool {
    if !valid_hex(provided, 64) || !valid_hex(expected, 64) {
        return false;
    }
    expected
        .bytes()
        .zip(provided.bytes())
        .fold(0u8, |a, (x, y)| a | (x ^ y))
        == 0
}

pub(crate) fn valid_prompt(prompt: &str) -> bool {
    !prompt.trim().is_empty()
        && prompt.len() <= MAX_PROMPT
        && !prompt
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}

pub(crate) fn valid_urls(urls: &[String]) -> bool {
    if urls.is_empty() || urls.len() > MAX_URLS {
        return false;
    }
    urls.iter().all(|u| {
        u.len() <= MAX_URL_LEN
            && (u.starts_with("https://") || u.starts_with("http://"))
            && u.is_ascii()
            && !u.bytes().any(|b| b <= 32 || b == 127 || b == b'\\')
            && !u.split('/').nth(2).is_some_and(|auth| auth.contains('@'))
    })
}

impl Shared {
    /// Authenticate and consume the nonce before exposing a proposal to the UI.
    pub(crate) fn begin(&self, token: &str, bytes: &[u8]) -> bool {
        if bytes.len() > MAX_FRAME {
            return false;
        }
        let Ok(packet) = serde_json::from_slice::<Packet>(bytes) else {
            return false;
        };
        let (prompt, urls) = match packet.request {
            Proposal::ProposeComparison { prompt } => (prompt, Vec::new()),
            Proposal::ProposeResearchSession { prompt, urls } => {
                if !valid_urls(&urls) {
                    return false;
                }
                (prompt, urls)
            }
        };
        if !same_token(token, &packet.token) || !valid_hex(&packet.id, 32) || !valid_prompt(&prompt)
        {
            return false;
        }
        let mut state = lock(&self.state);
        if state.stopped
            || state.pending.is_some()
            || state.seen.len() >= MAX_REQUESTS
            || !state.seen.insert(packet.id.clone())
        {
            return false;
        }
        state.pending = Some(Pending {
            id: packet.id,
            prompt,
            urls,
            deadline: Instant::now() + REVIEW_WAIT,
            delivered: false,
            response: None,
        });
        true
    }

    fn take(&self) -> String {
        let mut state = lock(&self.state);
        if state.stopped {
            return String::new();
        }
        let Some(pending) = state.pending.as_mut() else {
            return String::new();
        };
        if pending.delivered || Instant::now() >= pending.deadline {
            return String::new();
        }
        pending.delivered = true;
        serde_json::to_string(&Incoming {
            id: &pending.id,
            prompt: &pending.prompt,
            urls: &pending.urls,
        })
        .unwrap_or_default()
    }

    fn respond(&self, id: &str, accepted: bool) -> bool {
        let mut state = lock(&self.state);
        if state.stopped {
            return false;
        }
        let Some(pending) = state.pending.as_mut() else {
            return false;
        };
        if !pending.delivered
            || pending.id != id
            || pending.response.is_some()
            || Instant::now() >= pending.deadline
        {
            return false;
        }
        pending.response = Some(accepted);
        self.wake.notify_all();
        true
    }

    pub(crate) fn wait_result(&self) -> bool {
        let mut state = lock(&self.state);
        loop {
            if state.stopped {
                state.pending = None;
                return false;
            }
            let Some(pending) = state.pending.as_ref() else {
                return false;
            };
            if let Some(result) = pending.response {
                state.pending = None;
                return result;
            }
            let remaining = pending.deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                state.pending = None;
                return false;
            }
            let (next, _) = self
                .wake
                .wait_timeout(state, remaining)
                .unwrap_or_else(|e| e.into_inner());
            state = next;
        }
    }

    pub(crate) fn stop(&self) {
        let mut state = lock(&self.state);
        state.stopped = true;
        state.pending = None;
        state.seen.clear();
        self.wake.notify_all();
    }
}

pub struct PipeBridge {
    descriptor: String,
    shared: Arc<Shared>,
    #[cfg(windows)]
    server: Option<crate::windows_pipe::Server>,
}

/// Failure produces an unpaired bridge with an empty descriptor.
pub fn start_pipe() -> Box<PipeBridge> {
    let shared = Arc::new(Shared::default());
    #[cfg(windows)]
    if let Some((server, descriptor)) = crate::windows_pipe::Server::start(shared.clone()) {
        return Box::new(PipeBridge {
            descriptor,
            shared,
            server: Some(server),
        });
    }
    Box::new(PipeBridge {
        descriptor: String::new(),
        shared,
        #[cfg(windows)]
        server: None,
    })
}

impl PipeBridge {
    pub fn descriptor(&self) -> String {
        self.descriptor.clone()
    }
    pub fn try_receive(&self) -> String {
        self.shared.take()
    }
    pub fn respond(&self, id: &str, accepted: bool) -> bool {
        self.shared.respond(id, accepted)
    }

    pub fn stop(&mut self) {
        self.shared.stop();
        self.descriptor.clear();
        #[cfg(windows)]
        if let Some(server) = self.server.take() {
            server.stop();
        }
    }
}

impl Drop for PipeBridge {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn packet(token: &str, id: &str, request: serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(&json!({"token":token, "id":id, "request":request})).unwrap()
    }

    fn proposal() -> serde_json::Value {
        json!({"type":"propose_comparison", "prompt":"Compare these pages"})
    }

    #[test]
    fn unpaired_and_malformed_requests_never_reach_ui() {
        let shared = Shared::default();
        let token = "a".repeat(64);
        let id = "1".repeat(32);
        assert!(!shared.begin(&token, &packet(&"b".repeat(64), &id, proposal())));
        assert!(!shared.begin(&token, &packet(&token, "bad", proposal())));
        assert!(!shared.begin(
            &token,
            &packet(&token, &id, json!({"type":"send","prompt":"x"}))
        ));
        assert!(!shared.begin(
            &token,
            &packet(
                &token,
                &id,
                json!({"type":"propose_comparison","prompt":"x","approve":true})
            )
        ));
        assert!(!shared.begin(
            &token,
            &packet(
                &token,
                &id,
                json!({"type":"propose_comparison","prompt":"x".repeat(MAX_PROMPT + 1)})
            )
        ));
        assert!(!shared.begin(&token, &vec![b'x'; MAX_FRAME + 1]));
        assert!(shared.take().is_empty());
    }

    #[test]
    fn nonce_and_response_are_single_use() {
        let shared = Shared::default();
        let token = "a".repeat(64);
        let id = "1".repeat(32);
        let bytes = packet(&token, &id, proposal());
        assert!(shared.begin(&token, &bytes));
        assert!(!shared.respond(&id, true));
        assert!(!shared.take().is_empty());
        assert!(shared.take().is_empty());
        assert!(!shared.respond(&"2".repeat(32), true));
        assert!(shared.respond(&id, true));
        assert!(!shared.respond(&id, true));
        assert!(shared.wait_result());
        assert!(!shared.begin(&token, &bytes));
        assert!(!shared.respond(&id, true));
    }

    #[test]
    fn stop_invalidates_pending_and_future_requests() {
        let shared = Shared::default();
        let token = "a".repeat(64);
        let id = "1".repeat(32);
        let bytes = packet(&token, &id, proposal());
        assert!(shared.begin(&token, &bytes));
        assert!(!shared.take().is_empty());
        shared.stop();
        assert!(!shared.respond(&id, true));
        assert!(!shared.wait_result());
        assert!(shared.take().is_empty());
        assert!(!shared.begin(&token, &bytes));
    }

    #[test]
    fn expired_proposal_cannot_be_approved() {
        let shared = Shared::default();
        let token = "a".repeat(64);
        let id = "1".repeat(32);
        assert!(shared.begin(&token, &packet(&token, &id, proposal())));
        assert!(!shared.take().is_empty());
        lock(&shared.state).pending.as_mut().unwrap().deadline = Instant::now();
        assert!(!shared.respond(&id, true));
        assert!(!shared.wait_result());
    }

    #[cfg(windows)]
    #[test]
    fn windows_pipe_round_trip_and_replay() {
        let mut bridge = start_pipe();
        let descriptor: serde_json::Value = serde_json::from_str(&bridge.descriptor()).unwrap();
        let pipe = descriptor["pipe"].as_str().unwrap().to_owned();
        let token = descriptor["token"].as_str().unwrap().to_owned();
        let id = "1".repeat(32);
        let bytes = packet(&token, &id, proposal());
        let client_bytes = bytes.clone();
        let client_pipe = pipe.clone();
        let client =
            std::thread::spawn(move || crate::windows_pipe::exchange(&client_pipe, &client_bytes));
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let incoming = bridge.try_receive();
            if !incoming.is_empty() {
                let incoming: serde_json::Value = serde_json::from_str(&incoming).unwrap();
                assert_eq!(incoming["id"], id);
                assert!(bridge.respond(&id, true));
                break;
            }
            assert!(Instant::now() < deadline, "pipe did not receive request");
            std::thread::sleep(Duration::from_millis(10));
        }
        let reply = client.join().unwrap().unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&reply).unwrap()["status"],
            "queued"
        );
        let replay = crate::windows_pipe::exchange(&pipe, &bytes).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&replay).unwrap()["status"],
            "rejected"
        );
        bridge.stop();
        assert!(bridge.descriptor().is_empty());
        assert!(crate::windows_pipe::exchange(&pipe, &bytes).is_none());
    }
}
