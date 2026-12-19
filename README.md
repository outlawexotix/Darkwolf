# Darkwolf

<p align="center">
  <img src="assets/darkwolf-banner.png" alt="Darkwolf spatial browser banner" width="100%">
</p>

Darkwolf is an independent Windows browser built on Chromium. Its native spatial workspace puts live tabs on an interactive orbit and connects them to a browser-integrated AI agent.

## Download

Get **Darkwolf 0.4.0 Preview** from [GitHub Releases](https://github.com/outlawexotix/Darkwolf/releases/tag/v0.4.0). Download the Windows x64 setup and its `.sha256` file, then verify the checksum before installing. The unsigned preview may trigger Windows SmartScreen. [Installation and updates](docs/INSTALLATION.md) explains the per-user setup and updater.

## What’s new

- **Workspace snapshots** save and restore tabs and groups. Import and export portable workspaces with URL queries, fragments and credentials removed.
- **Workspace search and page insights** find tabs and commands, suggest related groups, compare page text and watch live pages for changes.
- **Agent controls** show source citations, require review for browser actions, and display session activity and provider usage.
- **Feature flags** let you control the new tools locally. Native startup, feature visibility and snapshot restoration were tested in an isolated Windows runtime.

## Account sign-in

- **ChatGPT subscription sign-in** connects eligible plans through OpenAI’s sign-in flow. Switch accounts and choose a model from the signed-in account’s catalog.
- **Gemini Google sign-in** connects through a Google Cloud Desktop OAuth client. Gemini API requests use the project’s quota and may incur charges. Google AI Pro and Ultra consumer subscriptions do not provide third-party API quota.
- **Safer requests** include an exact request review, optional PII and secret redaction, and account checks before sending. OAuth credentials are protected with Windows DPAPI.
- **Native panel and startup fixes** improve the Agent panel’s layout. Launcher and spatial navigation smoke tests cover startup, tab selection and orbit switching.

Read the [0.4.0 release notes](docs/RELEASE_NOTES_0.4.0.md) and [sign-in setup](docs/AGENT_AUTH.md).

See [workspace and Agent tools](docs/WORKSPACES.md)
for snapshots, search, page comparisons, reviewed actions and usage reporting.
See [feature flags](docs/FEATURE_FLAGS.md) for local rollout controls.

## Using Darkwolf

- Enter a URL or search in the address bar. Press `Ctrl+L` to focus it.
- Drag a panel header to move the orbit. Use `Alt+Left` and `Alt+Right` to step between panels. **Orbit: All** cycles through Chromium tab groups.
- Choose **◎ Agent** on a panel to pin it as context. **Compare** opens the comparison stage. **Menu** provides bookmarks, history, downloads, extensions and settings.
- Open **Agent**, select a provider and enter a task. Review the destination and exact request before sending. Responses stream into the panel.
- For ChatGPT, select **ChatGPT subscription** and **Continue with ChatGPT**. For Gemini, select **Gemini (Google sign-in)** and enter the absolute path to a Google Desktop OAuth client JSON file.
- API keys and local OpenAI-compatible runtimes remain available. Local presets include Ollama, LM Studio and Foundry Local. [MCP pairing](docs/MCP.md) lets trusted local Antigravity clients propose tasks for review.

## Build and test

Windows builds require Git, Python, Rust, Node.js, Visual Studio C++ tools, the Windows SDK and Debugging Tools. Installer builds also require Inno Setup 7. Chromium requires substantial disk space and build time.

```powershell
./scripts/preflight.ps1
./scripts/sync.ps1
./scripts/build-darkwolf.ps1
./scripts/build-installer.ps1 -Iscc "C:\Program Files\Inno Setup 7\ISCC.exe"
```

The setup and checksum are written to `release/`. See [build and release](docs/BUILD_AND_RELEASE.md), [validation](docs/VALIDATION.md) and [native controls](darkwolf/browser/README.md). The pinned Chromium checkout and build outputs are excluded from Git.

## Project layout

| Path | Purpose |
| --- | --- |
| `darkwolf/browser/` | Native spatial shell, Agent panel and OAuth integration |
| `darkwolf/agent/`, `darkwolf/providers/` | Agent approval logic and provider protocols |
| `darkwolf/chatgpt-auth/`, `darkwolf/google-auth/` | Windows OAuth helpers |
| `darkwolf/mcp-bridge/` | Local MCP proposal bridge |
| `darkwolf/launcher/`, `darkwolf/updater/` | Windows launch and update tools |
| `installer/`, `scripts/`, `docs/` | Packaging, tests and documentation |

## Security and licensing

Darkwolf uses a separate browser profile. Page content and outgoing requests remain subject to local review. See [security notes](docs/SECURITY.md) and [third-party notices](docs/THIRD_PARTY_NOTICES.md). No license grant for the original Darkwolf code or supplied artwork has been selected.
