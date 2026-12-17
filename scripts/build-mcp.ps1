$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
& cargo.exe build --release --locked --manifest-path "$root\darkwolf\mcp-bridge\Cargo.toml" --bin darkwolf-mcp
if ($LASTEXITCODE) { throw 'Darkwolf MCP helper build failed.' }
if (!(Test-Path -LiteralPath "$root\darkwolf\mcp-bridge\target\release\darkwolf-mcp.exe")) {
    throw 'Darkwolf MCP helper executable was not found.'
}
