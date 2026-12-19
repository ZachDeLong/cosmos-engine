# EXP-040 Part P and Part E under controlled machine load.
# Waits until two consecutive 10 s samples show no other process above 5% of
# total CPU and the GPU below 10% utilization, then runs perf-sym and the
# viewer frame benchmark. Gives up after $MaxHours without running anything.
param(
    [string]$Repo = "$HOME/cosmos-engine",
    [double]$MaxHours = 6
)
$ErrorActionPreference = 'Stop'
$out = Join-Path $Repo 'research/archive/EXP-040'
$log = Join-Path $out 'load-check.log'
$cores = [Environment]::ProcessorCount
$deadline = (Get-Date).AddHours($MaxHours)

function Get-LoadSample {
    $a = Get-Process | Select-Object Id, Name, CPU
    $g0 = [int](nvidia-smi --query-gpu=utilization.gpu --format=csv,noheader,nounits)
    Start-Sleep -Seconds 10
    $b = Get-Process | Select-Object Id, Name, CPU
    $g1 = [int](nvidia-smi --query-gpu=utilization.gpu --format=csv,noheader,nounits)
    $rows = foreach ($p in $b) {
        $q = $a | Where-Object { $_.Id -eq $p.Id }
        if ($q -and $null -ne $p.CPU -and $null -ne $q.CPU -and $p.Id -ne $PID) {
            [pscustomobject]@{ Name = $p.Name; Pct = 100 * ($p.CPU - $q.CPU) / (10 * $cores) }
        }
    }
    $top = $rows | Sort-Object Pct -Descending | Select-Object -First 3
    [pscustomobject]@{
        Time = (Get-Date).ToString('s')
        MaxPct = [math]::Round(($top | Select-Object -First 1).Pct, 2)
        Top = ($top | ForEach-Object { "$($_.Name) $([math]::Round($_.Pct, 1))%" }) -join ', '
        Gpu = [math]::Max($g0, $g1)
    }
}

"EXP-040 controlled-load runner started $((Get-Date).ToString('s')); criterion: no other process > 5% of total CPU and GPU < 10%, twice in a row" | Out-File -Encoding utf8 $log
$clean = 0
while ((Get-Date) -lt $deadline) {
    $s = Get-LoadSample
    $ok = ($s.MaxPct -le 5) -and ($s.Gpu -lt 10)
    "$($s.Time)  max other CPU $($s.MaxPct)%  GPU $($s.Gpu)%  [$($s.Top)]  $(if ($ok) {'clean'} else {'busy'})" | Out-File -Append -Encoding utf8 $log
    if ($ok) { $clean++ } else { $clean = 0 }
    if ($clean -ge 2) { break }
    Start-Sleep -Seconds 50
}
if ($clean -lt 2) {
    "gave up after $MaxHours h without a clean window; nothing was run" | Out-File -Append -Encoding utf8 $log
    exit 2
}
"clean window reached; running perf-sym" | Out-File -Append -Encoding utf8 $log
Push-Location $Repo
& ./target/release/cosmos-bench.exe encounter-proto perf-sym --out-dir research/archive/EXP-040/perf *> (Join-Path $out 'perf.log')
$after = Get-LoadSample
"after perf-sym: $($after.Time)  max other CPU $($after.MaxPct)%  GPU $($after.Gpu)%  [$($after.Top)]" | Out-File -Append -Encoding utf8 $log
"running the viewer frame benchmark" | Out-File -Append -Encoding utf8 $log
& ./target/release/cosmos-viewer.exe --encounter-bench --out research/archive/EXP-040/frame/frame.json *> (Join-Path $out 'frame.log')
$after = Get-LoadSample
"after the frame benchmark: $($after.Time)  max other CPU $($after.MaxPct)%  GPU $($after.Gpu)%  [$($after.Top)]" | Out-File -Append -Encoding utf8 $log
Pop-Location
"done $((Get-Date).ToString('s'))" | Out-File -Append -Encoding utf8 $log
