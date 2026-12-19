# EXP-040 Part E under controlled machine load (second script).
# controlled-load.ps1 ran Part P, then stopped before the frame benchmark:
# with $ErrorActionPreference = 'Stop', PowerShell 5.1 turned the bench's
# stderr status line into a terminating NativeCommandError. This script
# applies the same load check and runs only the viewer frame benchmark,
# with native stderr no longer fatal.
param(
    [string]$Repo = "$HOME/cosmos-engine",
    [double]$MaxHours = 3
)
$ErrorActionPreference = 'Continue'
$out = Join-Path $Repo 'research/archive/EXP-040'
$log = Join-Path $out 'load-check-frame.log'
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

"EXP-040 frame-benchmark runner started $((Get-Date).ToString('s')); criterion: no other process > 5% of total CPU and GPU < 10%, twice in a row" | Out-File -Encoding utf8 $log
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
"clean window reached; running the viewer frame benchmark" | Out-File -Append -Encoding utf8 $log
Push-Location $Repo
$p = Start-Process -FilePath ./target/release/cosmos-viewer.exe -ArgumentList '--encounter-bench', '--out', 'research/archive/EXP-040/frame/frame.json' -RedirectStandardError (Join-Path $out 'frame.log') -NoNewWindow -Wait -PassThru
"viewer exit code $($p.ExitCode)" | Out-File -Append -Encoding utf8 $log
$after = Get-LoadSample
"after the frame benchmark: $($after.Time)  max other CPU $($after.MaxPct)%  GPU $($after.Gpu)%  [$($after.Top)]" | Out-File -Append -Encoding utf8 $log
Pop-Location
"done $((Get-Date).ToString('s'))" | Out-File -Append -Encoding utf8 $log
