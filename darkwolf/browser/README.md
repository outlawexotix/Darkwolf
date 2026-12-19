# Native spatial browser shell

On Windows, normal Darkwolf windows open a native Chromium Views surface.
Web panels host the tab strip's live WebContents. Their layers share the
panel's perspective transform. Select a displaced panel to center it before
interacting with the page.

## Controls

- Enter a URL or search in the address bar. Ctrl+L focuses it.
- Drag a panel header horizontally and release to toss the orbit, scroll with
  the mouse wheel/trackpad, or press `Alt+Left` / `Alt+Right`. The orbit buttons
  step through panels smoothly in-place without flickering.
- Click **◎ Agent** on a card header to pin up to two pages as Agent context
  (drawing glowing tether lines to the Agent panel), or click **×** to close a
  tab directly from the orbit.
- Click **Compare** in the bottom orbit bar to flatten two pinned or adjacent
  panels 50/50 side-by-side in **Comparison Stage**. Click **Orbit: All** to
  cycle through Chromium Tab Group orbits.
- Click **Agent** in the top bar to collapse or expand the sidebar. Use **Menu**
  for bookmarks, history, downloads, extensions and settings. **Show standard
  browser controls** restores the regular Chromium toolbar, tab strip and
  extension actions.
- The native **Darkwolf Agent** panel streams responses live from OpenAI,
  Gemini, Anthropic or an OpenAI-compatible endpoint (with local presets for
  Ollama, LM Studio and Foundry Local). It supports structured multi-turn
  history, pre-send PII/secret redaction, multi-link review, provider-scoped
  Gemini keys in Windows Credential Manager, and native **Pair MCP
  (Antigravity)** proposals.
- Select **ChatGPT subscription** to sign in with an eligible plan and switch
  accounts. Select **Gemini (Google sign-in)** to connect a Google Cloud Desktop
  OAuth client. See [Agent authentication](../../docs/AGENT_AUTH.md).

Private, guest, fullscreen and split-view windows use standard Chromium
controls. Internal pages also use standard controls. The spatial view shows
up to five eligible panels at a time, with all tabs retained in the browser.
The spatial **Menu** also provides workspace snapshots, tab search, grouping
suggestions and local page comparisons. The Agent can propose individual
clicks, text entry and HTTPS navigation when explicitly enabled and reviewed.
See [workspace and Agent tools](../../docs/WORKSPACES.md) for details and
[feature flags](../../docs/FEATURE_FLAGS.md) for rollout controls.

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
