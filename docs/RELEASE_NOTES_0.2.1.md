# Darkwolf 0.2.1 Preview

## Bug Fixes

- **Fixed spatial tab-selection crash (`aura::Window` double-attachment):** `BrowserView::FinishDarkwolfTabSelection` now cleanly detaches `SpatialWorkspaceView` `WebView`s before `TabStripModel::ActivateTabAt()`, then detaches the standard `BrowserView` `WebView` and reattaches the spatial cards—eliminating the `Check failed: !std::ranges::contains(children_, child)` crash when clicking orbiting panels or stepping the orbit while keeping `SpatialWorkspaceView` and `NativeAgentPanel` alive in-place.

Includes all features introduced in [0.2.0](RELEASE_NOTES_0.2.0.md).
