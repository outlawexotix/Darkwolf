# Darkwolf 0.2.0 Preview

## Highlights

- **Live SSE Streaming:** `AgentSession` now streams responses incrementally over `SimpleURLLoader::DownloadAsStream` and the Rust `StreamDecoder` FFI, replacing buffered waits and 500ms UI polling while keeping fail-closed stream validation.
- **Flicker-Free Spatial Orbit & Ergonomics:** Selecting a panel or stepping the orbit now switches tabs in-place with smooth angle easing and cached card layouts. Added mouse-wheel/trackpad tossing, `Alt+Left` / `Alt+Right` keyboard stepping, per-card close (`×`) buttons, tab overflow counts, and a collapsible Agent sidebar toggle.
- **Spatial Context Tethering:** Pin up to two orbiting panels directly to **Darkwolf Agent** via the **◎ Agent** header button, visually connected to the sidebar with glowing tether lines.
- **Comparison Stage:** Toggle **Compare** in the orbit bar to flatten two pinned or adjacent panels 50/50 side-by-side with zero perspective distortion.
- **Named Orbits:** Filter the 3D orbit by Chromium Tab Groups directly from the bottom orbit bar (**Orbit: All / `<Group>`**).
- **Pre-Send PII Redaction & Prompt-Injection Isolation:** Local Rust PII/secret redaction (emails, JWTs, API keys, SSNs, phone numbers) runs before review, and extracted page text is wrapped in `<untrusted_web_page>` delimiters with provider-level system instructions.
- **Structured Multi-Turn, Multi-Link & Local Presets:** Proper multi-turn `messages` arrays across OpenAI, Anthropic, and Gemini; multi-link review selector for all URLs in a response; provider-scoped Gemini credentials in Windows Credential Manager; and one-click loopback presets for **Ollama**, **LM Studio**, and **Foundry Local**.
- **Native MCP Pairing & Google Antigravity SDK Support:** Pair local MCP clients directly inside the native **Darkwolf Agent** panel, use the new `propose_research_session` tool alongside `propose_comparison`, and connect Python agents with `darkwolf/mcp-bridge/examples/antigravity_sdk_client.py`.

## Notes

This preview uses an unsigned Windows x64 installer. Verify the published SHA-256 checksum before running Setup. Private, guest, split, and fullscreen views continue to use standard Chromium controls.
