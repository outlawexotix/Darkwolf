# Windows preview validation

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
