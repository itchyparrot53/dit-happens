# Measures start time and memory of the test build, counting its WebView2 processes too.
# Usage: .\measure.ps1 -Exe <path to dithappens.exe> [-Launches 3]
param([Parameter(Mandatory)][string]$Exe, [int]$Launches = 3)

$marks = Join-Path ([IO.Path]::GetTempPath()) "dithappens-marks-$PID.txt"
$env:DITHAPPENS_MARKS = $marks
# A folder of its own, so measuring never touches real history.
$env:DITHAPPENS_DATA = Join-Path ([IO.Path]::GetTempPath()) "dithappens-measure-$PID"

function Get-Tree([int]$RootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
    $ids = @($RootId)
    do {
        $before = $ids.Count
        $ids += @($all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } |
            ForEach-Object { [int]$_.ProcessId })
    } while ($ids.Count -gt $before)
    $ids
}

# Private working set is the figure Task Manager shows as "Memory".
function Get-Memory([int]$RootId) {
    $ids = Get-Tree $RootId
    $rows = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains [int]$_.IDProcess }
    $own = $rows | Where-Object { [int]$_.IDProcess -eq $RootId }
    [pscustomobject]@{
        Processes   = @($rows).Count
        TotalMB     = [Math]::Round(($rows | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB, 1)
        AppOnlyMB   = [Math]::Round($own.WorkingSetPrivate / 1MB, 1)
        CommittedMB = [Math]::Round(($rows | Measure-Object PrivateBytes -Sum).Sum / 1MB, 1)
    }
}

function Wait-Mark([string]$Name, [int]$Seconds, $Process) {
    $end = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $end) {
        if (Test-Path $marks) {
            $line = Get-Content $marks | Where-Object { $_ -match "^\d+ $Name" } | Select-Object -Last 1
            if ($line) { return $line }
        }
        if ($Process.HasExited) { throw "The app closed early with code $($Process.ExitCode)" }
        Start-Sleep -Milliseconds 100
    }
    throw "No '$Name' mark after $Seconds seconds"
}

function Start-App([switch]$Autorun) {
    Remove-Item $marks -ErrorAction SilentlyContinue
    $env:DITHAPPENS_TEST = if ($Autorun) { 'auto' } else { 'manual' }
    $p = Start-Process $Exe -PassThru
    $line = Wait-Mark 'ready' 30 $p
    $started = ([DateTimeOffset]$p.StartTime).ToUnixTimeMilliseconds()
    [pscustomobject]@{ Process = $p; ReadyMs = [long]($line -split ' ')[0] - $started }
}

function Stop-App($Process) {
    [void]$Process.CloseMainWindow()
    if (-not $Process.WaitForExit(5000)) { $Process.Kill() }
    Start-Sleep 2
}

"File: {0:N2} MB" -f ((Get-Item $Exe).Length / 1MB)
foreach ($i in 1..$Launches) {
    $app = Start-App
    "Launch ${i}: ready in $($app.ReadyMs) ms"
    if ($i -eq $Launches) {
        Start-Sleep 5
        "Idle after 5 s:  " + (Get-Memory $app.Process.Id | Out-String -Width 120).Trim()
    }
    Stop-App $app.Process
}
$app = Start-App -Autorun
$peak = 0
$end = (Get-Date).AddMinutes(4)
while (-not (Get-Content $marks | Select-String 'autorun-done') -and (Get-Date) -lt $end) {
    $peak = [Math]::Max($peak, (Get-Memory $app.Process.Id).TotalMB)
    Start-Sleep 3
}
Wait-Mark 'autorun-done' 5 $app.Process
"Peak during the run: $peak MB"
"After 50 calls:   " + (Get-Memory $app.Process.Id | Out-String -Width 120).Trim()
Stop-App $app.Process
Remove-Item $marks, $env:DITHAPPENS_DATA, Env:DITHAPPENS_TEST, Env:DITHAPPENS_MARKS, Env:DITHAPPENS_DATA -Recurse -ErrorAction SilentlyContinue

