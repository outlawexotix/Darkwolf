//! One run per active browser profile. The trusted browser supplies canonical
//! origins, unique random run IDs, fresh document IDs and monotonic timestamps.
//! Only Propose is exposed to a model. Never deserialize arbitrary control
//! events from a client. Revalidate live targets and effects before dispatch.
#![deny(unsafe_code)]

#[cfg(feature = "cxx-bridge")]
#[allow(unsafe_code)]
mod bridge;
mod codec;
mod coordinator;
mod pii;

pub use codec::{
    decode_response, encode_conversation, encode_request, new_stream_decoder, StreamDecoder,
};
pub use coordinator::{new_coordinator, AgentCoordinator};
pub use pii::{count_pii, redact_pii, scan_and_redact};

use std::collections::HashSet;

pub const MAX_STEPS: usize = 20;
pub const MAX_DURATION_MS: u64 = 300_000;
const MAX_BYTES: usize = 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub struct Scope {
    pub run: u128,
    pub profile: u64,
    /// Browser-owned endpoint and provider identity, never a display label.
    pub recipient: String,
    pub pages: Vec<Page>,
    /// Granted by trusted UI for this run. An empty set grants nothing.
    pub operations: HashSet<Operation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Operation {
    ListSelectedTabs,
    ReadPage,
    Find,
    Scroll,
    Navigate,
    Click,
    Fill,
    Send,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Page {
    pub tab: u64,
    pub document: u64,
    pub origin: String,
    pub private: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Action {
    pub id: u64,
    /// Browser-owned generation captured before starting the provider request.
    pub generation: u64,
    pub scope: Scope,
    pub tool: Tool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Effect {
    pub destination: String,
    pub payload: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Tool {
    ListSelectedTabs,
    ReadPage(Page),
    Find {
        page: Page,
        query: String,
    },
    Scroll {
        page: Page,
        delta: i32,
    },
    Navigate {
        page: Page,
        url: String,
    },
    Click {
        page: Page,
        element: u64,
        effect: Option<Effect>,
    },
    Fill {
        page: Page,
        element: u64,
        value: String,
    },
    /// Browser-created, already redacted outbound batch. Review every batch.
    Send(Vec<u8>),
}

pub enum Argument {
    Page(Page),
    Text(String),
    Element(u64),
    Delta(i32),
}

impl Tool {
    fn operation(&self) -> Operation {
        match self {
            Self::ListSelectedTabs => Operation::ListSelectedTabs,
            Self::ReadPage(_) => Operation::ReadPage,
            Self::Find { .. } => Operation::Find,
            Self::Scroll { .. } => Operation::Scroll,
            Self::Navigate { .. } => Operation::Navigate,
            Self::Click { .. } => Operation::Click,
            Self::Fill { .. } => Operation::Fill,
            Self::Send(_) => Operation::Send,
        }
    }

    /// Positional arguments from a strict decoder. The browser must resolve
    /// click effects independently. Clients cannot provide effect metadata.
    pub fn parse(name: &str, args: Vec<Argument>) -> Result<Self, Denial> {
        use Argument::*;
        Ok(match (name, args.as_slice()) {
            ("list_selected_tabs", []) => Self::ListSelectedTabs,
            ("read_page", [Page(p)]) => Self::ReadPage(p.clone()),
            ("find", [Page(p), Text(q)]) => Self::Find {
                page: p.clone(),
                query: q.clone(),
            },
            ("scroll", [Page(p), Delta(d)]) => Self::Scroll {
                page: p.clone(),
                delta: *d,
            },
            ("navigate", [Page(p), Text(url)]) => Self::Navigate {
                page: p.clone(),
                url: url.clone(),
            },
            ("click", [Page(p), Element(e)]) => Self::Click {
                page: p.clone(),
                element: *e,
                effect: None,
            },
            ("fill", [Page(p), Element(e), Text(v)]) => Self::Fill {
                page: p.clone(),
                element: *e,
                value: v.clone(),
            },
            _ => return Err(Denial::Malformed),
        })
    }

    fn needs_review(&self, scope: &Scope) -> Result<bool, Denial> {
        use Tool::*;
        if !scope.operations.contains(&self.operation()) {
            return Err(Denial::Forbidden);
        }
        let target = match self {
            ListSelectedTabs => return Ok(false),
            Send(bytes) if bytes.is_empty() || bytes.len() > MAX_BYTES => {
                return Err(Denial::Malformed)
            }
            Send(_) => return Ok(true),
            ReadPage(p)
            | Find { page: p, .. }
            | Scroll { page: p, .. }
            | Navigate { page: p, .. }
            | Click { page: p, .. }
            | Fill { page: p, .. } => p,
        };
        if !scope.pages.contains(target) {
            return Err(Denial::Forbidden);
        }
        match self {
            Find { query, .. } if query.trim().is_empty() || query.len() > MAX_BYTES => {
                Err(Denial::Malformed)
            }
            Scroll { delta: 0, .. } | Click { element: 0, .. } | Fill { element: 0, .. } => {
                Err(Denial::Malformed)
            }
            ReadPage(_) | Find { .. } | Scroll { .. } => Ok(false),
            Navigate { url, .. } if !web_url(url, false) => Err(Denial::Forbidden),
            Click { effect: None, .. } => Err(Denial::Ambiguous),
            Click {
                effect: Some(e), ..
            } if !web_url(&e.destination, false) || e.payload.len() > MAX_BYTES => {
                Err(Denial::Ambiguous)
            }
            Fill { value, .. } if value.len() > MAX_BYTES => Err(Denial::Malformed),
            _ => Ok(true),
        }
    }
}

// Conservative check on browser-canonicalized HTTP(S) URLs. The browser
// performs full URL parsing and checks restricted destinations separately.
fn web_url(s: &str, origin: bool) -> bool {
    if s.len() > 8192 || !s.is_ascii() || s.bytes().any(|b| b <= 32 || b == 127 || b == b'\\') {
        return false;
    }
    let Some(rest) = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if origin && authority != rest {
        return false;
    }
    let valid_port = |port: &str| {
        !port.is_empty()
            && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u16>().ok().is_some_and(|p| p != 0)
    };
    if let Some(rest) = authority.strip_prefix('[') {
        let Some((address, suffix)) = rest.split_once(']') else {
            return false;
        };
        return address.parse::<std::net::Ipv6Addr>().is_ok()
            && (suffix.is_empty() || suffix.strip_prefix(':').is_some_and(valid_port));
    }
    let host = if let Some((host, port)) = authority.rsplit_once(':') {
        if !valid_port(port) {
            return false;
        }
        host
    } else {
        authority
    };
    host.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

pub enum Event {
    Propose(Action),
    /// Only trusted UI can provide this exact approved proposal.
    Approve(Action),
    Decline,
    Complete {
        run: u128,
        id: u64,
        result: Vec<u8>,
    },
    Invalidated(u64),
    Pause,
    Resume(Scope),
    Timeout,
    TakeOver,
    Stop,
    ProfileLocked,
    ProviderChanged,
    Finish,
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Dispatch,
    Review,
    Recorded,
    Paused,
    Ready,
    Finished,
    Stopped,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Denial {
    Forbidden,
    Malformed,
    Duplicate,
    Mismatch,
    Clock,
    Expired,
    Exhausted,
    Ambiguous,
    Unexpected,
    Paused,
    Ended,
}

enum Phase {
    Ready,
    Review(Box<Action>),
    InFlight { id: u64, consequential: bool },
    Paused,
}

struct Active {
    scope: Scope,
    generation: u64,
    phase: Phase,
    seen: HashSet<u64>,
    results: Vec<Vec<u8>>,
}

pub struct Run {
    started: u64,
    last: u64,
    active: Option<Active>,
}

impl Run {
    pub fn new(scope: Scope, now_ms: u64) -> Result<Self, Denial> {
        let mut tabs = HashSet::new();
        if scope.run == 0
            || scope.profile == 0
            || scope.recipient.trim().is_empty()
            // A text-only request may send a prompt without access to pages.
            // An empty scope must never grant any page operations.
            || (scope.pages.is_empty()
                && (scope.operations.len() != 1 || !scope.operations.contains(&Operation::Send)))
            || scope.pages.iter().any(|p| {
                p.private
                    || p.tab == 0
                    || p.document == 0
                    || !tabs.insert(p.tab)
                    || !web_url(&p.origin, true)
            })
        {
            return Err(Denial::Forbidden);
        }
        Ok(Self {
            started: now_ms,
            last: now_ms,
            active: Some(Active {
                scope,
                generation: 0,
                phase: Phase::Ready,
                seen: HashSet::new(),
                results: Vec::new(),
            }),
        })
    }

    pub fn is_cleared(&self) -> bool {
        self.active.is_none()
    }

    /// Capture this value on the browser side when issuing a request. Never
    /// read it at callback time or deserialize it from a provider response.
    pub fn generation(&self) -> Option<u64> {
        self.active
            .as_ref()
            .filter(|active| matches!(active.phase, Phase::Ready))
            .map(|active| active.generation)
    }

    fn end(&mut self, outcome: Result<Decision, Denial>) -> Result<Decision, Denial> {
        self.active = None;
        outcome
    }

    /// Call serially with elapsed milliseconds from one browser monotonic
    /// clock. The service must schedule an expiry event even when idle.
    pub fn transition(&mut self, event: Event, now_ms: u64) -> Result<Decision, Denial> {
        use Event::*;
        let active = self.active.as_mut().ok_or(Denial::Ended)?;
        if matches!(
            event,
            Stop | ProfileLocked | ProviderChanged | TakeOver | Failed
        ) {
            return self.end(Ok(Decision::Stopped));
        }
        if now_ms < self.last {
            return self.end(Err(Denial::Clock));
        }
        self.last = now_ms;
        if now_ms - self.started >= MAX_DURATION_MS {
            return self.end(Err(Denial::Expired));
        }

        match event {
            Invalidated(tab) if active.scope.pages.iter().any(|p| p.tab == tab) => {
                self.end(Ok(Decision::Stopped))
            }
            Pause | Timeout => {
                // An interrupted write may have succeeded. Require a new run
                // instead of letting a model retry under a different ID.
                if matches!(
                    active.phase,
                    Phase::InFlight {
                        consequential: true,
                        ..
                    }
                ) {
                    return self.end(Ok(Decision::Stopped));
                }
                active.phase = Phase::Paused;
                Ok(Decision::Paused)
            }
            Resume(fresh) if matches!(active.phase, Phase::Paused) => {
                if fresh != active.scope {
                    return self.end(Err(Denial::Mismatch));
                }
                // No proposals are accepted while paused. Rotate before
                // returning to Ready, including after ambiguous interactions.
                let Some(next) = active.generation.checked_add(1) else {
                    return self.end(Err(Denial::Exhausted));
                };
                active.generation = next;
                active.phase = Phase::Ready;
                Ok(Decision::Ready)
            }
            _ if matches!(active.phase, Phase::Paused) => Err(Denial::Paused),
            Finish if matches!(active.phase, Phase::Ready) => self.end(Ok(Decision::Finished)),
            Propose(action) if matches!(active.phase, Phase::Ready) => {
                if action.scope != active.scope || action.generation != active.generation {
                    return Err(Denial::Mismatch);
                }
                // Consume the browser-issued request token even for a denied
                // proposal. A later callback from that request is stale.
                let Some(next) = active.generation.checked_add(1) else {
                    return self.end(Err(Denial::Exhausted));
                };
                active.generation = next;
                if action.id == 0 {
                    return Err(Denial::Malformed);
                }
                if active.seen.len() >= MAX_STEPS {
                    return self.end(Err(Denial::Exhausted));
                }
                if !active.seen.insert(action.id) {
                    return Err(Denial::Duplicate);
                }
                match action.tool.needs_review(&active.scope) {
                    Ok(true) => {
                        active.phase = Phase::Review(Box::new(action));
                        Ok(Decision::Review)
                    }
                    Ok(false) => {
                        active.phase = Phase::InFlight {
                            id: action.id,
                            consequential: false,
                        };
                        Ok(Decision::Dispatch)
                    }
                    Err(Denial::Ambiguous) => {
                        active.phase = Phase::Paused;
                        Err(Denial::Ambiguous)
                    }
                    Err(reason) => Err(reason),
                }
            }
            Approve(action) => {
                let Phase::Review(expected) = &active.phase else {
                    return Err(Denial::Unexpected);
                };
                if action != **expected {
                    active.phase = Phase::Ready;
                    return Err(Denial::Mismatch);
                }
                active.phase = Phase::InFlight {
                    id: action.id,
                    consequential: true,
                };
                Ok(Decision::Dispatch)
            }
            Decline if matches!(active.phase, Phase::Review(_)) => {
                active.phase = Phase::Ready;
                Ok(Decision::Ready)
            }
            Complete { run, id, result } => {
                if run != active.scope.run
                    || !matches!(active.phase,Phase::InFlight{id:pending,..} if pending==id)
                {
                    return Err(Denial::Unexpected);
                }
                if result.len() > MAX_BYTES {
                    return self.end(Err(Denial::Malformed));
                }
                active.results.push(result);
                active.phase = Phase::Ready;
                Ok(Decision::Recorded)
            }
            _ => Err(Denial::Unexpected),
        }
    }
}
