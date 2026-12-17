# Darkwolf spatial workspace

The workspace is a trusted Chromium WebUI at `chrome://darkwolf`. Its visual design follows the supplied charcoal and red cockpit reference, with a wolf emblem, perspective tab cards, a central workspace, side panels and a camera dock.

## Controls

- In a normal Windows browser window, open the app menu and choose **Darkwolf spatial workspace**. The entry is unavailable in private and guest windows.
- Select a tab card to inspect its title and origin, then choose **Open tab** to switch to the real browser tab.
- Filter tabs by title, origin, pinned state or group. Refresh tabs to obtain a new snapshot.
- Drag the stage background to orbit or pan. Grab a tab card to toss it back into its place. Scroll or use the zoom buttons to change distance. Reset view restores the starting camera.
- In the 3D view, drag a panel by its labeled handle and release to toss it. Side panels carry momentum along the orbit and gradually slow down. The workspace springs back to its starting position. Orbiting pauses while a panel is hovered or has keyboard focus. The dock can pause the orbit, reset panels or turn floating off.
- Focus a panel handle and use arrow keys to move it, Shift and arrow keys to toss it, or Home to return it to orbit. Floating panels require a desktop width above 1050 pixels and are disabled when reduced motion or forced colors are active.
- Focus the tab deck and use the arrow keys to select tabs. Shift and arrow keys move the camera. Plus and minus change zoom.
- Enter an HTTP or HTTPS address to open a new browser tab. History, bookmarks and settings open Chromium's built-in pages.
- Open **Extensions & plugins** to inspect visible installed extensions, open an extension's details, or launch Chromium's extension manager and the Chrome Web Store. Use the manager to change permissions, enable or disable extensions, and load unpacked extensions in developer mode.
- List view provides a flat alternative. Small screens, reduced-motion preferences, forced colors and unavailable WebGL use the accessible layout.

## Browser integration

The Mojo bridge returns opaque IDs, titles, origins, pin state and groups for eligible web tabs in the current foreground window. Private contexts, internal pages, opaque origins and error documents are excluded. IDs are invalidated on refresh and checked against the live document before activation. Navigation accepts HTTP and HTTPS without embedded credentials. Browser tools are limited to a fixed allowlist. Actions require a fresh user gesture.

When Chromium's tab preview feature and preference are enabled, the workspace displays an existing cached JPEG for the matching document if available. Missing previews use a graphic placeholder. Preview data is bounded, kept in memory, and cleared when the workspace loses focus or refreshes. The workspace never requests a new capture.

The hub and selected-tab panel are workspace controls. Opening a tab displays its live page in Chromium's normal content area. The metrics show actual tab counts, HTTPS counts and pinned counts.

WOLF-AI compares two eligible tabs using bounded static page text. Select a
provider and model, enter a prompt and review the exact outgoing body and
destination. Sending requires explicit approval. Stop cancels the operation.
OpenAI, Anthropic and OpenAI-compatible streaming endpoints are supported.
Credentials are held for the request. You can explicitly save a key for its
endpoint in Windows Credential Manager or remove it. See
[security notes](../../docs/SECURITY.md) for scope and limits.

## Extensions and native plugins

The extension list comes from the current profile's Chromium extension registry. Hidden internal extensions are excluded, and the workspace displays at most 256 entries. Extension details open in Chromium's own settings, where permission changes remain under the user's control. Store installation depends on the browser and store's current compatibility rules.

Darkwolf uses Chromium's extension platform and native messaging for desktop plugins. See `darkwolf/extensions/` and `darkwolf/native-host/` for the opt-in example and registration instructions. Native messaging hosts require an explicitly allowed extension origin. The example only answers a status ping and has no agent or filesystem access.

## Verification

For an interactive local preview, run `npm run spatial-preview` from `darkwolf/webui` and open `http://127.0.0.1:4173/`. The preview uses sample tabs and has no access to the native browser. Set `DARKWOLF_PREVIEW_PORT` to use another port.

From `darkwolf/webui`, run `npm run native-smoke` and `npm run scene-smoke`. Set `DARKWOLF_TEST_BROWSER` to a Chrome executable when Playwright's browser is not installed. These tests use a mock bridge. The scene test exercises real WebGL with a software renderer permitted for testing.

After `scripts/sync.ps1`, run `scripts/build-darkwolf.ps1`. It copies the managed overlay, applies `patches/webui.patch`, checks GN dependencies and builds Darkwolf in `chromium/src/out/DarkwolfNinja`. The patch remains applied to the Chromium checkout. The script refuses to overwrite unmanaged overlay files or changes to its patch targets. Unrelated working files are left untouched and may affect the build. Repeat the build to compile changes incrementally. A clean Chromium baseline can be built separately with `scripts/build-baseline.ps1` for troubleshooting.

The build scripts use Chromium's supported `use_siso=false` setting for local Ninja builds. This avoids the lengthy initial Siso filesystem scan observed on the Windows host. Keep Siso and Ninja outputs in separate directories.

`scripts/verify-sync.ps1 -Jobs 4` checks the pinned Git checkouts and their parent gitlinks independently. Sync runs this check after dependency hooks. Run it before applying the Darkwolf overlay, since the overlay intentionally changes tracked Chromium files. The verifier leaves the checkout unchanged.

Launch `chromium/src/out/DarkwolfNinja/Darkwolf.exe` to open the workspace with a separate Darkwolf profile. Keep the launcher beside `chrome.exe` and its supporting files. Browser arguments are forwarded, and an explicit `--user-data-dir` overrides the default profile. The launcher can also be built with `scripts/build-launcher.ps1` after the browser build. The mock tests do not establish native compilation, Mojo binding or browser runtime behavior.
