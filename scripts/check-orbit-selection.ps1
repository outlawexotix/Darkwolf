param(
    [Parameter(Mandatory=$true)][int]$BrowserProcessId,
    [Parameter(Mandatory=$true)][string]$FirstTitle,
    [Parameter(Mandatory=$true)][string]$SecondTitle
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

# Run only against the isolated browser started by smoke-spatial.cjs. Invoking
# the actual native buttons exercises StepOrbit and its tab-selection path.
$root = [System.Windows.Automation.AutomationElement]::RootElement
$processCondition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $BrowserProcessId)
$windows = $root.FindAll([System.Windows.Automation.TreeScope]::Children, $processCondition)
$window = $null
foreach ($candidate in $windows) {
    if ($candidate.Current.Name.Contains($SecondTitle)) { $window = $candidate; break }
}
if (!$window) { throw 'Isolated browser window not found.' }

foreach ($step in 1..10) {
    $name = if ($step % 2) { 'Orbit left' } else { 'Orbit right' }
    $expected = if ($step % 2) { $FirstTitle } else { $SecondTitle }
    $condition = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::NameProperty, $name)
    $button = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
    if (!$button) { throw "Missing native button: $name" }
    $pattern = $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $pattern.Invoke()
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        Start-Sleep -Milliseconds 100
        if (!(Get-Process -Id $BrowserProcessId -ErrorAction SilentlyContinue)) {
            throw 'Browser exited during orbit selection.'
        }
        $title = $window.Current.Name
    } while (!$title.Contains($expected) -and [DateTime]::UtcNow -lt $deadline)
    if (!$title.Contains($expected)) { throw "Orbit did not select $expected; window title: $title" }
    # Let the orbit settle before stepping back in the opposite direction.
    Start-Sleep -Milliseconds 1000
}
Write-Output 'Native orbit selection survived ten alternating steps.'
