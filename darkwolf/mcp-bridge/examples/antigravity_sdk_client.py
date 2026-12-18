"""Google Antigravity SDK client example for Darkwolf's local MCP bridge.

Connects a Google Antigravity SDK agent to a paired Darkwolf browser window via
`darkwolf-mcp.exe` (Stdio MCP) using a strict deny-by-default safety policy that
allows only Darkwolf's human-reviewed proposal tools.

Usage:
    pip install google-antigravity
    set GEMINI_API_KEY=<your-key>
    set DARKWOLF_MCP_PAIRING=<descriptor copied from Darkwolf Agent panel>
    set DARKWOLF_MCP_BIN=C:\Darkwolf\darkwolf\mcp-bridge\target\release\darkwolf-mcp.exe
    python antigravity_sdk_client.py "Compare the pricing tables on both tabs"
"""

import asyncio
import os
import sys

from google.antigravity import Agent, LocalAgentConfig, policy, types


async def main() -> None:
    pairing = os.environ.get("DARKWOLF_MCP_PAIRING", "").strip()
    if not pairing:
        raise SystemExit(
            "DARKWOLF_MCP_PAIRING is not set. Click 'Pair MCP (Antigravity)' "
            "in Darkwolf's Agent panel and copy the pairing descriptor."
        )

    mcp_bin = os.environ.get("DARKWOLF_MCP_BIN", "darkwolf-mcp.exe")
    task = (
        " ".join(sys.argv[1:]).strip()
        or "Propose a structured comparison of the two tabs paired in Darkwolf."
    )

    darkwolf_mcp = types.McpStdioServer(
        name="darkwolf",
        command=mcp_bin,
        args=[],
        env={"DARKWOLF_MCP_PAIRING": pairing},
        enabled_tools=["propose_comparison", "propose_research_session"],
    )

    # Strict deny-by-default policy: the agent may only propose tasks to Darkwolf.
    # Darkwolf still requires explicit local user review before reading/sending.
    policies = [
        policy.deny_all(),
        policy.allow(
            darkwolf_mcp,
            ["propose_comparison", "propose_research_session"],
        ),
    ]

    config = LocalAgentConfig(
        mcp_servers=[darkwolf_mcp],
        safety_policies=policies,
    )

    async with Agent(config) as agent:
        response = await agent.chat(task)
        print(await response.text())


if __name__ == "__main__":
    asyncio.run(main())
