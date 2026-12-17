param([ValidateRange(1, 8)][int]$Jobs = 4)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$lock = Get-Content -LiteralPath "$root\chromium.lock.json" -Raw | ConvertFrom-Json
$tools = Join-Path $root 'depot_tools'
$checkout = Join-Path $root 'chromium'
$source = Join-Path $checkout 'src'
$manifest = [IO.Path]::GetTempFileName()
$previous = @{}
$gitEnvironment = @{}
foreach ($entry in Get-ChildItem Env: | Where-Object { $_.Name -like 'GIT_*' }) {
    $gitEnvironment[$entry.Name] = $entry.Value
}
$settings = @{PATH="$tools;$env:PATH"; DEPOT_TOOLS_UPDATE='0'; DEPOT_TOOLS_WIN_TOOLCHAIN='0';
    GIT_CONFIG_NOSYSTEM='1'; GIT_CONFIG_GLOBAL='NUL'; GIT_ATTR_NOSYSTEM='1'; GIT_OPTIONAL_LOCKS='0';
    GIT_NO_LAZY_FETCH='1'; GIT_CONFIG_COUNT='2'; GIT_CONFIG_KEY_0='core.fsmonitor'; GIT_CONFIG_VALUE_0='false';
    GIT_CONFIG_KEY_1='core.autocrlf'; GIT_CONFIG_VALUE_1='false'}
try {
    foreach ($key in $gitEnvironment.Keys) { [Environment]::SetEnvironmentVariable($key, $null) }
    foreach ($key in $settings.Keys) {
        $previous[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key, $settings[$key])
    }
    $toolsRevision = & git.exe -C $tools rev-parse HEAD
    if ($LASTEXITCODE -or $toolsRevision -ne $lock.depotToolsRevision) { throw 'Unexpected depot_tools revision.' }
    $toolsChanges = & git.exe -C $tools status --porcelain --ignore-submodules=none --untracked-files=normal
    if ($LASTEXITCODE -or $toolsChanges) { throw 'depot_tools has local changes.' }
    $expectedConfig = "solutions = [{'name': 'src', 'url': 'https://chromium.googlesource.com/chromium/src.git', 'managed': False, 'custom_deps': {}, 'custom_vars': {}}]"
    if ((Get-Content -LiteralPath "$checkout\.gclient" -Raw).Trim() -ne $expectedConfig) { throw 'Unexpected .gclient configuration.' }
    $sourceRevision = & git.exe -C $source rev-parse HEAD
    if ($LASTEXITCODE -or $sourceRevision -ne $lock.revision) { throw 'Unexpected Chromium revision.' }
    $depsBlob = & git.exe -C $source rev-parse HEAD:DEPS
    if ($LASTEXITCODE -or $depsBlob -ne $lock.depsBlob) { throw 'Unexpected Chromium DEPS.' }
    $workingDepsBlob = & git.exe -C $source hash-object --no-filters "$source\DEPS"
    if ($LASTEXITCODE -or $workingDepsBlob -ne $lock.depsBlob) { throw 'Chromium DEPS has local changes.' }
    Push-Location $checkout
    try {
        & "$tools\gclient.bat" revinfo --ignore-dep-type cipd --ignore-dep-type gcs --output-json $manifest
        if ($LASTEXITCODE) { throw 'gclient revinfo failed.' }
        & "$tools\python3.bat" "$PSScriptRoot\verify-sync.py" --checkout $checkout --manifest $manifest --revision $lock.revision --jobs $Jobs
        if ($LASTEXITCODE) { throw 'Chromium checkout verification failed.' }
    } finally { Pop-Location }
} finally {
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key, $previous[$key]) }
    foreach ($key in $gitEnvironment.Keys) { [Environment]::SetEnvironmentVariable($key, $gitEnvironment[$key]) }
    Remove-Item -LiteralPath $manifest -ErrorAction SilentlyContinue
}
