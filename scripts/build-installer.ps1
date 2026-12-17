param(
    [Parameter(Mandatory=$true)][string]$Iscc,
    [string]$RuntimeDeps
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $root 'chromium\src\out\DarkwolfNinja'
$work = Join-Path $root '.work'
New-Item -ItemType Directory -Path $work -Force | Out-Null
if (!(Test-Path -LiteralPath $Iscc -PathType Leaf)) { throw 'Inno Setup 7 ISCC.exe was not found.' }
if (!$RuntimeDeps) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$vs) { throw 'Visual Studio C++ tools were not found.' }
    $env:DEPOT_TOOLS_WIN_TOOLCHAIN = '0'
    $env:DEPOT_TOOLS_UPDATE = '0'
    $env:vs2026_install = $vs
    $RuntimeDeps = Join-Path $work ('runtime-deps-' + [guid]::NewGuid().ToString('N') + '.txt')
    $source = Join-Path $root 'chromium\src'
    $gn = Join-Path $source 'buildtools\win\gn.exe'
    & python.exe -c "import subprocess,sys; f=open(sys.argv[1],'wb'); subprocess.run(sys.argv[2:],stdout=f,check=True)" $RuntimeDeps $gn desc (Join-Path 'out' 'DarkwolfNinja') '//chrome:chrome' runtime_deps
    if ($LASTEXITCODE) { throw 'Could not obtain Chromium runtime dependencies.' }
}
$stage = Join-Path $work ('package-' + [guid]::NewGuid().ToString('N'))
& python.exe "$root\scripts\stage-release.py" --deps $RuntimeDeps --output $stage
if ($LASTEXITCODE) { throw 'Runtime staging failed.' }
& $Iscc "/DStageDir=$stage" "$root\installer\Darkwolf.iss"
if ($LASTEXITCODE) { throw 'Installer compilation failed.' }
$setup = Join-Path $root 'release\Darkwolf-0.1.0-windows-x64-setup.exe'
if (!(Test-Path -LiteralPath $setup -PathType Leaf)) { throw 'Installer output was not found.' }
$stream = [IO.File]::OpenRead($setup)
$hash = [Security.Cryptography.SHA256]::Create()
try {
    $sha = [BitConverter]::ToString($hash.ComputeHash($stream)).Replace('-', '').ToLowerInvariant()
} finally {
    $hash.Dispose()
    $stream.Dispose()
}
"$sha  $([IO.Path]::GetFileName($setup))" | Set-Content -LiteralPath "$setup.sha256" -Encoding ascii
"Installer created in $root\release"
