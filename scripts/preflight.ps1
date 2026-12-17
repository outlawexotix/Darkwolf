# Requirements from docs/windows_build_instructions.md at the locked tag.
function Get-DarkwolfFacts {
    $drive = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($PSScriptRoot))
    $os = Get-CimInstance Win32_OperatingSystem -OperationTimeoutSec 5 -ErrorAction SilentlyContinue
    $architecture = $env:PROCESSOR_ARCHITEW6432
    if (!$architecture) { $architecture = $env:PROCESSOR_ARCHITECTURE }

    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = $null
    if (Test-Path $vswhere) {
        $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -format json | ConvertFrom-Json
    }
    $cpp = $null
    $atl = $false
    if ($vs.installationPath) {
        $vc = Join-Path $vs.installationPath 'VC'
        $tools = Get-Content "$vc\Auxiliary\Build\Microsoft.VCToolsVersion.default.txt" -ErrorAction SilentlyContinue | Select-Object -First 1
        $base = "$vc\Tools\MSVC\$tools"
        if (Test-Path "$base\bin\Hostx64\x64\cl.exe") { $cpp = $tools }
        $atl = (Test-Path "$base\atlmfc\include\afxwin.h") -and (Test-Path "$base\atlmfc\include\atlbase.h") -and (Test-Path "$base\atlmfc\lib\x64\*.lib")
    }

    $kit = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots' -ErrorAction SilentlyContinue).KitsRoot10
    $sdk = $debugger = $null
    if ($kit) {
        $sdkDir = '10.0.28000.0'
        if (!(Test-Path "$kit\Include\$sdkDir")) {
            # Show the installed alternative even if its build cannot be selected.
            $sdkDir = Get-ChildItem "$kit\Include" -Directory -ErrorAction SilentlyContinue |
                Where-Object { $_.Name -match '^10\.0\.\d+\.0$' } |
                Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1 -ExpandProperty Name
        }
        if ((Test-Path "$kit\Include\$sdkDir\um\Windows.h") -and (Test-Path "$kit\Lib\$sdkDir\um\x64\kernel32.lib")) {
            $sdk = (Get-Item "$kit\bin\$sdkDir\x64\rc.exe" -ErrorAction SilentlyContinue).VersionInfo.FileVersionRaw
        }
        $debugger = (Get-Item "$kit\Debuggers\x64\dbghelp.dll" -ErrorAction SilentlyContinue).VersionInfo.FileVersionRaw
    }
    $gitVersion = if (Get-Command git.exe -ErrorAction SilentlyContinue) { & git.exe --version }
    @{
        Windows=$os.Version; Architecture=$architecture; Filesystem=$drive.DriveFormat
        DiskGiB=[math]::Floor($drive.AvailableFreeSpace / 1GB)
        MemoryGiB=[math]::Round($os.TotalVisibleMemorySize / 1MB, 2)
        AvailableGiB=[math]::Round($os.FreePhysicalMemory / 1MB, 2)
        Git=$gitVersion; VisualStudio=$vs.installationVersion; Cpp=$cpp
        AtlMfc=$atl; SDK=$sdk; Debugger=$debugger; VsPath=$vs.installationPath
    }
}

function Test-DarkwolfHost {
    param([hashtable]$Facts = (Get-DarkwolfFacts))
    $min = (Get-Content "$PSScriptRoot\..\chromium.lock.json" -Raw | ConvertFrom-Json).requirements
    function Check-Requirement($name, [bool]$passed, $reason) {
        [pscustomobject]@{
            Name=$name; Actual=$Facts[$name]; Passed=$passed
            Reason=if (!$passed) { $reason }
        }
    }
    $checks = @(
        Check-Requirement Windows ([version]$Facts.Windows -ge [version]'10.0') 'Requires Windows 10 or later'
        Check-Requirement Architecture ($Facts.Architecture -eq 'AMD64') 'Requires Windows x64'
        Check-Requirement Filesystem ($Facts.Filesystem -eq 'NTFS') 'Checkout volume must be NTFS'
        Check-Requirement DiskGiB ($Facts.DiskGiB -ge $min.diskGiB) "Free at least $($min.diskGiB) GiB"
        Check-Requirement MemoryGiB ($Facts.MemoryGiB -ge $min.memoryGiB) "Requires $($min.memoryGiB) GiB RAM"
        Check-Requirement AvailableGiB ($Facts.AvailableGiB -gt 0) 'No available physical memory reported'
        Check-Requirement Git ($Facts.Git -like 'git version *') 'Install Git for Windows'
        Check-Requirement VisualStudio ([version]$Facts.VisualStudio -ge [version]$min.visualStudio) "Requires Visual Studio $($min.visualStudio) or newer"
        Check-Requirement Cpp ([bool]$Facts.Cpp) 'Install Desktop development with C++ and x64 tools'
        Check-Requirement AtlMfc $Facts.AtlMfc 'Install Microsoft.VisualStudio.Component.VC.ATLMFC'
        # The pinned setup_toolchain.py passes the exact SDK build to vcvarsall.
        Check-Requirement SDK (([version]$Facts.SDK -ge [version]$min.sdk) -and
            ([version]$Facts.SDK).ToString(3) -eq ([version]$min.sdk).ToString(3)) "Install Windows SDK $($min.sdk) or a serviced release of the same build"
        Check-Requirement Debugger ([version]$Facts.Debugger -ge [version]$min.debugger) "Install SDK Debugging Tools $($min.debugger) or newer"
    )
    [pscustomobject]@{
        Ready=($checks.Passed -notcontains $false); Checks=$checks; VsPath=$Facts.VsPath
    }
}

if ($MyInvocation.InvocationName -ne '.') {
    $result = Test-DarkwolfHost
    $result.Checks | Format-Table -AutoSize -Wrap
    if (!$result.Ready) { exit 1 }
}
