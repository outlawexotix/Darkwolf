param([ValidateRange(1, 8)][int]$Jobs = 4)
$ErrorActionPreference = 'Stop'

function Invoke-CheckedGit {
    & git.exe @args
    if ($LASTEXITCODE) { throw "git $args failed ($LASTEXITCODE)" }
}
function Assert-Clean($path) {
    # Chromium's DEPS git_dependencies=SYNC mirrors dependencies into gitlinks.
    if (Invoke-CheckedGit -C $path status --porcelain --ignore-submodules=none --untracked-files=normal) {
        throw "Local changes in $path. Refusing to modify this checkout."
    }
}
function Assert-Repository($path, $remote, $revision) {
    if ($revision -notmatch '^[0-9a-f]{40}$') { throw 'Invalid revision in lock' }
    if (!(Test-Path "$path\.git")) {
        if ((Test-Path $path) -and (Get-ChildItem $path -Force)) { throw "Nonempty directory at $path" }
        return
    }
    $origin = Invoke-CheckedGit -C $path remote get-url origin
    if (($origin -replace '\.git$','') -ne ($remote -replace '\.git$','')) { throw "Unexpected origin in $path" }
    Assert-Clean $path
}
function Assert-Lock($sourcePath, $revision, $depsBlob) {
    if ($revision -notmatch '^[0-9a-f]{40}$' -or $depsBlob -notmatch '^[0-9a-f]{40}$') {
        throw 'Invalid Chromium revision or DEPS blob in lock'
    }
    if (!(Test-Path "$sourcePath\.git")) { return }
    & git.exe -C $sourcePath cat-file -e "$revision^{commit}" 2>$null
    if ($LASTEXITCODE) { return } # A new object must first be fetched.
    $actual = & git.exe -C $sourcePath rev-parse --verify "$revision`:DEPS" 2>$null
    if ($LASTEXITCODE -or $actual -ne $depsBlob) { throw 'Unexpected DEPS manifest in locked commit' }
}
function Assert-ExistingDependencies($sourcePath) {
    if (!(Test-Path $sourcePath)) { return }
    # Walk independently of the index and ignore rules: gclient also manages
    # nested checkouts that need not be tracked as gitlinks by their parent.
    $python = Join-Path (Split-Path $PSScriptRoot -Parent) 'depot_tools\python3.bat'
    $json = & $python "$PSScriptRoot\find-nested-repositories.py" $sourcePath
    if ($LASTEXITCODE) { throw 'Nested checkout scan failed' }
    $paths = ConvertFrom-Json -InputObject ($json -join [Environment]::NewLine)
    foreach ($path in $paths) {
        Assert-Clean $path
    }
}
function Sync-Repository($path, $remote, $revision, $depsBlob = $null) {
    if (!(Test-Path "$path\.git")) {
        Invoke-CheckedGit init -q $path
        Invoke-CheckedGit -C $path remote add origin $remote
    }
    & git.exe -C $path rev-parse --verify --quiet "$revision^{commit}" | Out-Null
    if ($LASTEXITCODE) { Invoke-CheckedGit -C $path fetch --depth=1 --no-tags origin $revision }
    if ($depsBlob) { Assert-Lock $path $revision $depsBlob }
    Invoke-CheckedGit -C $path checkout --quiet --detach $revision
}
function Assert-Dependency($path, $revision) {
    if (!(Test-Path -LiteralPath "$path\.git")) { throw "Missing Git dependency $path" }
    if ($revision -notmatch '^[0-9a-f]{40}$' -or (Invoke-CheckedGit -C $path rev-parse HEAD) -ne $revision) {
        throw "Wrong revision in $path (expected $revision)"
    }
    Assert-Clean $path
}
function Assert-Dependencies {
    $json = & "$tools\gclient.bat" revinfo --ignore-dep-type cipd --ignore-dep-type gcs --output-json -
    if ($LASTEXITCODE) { throw 'gclient revinfo failed' }
    $manifest = ($json -join [Environment]::NewLine) | ConvertFrom-Json
    $count = 0
    foreach ($entry in $manifest.PSObject.Properties) {
        if ($entry.Name -eq 'src' -or !$entry.Value.url) { continue }
        Assert-Dependency (Join-Path $checkout $entry.Name) $entry.Value.rev
        $count++
    }
    if (!$count) { throw 'No Git dependencies reported by gclient' }
}
function Assert-SourcePin($path, $revision, $depsBlob) {
    if ((Invoke-CheckedGit -C $path rev-parse HEAD) -ne $revision) { throw "Wrong revision in $path" }
    if ((Invoke-CheckedGit -C $path rev-parse HEAD:DEPS) -ne $depsBlob) { throw 'Unexpected DEPS manifest' }
}
function Assert-Pins {
    foreach ($entry in @(@($source,$lock.revision), @($tools,$lock.depotToolsRevision))) {
        if ((Invoke-CheckedGit -C $entry[0] rev-parse HEAD) -ne $entry[1]) { throw "Wrong revision in $($entry[0])" }
        Assert-Clean $entry[0]
    }
    Assert-SourcePin $source $lock.revision $lock.depsBlob
}

