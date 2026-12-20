# Milestone 3 release qualification on the Windows RTX target (EXP-044, EXP-045).
# Protocol: docs/validation/release-qualification-protocol.md
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qualify.ps1
#
# Runs in an interactive desktop session (each trial opens a 1920x1080 window)
# with the GPU otherwise idle. Writes a fresh directory under target\qualify\
# and never overwrites one. Confirmatory runs require a clean tracked tree.
#
# Options (defaults are the pre-registered values; any change makes the run
# exploratory and the script records it in meta.json):
#   -OutDir DIR -Trials 5 -TrialSeconds 30 -WarmupSeconds 10 -PrepSeconds 60
#   -Scales 10000,100000,1000000 -Workloads live,playback,... -SkipAccuracy -AllowDirty

param(
    [string]$OutDir = "",
    [int]$Trials = 5,
    [double]$TrialSeconds = 30,
    [double]$WarmupSeconds = 10,
    [double]$PrepSeconds = 60,
    [string[]]$Scales = @('10000', '100000', '1000000'),
    [string[]]$Workloads = @('live', 'playback', 'compare1', 'compare2', 'edited', 'seek', 'stress100', 'stress300'),
    [switch]$SkipAccuracy,
    [switch]$AllowDirty,
    # EXP-047: seek candidates for every viewer process (empty = incumbent),
    # a directory of existing record-N.cosmosrp to use instead of new prep
    # records, and one of record-long-N.cosmosrp for seek-long, seek-cold
    # and seek-evict.
    [string]$SeekCandidates = '',
    [string]$RecordDir = '',
    [string]$LongRecordDir = ''
)

$ErrorActionPreference = 'Continue'
# `-File` passes a comma list as one string.
$Scales = @($Scales | ForEach-Object { $_ -split ',' } | ForEach-Object { [int]$_.Trim() })
$Workloads = @($Workloads | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() })
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
[System.IO.Directory]::SetCurrentDirectory($Root)

$rev = (git rev-parse HEAD).Trim()
$dirty = (git status --porcelain --untracked-files=no)
if ($dirty -and -not $AllowDirty) {
    throw "tracked files are modified; commit first (or pass -AllowDirty for an exploratory run)"
}
$preregistered = ($Trials -eq 5 -and $TrialSeconds -eq 30 -and $WarmupSeconds -eq 10 -and $PrepSeconds -eq 60 -and
    ($Scales -join ',') -eq '10000,100000,1000000' -and $Workloads.Count -eq 8 -and -not $SkipAccuracy -and -not $dirty -and
    -not $SeekCandidates -and -not $RecordDir -and -not $LongRecordDir)
if (-not $OutDir) {
    $OutDir = "target\qualify\{0}-{1}" -f $rev.Substring(0, 12), (Get-Date -Format 'yyyyMMdd-HHmmss')
}
$Out = Join-Path $Root $OutDir
if (Test-Path $Out) { throw "$Out exists; use a fresh directory" }
New-Item -ItemType Directory -Force $Out | Out-Null
$Log = Join-Path $Out 'qualify.log'
function Say([string]$m) { $line = "$(Get-Date -Format o)  $m"; Write-Host $line; Add-Content -Path $Log -Value $line }

$Viewer = Join-Path $Root 'target\release\cosmos-viewer.exe'
$Bench = Join-Path $Root 'target\release\cosmos-bench.exe'
$Smi = (Get-Command nvidia-smi -ErrorAction SilentlyContinue).Source

Say "revision $rev dirty=$([bool]$dirty) preregistered-settings=$preregistered"
cargo build --release --locked -p cosmos-viewer -p cosmos-bench 2>&1 | Out-Null
if ($LASTEXITCODE -ne 0) { throw "build failed" }

