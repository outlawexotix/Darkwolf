$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
& cargo.exe build --release --locked --manifest-path "$root\darkwolf\native-host\Cargo.toml"
if ($LASTEXITCODE) { throw 'Darkwolf native messaging example build failed.' }
if (!(Test-Path -LiteralPath "$root\darkwolf\native-host\target\release\darkwolf-native-probe.exe")) {
    throw 'Darkwolf native messaging example executable was not found.'
}
