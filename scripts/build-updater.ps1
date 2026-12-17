$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$output = Join-Path $root 'chromium\src\out\DarkwolfNinja'
if (!(Test-Path -LiteralPath (Join-Path $output 'chrome.exe'))) {
    throw 'Build the Darkwolf browser before packaging the updater.'
}
& cargo.exe build --release --locked --offline --manifest-path "$root\Cargo.toml" --target-dir "$root\target" -p darkwolf-updater
if ($LASTEXITCODE) { throw 'Darkwolf updater build failed.' }
Copy-Item -LiteralPath "$root\target\release\darkwolf-updater.exe" -Destination "$output\darkwolf-updater.exe" -Force
& python.exe "$root\scripts\set-windows-icon.py" "$output\darkwolf-updater.exe" "$root\assets\darkwolf.ico"
if ($LASTEXITCODE) { throw 'Could not embed the Darkwolf updater icon.' }
"Darkwolf updater ready at $output\darkwolf-updater.exe"