$gpu = if ($Smi) { (& $Smi --query-gpu=name,driver_version,memory.total --format=csv,noheader) } else { 'unknown' }
$meta = [ordered]@{
    schema = 'cosmos-qualify-run/v1'
    revision = $rev
    dirty = [bool]$dirty
    preregistered_settings = $preregistered
    started = (Get-Date -Format o)
    utc_offset_minutes = [System.TimeZoneInfo]::Local.GetUtcOffset((Get-Date)).TotalMinutes
    gpu = "$gpu"
    os = [System.Environment]::OSVersion.VersionString
    rustc = (rustc --version)
    seek_candidates = $SeekCandidates; record_dir = $RecordDir; long_record_dir = $LongRecordDir
    trials = $Trials; trial_seconds = $TrialSeconds; warmup_seconds = $WarmupSeconds; prep_seconds = $PrepSeconds
    scales = $Scales; workloads = $Workloads
    command = $MyInvocation.Line
    sampler = 'nvidia-smi 100 ms: timestamp, utilization.gpu, memory.used, power.draw.instant (board), clocks.sm, temperature.gpu; process sampler 250 ms: working set, private bytes, CPU time'
}
$Utf8 = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText((Join-Path $Out 'meta.json'), ($meta | ConvertTo-Json -Depth 4), $Utf8)

