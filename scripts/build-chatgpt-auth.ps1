$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
& cargo.exe build --release --locked --manifest-path "$root\Cargo.toml" --package darkwolf-chatgpt-auth
if ($LASTEXITCODE) { throw 'ChatGPT sign-in helper build failed.' }
$helper = Join-Path $root 'target\release\darkwolf-chatgpt-auth.exe'
if (!(Test-Path -LiteralPath $helper -PathType Leaf)) { throw 'ChatGPT sign-in helper was not found.' }
$browserOutput = Join-Path $root 'chromium\src\out\DarkwolfNinja'
if (Test-Path -LiteralPath $browserOutput -PathType Container) {
    Copy-Item -LiteralPath $helper -Destination (Join-Path $browserOutput 'darkwolf-chatgpt-auth.exe') -Force
}
