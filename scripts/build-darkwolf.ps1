param([ValidateRange(1, 8)][int]$Jobs = 2)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$source = Join-Path $root 'chromium\src'
$tools = Join-Path $root 'depot_tools'
$overlay = Join-Path $root 'darkwolf\browser'
$destination = Join-Path $source 'darkwolf\browser'
$marker = Join-Path $destination '.darkwolf-overlay.json'
$patches = @(
    (Join-Path $root 'patches\webui.patch'),
    (Join-Path $root 'patches\netlog-credentials.patch')
    (Join-Path $root 'patches\darkwolf-native-spatial.patch')
)
$lock = Get-Content "$root\chromium.lock.json" -Raw | ConvertFrom-Json

. "$PSScriptRoot\preflight.ps1"
$hostReport = Test-DarkwolfHost
if (!$hostReport.Ready) { throw 'Host preflight failed.' }

# Catch the same stylesheet rules used by Chromium before a long native build.
$node = Join-Path $source 'third_party\node\win\node.exe'
$stylelint = Join-Path $source 'third_party\node\node_modules\stylelint\bin\stylelint.mjs'
$styleConfig = Join-Path $source 'ui\webui\resources\tools\stylelint.config_base.mjs'
& $node $stylelint --config $styleConfig (Join-Path $overlay 'status.css')
if ($LASTEXITCODE) { throw 'Darkwolf stylesheet lint failed.' }

Push-Location $source
try {
    $revision = & git.exe rev-parse HEAD
    if ($LASTEXITCODE -or $revision -ne $lock.revision) { throw 'Unexpected Chromium revision.' }
    $staged = @(& git.exe diff --cached --name-only)
    if ($LASTEXITCODE -or $staged.Count) { throw 'Chromium has staged changes. Leaving them intact.' }
    $pendingPatches = @()
    foreach ($patch in $patches) {
        $entries = @(& git.exe apply --numstat $patch)
        if ($LASTEXITCODE -or !$entries.Count) { throw "Could not inspect $patch." }
        $allowed = @($entries | ForEach-Object { ($_ -split "`t", 3)[2] })
        # Inspect only the patch targets and leave unrelated files untouched.
        $changed = @(& git.exe diff --name-only --no-ext-diff --no-textconv --ignore-submodules=all -- @allowed)
        if ($LASTEXITCODE) { throw 'Could not inspect Darkwolf patch targets.' }
        if ($changed.Count) {
            if (!(Test-Path -LiteralPath $marker)) { throw 'Darkwolf patch targets have unmanaged changes.' }
            & git.exe apply --reverse --check $patch
            if ($LASTEXITCODE) { throw "The installed patch differs. Leaving it intact. $patch" }
        } else {
            & git.exe apply --check $patch
            if ($LASTEXITCODE) { throw "The patch does not apply. $patch" }
            $pendingPatches += $patch
        }
    }

    & python.exe (Join-Path $PSScriptRoot 'sync-darkwolf-overlays.py')
    if ($LASTEXITCODE) { throw 'Darkwolf overlay staging failed.' }
    foreach ($patch in $pendingPatches) {
        & git.exe apply $patch
        if ($LASTEXITCODE) { throw 'Could not apply the Darkwolf patch.' }
    }

    $settings = @{
        PATH="$tools;$env:PATH"; DEPOT_TOOLS_UPDATE='0'; DEPOT_TOOLS_WIN_TOOLCHAIN='0'
        vs2026_install=$hostReport.VsPath
    }
    $old = @{}
    try {
        foreach ($key in $settings.Keys) {
            $old[$key] = [Environment]::GetEnvironmentVariable($key)
            [Environment]::SetEnvironmentVariable($key, $settings[$key])
        }
        & "$tools\gn.bat" gen out\DarkwolfNinja --args='is_debug=false is_component_build=true symbol_level=0 use_siso=false'
        if ($LASTEXITCODE) { throw 'Darkwolf GN generation failed.' }
        & "$tools\gn.bat" check out\DarkwolfNinja //darkwolf/browser:browser
        if ($LASTEXITCODE) { throw 'Darkwolf GN dependency check failed.' }
        & "$tools\autoninja.bat" -C out\DarkwolfNinja -j $Jobs obj/darkwolf/browser/browser/darkwolf_ui.obj
        if ($LASTEXITCODE) { throw 'Darkwolf native integration compilation failed.' }
        & "$tools\autoninja.bat" -C out\DarkwolfNinja -j $Jobs chrome
        if ($LASTEXITCODE) { throw 'Darkwolf build failed.' }
        & "$PSScriptRoot\build-launcher.ps1"
        if (!$?) { throw 'Darkwolf launcher packaging failed.' }
        & "$PSScriptRoot\build-updater.ps1"
        if (!$?) { throw 'Darkwolf updater packaging failed.' }
        & "$PSScriptRoot\build-native-probe.ps1"
        if (!$?) { throw 'Darkwolf native messaging example build failed.' }
        & "$PSScriptRoot\build-mcp.ps1"
        if (!$?) { throw 'Darkwolf MCP helper build failed.' }
        & "$PSScriptRoot\build-chatgpt-auth.ps1"
        if (!$?) { throw 'Darkwolf ChatGPT sign-in helper build failed.' }
        & "$PSScriptRoot\build-google-auth.ps1"
        if (!$?) { throw 'Darkwolf Google sign-in helper build failed.' }
        "Darkwolf built at $source\out\DarkwolfNinja\Darkwolf.exe"
    } finally {
        foreach ($key in $old.Keys) { [Environment]::SetEnvironmentVariable($key, $old[$key]) }
    }
} finally { Pop-Location }
