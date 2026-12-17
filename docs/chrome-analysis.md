# Chrome for Windows and the Darkwolf browser

16 December 2026 · Local package review · [Feature checks](chrome-parity.md)

## Evidence and scope

The supplied installation contains two distinct launchers. The ordinary executable identifies version 158. The new_ prefix, matching second version tree and newer timestamps are consistent with an update waiting for activation. Which version is running remains unknown. No profile, credentials, browsing records or live page contents were inspected. No Chrome executable was launched or changed.

| Observation | chrome.exe | new_chrome.exe |
|---|---:|---:|
| Fixed file version | 158.0.8127.108 | 159.0.8154.107 |
| Launcher bytes | 4,264,600 | 4,767,384 |
| chrome.dll bytes | 315,749,528 | 319,224,472 |
| Main resource records + aliases | 5,962 + 131 | 5,924 + 147 |
| English records + aliases | 10,823 + 1,919 | 10,880 + 1,913 |
| Scale-specific records at each of 100% and 200% | 425 | 426 |
| Locale directory .pak files | 220 | 220 |

The review used REA 6.7.0 PE resource inspection for both launchers. A local Python inventory matched each launcher's SHA-256 to its inspection record, read the fixed version, and paired it with the corresponding directory. It checked version 5 DataPack index bounds, aliases and offsets, decompressed gzip entries, and decoded the English entries. Raw inspection records remain local. Counts include aliases. Neither file counts nor string matches count unique capabilities. These checks establish file identity within this review and do not establish publisher trust.

## Settings comparison

[100 distinct route literals](settings-checklist.csv) appeared across the two builds. In decoded resources containing both route constructors and clearBrowserData, the inventory captured literal first arguments of createChild and createSection. Chrome 158 had 98, Chrome 159 had 99, and 97 were shared. Only 158 matched /ai/historySearch. Only 159 matched /general and /ai/onDeviceAi. This is a change in packaged routing code. A feature may move, be gated or use a computed path. Relative path segments need their parent route. The CSV lists route literals, with runtime and Darkwolf checks explicitly open. Asset URLs were excluded from the route comparison.

## What the package tells us

**Application structure.** The main DLL is roughly 67–74 times the size of its launcher. Reproducing a launcher would miss the bulk of the browser. Versioned directories contain separate proxy-related support, PWA startup, notification, error reporting and elevation components. Side-by-side versioning suggests a useful update pattern for Darkwolf. Validate it with an interrupted update, previous-version recovery and an older profile schema before shipping. The files alone do not identify the precise update algorithm.

**Rendering.** Both directories include a V8 snapshot and ICU data alongside graphics libraries and scale-dependent resources. The [Chromium architecture](https://www.chromium.org/developers/design-documents/multi-process-architecture/) documents browser-owned navigation and renderer processes that can be shared or separated across pages and frames. Preserve that separation. A Darkwolf tab should retain its own navigation and permission context when a renderer is replaced. Test with two isolated sites, a cross-origin frame and a renderer crash. The review did not measure hardware acceleration, memory consumption or process counts.

**Features.** English resource IDs matching “tab group” went from 97 to 102, “split view” stayed at 36, and “reading mode” increased from 21 to 22. Both contain 5 memory saver, 9 energy saver, 17 live caption and 96 passkey matches. Exact “vertical tabs” yielded zero in both English packs. Keep vertical tabs in the documented acceptance suite because other wording, other packs and dynamic content remain possible. Treat groups, split layout and session restoration as interacting state. Test closing a grouped split pane, restoring after a crash and removing a group without losing bookmarks.

**Privacy and services.** Both packs have 47 third-party cookie matches, 51 Safe Browsing matches, 5 secure DNS matches and 348 extension matches. The presence of WidevineCdm and optimization components warrants separate distribution and compatibility checks. No evidence here establishes redistribution rights, protected playback or extension store access. [Chromium's API guidance](https://www.chromium.org/developers/how-tos/api-keys/) limits access to Chrome account services. Independent identity and encrypted sync require their own design. Test ordinary website sign-in separately from browser account sync and extension identity.

**Agent integration.** Gemini matches rose from 184 to 205 while “auto browse” stayed at 12. This is evidence of UI vocabulary alone. Provider independence is a new Darkwolf requirement. Keep provider selection, task permissions and browser actions separate. A local model and a hosted model should be able to perform the same fixture through different adapters. A provider with no structured tool support can remain read-only until its adapter passes validation.

## Workflows to validate in Darkwolf

| User action | Expected state transition | Failure to test |
|---|---|---|
| Enter a URL or query | Classify input, show destination, navigate, commit title and history in the selected profile | A failed request must not silently become a search containing private input |
| Grant a site permission | Bind the decision to profile, requesting origin and applicable embedding origin, then expose revocation | Revocation while a tab remains open and private-window teardown |
| Download a file | Show origin and target, track partial state, finalize only after completion | Restart during transfer, duplicate name, blocked file and canceled save |
| Install an extension | Show requested access, retain per-site decisions, recheck broader permissions on update | Disabled extension retaining access or running in private mode |
| Ask an agent to compare tabs | Select specific tabs, preview outgoing context, send minimal content, link results to source tabs | Page instructions attempting to expand scope or a tab navigating during approval |
| Ask an agent to submit a form | Present origin and proposed changes in trusted UI, confirm once, revalidate document and action immediately before execution | Stale approval, repeated submission, provider timeout and user takeover |

These are proposed behavioral contracts. The [56-row matrix](chrome-parity.md) provides broader test coverage. For agent runs, exclude secrets, payment fields and private tabs by default. Keep keys in the OS credential store. Provide stop, visible activity, bounded retries and a redacted local log. Avoid an unrestricted remote debugging port. For external agents, expose the same permission-checked operations via an authenticated local bridge.

## Remaining evidence gaps

Package identity and resource inventory are verified for the files listed. Architecture is corroborated by upstream documentation. Feature coverage is partial. No native function decompilation, live Chrome settings sweep, network tracing, policy enumeration or full option-by-option equivalence test was performed. A safe follow-up uses disposable profiles, local fixture pages and a versioned option ledger with default, scope, persistence, restart behavior, policy override and reset result for each control. Darkwolf had no passing product tests at the time of this review.
