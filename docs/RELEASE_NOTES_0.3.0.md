# Darkwolf 0.3.0 Preview

This release adds account sign-in to the native Darkwolf Agent and improves the panel and startup checks.

## Sign-in

- Connect an eligible ChatGPT subscription through OpenAI’s sign-in flow. Switch between saved accounts and load the selected account’s available models.
- Connect Gemini with a Google Cloud Desktop OAuth client. Requests use the configured project’s API quota and may incur charges. Google AI Pro and Ultra consumer quotas do not extend to third-party Gemini API requests.
- Store OAuth credentials with Windows DPAPI, refresh tokens when needed and support sign-out. Review the outgoing request before sending. Account changes require a new review.

See [Agent authentication](AGENT_AUTH.md) for setup, permissions and credential handling.

## Browser and packaging

- Fix the native Agent panel’s scrolling and improve guidance for missing Google OAuth configuration.
- Validate redacted conversation history with a local streaming provider. Check launcher startup, native controls, tab navigation and orbit selection in isolated profiles.
- Include both sign-in helpers in the Windows installer.

## Known limits

Live account consent and paid inference require the user’s own account and have not been verified in this preview. The Windows installer is unsigned. Verify the published SHA-256 checksum before installing.
