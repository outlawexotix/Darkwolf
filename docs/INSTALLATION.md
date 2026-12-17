# Windows installation

Download the x64 setup from the [release page](https://github.com/outlawexotix/Darkwolf/releases).
Compare its SHA-256 hash with the release's checksum file using
`Get-FileHash -Algorithm SHA256 .\Darkwolf-0.1.0-windows-x64-setup.exe`.
The preview is unsigned and Windows may display a security warning.

Run Setup and select a dedicated writable NTFS folder on the drive of your
choice. The default is `%LOCALAPPDATA%\Programs\Darkwolf`. Setup configures
the read and execute permissions required by Chromium's Windows sandbox and creates
desktop and Start menu shortcuts for the current user. No administrator
account is required for the default location.

Launch Darkwolf from either shortcut. The launcher opens the spatial workspace
with a separate profile at `%LOCALAPPDATA%\Darkwolf\User Data`. The browser
can also be started with Chromium command-line arguments. An explicit
`--user-data-dir` selects another profile.

Use Windows **Settings → Apps → Installed apps → Darkwolf → Uninstall** to
remove the application and shortcuts. The browser profile is retained.
Close running Darkwolf windows before uninstalling or replacing the app.

## Extensions

Open **Extensions & plugins** in the workspace, then choose **Manage
extensions**. Chromium controls installation and permission prompts.
Store access and extension compatibility depend on upstream Chromium.
The installer includes an optional native messaging example in
`plugins/native-probe`. Follow its README to register it and load the example
extension. Registration is explicit. The [native host guide](../darkwolf/native-host/README.md)
also covers building it from source.

## WOLF-AI companion

Open the workspace in a normal browser window and choose **Open agent** in
WOLF-AI Companion.
Select two web tabs, enter a model and prompt, and choose OpenAI, Anthropic or
an OpenAI-compatible endpoint. Enter an API key when required. Choose
**Prepare review** to inspect the destination and request body. **Send this
request** sends the selected page text and prompt to that provider. **Stop**
cancels an active request. Keys can be saved explicitly to Windows Credential
Manager for that endpoint and removed with **Forget saved key**.

## Troubleshooting

If the workspace is unavailable in a private or guest window, open a normal
browser window. If 3D controls are unavailable, check the browser's graphics
settings and system WebGL support. List view remains available when reduced
motion, forced colors or a small window prevents spatial rendering.

If startup fails, keep `Darkwolf.exe` and `chrome.exe` together with the
installed runtime files. Reinstall into a writable folder if files were moved.
