# Windows installation

Download the x64 setup from the [release page](https://github.com/outlawexotix/Darkwolf/releases).
Compare its SHA-256 hash with the release's checksum file using
`Get-FileHash -Algorithm SHA256 .\Darkwolf-<version>-windows-x64-setup.exe`,
substituting the downloaded version.
The preview is unsigned and Windows may display a security warning.

Run Setup and select a dedicated writable NTFS folder on the drive of your
choice. The default is `%LOCALAPPDATA%\Programs\Darkwolf`. Setup configures
the read and execute permissions required by Chromium's Windows sandbox and creates
desktop and Start menu shortcuts for the current user. No administrator
account is required for the default location.

Launch Darkwolf from either shortcut. The launcher opens the browser
with a separate profile at `%LOCALAPPDATA%\Darkwolf\User Data`. The browser
can also be started with Chromium command-line arguments. An explicit
`--user-data-dir` selects another profile.

The native spatial shell opens in normal browser windows. Select
**Menu → Show standard browser controls** to access the regular toolbar and
extension actions. Private and guest windows use standard Chromium controls.
The legacy workspace remains available at `chrome://darkwolf/`.

## Updates

Choose **Darkwolf Updates** in the Start menu. The updater checks the public
GitHub release list when opened.
Darkwolf uses the preview channel, which includes published previews and stable
releases. Select **Download** for a newer version, then **Install** after the
download is verified. Setup opens in the existing installation folder and may
ask to close Darkwolf. Save your work before continuing in Setup.

The updater checks the installer size and SHA-256 digest supplied by GitHub.
Preview installers are unsigned. The digest detects corruption and verifies
the asset against GitHub's release metadata, but does not provide an independent
publisher signature. Downloaded installers are stored under
`%LOCALAPPDATA%\Darkwolf\Updates`.

Use Windows **Settings → Apps → Installed apps → Darkwolf → Uninstall** to
remove the application and shortcuts. The browser profile is retained.
Close running Darkwolf windows before uninstalling or replacing the app.

## Extensions

Open **Menu → Extensions** in the native shell. Chromium controls
installation and permission prompts.
Store access and extension compatibility depend on upstream Chromium.
The installer includes an optional native messaging example in
`plugins/native-probe`. Follow its README to register it and load the example
extension. Registration is explicit. The [native host guide](../darkwolf/native-host/README.md)
also covers building it from source.

## Darkwolf Agent

In the native **Darkwolf Agent** panel, choose OpenAI, Anthropic, Gemini, an
OpenAI-compatible endpoint or an account sign-in option. Enter a model, prompt
and API key when required. See [Agent authentication](AGENT_AUTH.md) for ChatGPT
subscription and Google OAuth setup. Gemini API usage uses the Google Cloud
project’s quota and may incur charges.
Page context is optional. Choose **Prepare review** to inspect the destination
and request body, then **Send request** to send it. **Cancel** stops an active
request. Keys can be saved explicitly to Windows Credential Manager for that
endpoint and removed with **Remove saved key**.

## Troubleshooting

The native shell is available in normal windows. Private, guest, fullscreen,
split-view and internal pages use standard Chromium controls.

If startup fails, keep `Darkwolf.exe` and `chrome.exe` together with the
installed runtime files. Reinstall into a writable folder if files were moved.
