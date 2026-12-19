# Workspace and Agent tools

The current development build adds the following tools to the native spatial
workspace. Open **Menu** to find them. Feature availability can be controlled
with [feature flags](FEATURE_FLAGS.md).

## Workspaces

- **Save workspace snapshot** records regular web tabs, tab groups, the active
  tab, comparison mode and Agent pins in the current profile. Local snapshots
  retain URL queries and fragments. Keep your browser profile private.
- **Restore workspace snapshot** previews the tabs before opening them in the
  current window. Existing tabs remain open.
- **Export workspace** and **Import workspace** exchange JSON files. Portable
  files remove URL credentials, queries and fragments. URL paths and group names
  may still contain sensitive information, so inspect files before sharing.
- **Search tabs, history and commands** opens a searchable list of tabs, browser
  commands and enabled workspace tools. The shortcut is `Ctrl+Shift+P` in the
  spatial workspace.
- **Suggest tab groups** proposes groups based on shared host names. Review a
  suggestion before applying it.

## Page comparison and watching

**Compare page text** displays changes in the visible text of two selected live
tabs. **Start or stop watching current page** checks the current live tab every
30 seconds while the workspace is open. Watching does not reload pages or fetch
remote content. **View latest page change** opens the most recent local diff.
Navigation away from the watched URL stops the watch.

## Agent

- After a response, **Sources for this response** shows the reviewed source text.
  A quotation that matches a source can be found in the original tab. A match
  confirms the words appear in the reviewed text, not that the claim is correct.
- Enable **Allow action proposals for selected pages** before preparing a
  request to permit one proposed click, text entry or HTTPS navigation. Review
  the target and approve each action once. Clicking a control can submit a form
  or trigger site behavior. Closed or changed documents cancel the action.
- **Activity and permissions** shows recent session activity and can revoke
  pending permissions. Closing the panel or leaving the workspace cancels
  pending work.
- **Usage dashboard** shows request counts and provider-reported tokens for the
  current session. Available usage varies by provider. Consult the provider for
  current billing and quota.
