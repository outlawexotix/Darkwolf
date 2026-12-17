[CmdletBinding(SupportsShouldProcess)]
param(
    [string]$Executable,
    [ValidateSet('Chromium', 'Chrome')]
    [string]$Browser = 'Chromium',
    [switch]$Remove
)

$ErrorActionPreference = 'Stop'
$hostName = 'com.darkwolf.native_probe'
$origin = 'chrome-extension://hdgmomieeijnpappmdilcefjojmhkmnp/'
$manifestPath = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'host-manifest.json'))
$basePath = if ($Browser -eq 'Chromium') {
    'Software\Chromium\NativeMessagingHosts'
} else {
    'Software\Google\Chrome\NativeMessagingHosts'
}
$subkey = "$basePath\$hostName"

if (!$Remove) {
    if (!$Executable) { throw 'Supply -Executable with the built host executable path.' }
    $Executable = (Resolve-Path -LiteralPath $Executable).ProviderPath
    if ([IO.Path]::GetFileName($Executable) -ne 'darkwolf-native-probe.exe' -or
        !(Test-Path -LiteralPath $Executable -PathType Leaf)) {
        throw 'Expected darkwolf-native-probe.exe.'
    }
}

# Chromium checks the 32-bit view first. No machine-wide keys are changed.
$root = [Microsoft.Win32.RegistryKey]::OpenBaseKey(
    [Microsoft.Win32.RegistryHive]::CurrentUser,
    [Microsoft.Win32.RegistryView]::Registry32)
try {
    $existing = $root.OpenSubKey($subkey)
    try {
        $oldPath = if ($existing) { [string]$existing.GetValue('') } else { '' }
    } finally {
        if ($existing) { $existing.Dispose() }
    }
    if ($oldPath -and ![string]::Equals($oldPath, $manifestPath,
            [StringComparison]::OrdinalIgnoreCase)) {
        throw "An existing registration points elsewhere. Leaving it unchanged."
    }
    if ($Remove) {
        if (!$oldPath) { Write-Output 'No matching registration found.'; return }
        if ($PSCmdlet.ShouldProcess("HKCU\$subkey", 'Remove native host registration')) {
            $key = $root.OpenSubKey($subkey, $true)
            try { $key.DeleteValue('', $false) } finally { $key.Dispose() }
            $key = $root.OpenSubKey($subkey)
            try {
                $empty = $key -and $key.ValueCount -eq 0 -and $key.SubKeyCount -eq 0
            } finally { if ($key) { $key.Dispose() } }
            if ($empty) { $root.DeleteSubKey($subkey, $false) }
        }
        return
    }
    if ($PSCmdlet.ShouldProcess("HKCU\$subkey", 'Register native host')) {
        $manifest = @{
            name = $hostName
            description = 'Darkwolf native messaging ping and status probe'
            path = $Executable
            type = 'stdio'
            allowed_origins = @($origin)
        } | ConvertTo-Json -Depth 4
        [IO.File]::WriteAllText($manifestPath, $manifest, [Text.UTF8Encoding]::new($false))
        $key = $root.CreateSubKey($subkey)
        try { $key.SetValue('', $manifestPath, [Microsoft.Win32.RegistryValueKind]::String) }
        finally { $key.Dispose() }
    }
} finally {
    $root.Dispose()
}