function Start-Smi([string]$path) {
    if (-not $Smi) { return $null }
    Start-Process -FilePath $Smi -ArgumentList @(
        '--query-gpu=timestamp,utilization.gpu,memory.used,power.draw.instant,clocks.sm,temperature.gpu',
        '--format=csv,noheader,nounits', '-lms', '100') -PassThru -WindowStyle Hidden `
        -RedirectStandardOutput $path
}

function Invoke-Viewer([string[]]$ArgList, [string]$Base) {
    $smi = Start-Smi "$Base.gpu.csv"
    $p = Start-Process -FilePath $Viewer -ArgumentList $ArgList -PassThru `
        -RedirectStandardError "$Base.log" -RedirectStandardOutput "$Base.out"
    $null = $p.Handle  # keep the handle so ExitCode survives exit
    $proc = New-Object System.Collections.Generic.List[string]
    # Per-process GPU memory (EXP-047 Stage 0): typeperf binds its counter
    # instances when it starts, so it starts once the viewer has a device
    # (retried until it stays up). One sample a second is typeperf's floor.
    $tp = $null
    $tpAt = [DateTime]::UtcNow.AddSeconds(2)
    $memCsv = "$Base.gpumem.csv"
    while (-not $p.HasExited) {
        if ((-not $tp -or ($tp.HasExited -and -not (Test-Path $memCsv))) -and [DateTime]::UtcNow -ge $tpAt) {
            $tp = Start-Process -FilePath 'typeperf' -PassThru -WindowStyle Hidden -ArgumentList @(
                "`"\GPU Process Memory(pid_$($p.Id)_*)\Dedicated Usage`"",
                "`"\GPU Process Memory(pid_$($p.Id)_*)\Shared Usage`"",
                '-si', '1', '-f', 'CSV', '-o', "`"$memCsv`"", '-y')
            $tpAt = [DateTime]::UtcNow.AddSeconds(2)
        }
        try {
            $p.Refresh()
            $ms = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            $proc.Add("$ms,$($p.WorkingSet64),$($p.PrivateMemorySize64),$($p.TotalProcessorTime.TotalMilliseconds)")
        } catch { }
        Start-Sleep -Milliseconds 250
    }
    $p.WaitForExit()
    if ($tp -and -not $tp.HasExited) { Stop-Process -Id $tp.Id -ErrorAction SilentlyContinue }
    if ($smi) { Start-Sleep -Milliseconds 300; Stop-Process -Id $smi.Id -ErrorAction SilentlyContinue }
    [System.IO.File]::WriteAllLines("$Base.proc.csv", $proc.ToArray(), $Utf8)
    return $p.ExitCode
}

# Idle baseline: nothing of ours running.
Start-Sleep -Seconds 10
$idle = Start-Smi (Join-Path $Out 'idle.gpu.csv')
Start-Sleep -Seconds 20
if ($idle) { Stop-Process -Id $idle.Id -ErrorAction SilentlyContinue }
Say "idle baseline sampled"

# Recorded runs for the playback, comparison and seek workloads: a live
# edited session of PrepSeconds at 1 moon period per second.
$Prep = Join-Path $Out 'prep'
New-Item -ItemType Directory -Force $Prep | Out-Null
$records = @{}
$longRecords = @{}
foreach ($n in $Scales) {
    if ($LongRecordDir) { $longRecords[$n] = Join-Path $LongRecordDir "record-long-$n.cosmosrp" }
    if ($RecordDir) {
        $records[$n] = Join-Path $RecordDir "record-$n.cosmosrp"
        Say "record N=$n from $($records[$n])"
        continue
    }
    $base = Join-Path $Prep "record-$n"
    $code = Invoke-Viewer @('--tracers', "$n", '--qualify', 'edited', '--warmup-seconds', '0',
        '--trial-seconds', "$PrepSeconds", '--qualify-out', "$base.json") $base
    $records[$n] = "$base.cosmosrp"
    Say "prep record N=$n exit $code"
}
$candArgs = @()
if ($SeekCandidates) { $candArgs = @('--seek-candidates', $SeekCandidates) }

# Trials, interleaved by round so drift spreads over every workload.
for ($k = 1; $k -le $Trials; $k++) {
    foreach ($n in $Scales) {
        foreach ($w in $Workloads) {
            $dir = Join-Path $Out "trials\$n\$w"
            New-Item -ItemType Directory -Force $dir | Out-Null
            $base = Join-Path $dir "trial-$k"
            $argList = @('--tracers', "$n", '--qualify', $w, '--trial', "$k",
                '--warmup-seconds', "$WarmupSeconds", '--trial-seconds', "$TrialSeconds",
                '--qualify-out', "$base.json")
            $argList += $candArgs
            if ($w -in @('playback', 'compare1', 'compare2') -or $w -like 'seek*') {
                $rec = $records[$n]
                if ($w -in @('seek-long', 'seek-cold', 'seek-evict')) { $rec = $longRecords[$n] }
                $argList += @('--replay', $rec)
                if ($w -like 'seek*') { $argList += '--paused' }
            }
            $code = Invoke-Viewer $argList $base
            Say "round $k N=$n $w exit $code"
            if ($k -eq 1 -and $w -like 'stress*' -and (Test-Path "$base.cosmosrp")) {
                # Fresh-process replay of the stressed record (T4).
                $r = Start-Process -FilePath $Viewer -PassThru -Wait -ArgumentList @('--replay', "$base.cosmosrp",
                    '--speed', '300', '--frames', '2000000', '--until-finished') `
                    -RedirectStandardError "$base.replay.txt" -RedirectStandardOutput "$base.replay.out"
                Say "round $k N=$n $w replay exit $($r.ExitCode)"
            }
        }
    }
}

if (-not $SkipAccuracy) {
    & $Bench qualify accuracy --out (Join-Path $Out 'accuracy') 2>&1 | Tee-Object -FilePath (Join-Path $Out 'accuracy.log')
    Say "accuracy exit $LASTEXITCODE"
}
& $Bench qualify analyze --dir $Out 2>&1 | Tee-Object -FilePath (Join-Path $Out 'analyze.log') | Out-Null
Say "analyze exit $LASTEXITCODE"

# Checksums of everything this run wrote (records excluded from nothing).
Get-ChildItem -Path $Out -Recurse -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | ForEach-Object {
    $h = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    "$h  $($_.FullName.Substring($Out.Length + 1).Replace('\', '/'))"
} | ForEach-Object -Begin { $sums = @() } -Process { $sums += $_ } -End {
    [System.IO.File]::WriteAllLines((Join-Path $Out 'SHA256SUMS.txt'), $sums, $Utf8) }
Say "done: $Out"
