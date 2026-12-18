# Security notes

Darkwolf is a preview based on a pinned Chromium revision. Keep the browser
updated as Chromium releases security fixes. Darkwolf checks the public GitHub
release list when you open Updates. Downloads require an explicit action and
are verified against GitHub's SHA-256 asset digest before Setup can run.
Preview installers are unsigned. GitHub metadata and TLS do not provide an
independent publisher signature. Darkwolf does not provide Google Chrome's
account and sync services.

The workspace bridge limits tab information and actions to eligible tabs in
the active normal window. Private tabs and internal pages are excluded from
the workspace. Native messaging requires an explicitly registered host and
extension permission. The example host exposes only a status probe.

The native Darkwolf Agent and legacy WOLF-AI companion read bounded static
text from up to two selected tabs. Extracted page text is isolated inside
`<untrusted_web_page>` delimiters with a provider-level system instruction so
third-party page content is treated strictly as untrusted data. Optional
pre-send PII/secret redaction (enabled by default in the native panel) scans
and redacts emails, JWTs, API keys, SSNs, and formatted phone numbers before
review. It shows the provider destination and exact request body for approval
before sending, and streams responses fail-closed (discarding incomplete or
malformed streams). Text fields and editable content are excluded, although
page text can still contain private information. Review it carefully. The
browser cancels the operation when selected documents change or the browser
window becomes inactive. The legacy companion also requires its workspace tab
to stay active. Leaving the native shell cancels an in-progress request.
An explicitly paired local MCP client (paired either in the native Agent panel
or legacy WebUI) can only propose a comparison or research session for local
review. Pairing may remain active while another application has focus. The
client cannot read page text, approve requests, open URLs without approval, or
send data.
The provider credential is held for the request. You can explicitly save a
provider/endpoint-scoped key in Windows Credential Manager (Gemini keys are
scoped to `https://generativelanguage.googleapis.com`) or remove it from the
agent panel. Saved keys are never returned to the WebUI or stored in the
profile.
Requests omit browser cookies and reject redirects. OpenAI-compatible endpoints
require HTTPS, with HTTP permitted only on literal loopback addresses.

The native companion returns text and can open a reviewed HTTP or HTTPS link
after a separate user action. It cannot click page elements, execute arbitrary
scripts or install extensions.

Do not put API keys, browser profiles or native host registrations in the
repository. Treat third-party extensions and native hosts as software running
with their granted privileges. Review permissions before installing them.
