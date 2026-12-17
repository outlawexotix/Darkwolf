# Darkwolf native messaging probe

This standalone example connects an unpacked Manifest V3 extension to a Rust
host using the `nativeMessaging` permission. It supports only versioned ping
and status requests. It has no file, credential, shell, browser-control, or
agent-action interface.

## Build and test

From the repository root, run the following commands.

```powershell
cargo test --manifest-path darkwolf/native-host/Cargo.toml
cargo build --release --manifest-path darkwolf/native-host/Cargo.toml
node --test darkwolf/extensions/native-probe/contract.test.cjs darkwolf/extensions/native-probe/native-flow.test.cjs
```

The host reads and writes native-endian four-byte lengths followed by UTF-8
JSON. Frames are limited to 4096 bytes. Invalid frames, fields, versions,
nonces and origins terminate the host. Standard output contains frames only.
The popup flow test uses the release executable with a simulated browser
transport. Set `DARKWOLF_NATIVE_PROBE` to test a different executable.

## Optional Windows registration

Registration is an explicit per-user action. Inspect the script first. The
following example registers the built executable under the Chromium key in
the current user's 32-bit registry view. It writes
`host-manifest.json` beside the script. Use `-Browser Chrome` for a
Google-branded Chrome build instead.

```powershell
$hostExe = (Resolve-Path darkwolf/native-host/target/release/darkwolf-native-probe.exe).Path
& ./darkwolf/native-host/register-windows.ps1 -Executable $hostExe -WhatIf
& ./darkwolf/native-host/register-windows.ps1 -Executable $hostExe
```

Load `darkwolf/extensions/native-probe` as an unpacked extension using the
browser's extensions page with developer mode enabled. The expected extension
ID is `hdgmomieeijnpappmdilcefjojmhkmnp`. Open its toolbar popup and select
**Run check**. The two requests each launch a native host process.

To unregister the matching current-user entry, run the following command.
The generated manifest and build artifacts remain on disk.

```powershell
& ./darkwolf/native-host/register-windows.ps1 -Remove
```

Use the same `-Browser` value for removal as for installation. Browser
enterprise policies may disable extensions or native messaging. The browser
must support extensions and native messaging, and the host path must remain
valid. No registry changes are made by building or testing.

## Trust boundary

The public key pins the unpacked extension ID. This example does not retain a
private signing key. For distribution, use a controlled signing identity and
update the manifest key, host origin, registration script and contract test
together. The browser checks the exact `allowed_origins` value before launch.
The host also checks its origin argument, which a local process can spoof.
Native hosts run with the user's privileges, so this check is not authentication
against other local programs. Keep production capabilities separately reviewed
and narrowly scoped.
