//! Strict wire adapter for browser-owned events. Never pass model JSON to
//! this interface as an event. The browser resolves targets and creates events.
use crate::{Action, Decision, Denial, Effect, Event, Operation, Page, Run, Scope, Tool};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;

const MAX_EVENT_BYTES: usize = 2 * 1024 * 1024;
const MAX_PAGES: usize = 32;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireScope {
    run: String,
    profile: u64,
    recipient: String,
    pages: Vec<WirePage>,
    operations: Vec<WireOperation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePage {
    tab: u64,
    document: u64,
    origin: String,
    private: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireOperation {
    ListSelectedTabs,
    ReadPage,
    Find,
    Scroll,
    Navigate,
    Click,
    Fill,
    Send,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAction {
    id: u64,
    generation: u64,
    scope: WireScope,
    tool: WireTool,
}

#[derive(Deserialize)]
#[serde(tag = "name", rename_all = "snake_case", deny_unknown_fields)]
enum WireTool {
    ListSelectedTabs {},
    ReadPage {
        page: WirePage,
    },
    Find {
        page: WirePage,
        query: String,
    },
    Scroll {
        page: WirePage,
        delta: i32,
    },
    Navigate {
        page: WirePage,
        url: String,
    },
    Click {
        page: WirePage,
        element: u64,
        effect: Option<WireEffect>,
    },
    Fill {
        page: WirePage,
        element: u64,
        value: String,
    },
    Send {
        payload: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireEffect {
    destination: String,
    payload: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum WireEvent {
    Propose {
        action: WireAction,
    },
    Approve {
        action: WireAction,
    },
    Decline {},
    Complete {
        run: String,
        id: u64,
        result: String,
    },
    Invalidated {
        tab: u64,
    },
    Pause {},
    Resume {
        scope: WireScope,
    },
    Timeout {},
    TakeOver {},
    Stop {},
    ProfileLocked {},
    ProviderChanged {},
    Finish {},
    Failed {},
}

fn run_id(value: &str) -> Result<u128, Denial> {
    if value.len() != 32
        || !value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(Denial::Malformed);
    }
    u128::from_str_radix(value, 16).map_err(|_| Denial::Malformed)
}

impl From<WirePage> for Page {
    fn from(page: WirePage) -> Self {
        Self {
            tab: page.tab,
            document: page.document,
            origin: page.origin,
            private: page.private,
        }
    }
}

impl TryFrom<WireScope> for Scope {
    type Error = Denial;
    fn try_from(scope: WireScope) -> Result<Self, Denial> {
        if scope.recipient.len() > 2048
            || scope.pages.len() > MAX_PAGES
            || scope.operations.len() > 8
        {
            return Err(Denial::Malformed);
        }
        let mut operations = HashSet::new();
        for operation in scope.operations {
            let op = match operation {
                WireOperation::ListSelectedTabs => Operation::ListSelectedTabs,
                WireOperation::ReadPage => Operation::ReadPage,
                WireOperation::Find => Operation::Find,
                WireOperation::Scroll => Operation::Scroll,
                WireOperation::Navigate => Operation::Navigate,
                WireOperation::Click => Operation::Click,
                WireOperation::Fill => Operation::Fill,
                WireOperation::Send => Operation::Send,
            };
            if !operations.insert(op) {
                return Err(Denial::Malformed);
            }
        }
        Ok(Self {
            run: run_id(&scope.run)?,
            profile: scope.profile,
            recipient: scope.recipient,
            pages: scope.pages.into_iter().map(Into::into).collect(),
            operations,
        })
    }
}

impl From<WireTool> for Tool {
    fn from(tool: WireTool) -> Self {
        match tool {
            WireTool::ListSelectedTabs {} => Self::ListSelectedTabs,
            WireTool::ReadPage { page } => Self::ReadPage(page.into()),
            WireTool::Find { page, query } => Self::Find {
                page: page.into(),
                query,
            },
            WireTool::Scroll { page, delta } => Self::Scroll {
                page: page.into(),
                delta,
            },
            WireTool::Navigate { page, url } => Self::Navigate {
                page: page.into(),
                url,
            },
            WireTool::Click {
                page,
                element,
                effect,
            } => Self::Click {
                page: page.into(),
                element,
                effect: effect.map(|e| Effect {
                    destination: e.destination,
                    payload: e.payload.into_bytes(),
                }),
            },
            WireTool::Fill {
                page,
                element,
                value,
            } => Self::Fill {
                page: page.into(),
                element,
                value,
            },
            WireTool::Send { payload } => Self::Send(payload.into_bytes()),
        }
    }
}

impl TryFrom<WireAction> for Action {
    type Error = Denial;
    fn try_from(action: WireAction) -> Result<Self, Denial> {
        Ok(Self {
            id: action.id,
            generation: action.generation,
            scope: action.scope.try_into()?,
            tool: action.tool.into(),
        })
    }
}

impl TryFrom<WireEvent> for Event {
    type Error = Denial;
    fn try_from(event: WireEvent) -> Result<Self, Denial> {
        Ok(match event {
            WireEvent::Propose { action } => Self::Propose(action.try_into()?),
            WireEvent::Approve { action } => Self::Approve(action.try_into()?),
            WireEvent::Decline {} => Self::Decline,
            WireEvent::Complete { run, id, result } => Self::Complete {
                run: run_id(&run)?,
                id,
                result: result.into_bytes(),
            },
            WireEvent::Invalidated { tab } => Self::Invalidated(tab),
            WireEvent::Pause {} => Self::Pause,
            WireEvent::Resume { scope } => Self::Resume(scope.try_into()?),
            WireEvent::Timeout {} => Self::Timeout,
            WireEvent::TakeOver {} => Self::TakeOver,
            WireEvent::Stop {} => Self::Stop,
            WireEvent::ProfileLocked {} => Self::ProfileLocked,
            WireEvent::ProviderChanged {} => Self::ProviderChanged,
            WireEvent::Finish {} => Self::Finish,
            WireEvent::Failed {} => Self::Failed,
        })
    }
}

fn parse_scope(input: &str) -> Result<Scope, Denial> {
    if input.len() > MAX_EVENT_BYTES {
        return Err(Denial::Malformed);
    }
    serde_json::from_str::<WireScope>(input)
        .map_err(|_| Denial::Malformed)?
        .try_into()
}

fn parse_event(input: &str) -> Result<Event, Denial> {
    if input.len() > MAX_EVENT_BYTES {
        return Err(Denial::Malformed);
    }
    serde_json::from_str::<WireEvent>(input)
        .map_err(|_| Denial::Malformed)?
        .try_into()
}

fn decision_name(decision: Decision) -> &'static str {
    match decision {
        Decision::Dispatch => "dispatch",
        Decision::Review => "review",
        Decision::Recorded => "recorded",
        Decision::Paused => "paused",
        Decision::Ready => "ready",
        Decision::Finished => "finished",
        Decision::Stopped => "stopped",
    }
}

fn denial_name(denial: Denial) -> &'static str {
    match denial {
        Denial::Forbidden => "forbidden",
        Denial::Malformed => "malformed",
        Denial::Duplicate => "duplicate",
        Denial::Mismatch => "mismatch",
        Denial::Clock => "clock",
        Denial::Expired => "expired",
        Denial::Exhausted => "exhausted",
        Denial::Ambiguous => "ambiguous",
        Denial::Unexpected => "unexpected",
        Denial::Paused => "paused",
        Denial::Ended => "ended",
    }
}

pub struct AgentCoordinator {
    run: Option<Run>,
    initial_denial: Option<Denial>,
}

/// Invalid scopes create an inert coordinator. The first transition reports
/// the reason, and subsequent transitions report that the run has ended.
pub fn new_coordinator(scope_json: &str, now_ms: u64) -> Box<AgentCoordinator> {
    let run = parse_scope(scope_json).and_then(|scope| Run::new(scope, now_ms));
    Box::new(match run {
        Ok(run) => AgentCoordinator {
            run: Some(run),
            initial_denial: None,
        },
        Err(reason) => AgentCoordinator {
            run: None,
            initial_denial: Some(reason),
        },
    })
}

impl AgentCoordinator {
    /// The browser must capture this before issuing the provider request.
    /// u64::MAX means that no request can currently be issued.
    pub fn generation(&self) -> u64 {
        self.run
            .as_ref()
            .and_then(Run::generation)
            .unwrap_or(u64::MAX)
    }

    pub fn transition(&mut self, event_json: &str, now_ms: u64) -> String {
        let Some(run) = self.run.as_mut() else {
            return json!({"denial": denial_name(self.initial_denial.take().unwrap_or(Denial::Ended))}).to_string();
        };
        let event = match parse_event(event_json) {
            Ok(event) => event,
            Err(reason) => {
                // A malformed trusted event invalidates pending approvals too.
                let _ = run.transition(Event::Failed, now_ms);
                return json!({"denial": denial_name(reason)}).to_string();
            }
        };
        match run.transition(event, now_ms) {
            Ok(decision) => json!({"decision": decision_name(decision)}),
            Err(denial) => json!({"denial": denial_name(denial)}),
        }
        .to_string()
    }
}