if ($MyInvocation.InvocationName -eq '.') { return }
. "$PSScriptRoot\preflight.ps1"
$report = Test-DarkwolfHost
if (!$report.Ready) {
    $report.Checks | Where-Object { !$_.Passed } | Format-Table -Wrap
    throw 'Host preflight failed before sync.'
}

$root = Split-Path $PSScriptRoot -Parent
$lock = Get-Content "$root\chromium.lock.json" -Raw | ConvertFrom-Json
$tools = "$root\depot_tools"
$checkout = "$root\chromium"
$source = "$checkout\src"
$url = 'https://chromium.googlesource.com/chromium/src.git'
$toolsUrl = 'https://chromium.googlesource.com/chromium/tools/depot_tools.git'
$config = "solutions = [{'name': 'src', 'url': '$url', 'managed': False, 'custom_deps': {}, 'custom_vars': {}}]"
if ((Test-Path "$checkout\.gclient") -and ((Get-Content "$checkout\.gclient" -Raw).Trim() -cne $config)) {
    throw 'Existing .gclient differs from the pinned configuration. Leaving it intact.'
}
$settings = @{
    PATH="$tools;$env:PATH"; DEPOT_TOOLS_UPDATE='0'; DEPOT_TOOLS_WIN_TOOLCHAIN='0'
    vs2026_install=$report.VsPath; GIT_TERMINAL_PROMPT='0'; GIT_CONFIG_COUNT='2'
    GIT_CONFIG_KEY_0='core.autocrlf'; GIT_CONFIG_VALUE_0='false'
    GIT_CONFIG_KEY_1='core.longpaths'; GIT_CONFIG_VALUE_1='true'
}
$old = @{}
try {
    foreach ($key in $settings.Keys) {
        $old[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key,$settings[$key])
    }
    Assert-Repository $tools $toolsUrl $lock.depotToolsRevision
    Assert-Repository $source $url $lock.revision
    Assert-Lock $source $lock.revision $lock.depsBlob
    Sync-Repository $tools $toolsUrl $lock.depotToolsRevision
    & "$tools\bootstrap\win_tools.bat"
    if ($LASTEXITCODE) { throw 'depot_tools bootstrap failed' }
    Assert-ExistingDependencies $source
    Sync-Repository $source $url $lock.revision $lock.depsBlob
    # Existing clean dependencies may still point to the prior gitlink commits
    # until gclient moves them to the newly checked-out DEPS revisions.
    Assert-SourcePin $source $lock.revision $lock.depsBlob
    if ((Invoke-CheckedGit -C $tools rev-parse HEAD) -ne $lock.depotToolsRevision) { throw "Wrong revision in $tools" }
    Assert-Clean $tools
    Push-Location $checkout
    try {
        # An unmanaged solution leaves Chromium's SHA under this script's control.
        if (!(Test-Path .gclient)) {
            Set-Content .gclient $config -Encoding Ascii
        }
        & "$tools\gclient.bat" sync --no-history --jobs $Jobs --revision "src@$($lock.revision)"
        if ($LASTEXITCODE) { throw 'gclient sync failed' }
        & "$PSScriptRoot\verify-sync.ps1" -Jobs $Jobs
        if ($LASTEXITCODE) { throw 'Chromium checkout verification failed' }
        "Clean Chromium $($lock.tag) $($lock.revision) DEPS $($lock.depsBlob) depot_tools $($lock.depotToolsRevision)"
    } finally { Pop-Location }
} finally {
    foreach ($key in $old.Keys) { [Environment]::SetEnvironmentVariable($key,$old[$key]) }
}
