param([ValidateRange(1, 8)][int]$Jobs = 2)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
. "$PSScriptRoot\preflight.ps1"
$hostReport = Test-DarkwolfHost
if (!$hostReport.Ready) { throw 'Host preflight failed. Run preflight.ps1 for details.' }
$lock = Get-Content "$root\chromium.lock.json" -Raw | ConvertFrom-Json
$source = Join-Path $root 'chromium\src'
$tools = Join-Path $root 'depot_tools'
$revision = & git.exe -C $source rev-parse HEAD
if ($LASTEXITCODE -or $revision -ne $lock.revision) { throw 'Chromium revision does not match the lock.' }
$depsBlob = & git.exe -C $source rev-parse HEAD:DEPS
if ($LASTEXITCODE -or $depsBlob -ne $lock.depsBlob) { throw 'Chromium DEPS does not match the lock.' }
if (!(Test-Path "$root\chromium\.gclient") -or
    !(Test-Path "$root\chromium\.gclient_entries") -or
    !(Test-Path "$source\buildtools")) {
    throw 'Run scripts/sync.ps1 before building.'
}
$previous = @{}
$settings = @{
    PATH = "$tools;$env:PATH"
    DEPOT_TOOLS_UPDATE = '0'
    DEPOT_TOOLS_WIN_TOOLCHAIN = '0'
    vs2026_install = $hostReport.VsPath
}
try {
    foreach ($key in $settings.Keys) {
        $previous[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key, $settings[$key])
    }
    Push-Location $source
    try {
        & "$tools\gn.bat" gen out\DarkwolfNinjaBaseline --args='is_debug=false is_component_build=true symbol_level=0 use_siso=false'
        if ($LASTEXITCODE) { throw 'GN generation failed.' }
        & "$tools\autoninja.bat" -C out\DarkwolfNinjaBaseline -j $Jobs chrome
        if ($LASTEXITCODE) { throw 'Chromium baseline build failed.' }
        "Chromium baseline built at $revision"
    } finally { Pop-Location }
} finally {
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key, $previous[$key]) }
}
