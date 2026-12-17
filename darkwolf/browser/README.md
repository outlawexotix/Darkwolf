# Native spatial browser shell

On Windows, normal Darkwolf windows open a native Chromium Views surface.
Web panels host the tab strip's live WebContents. Their layers share the
panel's perspective transform. Select a displaced panel to center it before
interacting with the page.

## Controls

- Enter a URL or search in the address bar. Ctrl+L focuses it.
- Drag a panel header horizontally and release to toss the orbit. The orbit
  slows over time. The orbit buttons step through the panels.
- Use **Menu** for bookmarks, history, downloads, extensions and settings.
  **Show standard browser controls** restores the regular Chromium toolbar,
  tab strip and extension actions.
- The native **Darkwolf Agent** panel accepts a task with optional page
  context. Choose OpenAI, Gemini, Anthropic or an OpenAI-compatible endpoint.
  Prepare and review the exact outgoing request before sending. Cancel stops
  a request. A proposed HTTP or HTTPS link opens only after separate approval.
- Keys can be saved to Windows Credential Manager for the selected endpoint.
  Removing a saved key does not revoke it at the provider.

Private, guest, fullscreen and split-view windows use standard Chromium
controls. Internal pages also use standard controls. The spatial view shows
up to five eligible panels at a time, with all tabs retained in the browser.
The agent currently supports requests, page context and reviewed link opening.
It does not autonomously click or type into websites.

## Integration

`spatial_workspace_view.{h,cc}` implements the native shell.
`native_agent_panel.{h,cc}` connects the panel to the Rust-backed
`AgentSession`. The browser-view patch in `patches/darkwolf-native-spatial.patch`
installs the shell in Chromium's browser window. The older
`chrome://darkwolf/` WebUI remains available for existing bridge and MCP
workflows.

After syncing Chromium, run `scripts/build-darkwolf.ps1` to stage the overlay,
apply the patches, check GN dependencies and build. The Chromium checkout
and generated output are excluded from this repository.
