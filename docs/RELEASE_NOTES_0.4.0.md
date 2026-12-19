# Darkwolf 0.4.0 Preview

Darkwolf 0.4.0 adds workspace tools and more control over the native Agent.

## Workspaces

- Save and restore tabs, groups, comparison mode and Agent pins. Review the URLs before opening a snapshot.
- Import and export portable workspaces. Exports remove URL credentials, queries and fragments. Review paths and group names before sharing.
- Search tabs and commands with `Ctrl+Shift+P` in the spatial workspace. Review suggestions for grouping related tabs.
- Compare the visible text of two tabs or explicitly watch a live page for changes.

## Agent and browser

- Review source citations and approve proposed browser actions individually.
- View session activity, revoke pending permissions and see provider-reported usage.
- Control the new tools with local Chromium feature flags.
- Fix spatial shell rendering and a crash when restoring a workspace.

See [workspace and Agent tools](WORKSPACES.md) and [feature flags](FEATURE_FLAGS.md) for details. Account sign-in remains available through the [sign-in setup](AGENT_AUTH.md).

## Known limits

The Windows installer is unsigned. Verify its published SHA-256 checksum before installing. Live account consent and paid provider inference require your own account and were not verified for this preview.
