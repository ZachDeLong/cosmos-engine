# EXP-042 under controlled machine load: waits for a clean window (no other
# process above 5% of total CPU and GPU below 10%, twice in a row), then
# runs one encounter-proto stage. Native stderr is redirected to a log and
# never fatal.
param(
    [string]$Repo = "$HOME/cosmos-engine",
    [string]$Stage = 'ds-stage1',
    [string]$Dir = 'stage1',
    [double]$MaxHours = 3,
    # GPU utilization threshold (%). Stage 1 times CPU only; desktop
    # graphics clients (no compute clients) may then be ignored with 101.
    [double]$GpuMax = 10
)
$ErrorActionPreference = 'Continue'
$out = Join-Path $Repo "research/archive/EXP-042/$Dir"
New-Item -ItemType Directory -Force $out | Out-Null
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

"EXP-042 $Stage runner started $((Get-Date).ToString('s')); criterion: no other process > 5% of total CPU and GPU < $GpuMax%, twice in a row" | Out-File -Encoding utf8 $log
$clean = 0
while ((Get-Date) -lt $deadline) {
    $s = Get-LoadSample
    $ok = ($s.MaxPct -le 5) -and ($s.Gpu -lt $GpuMax)
    "$($s.Time)  max other CPU $($s.MaxPct)%  GPU $($s.Gpu)%  [$($s.Top)]  $(if ($ok) {'clean'} else {'busy'})" | Out-File -Append -Encoding utf8 $log
    if ($ok) { $clean++ } else { $clean = 0 }
    if ($clean -ge 2) { break }
    Start-Sleep -Seconds 50
}
if ($clean -lt 2) {
    "gave up after $MaxHours h without a clean window; nothing was run" | Out-File -Append -Encoding utf8 $log
    exit 2
}
"clean window reached; running encounter-proto $Stage" | Out-File -Append -Encoding utf8 $log
Push-Location $Repo
$p = Start-Process -FilePath ./target/release/cosmos-bench.exe -ArgumentList 'encounter-proto', $Stage, '--out-dir', "research/archive/EXP-042/$Dir" -RedirectStandardError (Join-Path $out 'run.log') -RedirectStandardOutput (Join-Path $out 'stdout.md') -NoNewWindow -Wait -PassThru
"exit code $($p.ExitCode) at $((Get-Date).ToString('s'))" | Out-File -Append -Encoding utf8 $log
$after = Get-LoadSample
"after: $($after.Time)  max other CPU $($after.MaxPct)%  GPU $($after.Gpu)%  [$($after.Top)]" | Out-File -Append -Encoding utf8 $log
Pop-Location
