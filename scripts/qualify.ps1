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
#
# EXP-047 Stage 2 options (scripts\qualify-4a.ps1 sets them; none changes
# the Milestone 3 defaults):
#   -LoadGate      GPU utilization below 15% for 5 s before every trial; a
#                  trial whose gate fails twice in a row is not run and fails
#   -InputSums F   JSON {path: sha256}; every record is hashed before every
#                  trial that reads it and a mismatch stops the run
#   -FreezeMeta F  JSON whose top-level keys are merged into meta.json
#   -Viewer P -Bench P -NoBuild   run prebuilt binaries (incumbent control)
#   -Strict        exit 1 if the build or the analyzer fails (a failed
#                  accuracy gate is recorded in accuracy.exit, not fatal)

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
    # EXP-047: seek candidates for every viewer process (empty = the
    # viewer's default, A'+A+B+D+F since ADR-033; `incumbent` = Milestone 3),
    # a directory of existing record-N.cosmosrp to use instead of new prep
    # records, and one of record-long-N.cosmosrp for seek-long, seek-cold
    # and seek-evict.
    [string]$SeekCandidates = '',
    [string]$RecordDir = '',
    [string]$LongRecordDir = '',
    [switch]$LoadGate,
    [string]$InputSums = '',
    [string]$FreezeMeta = '',
    [string]$Viewer = '',
    [string]$Bench = '',
    [switch]$NoBuild,
    [switch]$Strict,
    # File name of the -RecordDir records ({0} = tracers).
    [string]$RecordName = 'record-{0}.cosmosrp'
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
    -not $SeekCandidates -and -not $RecordDir -and -not $LongRecordDir -and -not $Viewer -and -not $NoBuild -and $RecordName -eq 'record-{0}.cosmosrp')
if (-not $OutDir) {
    $OutDir = "target\qualify\{0}-{1}" -f $rev.Substring(0, 12), (Get-Date -Format 'yyyyMMdd-HHmmss')
}
Import-Module (Join-Path $PSScriptRoot 'exp047-native.psm1') -Force
# An absolute -OutDir is used as given (EXP-047 deviation D-S2-1).
$Out = Resolve-RunPath -Root $Root -Path $OutDir
if (Test-Path $Out) { throw "$Out exists; use a fresh directory" }
New-Item -ItemType Directory -Force $Out | Out-Null
$Log = Join-Path $Out 'qualify.log'
function Say([string]$m) { $line = "$(Get-Date -Format o)  $m"; Write-Host $line; Add-Content -Path $Log -Value $line }

if (-not $Viewer) { $Viewer = Join-Path $Root 'target\release\cosmos-viewer.exe' }
if (-not $Bench) { $Bench = Join-Path $Root 'target\release\cosmos-bench.exe' }
$Smi = (Get-Command nvidia-smi -ErrorAction SilentlyContinue).Source
$failures = New-Object System.Collections.Generic.List[string]

function Invoke-Logged([string]$Exe, [string[]]$ArgList, [string]$LogBase) {
    # Own exit code, no pipeline (exp047-native.psm1).
    return Invoke-Native -Exe $Exe -ArgList $ArgList -LogBase $LogBase -AllowFail
}

