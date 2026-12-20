# EXP-047 Stage 1 development timing (exploratory; protocol "Stage 1").
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\exp047-stage1.ps1 [-Configs none,A2,A,B,D,F,C] [-OutRoot DIR]
#
# For each configuration (one candidate alone, or the incumbent), runs
# scripts\qualify.ps1 on the development records with the seek, seek-long
# and seek-cold workloads (3 trials of 30 s per scale), then the 1M
# playback and compare2 non-regression smoke (3 trials). Needs a clean
# tracked tree and must not overlap a rebuild of target\release.

param(
    [string[]]$Configs = @('none', 'A2', 'A', 'B', 'D', 'F', 'C'),
    [string]$OutRoot = 'target\exp-047\stage1\timing',
    [string]$RecordDir = 'research\archive\EXP-047\stage0\dev-inputs',
    [string]$LongRecordDir = 'research\archive\EXP-047\stage1\dev-long',
    [int]$Trials = 3
)

$ErrorActionPreference = 'Continue'
$Configs = @($Configs | ForEach-Object { $_ -split '[,;]' } | ForEach-Object { $_.Trim() })
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
$Q = Join-Path $PSScriptRoot 'qualify.ps1'
$log = Join-Path $OutRoot 'stage1.log'
New-Item -ItemType Directory -Force $OutRoot | Out-Null

function Wait-Idle {
    # Controlled load (EXP-043 deviation 17): GPU utilization below 15%
    # for 5 s before each configuration.
    for ($i = 0; $i -lt 120; $i++) {
        $u = & nvidia-smi --query-gpu=utilization.gpu --format=csv,noheader,nounits -lms 1000 -c 5 2>$null |
            ForEach-Object { [int]$_ } | Measure-Object -Maximum
        if ($u.Maximum -lt 15) { return }
        "$(Get-Date -Format o) waiting: GPU utilization $($u.Maximum)%" | Add-Content $log
    }
}

foreach ($c in $Configs) {
    $tag = $c
    # An empty argument would be dropped by Windows PowerShell 5.1, so the
    # incumbent simply omits -SeekCandidates.
    $cand = @()
    # Combinations are named with '+' (A2+A+B+D); the viewer takes commas.
    if ($c -ne 'none') { $cand = @('-SeekCandidates', ($c -replace '\+', ',')) }
    Wait-Idle
    "$(Get-Date -Format o) config $c start" | Add-Content $log
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $Q, '-OutDir', (Join-Path $OutRoot "$tag\seek"),
        '-Workloads', 'seek,seek-long,seek-cold', '-Trials', "$Trials", '-SkipAccuracy',
        '-RecordDir', $RecordDir, '-LongRecordDir', $LongRecordDir) + $cand
    & powershell @a
    "$(Get-Date -Format o) config $c seek family exit $LASTEXITCODE" | Add-Content $log
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $Q, '-OutDir', (Join-Path $OutRoot "$tag\smoke"),
        '-Workloads', 'playback,compare2', '-Scales', '1000000', '-Trials', "$Trials", '-SkipAccuracy',
        '-RecordDir', $RecordDir) + $cand
    & powershell @a
    "$(Get-Date -Format o) config $c smoke exit $LASTEXITCODE" | Add-Content $log
}
"$(Get-Date -Format o) done" | Add-Content $log
