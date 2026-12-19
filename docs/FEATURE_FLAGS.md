# Darkwolf feature flags

Darkwolf uses Chromium's `base::FeatureList` for local release controls. The
features below are enabled by default and can be disabled independently at
browser startup. Changing a flag requires restarting all Darkwolf windows.
The flags have no remote service, account identifier, or telemetry dependency.

| Flag | Controls |
| --- | --- |
| `DarkwolfWorkspaceSnapshots` | Saving and restoring spatial workspaces |
| `DarkwolfCommandPalette` | Workspace command and tab search |
| `DarkwolfTabSuggestions` | Related-tab grouping suggestions |
| `DarkwolfPageInsights` | Page comparison and explicitly enabled monitoring |
| `DarkwolfPortableWorkspaces` | Workspace import and export |
| `DarkwolfAgentCitations` | Source references for Agent responses |
| `DarkwolfAgentActions` | Reviewed browser actions from the Agent |
| `DarkwolfAgentActivity` | Agent permission and activity controls |
| `DarkwolfUsageDashboard` | Local provider usage reporting |

For example, start a separate test profile with page insights and Agent actions
disabled. Close any existing Darkwolf instance first if using the same profile.

```powershell
./Darkwolf.exe --user-data-dir="$env:TEMP\Darkwolf-Flag-Test" --disable-features=DarkwolfPageInsights,DarkwolfAgentActions
```

Use `--enable-features=Name1,Name2` to explicitly enable features. The launcher
forwards Chromium switches to the browser. Use an unused profile path for tests.
Flags control feature availability. They never grant access to a tab, bypass
request review, enable monitoring without consent, or authorize provider charges.

Definitions live in `darkwolf/browser/feature_flags.{h,cc}`. When adding or
retiring a flag, update its call sites and this table together. Remove temporary
flags after the associated rollout is complete. Test both enabled and disabled
paths before changing defaults.

Run the flag, workspace serialization and page-difference unit tests with
`./scripts/test-darkwolf-native.ps1` after syncing Chromium. The script requires
the Windows C++ toolchain used by the browser build.

To check the native shell with feature controls enabled and disabled, run
`node scripts/smoke-workspace.cjs <runtime-folder> <new-run-folder>` on Windows.
The runtime folder must contain `chrome.exe` and its Chromium dependencies.
Install Playwright's dependencies with `npm ci --prefix darkwolf/webui` first.
The test uses isolated profiles and retains its logs and accessibility trees in
the new run folder. A locally staged runtime must be readable by Windows app
containers for Chromium's sandbox to start.
