# Darkwolf local MCP bridge

This optional Windows-only bridge lets an explicitly paired MCP client propose a
comparison of selected tabs or a research session with a prompt and up to five
HTTP(S) URLs. It exposes `propose_comparison` and `propose_research_session`.
It cannot enumerate tabs, read page text, send
requests to a provider, approve a request, or obtain results. The browser must
validate the paired documents, route the proposal through its coordinator, and
show the exact provider request for local approval before sending anything.

## Build and use

Build the helper with `cargo build --release --locked --manifest-path
darkwolf/mcp-bridge/Cargo.toml`. The executable is
`darkwolf/mcp-bridge/target/release/darkwolf-mcp.exe` when using Cargo's default
target directory. Run `cargo test --locked --features cxx-bridge --manifest-path
darkwolf/mcp-bridge/Cargo.toml` for the transport and contract tests.

In Darkwolf, select the two tabs and explicitly start local MCP pairing. Copy
the pairing descriptor into the MCP client's environment variable
`DARKWOLF_MCP_PAIRING` when launching `darkwolf-mcp.exe` as a stdio server.
The descriptor contains a session secret. Keep it out of source control, logs,
and shared configuration. Stop pairing in the workspace to revoke it. Re-pair
after stopping or closing the workspace. Do not run the helper without a
descriptor expecting it to discover a browser.

The MCP client sends normal newline-delimited JSON-RPC. The helper supports
initialization, ping, tool listing and proposal calls. A queued reply only
means that a proposal was handed to the browser for review. A failure may mean
the session expired, stopped, was not paired, or the browser rejected it.

## Browser integration

Link `//darkwolf/mcp-bridge:bridge` and include
`darkwolf/mcp-bridge/src/bridge.rs.h`. The CXX API is in
`darkwolf::mcp`. `start_pipe()` returns a box whose `descriptor()` is empty
on failure. Start it only after an explicit local pairing gesture and after
binding the selected documents and provider settings. Poll `try_receive()`
on the UI sequence. It returns an empty string or a JSON object containing
`id` and `prompt`. Validate current document scope and queue a proposal for
local review, then call `respond(id, true)` to acknowledge the queue. Call
`respond(id, false)` when rejecting it. The acknowledgement is single-use
and expires after 60 seconds. It grants no permission to send. Use the
existing coordinator and exact-body approval for any subsequent provider call.
Stop and discard the bridge on unpair, document invalidation, profile lock,
workspace destruction, or provider change. Never pass client JSON to the
coordinator as a trusted control event.

The transport uses a random pipe name, a protected current-user SID DACL,
remote-client rejection, a random 256-bit session token, bounded 8 KiB frames,
and single-use nonces. It allows at most 64 authenticated proposals per
pairing. It does not protect against software already able to read the user's
process memory or pairing environment.
