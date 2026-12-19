param(
    [Parameter(Mandatory=$true)][int]$BrowserProcessId,
    [Parameter(Mandatory=$true)][string]$WindowTitle
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

# Accessibility names can exist even when the scroll contents have zero size.
# Verify the actual native controls in the isolated browser window.
$processCondition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $BrowserProcessId)
$nameCondition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::NameProperty, 'Agent provider')
$deadline = [DateTime]::UtcNow.AddSeconds(30)
do {
    $windows = [System.Windows.Automation.AutomationElement]::RootElement.FindAll(
        [System.Windows.Automation.TreeScope]::Children, $processCondition)
    $visible = $false
    foreach ($window in $windows) {
        if (!$window.Current.Name.Contains($WindowTitle)) { continue }
        $provider = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $nameCondition)
        if (!$provider) { continue }
        $bounds = $provider.Current.BoundingRectangle
        $windowBounds = $window.Current.BoundingRectangle
        $visible = !$bounds.IsEmpty -and $bounds.Width -gt 0 -and $bounds.Height -gt 0 -and
            $bounds.IntersectsWith($windowBounds) -and !$provider.Current.IsOffscreen
        if ($visible) { break }
    }
    if (!$visible) { Start-Sleep -Milliseconds 250 }
} while (!$visible -and [DateTime]::UtcNow -lt $deadline)
if (!$visible) { throw 'Native Agent provider control has no visible bounds.' }
Write-Output 'Native Agent provider control has visible bounds.'
