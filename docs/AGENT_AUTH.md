# Agent authentication

Darkwolf supports a local Windows user per browser profile. ChatGPT registrations
remain separate for each account and workspace. Google sign-in uses one active
OAuth session for the configured Cloud project per profile. Signing out of
Google permits connecting a different account or project.

## ChatGPT

Select **ChatGPT subscription**, then **Continue with ChatGPT**. Complete the
system-browser consent flow for an eligible plan. Darkwolf retrieves the
account's model catalog and uses the selected model through the Responses API.
Use the account selector to add or switch registrations. **Manage ChatGPT
usage** opens the plan's usage settings.

This uses OpenAI's [local open-source plan integration](https://developers.openai.com/siwc/token-sharing-open-source).
Eligibility and usage limits are controlled by OpenAI and the account's workspace.

## Google Gemini

Enable the Generative Language API in a Google Cloud project. Configure its
OAuth consent screen and create a **Desktop app** OAuth client. Download the
client JSON, select **Gemini (Google sign-in)** and enter its absolute path.
Choose **Sign in with Google** and complete consent in the system browser.
Enter a Gemini model name in the model field. The project shown in the panel
is the quota project for requests. Project API usage can incur charges.

Google AI Pro and Ultra consumer plans do not provide third-party Gemini API
quota. See the [Google OAuth guide](https://aistudio.google.com/docs/oauth) and
[Google's developer forum guidance](https://discuss.ai.google.dev/t/question-official-way-for-a-third-party-desktop-app-to-use-a-users-google-ai-pro-ultra-subscription-with-gemini/199349).
External OAuth apps may require Google verification or configured test users.

## Security boundaries

- The native helper opens a loopback listener and uses a fresh state and PKCE
  verifier for each login. ChatGPT also validates the signed ID token, issuer,
  audience, expiry, nonce and account identity before saving credentials.
- Credentials are encrypted with Windows user-scoped DPAPI. Exclusive locks
  serialize token refresh and account changes. A failed remote revocation is
  reported when signing out locally.
- The browser receives tokens over a private process pipe. Provider requests
  use fixed HTTPS destinations, omit cookies and reject redirects. Google
  requests carry the validated quota project. Catalog requests send only the
  ChatGPT access token.
- The user reviews the outgoing request. Before sending, Darkwolf checks the
  selected documents and compares the current account or Google session to the
  one used during review. A changed account or unavailable credential requires
  a new review. Third-party page content remains untrusted.
- DPAPI protects credentials from other Windows users at rest. Software
  running as the same Windows user, or a compromised browser installation,
  can access them. Keep the installation and browser profile secure.
