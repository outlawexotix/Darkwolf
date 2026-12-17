<p align="center">
  <img src="assets/darkwolf-banner.png" alt="Darkwolf spatial browser banner" width="100%">
</p>

# Darkwolf

Darkwolf is an independent Windows desktop browser built on Chromium. Its
spatial workspace organizes open web tabs into an interactive 3D view, with
extension management and a Rust-backed, provider-configurable page comparison agent.

**Current release: 0.1.0 Preview.** The spatial workspace displays tab previews
and controls. Live websites open in Chromium's normal content area. The
WOLF-AI companion can compare two selected pages after you review and approve
the outgoing request. It supports OpenAI, Anthropic and OpenAI-compatible
streaming endpoints.

## Install

1. Download the Windows x64 setup executable from
   [Releases](https://github.com/outlawexotix/Darkwolf/releases).
2. Run it and choose an installation folder on a writable drive.
3. Launch **Darkwolf** from the desktop or Start menu shortcut.

The installer runs per user and adds an entry to Windows Installed apps.
Uninstall there to remove the application. Your browser profile remains in
`%LOCALAPPDATA%\Darkwolf\User Data`. The preview installer is unsigned, so
Windows may show a SmartScreen warning. Verify the published SHA-256 checksum
before running it.

## Explore

- Open the spatial workspace from the browser menu or launch Darkwolf.
- Drag the background to orbit, pan and zoom. Grab and toss panels in 3D view.
- Select a tab card to inspect its origin and switch to the live tab.
- Filter tabs by title, origin, pinned state or group. Use list view for a
  simpler layout.
- Open **Extensions & plugins** to inspect installed extensions and open
  Chromium's extension manager. Extension availability depends on Chromium
  and store compatibility.
- Use bookmarks, history and settings through the workspace controls.
- In **WOLF-AI Companion**, choose **Open agent**, select two tabs, and enter your provider,
  model and prompt. Review the exact request and destination before sending.
  Provider usage may incur charges. Use **Stop** to cancel an active request.
- Save an endpoint-scoped key to Windows Credential Manager only if you
  choose. The installer also includes an opt-in native messaging example.
- Pair a local MCP client to propose comparison tasks for the two selected
  tabs. Local review and approval remain required. See [MCP setup](docs/MCP.md).

See [workspace controls](darkwolf/browser/README.md) and
[installation and troubleshooting](docs/INSTALLATION.md).

## Build on Windows

Building Chromium requires substantial time and disk space. Install the
Visual Studio C++ components, Windows SDK and debugging tools checked by
`scripts/preflight.ps1`. The pinned Chromium revision and requirements are in
`chromium.lock.json`. Also install Git, Python, Rust, Node.js and Inno Setup 7
to build the installer.

```powershell
./scripts/preflight.ps1
./scripts/sync.ps1
./scripts/build-darkwolf.ps1
./scripts/build-installer.ps1 -Iscc "C:\Program Files\Inno Setup 7\ISCC.exe"
```

The installer is written to `release/`. See
[build and release details](docs/BUILD_AND_RELEASE.md) for tests and packaging.
See [Windows preview validation](docs/VALIDATION.md) for tested behavior and limits.
The Chromium checkout and depot tools are fetched separately and are excluded
from this repository.

## Project layout

| Path | Purpose |
| --- | --- |
| `darkwolf/browser/` | Chromium integration and spatial WebUI |
| `darkwolf/webui/` | Standalone workspace preview and browser tests |
| `darkwolf/agent/` | Rust agent policy and approval state machine |
| `darkwolf/providers/` | OpenAI and Anthropic protocol codecs |
| `darkwolf/extensions/`, `darkwolf/native-host/` | Opt-in native messaging example |
| `darkwolf/launcher/` | Windows launcher |
| `installer/`, `scripts/` | Build and installer tooling |
| `docs/` | Design, analysis and verification material |

## Security and licensing

Darkwolf uses a separate browser profile. Native messaging is opt-in and
requires an explicitly registered host. The example host only answers
status requests. See [security notes](docs/SECURITY.md).

Chromium and third-party notices are described in
[Third-party notices](docs/THIRD_PARTY_NOTICES.md). No license grant for the
original Darkwolf code or supplied artwork has been selected.
