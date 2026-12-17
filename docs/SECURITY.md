# Security notes

Darkwolf is a preview based on a pinned Chromium revision. Keep the browser
updated as Chromium releases security fixes. The project does not provide an
automatic update service or Google Chrome's account and sync services.

The workspace bridge limits tab information and actions to eligible tabs in
the active normal window. Private tabs and internal pages are excluded from
the workspace. Native messaging requires an explicitly registered host and
extension permission. The example host exposes only a status probe.

The WOLF-AI companion reads bounded static text from two selected tabs.
It shows the provider destination and exact request body for approval before
sending. Text fields and editable content are excluded, although page text can
still contain private information. Review it carefully. The browser cancels
the operation when the selected documents change or the workspace tab is no
longer active in its browser window.
An explicitly paired local MCP client can only propose a task for the selected
tabs. Pairing may remain active while another application has focus. The client
cannot read page text, approve requests or send data.
The provider credential is held for the request. You can explicitly save an
endpoint-scoped key in Windows Credential Manager or remove it from the agent
panel. Saved keys are never returned to the WebUI or stored in the profile.
Requests omit browser cookies and reject redirects. OpenAI-compatible endpoints
require HTTPS, with HTTP permitted only on literal loopback addresses.

The companion currently compares pages and returns text. It cannot click
elements, execute arbitrary scripts or install extensions.

Do not put API keys, browser profiles or native host registrations in the
repository. Treat third-party extensions and native hosts as software running
with their granted privileges. Review permissions before installing them.
