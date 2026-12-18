# Windows preview validation

## 0.2.0 Preview

- Compiled and linked all updated C++ and Rust targets (`agent_credentials`,
  `agent_pairing`, `agent_session`, `native_agent_panel`,
  `spatial_workspace_view`, `darkwolf-agent`, `darkwolf-providers`,
  `darkwolf-mcp-bridge`, `darkwolf-launcher`, `darkwolf-updater`) against the
  pinned Chromium 159.0.8154.60 build with `gn check` passing.
- `scripts/smoke-spatial.cjs` passed in an isolated headful browser, verifying
  native accessibility names (including `DARKWOLF`, `Address and search`,
  `Orbit left`, `Orbit right`, `Orbit: All`, `Compare`, `◎ Agent`, `×`,
  `Pair MCP (Antigravity)`, `Redact detected PII/secrets before sending`, and
  `Proposed links`), live panel titles, tab activation, and live navigation.
- Rust test suites passed across all crates (`darkwolf-providers` 10/10,
  `darkwolf-agent` 35/35 including PII redactor, structured multi-turn codec,
  and incremental `StreamDecoder`, `darkwolf-mcp-bridge` including
  `propose_research_session`, `darkwolf-launcher` 2/2, `darkwolf-updater` 6/6).
- Python unit tests (`tests/verify_sync_test.py`, 7/7), WebUI tests (7/7), and
  native-probe extension tests (4/4) all passed.

## Native spatial shell (0.1.1)

The native shell adds live tab surfaces and a browser-owned agent panel.
The Windows native shell compiled and linked with the pinned Chromium build.
`scripts/smoke-spatial.cjs` verified native accessibility names, live panel titles,
tab activation and navigation in an isolated browser with extensions disabled.
The staged browser passed the same check after its Windows sandbox permissions
were configured. `scripts/verify-windows-icons.py` verified that the launcher,
updater, browser executable and browser window resources contain the supplied
Darkwolf icon. Setup and its shortcuts use the Darkwolf icon as well. The
taskbar and window icon have not been visually checked on a Windows desktop.
Physical grab and toss, pointer hit testing, visual compositing, permission
dialogs and extension toolbar actions still need Windows desktop verification.
See [build and release](BUILD_AND_RELEASE.md).

## Earlier preview

The 0.1.0 preview was built on Windows x64 with Chromium 159.0.8154.60.
The native build, Rust tests, formatting and Clippy checks completed successfully.
The staged browser and the installed application were exercised with isolated
browser profiles and a local test provider.

The installed checks covered the workspace, extension manager, navigation and
live tab switching, the example extension and native messaging host, local
MCP proposals, request review, the exact outgoing request, streaming responses,
Windows credential storage and removal, cancellation, and stale-document
invalidation. Setup created working desktop and Start menu shortcuts.
Uninstall removed the shortcuts and application registration.

These checks use a loopback provider. Live paid provider accounts, every
extension and every Chromium feature have not been verified. Darkwolf does
not include Google Chrome account services or an automatic security updater.
The installer is unsigned. See [security notes](SECURITY.md) for details.
