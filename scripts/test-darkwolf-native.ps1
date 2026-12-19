param([ValidateRange(1, 8)][int]$Jobs = 2)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$source = Join-Path $root 'chromium\src'
$gn = Join-Path $source 'buildtools\win\gn.exe'
$ninja = Join-Path $source 'third_party\ninja\ninja.exe'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (!$vs) { throw 'Visual Studio C++ tools were not found.' }
if (!(Test-Path $gn) -or !(Test-Path $ninja)) { throw 'Sync the pinned Chromium checkout first.' }

$settings = @{
    PATH="$root\depot_tools;$env:PATH"
    DEPOT_TOOLS_UPDATE='0'
    DEPOT_TOOLS_WIN_TOOLCHAIN='0'
    vs2026_install=$vs
}
$old = @{}
try {
    foreach ($key in $settings.Keys) {
        $old[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key, $settings[$key])
    }
    & python.exe "$PSScriptRoot\sync-darkwolf-overlays.py"
    if ($LASTEXITCODE) { throw 'Overlay staging failed.' }
    Push-Location $source
    try {
        & $gn gen out\DarkwolfNinja '--args=is_debug=false is_component_build=true symbol_level=0 use_siso=false'
        if ($LASTEXITCODE) { throw 'GN generation failed.' }
        & $gn check out\DarkwolfNinja //darkwolf/browser:browser
        if ($LASTEXITCODE) { throw 'Browser dependency check failed.' }
        & $ninja -C out\DarkwolfNinja -j $Jobs darkwolf_browser_unittests
        if ($LASTEXITCODE) { throw 'Native test build failed.' }
        & .\out\DarkwolfNinja\darkwolf_browser_unittests.exe
        if ($LASTEXITCODE) { throw 'Native tests failed.' }
    } finally { Pop-Location }
} finally {
    foreach ($key in $old.Keys) { [Environment]::SetEnvironmentVariable($key, $old[$key]) }
}
