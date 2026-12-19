# Local MCP helper

Darkwolf includes a local MCP stdio helper at `plugins/mcp/darkwolf-mcp.exe`.
Pairing is available directly inside the native **Darkwolf Agent** panel
(**Pair MCP (Antigravity)**) as well as in the legacy `chrome://darkwolf/`
workspace. It offers two strictly human-reviewed proposal tools:
`propose_comparison` and `propose_research_session`. It cannot list tabs, read
page text, approve a request or send data to a provider.

See [antigravity_sdk_client.py](../darkwolf/mcp-bridge/examples/antigravity_sdk_client.py)
for an example connecting a Google Antigravity Python SDK agent with a
deny-by-default safety policy.

1. Open **Darkwolf Agent**, select two tabs as context, and choose **Pair MCP (Antigravity)**.
2. Select the private pairing details and copy them into your local MCP client's
   environment variable `DARKWOLF_MCP_PAIRING` for the helper process.
3. Configure the client to launch `darkwolf-mcp.exe` using stdio. The exact
   configuration format depends on the client.
4. When the client proposes a task, choose **Copy to draft** or **Decline** in
   Darkwolf. Preparing and sending a request still require local approval.
5. Choose **End pairing** when finished. Closing the panel, changing the
   selected documents or switching away from the workspace tab also ends the
   pairing. Pairing can continue while another application has focus.

The pairing details are a temporary secret. Share them only with a trusted
local client and remove them from client configuration when the session ends.
The helper needs no browser profile or provider key.

## Google Antigravity

1. In Darkwolf, select two tabs as context and choose **Pair MCP (Antigravity)**.
2. Choose **Set up Google Antigravity**, then **Select configuration**.
3. In Antigravity, open **MCP Servers**, choose **Manage MCP Servers** and
   **View raw config**. Merge the generated `darkwolf` entry into `mcpServers`.
   Preserve any existing servers. The generated command points to the installed
   helper and the environment contains the temporary pairing descriptor.
4. Reload the MCP server in Antigravity. Ask it to use
   `propose_comparison` with a comparison prompt. Review the proposal in Darkwolf,
   then prepare and approve the provider request locally.
5. End pairing and remove the temporary entry from Antigravity's configuration.
   Pair again to obtain a new descriptor after the session expires.

Pairings expire after five minutes. The configuration contains a secret, so keep
it on this computer and out of source control. Antigravity acts as an external
proposal client. It cannot read the selected pages or approve a request through
this bridge. See [Google's MCP configuration documentation](https://antigravity.google/docs/mcp/).
