# EXP-043 under controlled machine load (protocol: no other process above 5%
# of total CPU over a 10 s sample, and GPU utilization below a threshold), twice in a
# row; then runs one command. Native stderr goes to a log and is never fatal.
# Adapted from EXP-042's script; adds the compute-client check and runs
# either cosmos-bench or cosmos-viewer.
param(
    [string]$Repo = "$HOME/cosmos-engine",
    [string]$Dir = 'time',
    [ValidateSet('bench', 'viewer')]
    [string]$Exe = 'bench',
    [string[]]$Arguments = @('encounter-proto', 'abs-time', '--out-dir', 'research/archive/EXP-043/time'),
    [double]$MaxHours = 3,
    # GPU utilization threshold (%), the compute-load signal. Under WDDM,
    # nvidia-smi lists every process holding a GPU context (explorer, the
    # desktop apps) as a "compute app" with N/A memory, so that list cannot
    # tell desktop clients from compute jobs: it is logged, not gated on
    # (amended 2026-12-19 after the first abs-time wait never passed; no
    # timing had been taken). Default 15: the idle desktop measured 0-9%.
    [double]$GpuMax = 15
)
$ErrorActionPreference = 'Continue'
$out = Join-Path $Repo "research/archive/EXP-043/$Dir"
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
    $compute = (nvidia-smi --query-compute-apps=process_name --format=csv,noheader) | Where-Object { $_ -and $_.Trim() }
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
        Compute = (@($compute) -join '; ')
    }
}

"EXP-043 $Exe $($Arguments -join ' ') started $((Get-Date).ToString('s')); criterion: no other process > 5% of total CPU, GPU < $GpuMax% (GPU-context process list logged only), twice in a row" | Out-File -Encoding utf8 $log
$clean = 0
while ((Get-Date) -lt $deadline) {
    $s = Get-LoadSample
    $ok = ($s.MaxPct -le 5) -and ($s.Gpu -lt $GpuMax)
    "$($s.Time)  max other CPU $($s.MaxPct)%  GPU $($s.Gpu)%  compute [$($s.Compute)]  [$($s.Top)]  $(if ($ok) {'clean'} else {'busy'})" | Out-File -Append -Encoding utf8 $log
    if ($ok) { $clean++ } else { $clean = 0 }
    if ($clean -ge 2) { break }
    Start-Sleep -Seconds 50
}
if ($clean -lt 2) {
    "gave up after $MaxHours h without a clean window; nothing was run" | Out-File -Append -Encoding utf8 $log
    exit 2
}
"clean window reached; running" | Out-File -Append -Encoding utf8 $log
Push-Location $Repo
$exePath = if ($Exe -eq 'bench') { './target/release/cosmos-bench.exe' } else { './target/release/cosmos-viewer.exe' }
$p = Start-Process -FilePath $exePath -ArgumentList $Arguments -RedirectStandardError (Join-Path $out 'run.log') -RedirectStandardOutput (Join-Path $out 'stdout.md') -NoNewWindow -Wait -PassThru
"exit code $($p.ExitCode) at $((Get-Date).ToString('s'))" | Out-File -Append -Encoding utf8 $log
$after = Get-LoadSample
"after: $($after.Time)  max other CPU $($after.MaxPct)%  GPU $($after.Gpu)%  compute [$($after.Compute)]  [$($after.Top)]" | Out-File -Append -Encoding utf8 $log
Pop-Location
exit $p.ExitCode
