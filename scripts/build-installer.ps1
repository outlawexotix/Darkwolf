param(
    [Parameter(Mandatory=$true)][string]$Iscc,
    [string]$RuntimeDeps,
    [string]$OutputDir,
    [string]$OutputBaseName
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $root 'chromium\src\out\DarkwolfNinja'
$work = Join-Path $root '.work'
New-Item -ItemType Directory -Path $work -Force | Out-Null
if (!(Test-Path -LiteralPath $Iscc -PathType Leaf)) { throw 'Inno Setup 7 ISCC.exe was not found.' }
$metadata = & cargo.exe metadata --no-deps --locked --offline --format-version 1 --manifest-path "$root\Cargo.toml" | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Could not read Darkwolf version.' }
$version = ($metadata.packages | Where-Object name -eq 'darkwolf-updater').version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid Darkwolf version.' }
& "$PSScriptRoot\build-updater.ps1"
if (!$?) { throw 'Darkwolf updater packaging failed.' }
& "$PSScriptRoot\build-chatgpt-auth.ps1"
if (!$?) { throw 'Darkwolf ChatGPT sign-in helper packaging failed.' }
& "$PSScriptRoot\build-google-auth.ps1"
if (!$?) { throw 'Darkwolf Google sign-in helper packaging failed.' }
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
    Push-Location -LiteralPath $source
    try {
        & python.exe -c "import subprocess,sys; f=open(sys.argv[1],'wb'); subprocess.run(sys.argv[2:],stdout=f,check=True)" $RuntimeDeps $gn desc (Join-Path 'out' 'DarkwolfNinja') '//chrome:chrome' runtime_deps
        $gnExit = $LASTEXITCODE
    } finally {
        Pop-Location
    }
    if ($gnExit) { throw 'Could not obtain Chromium runtime dependencies.' }
}
$stage = Join-Path $work ('package-' + [guid]::NewGuid().ToString('N'))
& python.exe "$root\scripts\stage-release.py" --deps $RuntimeDeps --output $stage
if ($LASTEXITCODE) { throw 'Runtime staging failed.' }
if (!$OutputDir) { $OutputDir = Join-Path $root 'release' }
if (!$OutputBaseName) { $OutputBaseName = "Darkwolf-$version-windows-x64-setup" }
if ($OutputBaseName -in @('.', '..') -or $OutputBaseName -ne [IO.Path]::GetFileName($OutputBaseName) -or $OutputBaseName -match '[\\/:*?"<>|]') { throw 'Invalid output base name.' }
New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
$OutputDir = (Resolve-Path -LiteralPath $OutputDir).Path
& $Iscc "/DStageDir=$stage" "/DAppVersion=$version" "/O$OutputDir" "/F$OutputBaseName" "$root\installer\Darkwolf.iss"
if ($LASTEXITCODE) { throw 'Installer compilation failed.' }
$setup = Join-Path $OutputDir "$OutputBaseName.exe"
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
"Installer created in $OutputDir"
