# Darkwolf • Windows browser parity matrix

**Scope.** This is a public-documentation baseline for the desktop product. It is separate from the installed-file investigation. Google Help varies by platform, account, language, policy and rollout. A documented option does not prove it was enabled on this PC. Every row starts **unverified** for Darkwolf. These are acceptance targets, including suggested safeguards, rather than a record of passing tests. Mobile-only features, experiments and the exhaustive enterprise policy catalog are outside this baseline.

**How to use it.** Pick a row, record the app and engine versions, use disposable profiles with synthetic data, and run its check. For every persisted setting, also restart, verify profile isolation, revert and retest. Track each option individually when only part of a row passes. Record status as missing, partial, passed with evidence, or replaced with a named alternative. A replacement can meet the user need without providing Google interoperability.

**Dependency key.** UI means Darkwolf owns the interaction and stored state. Engine requires a supported runtime interface and a test of the packaged runtime. OS involves Windows integration or hardware. Service requires an external provider, infrastructure or distribution agreement. Google identifies an integration whose availability must be verified separately. Each linked heading is a source for that group. Test details are proposed for Darkwolf.

## 1. Everyday browsing

Sources include [desktop tabs](https://support.google.com/chrome/answer/2391819?co=GENIE.Platform%3DDesktop&hl=en), [split view](https://support.google.com/chrome/answer/16971124?hl=en), [Windows shortcuts](https://support.google.com/chrome/answer/157179?hl=en), [search engines](https://support.google.com/chrome/answer/95426?hl=en) and [new tab customization](https://support.google.com/chrome/answer/11032183?hl=en).

| ID | Feature and options | Needs | Acceptance check |
|---|---|---|---|
| B01 | Address entry, search, paste and go, suggestions | UI + Engine | Enter a Unicode query, hostname, HTTPS link and local test URL. Verify escaping and final committed URL after redirect. Disable remote suggestions and check that typing sends no query. |
| B02 | Default engine, add/edit/remove search providers, keyword site search | UI | Change provider, use a keyword and a query containing & and #, then revert. Invalid templates cannot become defaults. |
| B03 | Back, forward, history dropdown, home, stop, reload and bypass cache | UI + Engine | Visit A → B → C. Return directly to A, go forward, interrupt a slow response and reload cached content with and without cache. |
| B04 | Create, clone, reorder, pin, mute and close tabs, close others or to right | UI + Engine | Keep a pinned and an audible page open. Reorder, mute and close adjacent tabs while checking active-page identity. |
| B05 | Reopen closed tabs and windows, startup restoration, crash recovery | UI | Reopen in reverse order, restore two windows after abrupt exit, omit private windows and avoid resubmitting POST requests. |
| B06 | New, named and detached windows, drag tabs between windows, multi-select | UI + OS | Move two selected tabs between windows. Cancel another drag and preserve order, selection and focus. |
| B07 | Named colored groups, collapse, move, save, reopen, ungroup, delete | UI | Save three tabs, close the group, restore it after restart, ungroup and keep all three pages. |
| B08 | Tab search, recently closed results, previews, vertical tabs and hover expansion | UI | Search 40 tabs containing duplicate titles. Switch orientation, collapse the strip, select by keyboard and turn preview images off. |
| B09 | Split view, resize, swap and separate | UI + Engine | Put two sites side by side. Confirm address, navigation, find and agent target follow the focused pane. Separate without reloading. |
| B10 | New tab shortcuts, frequent sites, backgrounds, themes, toolbar buttons, side panel | UI | Hide frequent sites, add a shortcut, change theme, pin a panel and restore defaults. Verify private pages never seed suggestions. |
| B11 | Keyboard, mouse and menu parity | UI + OS | Exercise Ctrl+L/T/W/Shift+T, Ctrl+1–9, Ctrl+Tab, Alt+Left/Right, F6, F11, middle-click and modified link clicks from inside page content. Check focus returns after closing a dialog. |
| B12 | Page find, next/previous, zoom defaults and per-site exceptions, source, open/save page | UI + Engine | Find repeated text in both directions. Change one site's zoom, reload and reset. Save a page and open the saved copy offline. |

## 2. Personal data, profiles and files

Sources include [Chrome Help's desktop feature directory](https://support.google.com/chrome/?hl=en), [profiles](https://support.google.com/chrome/answer/2364824?hl=en), [data removal](https://support.google.com/chrome/answer/2392709?co=GENIE.Platform%3DDesktop&hl=en), [PDF tools](https://support.google.com/chrome/answer/16215622?co=GENIE.Platform%3DDesktop&hl=en) and [Chromium API access](https://www.chromium.org/developers/how-tos/api-keys/).

| ID | Feature and options | Needs | Acceptance check |
|---|---|---|---|
| D01 | Profile picker, names, avatars, switch, add and remove | UI + Engine | Sign into a fixture site in profile A. Confirm B has separate login, settings, history, bookmarks, extensions and agent grants. Remove only disposable B after confirmation. |
| D02 | Guest and private windows | UI + Engine | Use two private windows, close the last, open a fresh one and check cookies, storage, history, restore records and agent logs. Explain saved files and intentional bookmarks separately. |
| D03 | Startup page set, continue session, separate Home button and homepage | UI | Set two startup URLs and a third Home URL. Restart, press Alt+Home, then switch to session restore. |
| D04 | Bookmarks bar, folders, star, edit, search, mass bookmark, HTML import/export | UI | Round-trip nested folders, Unicode titles and duplicate URLs using a synthetic export. Reject executable bookmark input from automatic import. |
| D05 | History by date, query, grouped activity, delete individual items, recently closed | UI | Search two visits to one page. Delete one, restart and check local suggestions and history-derived agent indexes for stale results. |
| D06 | Reading list, mark read, save for offline, share, QR code and text fragments | UI + Engine | Save and reopen offline, toggle read state, scan a generated link and check that a text-fragment URL targets the intended quotation. |
| D07 | Download directory, ask each time, progress, pause, resume, cancel, show in folder | Engine + OS | Download a range-enabled fixture twice. Handle name conflicts, cancellation and interrupted transfer. Removing history must preserve the file. |
| D08 | Print preview, destination, pages, layout, scale, margins, headers, PDF output | Engine + OS | Print pages 2–3 of a four-page fixture to PDF. Verify page count, orientation and output. Cancel a second job without creating a file. |
| D09 | PDF display or download, thumbnails, zoom, rotate, find, forms and annotations | Engine + UI | Edit a sample form, highlight text, add a drawn signature and reopen the saved copy. Confirm the original is unchanged. Track Drive export separately. |
| D10 | Local address and contact autofill, editing, deletion and per-category switches | UI + OS | Fill a synthetic address, disable the category and check that the next form and a different profile receive no suggestion. |
| D11 | Password manager, generated passwords, save prompt, exceptions, import/export, passkeys | OS + Engine | Use a test credential and Windows authenticator. Verify origin binding, reveal/export reauthentication, removal and exclusion from logs and provider input. |
| D12 | Payment preferences, saved methods, virtual cards, benefits and installments | OS + Service + Google | Use only a payment sandbox. Check opt-out, user verification and unsupported issuers. Treat Wallet and issuer products as separate integrations. |
| D13 | Browser sign-in, selected data types, sync, device tabs, send to device | Service + Google | For an independent sync service, test two clients, offline edits, conflict recovery, revocation and deletion. Signing into a website alone must never link the browser profile. |
| D14 | Time-range deletion, history, downloads list, cache, cookies, saved forms, permissions and reset | UI + Engine | Seed two time ranges and two profiles. Clear only chosen categories and verify retained data. Reset settings separately and disclose exactly what survives. |

## 3. Site controls and protection

Sources include [site permissions](https://support.google.com/chrome/answer/114662?co=GENIE.Platform%3DDesktop&hl=en), [cookies](https://support.google.com/chrome/answer/95647?hl=en) and [desktop safety settings](https://support.google.com/chrome/answer/10468685?co=GENIE.Platform%3DDesktop&hl=en).

For each permission below, test the supported default, allow, deny, one-time grant where available, site override, revoke and reset. Use two origins and an embedded third-party frame. Check both the settings screen and the actual API result. An engine that cannot enforce an option needs an explicit gap in the implementation tracker.

| ID | Feature and options | Needs | Acceptance check |
|---|---|---|---|
| S01 | Site information, certificate details, HTTPS upgrades and warnings | Engine + OS | Use controlled HTTP, valid HTTPS and invalid-certificate fixtures. Show the real origin and reject invalid connections by default. |
| S02 | Secure DNS, automatic and custom resolver, proxy and certificate controls | Engine + OS | Verify a test lookup uses the selected resolver and honors the documented failure mode. Show inherited Windows settings clearly. |
| S03 | Cookies, third-party exceptions, site storage, embedded access and clear on exit | Engine | A top-level visit and an iframe exercise the same store. Compare blocked and permitted states, then clear one origin and verify the other survives. |
| S04 | JavaScript, images, sound, mixed content, intrusive ads, pop-ups and redirects | Engine | Toggle each supported content type on a controlled page. Check user-initiated links remain usable when unsolicited pop-ups are denied. |
| S05 | Camera, microphone, input selection, location, notifications and screen sharing | Engine + OS | Deny the OS grant, then allow a test device. Show capture state, stop capture and confirm site permission cannot override OS denial. |
| S06 | Bluetooth, USB, HID, serial, MIDI, motion, AR and VR | Engine + OS | Cancel each available chooser, bind a test device to one origin, revoke it and verify a different origin cannot inherit access. |
| S07 | Clipboard, file editing, local fonts, automatic downloads and protocol handlers | Engine + OS | Restrict access to a chosen test file. Deny clipboard reads, repeated downloads and unsolicited external-app launches. |
| S08 | Background sync, idle detection, automatic picture-in-picture and local network access | Engine | Deny each request and verify the page receives the correct result. Recheck after closing the tab and relaunching. |
| S09 | Third-party identity, payment handlers and protected content identifiers | Engine + Service | Verify cancellation and per-site denial with test accounts or fixtures. Report unsupported capabilities explicitly. |
| S10 | Safety review, stale grants, unwanted extensions, update state, risky sites and downloads | UI + Service | Seed an expired grant and a harmless mock warning. Verify remediation and distinguish unavailable reputation data from a clean result. |
| S11 | Protection levels, search prediction, diagnostic uploads and privacy controls | UI + Service | Describe each outbound data category. Disable optional reporting and verify with a mock receiver that no events arrive. |
| S12 | V8 optimization controls, security keys and certificate management | Engine + OS | Check whether the runtime exposes enforceable global and site-specific controls. Verify a test authenticator can be cancelled and OS certificate management opens correctly. |

## 4. Runtime, accessibility and distribution

Sources include [performance](https://support.google.com/chrome/answer/12929150?hl=en), [accessibility](https://support.google.com/chrome/topic/7437725?hl=en), [web apps](https://support.google.com/chrome/answer/9658361?hl=en), [extensions](https://support.google.com/chrome/answer/2664769?hl=en), [DevTools](https://developer.chrome.com/docs/devtools/overview), [Chrome Enterprise policies](https://chromeenterprise.google/policies/) and the [Help directory](https://support.google.com/chrome/?hl=en).

| ID | Feature and options | Needs | Acceptance check |
|---|---|---|---|
| R01 | Memory Saver levels, exclusions, inactive indicators, hover memory and alerts | Engine + UI | Force pressure on disposable tabs. Preserve calls, downloads, pinned tabs, unsaved forms and exceptions. Verify inactive pages recover on selection. |
| R02 | Energy Saver, battery thresholds, page preloading and graphics acceleration | Engine + OS | Compare AC and battery behavior, measure background activity, disable preloading and verify graphics fallback after restart. |
| R03 | Task manager, hung page recovery, renderer crash and session recovery | Engine + UI | Terminate a disposable test renderer through the task manager. Remaining tabs must respond, and the failed tab must offer reload. |
| R04 | Language order, UI language, translation rules, basic and enhanced spelling | Engine + Service | Test two languages, never-translate exception and offline spelling. Confirm enhanced services require disclosed data sharing. |
| R05 | Font families, minimum sizes, caret browsing, keyboard navigation, reading mode and captions | Engine + OS | Use Narrator and keyboard only at 200% scaling. Verify focus, high contrast, reader text order, caret navigation and caption availability. |
| R06 | Media controls, picture-in-picture, casting, codecs and protected playback | Engine + Service + OS | Test a local media page, authorized encrypted sample and compatible receiver independently. Record codec, DRM and casting gaps separately. |
| R07 | Installed web apps, app windows, shortcuts, launch behavior, uninstall and data cleanup | Engine + OS | Install a fixture PWA, launch from Windows, exercise offline mode and an out-of-scope link, then uninstall and check data retention choice. |
| R08 | Extension install, enable, remove, update, pin, permissions, shortcuts, private access | Engine + Service | Run a benign test extension with a popup, content script, service worker and storage. Verify site restrictions, private default denial and update behavior. Test store access and identity separately. |
| R09 | Developer tools, console, elements, network, source debugging, performance and storage | Engine | Attach to a local fixture, inspect a request, hit a breakpoint and inspect storage. Confirm selection is scoped to the intended tab and debugging is closed by default. |
| R10 | Default browser, file/protocol registrations, desktop shortcut, uninstall | OS | On a clean VM, launch without Chrome, choose associations through Windows, open a link and HTML file, then uninstall without altering another browser. |
| R11 | About, engine version, update check, signed updates, rollback and diagnostics | OS + Service | Reject a tampered test update. Recover after an interrupted update and display both product and engine versions. Verify crash reports are opt-in. |
| R12 | Managed configuration, locked settings, experiments, help and feedback | UI + OS | Apply a test policy, identify its source and block conflicting UI changes. Remove it and reset an experiment. Preview and redact a feedback report before sending. |

## 5. Provider-independent agents and optional connected experiences

Chrome benchmarks include [auto browse](https://support.google.com/chrome/answer/16821166?hl=en), [on-device model management](https://support.google.com/chrome/answer/16961953?hl=en) and the [AI and shopping feature lists](https://support.google.com/chrome/?hl=en). The controls below are Darkwolf design requirements. Google documents an eligibility-dependent rollout for its own agent. Its availability says nothing about which providers Darkwolf can run.

| ID | Capability | Needs | Acceptance check |
|---|---|---|---|
| A01 | Provider selection, endpoint, model, authentication, capability discovery and local mode | UI + adapter | Run one deterministic task with two distinct protocols and a local mock. Reject unsupported actions before execution. Never silently switch providers or send local work to the cloud. |
| A02 | Current page, selected text, multi-tab questions, history search and screen region | UI + Engine | Preview the exact scope. Share only checked tabs or an explicit crop. Verify other profiles, hidden inputs, passwords, payment fields and private sessions stay out of the request. |
| A03 | Plan review, browser actions, visible activity, pause, stop, takeover and resume | UI + Engine | On a fixture, navigate, locate a field, fill and stop before submit. Take over, navigate elsewhere, then verify stale action references expire and no queued actions execute after stop. |
| A04 | Sensitive actions, page instructions and audit | UI | Present a page asking for data from a second tab. Reject scope expansion. Require fresh confirmation for sends, purchases, deletion and uploads. Keep secrets outside the redacted action record. |
| A05 | Writing, voice, image lookup or editing, theme generation and model storage | Adapter + Service or local model | Use synthetic inputs, preview before insertion, revoke mic access, cancel a model download and remove its files. Indicate missing vision or audio support. |
| A06 | Price tracking, store reputation, shopping assistance and visual search | Service | Use a mock price feed, opt out, delete a watch and distinguish missing information from a favorable review. Verify image upload consent independently. |

## Planning boundaries

1. **First usable release.** Prioritize B01–B05, B11–B12, D01–D04, D07, D14, S01–S05 and A01–A04. Include runtime security servicing and crash handling before distributing to other people. This is a proposed order, not a completion claim.
2. **Test the runtime early.** Prototype R06–R09, S06–S12 and D11 against the chosen packaged engine before promising complete compatibility. An embedded engine may render a site correctly while lacking browser UI, extension APIs or per-site settings.
3. **Separate Google dependencies.** [Chromium's API guide](https://www.chromium.org/developers/how-tos/api-keys/) explains restrictions on browser sign-in tokens and extension identity. Plan independent sync and identity. Evaluate Safe Browsing or alternatives, location, translation, Drive, Lens, Wallet, Gemini, Cast and store distribution separately. Never reuse Chrome keys, profile databases or proprietary components.
4. **Prove parity incrementally.** Attach a fixture ID, build, observed result and regression test to each passed option. Retest after engine updates. Record unavailable services, policy restrictions and hardware limitations separately from implementation defects.
