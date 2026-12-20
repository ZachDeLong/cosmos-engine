# EXP-047 Stage 2 runner: freeze checks, blind confirmation records and the
# confirmatory re-qualification (docs/validation/seek-performance-protocol.md,
# "Freeze and mechanical enforcement" and "Stage 2"; Amendment 2;
# docs/validation/seek-performance-freeze.md).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qualify-4a.ps1 -Step verify -Pin <F1>
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qualify-4a.ps1 -Step confirm-records -Pin <F1>
#   (commit research\archive\EXP-047\inputs\ alone as F2)
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qualify-4a.ps1 -Step confirm -Pin <F1>
#
# -Pin is the full SHA of F1 as Zach recorded it outside the implementing
# session. Every native command runs through Invoke-Native (exp047-native.psm1), which returns
# the tool's own exit code (stdout and stderr go to files, never through a
# pipeline); any failure stops the script with exit 1 and names the step.

param(
    [Parameter(Mandatory = $true)][ValidateSet('verify', 'confirm-records', 'confirm')][string]$Step,
    [Parameter(Mandatory = $true)][string]$Pin,
    [ValidateSet('auto', 'records', 'confirm')][string]$Stage = 'auto',
    [double]$RecordSeconds = 600
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
[System.IO.Directory]::SetCurrentDirectory($Root)
$Utf8 = New-Object System.Text.UTF8Encoding($false)
$RC = 'A2,A,B,D,F'
$Scales = @(10000, 100000, 1000000)
$Inputs = 'research\archive\EXP-047\inputs'
$Freeze = 'research\archive\EXP-047\freeze.json'
$Incumbent = 'e10a02c9cfdf45ff24dded29597a363c13cc44b1'
$Viewer = Join-Path $Root 'target\release\cosmos-viewer.exe'
$Bench = Join-Path $Root 'target\release\cosmos-bench.exe'
$script:Log = $null

function Say([string]$m) {
    $line = "$(Get-Date -Format o)  $m"
    Write-Host $line
    if ($script:Log) { Add-Content -Path $script:Log -Value $line -Encoding UTF8 }
}

Import-Module (Join-Path $PSScriptRoot 'exp047-native.psm1') -Force
# Child runners start in Windows PowerShell 5.1 by its System32 path with
# its own module path, and the incumbent export is unpacked with Windows'
# tar.exe (Get-WindowsPowerShell, Get-SystemTar; EXP-047 deviation D-S2-1).
# Invoke-Native from the module, with each call logged here.
function Run-Native([string]$Exe, [string[]]$ArgList, [string]$LogBase, [switch]$AllowFail, [string]$WorkDir = '') {
    $code = Invoke-Native -Exe $Exe -ArgList $ArgList -LogBase $LogBase -AllowFail -WorkDir $WorkDir
    Say "$(Split-Path -Leaf $Exe) $($ArgList -join ' ') -> exit $code"
    if ($code -ne 0 -and -not $AllowFail) {
        throw "$(Split-Path -Leaf $Exe) $($ArgList -join ' ') failed with exit $code (see $LogBase.log)"
    }
    return $code
}

function Test-Pin {
    if ($Pin -notmatch '^[0-9a-f]{40}$') { throw "-Pin must be the full 40-hex SHA of F1, got '$Pin'" }
}

function Build-RC([string]$Dir) {
    Run-Native 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench') (Join-Path $Dir 'build') | Out-Null
    foreach ($b in @($Viewer, $Bench)) { if (-not (Test-Path $b)) { throw "missing $b after build" } }
}

function Verify-Freeze([string]$Dir, [string]$St) {
    # The checks run in the binary just built from HEAD; it also compares its
    # own compiled constants with freeze.json.
    $code = Run-Native $Bench @('freeze', 'verify', '--pin', $Pin, '--stage', $St, '--meta-out', (Join-Path $Dir 'freeze-meta.json')) (Join-Path $Dir "freeze-verify-$St") -AllowFail
    Get-Content (Join-Path $Dir "freeze-verify-$St.out") | ForEach-Object { Say "  $_" }
    if ($code -ne 0) { throw "freeze verify ($St) failed: exit $code" }
}

function Get-Json([string]$Path) { Get-Content -Raw -Encoding UTF8 $Path | ConvertFrom-Json }
function Set-Json([string]$Path, $Value) {
    [System.IO.File]::WriteAllText($Path, ($Value | ConvertTo-Json -Depth 12), $Utf8)
}

Test-Pin
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$head = (& git rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'git rev-parse HEAD failed' }

switch ($Step) {
    'verify' {
        $Dir = Join-Path $Root "target\exp-047\freeze-verify\$stamp"
        New-Item -ItemType Directory -Force $Dir | Out-Null
        $script:Log = Join-Path $Dir 'qualify-4a.log'
        $st = $Stage
        if ($st -eq 'auto') { $st = if (Test-Path (Join-Path $Inputs 'receipt.json')) { 'confirm' } else { 'records' } }
        Build-RC $Dir
        Verify-Freeze $Dir $st
        Say "freeze verify ($st) PASS at HEAD $head against pin $Pin"
    }

    'confirm-records' {
        # Protocol "Freeze" step 2: three 10-minute live edited records with
        # the F1 build. Only the .cosmosrp files, their SHA-256 values and
        # provenance are kept; no seek and no analyzer runs, and the
        # recording runs' frame data is deleted without being read (only
        # each run's end_digests entry is extracted, for V3).
        $Dir = Join-Path $Root "target\exp-047\confirm-records\$stamp"
        New-Item -ItemType Directory -Force $Dir | Out-Null
        $script:Log = Join-Path $Dir 'qualify-4a.log'
        if (Test-Path $Inputs) { throw "$Inputs exists; confirmation records are generated once" }
        Build-RC $Dir
        Verify-Freeze $Dir 'records'
        New-Item -ItemType Directory -Force $Inputs | Out-Null
        $started = Get-Date -Format o
        foreach ($n in $Scales) {
            $base = Join-Path $Dir "record-$n"
            $code = Run-Native $Viewer @('--tracers', "$n", '--qualify', 'edited', '--warmup-seconds', '0',
                '--trial-seconds', "$RecordSeconds", '--qualify-out', "$base.json") $base -AllowFail
            if ($code -ne 0 -or -not (Test-Path "$base.cosmosrp") -or -not (Test-Path "$base.json")) {
                throw "recording N=$n failed (exit $code)"
            }
            $name = "record-long-$n.cosmosrp"
            Run-Native $Bench @('freeze', 'live', '--trial', "$base.json", '--out', (Join-Path $Inputs "$name.live.json")) "$base.live" | Out-Null
            Remove-Item "$base.json" -Force
            Get-ChildItem -Path $Dir -Filter "record-$n.*.csv" | Remove-Item -Force
            Copy-Item "$base.cosmosrp" (Join-Path $Inputs $name)
            Say "record N=$n -> $Inputs\$name (frame data deleted unread)"
        }
        Run-Native $Bench @('freeze', 'receipt', '--pin', $Pin, '--binaries', "$Viewer,$Bench", '--started', $started) (Join-Path $Dir 'receipt') | Out-Null
        Say "receipt written: $Inputs\receipt.json. Commit $Inputs\ alone as F2 (its diff from F1 must touch nothing else)."
    }

    'confirm' {
        $Run = Join-Path $Root ("target\exp-047\stage2\{0}-{1}" -f $head.Substring(0, 12), $stamp)
        if (Test-Path $Run) { throw "$Run exists" }
        New-Item -ItemType Directory -Force $Run | Out-Null
        $script:Log = Join-Path $Run 'qualify-4a.log'
        $steps = [ordered]@{}
        Build-RC $Run
        Verify-Freeze $Run 'confirm'
        $fm = Get-Json (Join-Path $Run 'freeze-meta.json')
        $man = Get-Json $Freeze
        $rcpt = Get-Json (Join-Path $Inputs 'receipt.json')

        # Input hashes for the per-trial checks, and live digests for V3.
        $sums = [ordered]@{}
        $live = [ordered]@{}
        foreach ($r in $man.inputs.reused_milestone3_regression.records) {
            $sums[$r.path] = $r.sha256
            $live[(Split-Path -Leaf $r.path)] = $r.live_digest
        }
        foreach ($p in $rcpt.files.PSObject.Properties) {
            $sums["research/archive/EXP-047/inputs/$($p.Name)"] = $p.Value.sha256
            $live[$p.Name] = $p.Value.live_digest
        }
        Set-Json (Join-Path $Run 'input-sums.json') $sums
        Set-Json (Join-Path $Run 'live-digests.json') $live

        # V1-V8 at the release candidate (a V failure stops the run).
        $env:COSMOS_REQUIRE_GPU = '1'
        $recs = @($man.inputs.reused_milestone3_regression.records | ForEach-Object { $_.path }) +
            @($Scales | ForEach-Object { "research/archive/EXP-047/inputs/record-long-$_.cosmosrp" })
        $steps.v6_v8 = Run-Native 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-gpu', '--test', 'replay_modes') (Join-Path $Run 'verify\replay_modes')
        $steps.core = Run-Native 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-core') (Join-Path $Run 'verify\core')
        $steps.v1_v3 = Run-Native $Bench @('seek-verify', '--cands', $RC, '--twins', '--records', ($recs -join ','),
            '--live-digests', (Join-Path $Run 'live-digests.json'), '--require-live', '--out', (Join-Path $Run 'verify\verify.json')) (Join-Path $Run 'verify\seek-verify')

        # The release candidate: every Milestone 3 workload on the reused
        # archived records and the new seek workloads (seek-long, seek-cold,
        # seek-evict on the confirmation records; seek-compare2 on the
        # archived ones), five trials each, interleaved by round, with A0.
        $q = Join-Path $PSScriptRoot 'qualify.ps1'
        $rcArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $q, '-OutDir', (Join-Path $Run 'rc'),
            '-Workloads', 'live,playback,compare1,compare2,edited,seek,stress100,stress300,seek-long,seek-cold,seek-compare2,seek-evict',
            '-Trials', '5', '-SeekCandidates', $RC, '-RecordDir', 'research\archive\EXP-045\inputs', '-LongRecordDir', $Inputs,
            '-LoadGate', '-InputSums', (Join-Path $Run 'input-sums.json'), '-FreezeMeta', (Join-Path $Run 'freeze-meta.json'),
            '-NoBuild', '-Strict')
        $steps.rc = Run-Native (Get-WindowsPowerShell) $rcArgs (Join-Path $Run 'rc-runner')

        # Same-day incumbent control: e10a02c exported (not checked out) and
        # built --locked in its own target directory; its viewer runs the
        # seek workload, three trials per scale, on the identical archived
        # records and on the confirmation records; the frozen 4A analyzer
        # scores it (historical estimator only).
        $inc = Join-Path $Root 'target\exp-047\incumbent'
        if (Test-Path (Join-Path $inc 'src')) { Remove-Item -Recurse -Force (Join-Path $inc 'src') }
        New-Item -ItemType Directory -Force (Join-Path $inc 'src') | Out-Null
        $tar = Join-Path $inc 'src.tar'
        Run-Native 'git' @('archive', '--format=tar', '-o', $tar, $Incumbent) (Join-Path $Run 'incumbent\archive') | Out-Null
        Run-Native (Get-SystemTar) @('-xf', $tar, '-C', (Join-Path $inc 'src')) (Join-Path $Run 'incumbent\untar') | Out-Null
        # Built from inside the export so its own rust-toolchain.toml and
        # .cargo/config.toml apply.
        Run-Native 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer',
            '--target-dir', (Join-Path $inc 'target')) (Join-Path $Run 'incumbent\build') -WorkDir (Join-Path $inc 'src') | Out-Null
        $incViewer = Join-Path $inc 'target\release\cosmos-viewer.exe'
        $control = [ordered]@{ incumbent = $Incumbent; viewer = $incViewer
            viewer_sha256 = (Get-FileHash $incViewer -Algorithm SHA256).Hash.ToLower()
            note = 'Control, not a re-qualification: incumbent viewer, frozen 4A analyzer, historical estimator only.' }
        $cm = [ordered]@{}
        foreach ($p in $fm.PSObject.Properties) { $cm[$p.Name] = $p.Value }
        $cm.control = $control
        Set-Json (Join-Path $Run 'control-meta.json') $cm
        foreach ($set in @(@{ name = 'archived'; dir = 'research\archive\EXP-045\inputs'; pattern = '' },
                @{ name = 'confirmation'; dir = $Inputs; pattern = 'record-long-{0}.cosmosrp' })) {
            $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $q, '-OutDir', (Join-Path $Run "control-$($set.name)"),
                '-Workloads', 'seek', '-Trials', '3', '-SkipAccuracy', '-RecordDir', $set.dir, '-Viewer', $incViewer, '-Bench', $Bench,
                '-NoBuild', '-LoadGate', '-InputSums', (Join-Path $Run 'input-sums.json'), '-FreezeMeta', (Join-Path $Run 'control-meta.json'), '-Strict')
            if ($set.pattern) { $a += @('-RecordName', $set.pattern) }
            $steps["control_$($set.name)"] = Run-Native (Get-WindowsPowerShell) $a (Join-Path $Run "control-$($set.name)-runner")
        }

        # Scoring under the frozen rules.
        Set-Json (Join-Path $Run 'steps.json') $steps
        Run-Native 'python' @('-I', (Join-Path $PSScriptRoot 'exp047_stage2_decide.py'), '--run', $Run, '--pin', $Pin) (Join-Path $Run 'decide') | Out-Null
        Get-ChildItem -Path $Run -Recurse -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | ForEach-Object {
            "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.FullName.Substring($Run.Length + 1).Replace('\', '/'))"
        } | Set-Content -Path (Join-Path $Run 'SHA256SUMS.txt') -Encoding UTF8
        Say "Stage 2 done: $Run (decision in decision.md)"
    }
}
exit 0
