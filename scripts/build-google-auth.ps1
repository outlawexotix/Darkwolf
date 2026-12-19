$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$manifest = Join-Path $root 'darkwolf\google-auth\Cargo.toml'
& cargo.exe build --release --locked --manifest-path $manifest
if ($LASTEXITCODE) { throw 'Google sign-in helper build failed.' }
$helper = Join-Path $root 'darkwolf\google-auth\target\release\darkwolf-google-auth.exe'
if (!(Test-Path -LiteralPath $helper -PathType Leaf)) { throw 'Google sign-in helper was not found.' }
$browserOutput = Join-Path $root 'chromium\src\out\DarkwolfNinja'
if (Test-Path -LiteralPath $browserOutput -PathType Container) {
    Copy-Item -LiteralPath $helper -Destination (Join-Path $browserOutput 'darkwolf-google-auth.exe') -Force
}
