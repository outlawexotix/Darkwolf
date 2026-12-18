<p align="center">
  <img src="assets/darkwolf-banner.png" alt="Darkwolf spatial browser banner" width="100%">
</p>

# Darkwolf

Darkwolf is an independent Windows desktop browser built on Chromium. Its
native spatial shell places live web tabs on an interactive orbit, with
Chromium navigation, extension management and a Rust-backed AI companion.

The **0.2.0** preview upgrades the native spatial shell and Darkwolf Agent with
live SSE streaming, flicker-free in-place orbit switching, spatial context
tethering (**Pin to Agent**), a 50/50 **Comparison Stage**, **Named Orbits**
backed by Chromium Tab Groups, pre-send PII/secret redaction, provider-scoped
Gemini keys, local runtime presets (Ollama, LM Studio, Foundry Local), and
native MCP pairing for Google Antigravity and the Google Antigravity Python SDK.
See [Release Notes 0.2.0](docs/RELEASE_NOTES_0.2.0.md) and
[MCP setup](docs/MCP.md#google-antigravity).

## Install

1. Download the Windows x64 setup executable from
   [Releases](https://github.com/outlawexotix/Darkwolf/releases).
2. Run it and choose an installation folder on a writable drive.
3. Launch **Darkwolf** from the desktop or Start menu shortcut.

Use **Darkwolf Updates** in the Start menu to check GitHub, download a newer
installer and open Setup after its SHA-256 digest is verified. See the
[update guide](docs/INSTALLATION.md#updates).

The installer runs per user and adds an entry to Windows Installed apps.
Uninstall there to remove the application. Your browser profile remains in
`%LOCALAPPDATA%\Darkwolf\User Data`. The preview installer is unsigned, so
Windows may show a SmartScreen warning. Verify the published SHA-256 checksum
before running it.

## Explore

- Enter an address in the native bar or press Ctrl+L.
- Drag a panel header and release to toss the orbit, scroll with the mouse
  wheel/trackpad, or press `Alt+Left` / `Alt+Right` to step through panels.
- Click **◎ Agent** on any panel header to pin up to two pages directly into
  **Darkwolf Agent** (with glowing spatial context tethers), or click **Compare**
  in the bottom bar to flatten two panels side-by-side in **Comparison Stage**.
- Click **Orbit: All** in the bottom bar to filter the 3D orbit by Chromium Tab
  Groups, or click **Agent** in the top bar to collapse/expand the sidebar.
- Use **Menu** for bookmarks, history, downloads, extensions and settings.
  **Show standard browser controls** restores Chromium's regular controls,
  including its extension toolbar.
- In **Darkwolf Agent**, select OpenAI, Google Gemini, Anthropic, or an
  OpenAI-compatible endpoint (including one-click local presets for Ollama,
  LM Studio, and Foundry Local). Review the exact request, PII scan status, and
  destination before sending; responses stream live.
- Save a provider-scoped key (including model-independent Gemini keys) to
  Windows Credential Manager only if you choose.
- Click **Pair MCP (Antigravity)** directly inside the native **Darkwolf Agent**
  panel to pair Google Antigravity or a Python Antigravity SDK client for
  `propose_comparison` and `propose_research_session` proposals. Local review
  and approval remain required. See [MCP setup](docs/MCP.md).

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
| `darkwolf/browser/` | Native Chromium spatial shell, agent panel and legacy WebUI |
| `darkwolf/webui/` | Standalone workspace preview and browser tests |
| `darkwolf/agent/` | Rust agent policy and approval state machine |
| `darkwolf/providers/` | OpenAI, Anthropic and Gemini protocol codecs |
| `darkwolf/extensions/`, `darkwolf/native-host/` | Opt-in native messaging example |
| `darkwolf/launcher/` | Windows launcher |
| `darkwolf/updater/` | Windows update checking, download and installation |
| `installer/`, `scripts/` | Build and installer tooling |
| `docs/` | Design, analysis and verification material |

## Security and licensing

Darkwolf uses a separate browser profile. Native messaging is opt-in and
requires an explicitly registered host. The example host only answers
status requests. See [security notes](docs/SECURITY.md).

Chromium and third-party notices are described in
[Third-party notices](docs/THIRD_PARTY_NOTICES.md). No license grant for the
original Darkwolf code or supplied artwork has been selected.
