$ErrorActionPreference = 'Stop'
$script = Join-Path $PSScriptRoot '..\scripts\preflight.ps1'
if (Test-Path $script) { . $script }

$good = @{
    Windows='10.0.26100'; Architecture='AMD64'; Filesystem='NTFS'; DiskGiB=100
    MemoryGiB=8; AvailableGiB=4; Git='git version 2.52.0.windows.1'
    VisualStudio='18.0.0'; Cpp='14.50.0'; AtlMfc=$true
    SDK='10.0.28000.2270'; Debugger='10.0.26100.3323'
}
$cases = @{
    SDK=$null; AtlMfc=$false; Debugger=$null; DiskGiB=99.99; Filesystem='FAT32'
    Architecture='ARM64'; Windows='6.3'; MemoryGiB=7; VisualStudio='17.14'
    Git=''; Cpp=$null; AvailableGiB=$null
}
$failures = 0
function Assert-HostCheck($field, $value) {
    if (!(Test-Path Function:\Test-DarkwolfHost)) { throw 'Missing Test-DarkwolfHost' }
    $facts = $good.Clone()
    if ($field) { $facts[$field] = $value }
    $result = Test-DarkwolfHost -Facts $facts
    $failed = @($result.Checks | Where-Object { !$_.Passed })
    if ($field) {
        if ($result.Ready -or $failed.Count -ne 1 -or $failed[0].Name -ne $field -or !$failed[0].Reason) {
            throw "Expected exactly one blocker for $field"
        }
    } elseif (!$result.Ready -or $failed.Count -or $result.Checks.Count -ne $good.Count) {
        throw 'Known good fixture blocked or incomplete'
    }
}
foreach ($field in $cases.Keys) {
    try { Assert-HostCheck $field $cases[$field]; "PASS $field" }
    catch { "FAIL $field - $_"; $failures++ }
}
if ($failures) { throw "$failures failed checks" }
Assert-HostCheck SDK '10.0.28000.2269'
# setup_toolchain.py explicitly requests 10.0.28000.0 from vcvarsall.
Assert-HostCheck SDK '10.0.29000.2600'
Assert-HostCheck Debugger '10.0.26100.3322'
Assert-HostCheck $null $null
'PASS version boundaries and healthy host'

. "$PSScriptRoot\..\scripts\sync.ps1"
$fixture = Join-Path ([IO.Path]::GetTempPath()) ("darkwolf-test-" + [guid]::NewGuid())
$dep = "$fixture\dep"
try {
    Invoke-CheckedGit init -q $fixture
    Invoke-CheckedGit init -q $dep
    Set-Content "$dep\file" 'original'
    Invoke-CheckedGit -C $dep add file
    Invoke-CheckedGit -C $dep -c user.name=fixture -c user.email=test@example.invalid commit -qm fixture
    $sha = Invoke-CheckedGit -C $dep rev-parse HEAD
    Invoke-CheckedGit -C $fixture update-index --add --cacheinfo "160000,$sha,dep"
    Invoke-CheckedGit -C $fixture -c user.name=fixture -c user.email=test@example.invalid commit -qm parent
    Assert-Clean $fixture
    Assert-Dependency $dep $sha
    try { Assert-Dependency $dep ('0' * 40); throw 'Missed wrong revision' }
    catch { if ($_ -notlike 'Wrong revision*') { throw } }
    Add-Content "$dep\file" 'user edit'
    try { Assert-Clean $fixture; throw 'Missed dirty dependency' }
    catch { if ($_ -notlike 'Local changes*') { throw } }
    'PASS clean, mismatched and dirty dependencies'
    Invoke-CheckedGit -C $dep checkout -- file
    Set-Content "$fixture\.gitignore" 'ignored/'
    Set-Content "$fixture\DEPS" 'fixture manifest'
    Invoke-CheckedGit -C $fixture add .gitignore DEPS
    Invoke-CheckedGit -C $fixture -c user.name=fixture -c user.email=test@example.invalid commit -qm manifest
    $rootSha = Invoke-CheckedGit -C $fixture rev-parse HEAD
    $blob = Invoke-CheckedGit -C $fixture rev-parse HEAD:DEPS
    Assert-Lock $fixture $rootSha $blob
    try { Assert-Lock $fixture $rootSha ('0' * 40); throw 'Missed wrong DEPS' }
    catch { if ($_ -notlike 'Unexpected DEPS*') { throw } }
    try { Assert-Lock $fixture $rootSha 'bad'; throw 'Missed invalid DEPS' }
    catch { if ($_ -notlike 'Invalid Chromium*') { throw } }
    $ignored = "$fixture\ignored"
    Invoke-CheckedGit init -q $ignored
    Set-Content "$ignored\file" 'original'
    Invoke-CheckedGit -C $ignored add file
    Invoke-CheckedGit -C $ignored -c user.name=fixture -c user.email=test@example.invalid commit -qm ignored
    Assert-ExistingDependencies $fixture
    Add-Content "$ignored\file" 'user edit'
    Assert-Clean $fixture
    try { Assert-ExistingDependencies $fixture; throw 'Missed ignored dirty dependency' }
    catch { if ($_ -notlike 'Local changes*') { throw } }
    'PASS lock validation and ignored nested dependency'
    Invoke-CheckedGit -C $ignored checkout -- file
    Add-Content "$dep\file" 'next revision'
    Invoke-CheckedGit -C $dep add file
    Invoke-CheckedGit -C $dep -c user.name=fixture -c user.email=test@example.invalid commit -qm next
    $nextDep = Invoke-CheckedGit -C $dep rev-parse HEAD
    Invoke-CheckedGit -C $fixture update-index --cacheinfo "160000,$nextDep,dep"
    Invoke-CheckedGit -C $fixture -c user.name=fixture -c user.email=test@example.invalid commit -qm next-parent
    $nextParent = Invoke-CheckedGit -C $fixture rev-parse HEAD
    Invoke-CheckedGit -C $dep checkout -q --detach $sha
    Assert-SourcePin $fixture $nextParent $blob
    try { Assert-Clean $fixture; throw 'Missed pending gitlink update' }
    catch { if ($_ -notlike 'Local changes*') { throw } }
    Invoke-CheckedGit -C $dep checkout -q --detach $nextDep
    Assert-Clean $fixture
    'PASS clean dependency revision transition'
} finally {
    if ((Test-Path $fixture) -and ((Resolve-Path $fixture).Path -eq $fixture) -and
        ((Split-Path $fixture -Leaf) -match '^darkwolf-test-[0-9a-f-]{36}$')) {
        Remove-Item -LiteralPath $fixture -Recurse -Force
    }
}
