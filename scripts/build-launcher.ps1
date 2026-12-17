$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$output = Join-Path $root 'chromium\src\out\DarkwolfNinja'
if (!(Test-Path -LiteralPath (Join-Path $output 'chrome.exe'))) {
    throw 'Build the Darkwolf browser before packaging the launcher.'
}
& cargo.exe build --release --locked --offline --manifest-path "$root\Cargo.toml" --target-dir "$root\target" -p darkwolf-launcher
if ($LASTEXITCODE) { throw 'Darkwolf launcher build failed.' }
Copy-Item -LiteralPath "$root\target\release\darkwolf-launcher.exe" -Destination "$output\Darkwolf.exe" -Force
& python.exe "$root\scripts\set-windows-icon.py" "$output\Darkwolf.exe" "$root\assets\darkwolf.ico"
if ($LASTEXITCODE) { throw 'Could not embed the Darkwolf icon.' }
"Darkwolf launcher ready at $output\Darkwolf.exe"
