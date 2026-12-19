# Build and release

## Build

Use Windows x64 with Git, Python 3, Rust, Node.js, Visual Studio C++ tools,
the Windows SDK and Debugging Tools. The exact requirements and Chromium
revision are recorded in `chromium.lock.json`. Chromium requires substantial
disk space and build time.

```powershell
./scripts/preflight.ps1
./scripts/sync.ps1
./scripts/build-darkwolf.ps1
```

The build creates `chromium/src/out/DarkwolfNinja/Darkwolf.exe` and its
Chromium runtime. The sync script fetches Chromium and depot tools outside
the tracked source. See [native shell integration](../darkwolf/browser/README.md)
for controls, build details and verification.

## Tests

```powershell
cargo test --workspace
cargo test --manifest-path darkwolf/providers/Cargo.toml
cargo test --manifest-path darkwolf/google-auth/Cargo.toml --locked
cargo test --manifest-path darkwolf/native-host/Cargo.toml
cd darkwolf/webui
npm ci
npm run native-smoke
npm run scene-smoke
cd ../..
```

The WebUI tests use a mock browser bridge. Test the built browser separately
by launching Darkwolf and checking the native shell, live panel input,
navigation and extension manager. The scene test covers the legacy WebUI and
needs a compatible Chromium browser.

To exercise the native agent against a local streaming test provider, use
Node.js 22 or newer and pass a new, unused profile directory.

```powershell
npm ci --prefix darkwolf/webui
node scripts/smoke-agent.cjs chromium/src/out/DarkwolfNinja .work/agent-test-profile
```

The test checks local MCP proposals, request review, the exact outgoing body,
the response, cancellation and stale results. It uses a loopback server.
Pass `--test-credentials` to also test Windows Credential Manager using a
unique synthetic endpoint and key. The test removes its temporary credential.
Pass `--test-google` to exercise Gemini against an isolated local HTTPS server.
This test requires OpenSSL on PATH or `DARKWOLF_OPENSSL` set to its executable.
It uses a temporary certificate and browser-only host mapping. No Google key
or network request to Google is needed.

To inspect the native spatial shell and live tab titles through Chromium's
accessibility tree, run the following with a new profile directory.

```powershell
node scripts/smoke-spatial.cjs chromium/src/out/DarkwolfNinja .work/spatial-test-profile
```

This opens an isolated browser and a separate accessibility inspector window.
It checks native control names and tab navigation. Visual compositing,
physical dragging and pointer hit testing require a desktop check.
Add `--test-orbit` to exercise native orbit selection. Use
`scripts/smoke-launcher.cjs` to check launcher startup, and
`scripts/smoke-native-history.cjs` to exercise reviewed, redacted conversation
history with a local streaming provider. Each test requires a new profile.

Run `./scripts/test-darkwolf-native.ps1` for the native workspace, page-diff
and feature-flag unit tests. Run
`node scripts/smoke-workspace.cjs chromium/src/out/DarkwolfNinja .work/workspace-smoke`
with a new run directory to check the native shell with features enabled and
disabled. Install the WebUI test dependencies with `npm ci --prefix darkwolf/webui`.

## Update verification

```powershell
cargo test --locked -p darkwolf-updater
cargo test --locked -p darkwolf-updater live_public_release_download -- --ignored --nocapture
```

The second command downloads and verifies the current public installer without
running it. It requires network access and substantial temporary disk space.
Publish releases with a `vX.Y.Z` tag and an asset named
`Darkwolf-X.Y.Z-windows-x64-setup.exe`. GitHub must supply the asset's SHA-256
digest. Include the generated `.sha256` file for manual verification.

## Installer

Install Inno Setup 7 and pass the location of its command-line compiler.

```powershell
./scripts/build-installer.ps1 -Iscc "C:\Program Files\Inno Setup 7\ISCC.exe"
```

The script obtains Chromium's GN runtime dependency list, stages the runtime
without symbols and source maps, embeds the Darkwolf icon in the browser,
packages the ChatGPT and Google sign-in helpers, and compiles the per-user
installer in `release/`. Staging directories are
kept under `.work/` for inspection. To reuse an existing GN dependency list,
pass `-RuntimeDeps <path>`. The launcher icon is embedded by
`scripts/build-launcher.ps1`.

The supplied artwork is in `assets/darkwolf-artwork.png`. With Pillow
installed, run `python scripts/build-branding.py` to regenerate the icon and
banner. Check the installer in an isolated directory before publication and
publish its SHA-256 checksum with the release. Code signing requires a
separate trusted certificate and is not configured for this preview.

The installer selects a dedicated writable NTFS directory and grants the
restricted application packages group inherited read and execute access
inside that directory for Chromium's sandbox. Existing unrelated folders
are rejected.
