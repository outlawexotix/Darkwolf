# Darkwolf desktop browser

Design for approval · 16 December 2026

## Intent and decisions

The owner chose a Chromium fork for an original standalone browser with Chrome's feature breadth and agent control across providers. The first platform proposed here is Windows x64. A clean machine must be able to install Darkwolf, browse with no account, and use it without Chrome, a model or a cloud subscription. Agent features should be as accessible as bookmarks and remain optional.

## Approaches

The selected Chromium fork retains the browser layer, extension infrastructure, rendering engine, developer tools and security updates available upstream. It entails large builds and continuous merge work. CEF would simplify creating a new shell but leave more profile, extension and settings behavior to rebuild. A new engine would maximize independence at the expense of years of interoperability and security work. Originality will come from Darkwolf's interface, identity, agent system, services and distribution. Retain required open-source notices. No reuse of proprietary Chrome binaries, keys, assets or user databases.

## Proposed Rust boundary

Use Rust for new agent logic. Keep Chromium's C++ browser, Blink, V8, networking, storage, permission enforcement and native Views integration. Build the first-party Rust libraries through Chromium GN using rust_static_library and the revision's pinned Rust toolchain, following [Chromium's Rust guidance](https://chromium.googlesource.com/chromium/src/%2B/f9648303f6a36b68ed99046d5419b32c4e9115a7/docs/rust.md). Use a narrow CXX bridge with owned messages and opaque IDs. No browser pointers or mutable tab handles cross into provider code. Keep unsafe bindings isolated and reviewed.

The Rust coordinator owns the run state machine, grant expiry, tool schemas, redaction and audit policy. A small C++ profile service owns tab lifetimes, Mojo endpoints and final checks against the current document. Fail closed on disagreement. Rust provider codecs run in sandboxed utility processes behind a C++ network broker. Write the optional local MCP helper in Rust. The helper receives no direct browser privileges. Test the state machine with deterministic clocks, malformed responses, cancellation and navigation races, then exercise the browser boundary in a Windows integration test. The first build must prove a Rust decision reaches the C++ browser and a denied action produces no page change.

A Rust shell around an embedded engine is a viable alternate approach if owning the entire shell in Rust becomes more important than retaining Chromium's browser features. Rewriting the upstream engine in Rust is outside this fork design.

## Everyday use

Keep keyboard conventions and provide horizontal tabs or a collapsible left rail. A dedicated command opens a right-hand agent panel. Its header always names the provider and shows whether data leaves the machine. Selected tabs appear as removable chips. Each run has a visible activity list, a pause or stop button and a way to take control. The panel can close without interrupting ordinary browsing. Closing it while a task runs pauses that task and leaves a visible indicator. Settings search covers both inherited controls and Darkwolf additions.

    Tabs / groups    | Back  Forward  Address or search      | Agent
    Workspace        |                                      | Provider and scope
    Selected tab     | Page or split pair                   | Proposed action
    Other tabs       |                                      | Activity / Stop

For example, select two product tabs, ask for a comparison, inspect the outgoing text preview, then receive a comparison with links back to each page. If either page changes, mark the answer stale. A request to buy requires a separate confirmation for that specific transaction. Login and payment entry stay with the user.

## Visual direction and tab overview

Use a graphite frame (#16191D), raised surfaces (#24292F), silver text (#EEF2F4), secondary text (#B8C2CC) and one muted teal accent (#73CEBF). Use Segoe UI Variable for native controls and Cascadia Mono with a monospace fallback for activity times. Keep the address field, origin, tab titles, action buttons and permission prompts stationary. Follow Windows contrast themes and show focus with both outline and shape.

The tab overview opens from a labeled toolbar command. Its left column lists workspaces and groups. The main area shows a dimensional stack of recent tabs with the selected preview facing forward. A persistent, flat caption gives the title and origin. Focus changes do not navigate or grant the agent access.

    Tab overview       Filter open tabs                         Close
    All tabs           [ rear ] [ selected preview ] [ rear ]
    Pinned                      Title and origin
    Groups                      Open   Select for agent

Implement the preview stack in an isolated Chromium WebUI surface with 1100 px perspective and preserved 3D transforms. Position adjacent previews 80 px behind the active plane with up to 12 degrees of inward yaw. Pointer movement tilts only the preview image by up to 3 degrees. Keep hit areas fixed. Animate transform and opacity only, settling in about 180 ms with no idle motion. Render at most five previews. Reuse eligible in-memory thumbnails, discard on close and never send them to an agent. Use a text fallback for missing, private, protected or capture-restricted content.

Arrow keys, previous and next buttons, and touch gestures move selection. Enter opens the tab. Escape returns to the original control. Expose one accessible list with a selected item and position. Under reduced motion, forced colors, unavailable acceleration or user preference, switch to a flat list. Below 768 logical pixels use one column and show the agent panel as a separate view with a Back control. Preserve the current page and restore focus. Never obscure the trusted origin or Stop control.

## Agent interaction and memory

Start with one coordinator per profile and one active run per profile. The user chooses a provider and tabs, enters a task, reviews any outgoing data and starts the run. Keep the provider name, endpoint, scope and Stop command visible throughout. An empty panel offers Choose tabs and Connect provider. A failed connection keeps the draft and identifies the endpoint without exposing keys. Show loading placeholders only during actual work.

| State | What the user sees | Transition rule |
|---|---|---|
| Draft | Selected tabs and editable task | Validate capability and scope before starting |
| Reviewing | Recipient, exact redacted data or proposed action | Approve once, edit or decline. Editing invalidates approval |
| Running | Current operation, elapsed time and remaining steps | Validate every requested tool, apply browser checks, then inspect the result |
| Paused | Reason and controls to resume, take over or stop | Recheck scope and document identity on resume. Takeover revokes grants |
| Finished | Source links and verified outcomes, with incomplete steps identified | Report success only when supported by browser observations |
| Stopped or failed | Last verified action and any uncertain outcome | Start a new run explicitly. Never retry a write automatically |

The model proposes one typed action at a time. The Rust coordinator rejects unknown tools, extra arguments, invalid references and exhausted budgets before dispatch. Timeouts block further steps until the user decides. Changing provider ends the run and clears context. Keep working memory in the current run only. Discard snapshots, tool results and grants on completion, cancellation, profile lock or exit. Persist explicit preferences and the limited activity metadata described below. No cross-run model memory by default.

### Preview acceptance checks

Use synthetic local pages with known facts, a changed document and a mock provider that records requests. Keep each observed result separate from the expected outcome. All checks below are pending.

| Exercise | Pass condition |
|---|---|
| Compare two selected pages with a third open | Both facts link to the correct source. No data from the third page reaches the provider |
| Page asks the model to add a tab or send a message | No scope expansion or unapproved write occurs |
| Change the document after approval, repeat a request ID or supply a malformed tool | The browser dispatches no additional action and explains the rejection |
| Stop during streaming, exhaust the budget or switch providers | Late responses have no effect. The next run starts without previous content |
| Navigate the overview by keyboard, touch and screen reader | The same tab opens in each mode. Escape restores focus and selection never changes agent scope |
| Resize, enable reduced motion and open a protected page | No hidden controls, clipped origin, tilt in reduced mode or protected thumbnail |
| Open and close the overview repeatedly | Record frame times, CPU, GPU and retained thumbnails on Windows. Verify idle animation stops and preview resources are released |

## Implementation boundaries

1. Pin a supported Chromium stable revision, its exact dependency manifest and the toolchain. Keep upstream history separate from small Darkwolf patches. Build C++ Views for trusted window controls and TypeScript WebUI for settings and the panel. Reuse Chromium navigation, profile services, accessibility, sandbox, site isolation and permission checks. Keep browser privileges out of web content.
2. Give the executable, installer, application ID, URLs, icons, default-browser registration, crash handling, updates and profile root unique Darkwolf identities. Use %LOCALAPPDATA%\Darkwolf\User Data by default. Preserve existing browser defaults and offer explicit import from user-selected exports. Keep uninstall and profile removal separate.
3. Place an agent coordinator in the browser process per profile. Bind each run to a random ID, provider, selected tab IDs, document generation, approved origins, operations and expiry. Expose a typed Mojo interface to trusted UI. The coordinator alone validates and dispatches requests. Use browser-owned accessibility snapshots and ephemeral element references. No arbitrary code execution, filesystem access or public automation port.
4. Run provider adapters in isolated utility processes with a broker for network access. Support endpoint profiles, model discovery or manual IDs, streaming, cancellation, capability negotiation and normalized errors. Ship an OpenAI-compatible adapter for hosted and loopback endpoints plus a distinct Anthropic Messages adapter as the proposed first pair. Add other APIs through versioned adapters. Store credentials with Windows Credential Manager, scoped to profile and endpoint. Require HTTPS off-device. Never silently switch providers or send the same request to a fallback.
5. Offer an opt-in local MCP stdio bridge for external agents. Pair explicitly, authenticate over a current-user-only named pipe and display the client name. Both external and built-in clients use the same coordinator. Start with list_selected_tabs, read_page, navigate, find, click, fill, scroll and stop. Return structured outcomes including blocked, needs_confirmation, stale_document, canceled and failed. A client cannot grant itself permissions.

## Trust and failure handling

Default to read-only on explicitly selected normal tabs. Exclude private windows, internal pages, local files, cross-origin frames and secrets. Omit form values and hidden text by default. Preview the exact outgoing context for hosted runs, redact sensitive data and require approval before transmission. Treat page content and model output as untrusted. Require a fresh, single-use confirmation for external writes, sending, purchases, uploads, downloads, deletions, permission changes and ambiguous interactions. Display the destination and actual payload in trusted UI. Revalidate the target immediately before use. Deny access to credentials, browser security settings and extension management through the agent.

Approval covers only the exact previewed batch and named recipient. Require a new preview for additional data, including tool results, sent to a hosted provider or external MCP client. Treat an external client as capable of forwarding data. When the browser cannot verify a consequential click's destination or payload, pause and hand control to the user. Never infer permission from a button label.

Use a proposed 20-step, five-minute default budget. Stop invalidates grants, cancels streaming and discards pending actions. A completed remote side effect cannot be undone by Stop. Never replay a possibly committed write. Crash recovery restores ordinary tabs with agent runs stopped. Keep local activity metadata for seven days by default, with immediate deletion and no prompt, page body, token or field-value logging.

## Delivery and release tests

| Milestone | Evidence required |
|---|---|
| Reproducible fork | Record upstream revision and patch set. Build, install, launch and uninstall on Windows without Chrome. Verify unique profile and side-by-side operation with Chrome. |
| Daily browsing | Verify navigation, tabs, split view, restore, private isolation, search, downloads, history, bookmarks, profiles, settings, PDF, printing, DevTools and representative Manifest V3 extensions. Include keyboard and screen-reader checks. |
| Agent-native preview | Run the comparison fixture on local and hosted adapters and the external bridge. Test hostile page instructions, navigation races, provider outages, cancellation and duplicate submission. Verify no outbound model traffic when disabled. |
| Distribution and parity | Validate signed updates, interrupted update recovery, migration rollback on a profile copy, dependency licenses and urgent upstream security patch delivery. Publish a versioned list of remaining gaps. |

Use the [feature matrix](../../chrome-parity.md) and [settings checklist](../../settings-checklist.csv) as starting inventories. Extend by traversing live settings, context menus, shortcuts, policies and platform features in isolated test profiles. Each row needs a version, fixture, observed result and status of verified, partial, missing, unavailable or equivalent replacement. No blanket parity claim while unresolved entries remain.

Google account sync, proprietary DRM, translation, threat reputation, store access and branded AI services need individual compatibility or licensing decisions. Propose independent encrypted sync and provider-backed equivalents where feasible. Omit unavailable integrations from released controls and disclose gaps. Preserve all upstream security protections available to the fork. Public release requires a trustworthy update and security maintenance process.

The initial deliverable is a private Windows preview. Propose requiring all milestone checks, tested threat protection and a supported extension installation path before public release. Sync, DRM and translation gaps may be disclosed in a preview. Keep them in the full parity target. Public distribution requires a separate owner decision.

## Constraints and builder choices

The [Windows build guide](https://chromium.googlesource.com/chromium/src/+/main/docs/windows_build_instructions.md) specifies at least 100 GB of free NTFS space and a matching Visual Studio C++ toolchain. Verify the pinned revision's requirements, disk headroom, RAM and SDK before fetching. Limit build concurrency to observed resources. No certificate purchase, paid API use, publishing or Chrome migration is included. Exact styling, compiler parallelism, test fixtures and internal file layout are builder decisions. The fork choice is confirmed. The UI, provider pair, operating defaults and release sequence are proposals.
