# Local MCP helper

Darkwolf includes a local MCP stdio helper at `plugins/mcp/darkwolf-mcp.exe`.
It offers one tool, `propose_comparison`. It cannot list tabs, read page text,
approve a request or send data to a provider.

1. Open **WOLF-AI Companion**, select two tabs, and choose **Pair external agent**.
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
