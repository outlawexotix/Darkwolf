//! Minimal MCP stdio server. Pairing is supplied by the local browser through
//! DARKWOLF_MCP_PAIRING. Never print the pairing descriptor to stdout or logs.
use darkwolf_mcp_bridge::{propose_comparison, propose_research_session};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

const MAX_LINE: u64 = 16384;
const VERSION: &str = "2025-06-18";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call {
    name: String,
    arguments: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ComparisonArguments {
    prompt: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResearchArguments {
    prompt: String,
    urls: Vec<String>,
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "error":{"code":code, "message":message}})
}

fn tools() -> Value {
    json!([
        {
            "name":"propose_comparison",
            "description":"Propose a comparison of the tabs paired in Darkwolf. Local review is required before any provider request.",
            "inputSchema":{
                "type":"object",
                "properties":{"prompt":{"type":"string","description":"Comparison task","maxLength":4000}},
                "required":["prompt"], "additionalProperties":false
            }
        },
        {
            "name":"propose_research_session",
            "description":"Propose up to 5 HTTP(S) URLs and a research task for local review in Darkwolf. Nothing is opened or sent without local user approval.",
            "inputSchema":{
                "type":"object",
                "properties":{
                    "prompt":{"type":"string","description":"Research task","maxLength":4000},
                    "urls":{"type":"array","items":{"type":"string","maxLength":2048},"minItems":1,"maxItems":5}
                },
                "required":["prompt","urls"], "additionalProperties":false
            }
        }
    ])
}

fn handle(message: Value, initialized: &mut bool, pairing: &str) -> Option<Value> {
    let Some(object) = message.as_object() else {
        return Some(error(Value::Null, -32600, "Invalid request"));
    };
    let id = object.get("id").cloned();
    let valid_id = id
        .as_ref()
        .is_none_or(|id| id.is_string() || id.is_i64() || id.is_u64());
    if object.get("jsonrpc") != Some(&json!("2.0")) || !valid_id {
        return Some(error(Value::Null, -32600, "Invalid request"));
    }
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        return Some(error(id.unwrap_or(Value::Null), -32600, "Invalid request"));
    };
    // Notifications never receive a response and cannot trigger proposals.
    let id = id?;
    let params = object.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            if *initialized
                || !params.get("protocolVersion").is_some_and(Value::is_string)
                || !params.get("capabilities").is_some_and(Value::is_object)
                || !params.get("clientInfo").is_some_and(Value::is_object)
            {
                return Some(error(id, -32602, "Invalid initialization"));
            }
            *initialized = true;
            json!({"protocolVersion":VERSION, "capabilities":{"tools":{}},
                   "serverInfo":{"name":"darkwolf-mcp","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" if *initialized => {
            if !params.is_null() && params != json!({}) {
                return Some(error(id, -32602, "Invalid parameters"));
            }
            json!({"tools":tools()})
        }
        "tools/call" if *initialized => {
            let Ok(call) = serde_json::from_value::<Call>(params) else {
                return Some(error(id, -32602, "Invalid parameters"));
            };
            let queued = match call.name.as_str() {
                "propose_comparison" => {
                    let Ok(args) = serde_json::from_value::<ComparisonArguments>(call.arguments) else {
                        return Some(error(id, -32602, "Invalid parameters"));
                    };
                    propose_comparison(pairing, &args.prompt)
                }
                "propose_research_session" => {
                    let Ok(args) = serde_json::from_value::<ResearchArguments>(call.arguments) else {
                        return Some(error(id, -32602, "Invalid parameters"));
                    };
                    propose_research_session(pairing, &args.prompt, &args.urls)
                }
                _ => return Some(error(id, -32602, "Unknown tool")),
            };
            json!({"content":[{"type":"text","text": if queued {
                "Proposal queued for local review."
            } else {
                "Proposal rejected or no paired Darkwolf workspace is available."
            }}], "isError":!queued})
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn main() -> io::Result<()> {
    let pairing = std::env::var("DARKWOLF_MCP_PAIRING").unwrap_or_default();
    let mut input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut initialized = false;
    loop {
        let mut line = Vec::new();
        // Limit allocation even if the peer never sends a newline.
        let n = (&mut input)
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        if n as u64 > MAX_LINE || !line.ends_with(b"\n") {
            let reply = error(
                Value::Null,
                -32700,
                "Message exceeds limit or is incomplete",
            );
            serde_json::to_writer(&mut output, &reply)?;
            output.write_all(b"\n")?;
            output.flush()?;
            break;
        }
        let reply = match serde_json::from_slice(&line) {
            Ok(message) => handle(message, &mut initialized, &pairing),
            Err(_) => Some(error(Value::Null, -32700, "Parse error")),
        };
        if let Some(reply) = reply {
            serde_json::to_writer(&mut output, &reply)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_lists_only_scoped_proposal_tool() {
        let mut initialized = false;
        let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":VERSION,"capabilities":{},"clientInfo":{"name":"test","version":"1"}
        }});
        assert_eq!(
            handle(init, &mut initialized, "").unwrap()["result"]["protocolVersion"],
            VERSION
        );
        assert!(initialized);
        let list = json!({"jsonrpc":"2.0","id":2,"method":"tools/list"});
        let reply = handle(list, &mut initialized, "").unwrap();
        let tools = reply["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0]["name"], "propose_comparison");
        assert_eq!(tools[1]["name"], "propose_research_session");
    }

    #[test]
    fn notifications_unknown_tools_and_unpaired_calls_cannot_dispatch() {
        let mut initialized = true;
        let call = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{
            "name":"propose_comparison","arguments":{"prompt":"Compare"}
        }});
        assert_eq!(
            handle(call.clone(), &mut initialized, "").unwrap()["result"]["isError"],
            true
        );
        let mut notification = call.clone();
        notification.as_object_mut().unwrap().remove("id");
        assert!(handle(notification, &mut initialized, "").is_none());
        let mut unknown = call.clone();
        unknown["params"]["name"] = json!("send");
        assert_eq!(
            handle(unknown, &mut initialized, "").unwrap()["error"]["code"],
            -32602
        );
        let mut extra = call;
        extra["params"]["arguments"]["approve"] = json!(true);
        assert_eq!(
            handle(extra, &mut initialized, "").unwrap()["error"]["code"],
            -32602
        );
    }
}