Say "revision $rev dirty=$([bool]$dirty) preregistered-settings=$preregistered"
if (-not $NoBuild) {
    $code = Invoke-Logged 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench') (Join-Path $Out 'build')
    if ($code -ne 0) { throw "build failed (exit $code); see $(Join-Path $Out 'build.log')" }
}
foreach ($b in @($Viewer, $Bench)) { if (-not (Test-Path $b)) { throw "missing binary $b" } }
$sums = @{}
if ($InputSums) {
    (Get-Content -Raw $InputSums | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $sums[$_.Name] = $_.Value }
}
function Assert-Input([string]$path) {
    # EXP-047: an input's SHA-256 is checked before every trial that reads it.
    if (-not $InputSums) { return }
    $key = (Resolve-Path $path).Path.Substring($Root.Length + 1).Replace('\', '/')
    if (-not $sums.ContainsKey($key)) { throw "input $key is not in $InputSums" }
    $h = (Get-FileHash $path -Algorithm SHA256).Hash.ToLower()
    if ($h -ne $sums[$key]) { throw "input $key SHA-256 $h differs from $($sums[$key])" }
}
function Wait-LoadGate([string]$what) {
    # EXP-043 deviation 17, EXP-047 protocol "Controlled load": utilization
    # below 15% for 5 s, from five one-second nvidia-smi samples (each call's
    # exit code checked: nvidia-smi rejects `-c` with --query-gpu, which made
    # the Stage 1 runner's gate pass without sampling). One attempt waits up
    # to 60 s; the trial fails if two attempts in a row fail.
    if (-not $LoadGate) { return $true }
    if (-not $Smi) { throw "-LoadGate needs nvidia-smi" }
    $gl = Join-Path $Out 'loadgate'
    for ($attempt = 1; $attempt -le 2; $attempt++) {
        $deadline = [DateTime]::UtcNow.AddSeconds(60)
        $quiet = 0
        $max = 0
        while ([DateTime]::UtcNow -lt $deadline) {
            $code = Invoke-Native -Exe $Smi -ArgList @('--query-gpu=utilization.gpu', '--format=csv,noheader,nounits') -LogBase $gl -AllowFail
            if ($code -ne 0) { throw "nvidia-smi exited $code in the load gate" }
            $u = [int]((Get-Content "$gl.out" | Select-Object -First 1).Trim())
            if ($u -lt 15) { $quiet++ } else { $quiet = 0; $max = [Math]::Max($max, $u) }
            if ($quiet -ge 5) {
                if ($attempt -gt 1 -or $max -gt 0) { Say "load gate $what passed (attempt $attempt; max busy sample $max%)" }
                return $true
            }
            Start-Sleep -Milliseconds 1000
        }
        Say "load gate $what attempt $attempt failed (max sample $max%)"
    }
    return $false
}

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
    record_name = $RecordName; viewer = $Viewer; bench = $Bench; no_build = [bool]$NoBuild; load_gate = [bool]$LoadGate; input_sums = $InputSums
    binaries_sha256 = [ordered]@{ viewer = (Get-FileHash $Viewer -Algorithm SHA256).Hash.ToLower(); bench = (Get-FileHash $Bench -Algorithm SHA256).Hash.ToLower() }
    command = $MyInvocation.Line
    sampler = 'nvidia-smi 100 ms: timestamp, utilization.gpu, memory.used, power.draw.instant (board), clocks.sm, temperature.gpu; process sampler 250 ms: working set, private bytes, CPU time'
}
if ($FreezeMeta) {
    (Get-Content -Raw $FreezeMeta | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $meta[$_.Name] = $_.Value }
}
$Utf8 = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText((Join-Path $Out 'meta.json'), ($meta | ConvertTo-Json -Depth 12), $Utf8)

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
    # The analyzer fails a trial whose process exited nonzero.
    [System.IO.File]::WriteAllText("$Base.exit", "$($p.ExitCode)", $Utf8)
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
        $records[$n] = Join-Path $RecordDir ($RecordName -f $n)
        Say "record N=$n from $($records[$n])"
        continue
    }
    if ($InputSums) { throw "-InputSums needs -RecordDir (no prep records in a checked run)" }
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
                Assert-Input $rec
                $argList += @('--replay', $rec)
                if ($w -like 'seek*') { $argList += '--paused' }
            }
            if (-not (Wait-LoadGate "round $k N=$n $w")) {
                [System.IO.File]::WriteAllText("$base.loadgate-failed.txt", "load gate failed twice in a row", $Utf8)
                Say "round $k N=$n $w not run: load gate failed twice in a row (trial fails)"
                continue
            }
            $code = Invoke-Viewer $argList $base
            Say "round $k N=$n $w exit $code"
            if ($k -eq 1 -and $w -like 'stress*' -and (Test-Path "$base.cosmosrp")) {
                # Fresh-process replay of the stressed record (T4), through
                # the same seek candidates (EXP-047 V7).
                $r = Start-Process -FilePath $Viewer -PassThru -Wait -ArgumentList (@('--replay', "$base.cosmosrp",
                    '--speed', '300', '--frames', '2000000', '--until-finished') + $candArgs) `
                    -RedirectStandardError "$base.replay.txt" -RedirectStandardOutput "$base.replay.out"
                Say "round $k N=$n $w replay exit $($r.ExitCode)"
            }
        }
    }
}

if (-not $SkipAccuracy) {
    $code = Invoke-Logged $Bench @('qualify', 'accuracy', '--out', (Join-Path $Out 'accuracy')) (Join-Path $Out 'accuracy')
    Say "accuracy exit $code"
    # A failed accuracy gate is a result (A0), not a runner failure: the
    # exit code is kept and A0 is judged from accuracy.json, failing closed.
    [System.IO.File]::WriteAllText((Join-Path $Out 'accuracy.exit'), "$code", $Utf8)
}
$code = Invoke-Logged $Bench @('qualify', 'analyze', '--dir', $Out) (Join-Path $Out 'analyze')
Say "analyze exit $code"
if ($code -ne 0) { $failures.Add("analyze exit $code") }

# Checksums of everything this run wrote (records excluded from nothing).
Get-ChildItem -Path $Out -Recurse -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | ForEach-Object {
    $h = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    "$h  $($_.FullName.Substring($Out.Length + 1).Replace('\', '/'))"
} | ForEach-Object -Begin { $sums = @() } -Process { $sums += $_ } -End {
    [System.IO.File]::WriteAllLines((Join-Path $Out 'SHA256SUMS.txt'), $sums, $Utf8) }
Say "done: $Out"
if ($Strict -and $failures.Count -gt 0) {
    Say "FAILED: $($failures -join '; ')"
    exit 1
}
