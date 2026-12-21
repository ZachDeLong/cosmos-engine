# EXP-050 registered validation run (docs/validation/phase-wrap-guard-protocol.md).
#
#   pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\exp050-run.ps1
#
# Builds the candidate (release), the validation-only builds of the viewer
# and the bench, the cross-build comparator (c29f913 plus the dump harness
# only) and the KN negative-control tree (the comparator plus one changed
# constant in wh_polar). Then runs the production-exclusion probes, K, G1,
# G2, B1/B3, B2, B4, P1 and P2 (with the pre-declared escalation), and the
# check. Every native command goes through Invoke-Native and every exit code
# is kept in steps.json. A stage does not start once the registered 3.5 h
# GPU ceiling has passed since the GPU claim. Needs a clean tracked tree.
#
# Harness-failure rerun (protocol section 5): -Only names the stages to run
# again, -Base the run whose other stages stand, -GpuMinutesUsed the GPU time
# already spent against the same ceiling.

param([string]$Comparator = 'c29f913', [string[]]$Only = @(), [string]$Base = '', [double]$GpuMinutesUsed = 0)
function Want([string]$Stage) { return ($Only.Count -eq 0) -or ($Only -contains $Stage) }

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
[System.IO.Directory]::SetCurrentDirectory($Root)
Import-Module (Join-Path $PSScriptRoot 'exp047-native.psm1') -Force
$Utf8 = New-Object System.Text.UTF8Encoding($false)
$CeilingMin = 210

$head = (& git rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'git rev-parse failed' }
if (& git status --porcelain --untracked-files=no) { throw 'tracked files are modified; commit first' }
$Comparator = (& git rev-parse $Comparator).Trim()
$Run = Join-Path $Root ("target\exp-050\run\{0}-{1}" -f $head.Substring(0, 12), (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $Run | Out-Null
if ($Only.Count -gt 0) {
    if (-not $Base -or -not (Test-Path (Join-Path $Base 'steps.json'))) { throw 'a rerun needs -Base with the earlier run' }
    $Base = (Resolve-Path $Base).Path
    [System.IO.File]::WriteAllText((Join-Path $Run 'rerun.json'), ([ordered]@{ base = $Base; stages = $Only; gpu_minutes_before = $GpuMinutesUsed } | ConvertTo-Json), $Utf8)
}
$Log = Join-Path $Run 'run.log'
function Say([string]$m) { $l = "$(Get-Date -Format o)  $m"; Write-Host $l; Add-Content -Path $Log -Value $l -Encoding UTF8 }
$steps = [ordered]@{}
function Save-Steps { [System.IO.File]::WriteAllText((Join-Path $Run 'steps.json'), ($steps | ConvertTo-Json -Depth 4), $Utf8) }
function Step([string]$Name, [string]$Exe, [string[]]$A, [string]$WorkDir = '') {
    $c = Invoke-Native -Exe $Exe -ArgList $A -LogBase (Join-Path $Run "logs\$Name") -AllowFail -WorkDir $WorkDir
    Say "$Name : $(Split-Path -Leaf $Exe) $($A -join ' ') -> exit $c"
    $steps[$Name] = $c
    Save-Steps
    return $c
}
$GpuStart = $null
function Gate([string]$Stage) {
    if ($GpuStart -and (((Get-Date) - $GpuStart).TotalMinutes + $GpuMinutesUsed) -ge $CeilingMin) {
        Say "GPU ceiling of 3.5 h reached before $Stage; stopping for review"
        $steps['ceiling_reached_before'] = $Stage
        Save-Steps
        exit 2
    }
    Say "stage $Stage"
}

Say "EXP-050 run at HEAD $head, comparator $Comparator, shell $($PSVersionTable.PSEdition) $($PSVersionTable.PSVersion)"
$env:COSMOS_REQUIRE_GPU = '1'
Remove-Item Env:CUBECL_DEBUG_LOG -ErrorAction SilentlyContinue

# ---------------------------------------------------------------- builds
$FixedBench = Join-Path $Root 'target\release\cosmos-bench.exe'
$FixedViewer = Join-Path $Root 'target\release\cosmos-viewer.exe'
$ValDir = Join-Path $Root 'target\exp-050\build-validation'
$ValBench = Join-Path $ValDir 'release\cosmos-bench.exe'
$ValViewer = Join-Path $ValDir 'release\cosmos-viewer.exe'
if ((Step 'build_fixed' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench')) -ne 0) { throw 'fixed build' }
if ((Step 'build_validation' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench',
            '--features', 'cosmos-viewer/validation cosmos-bench/validation', '--target-dir', $ValDir)) -ne 0) { throw 'validation build' }

function Hash-Tree([string]$Dir) {
    $h = @{}
    Get-ChildItem -Path $Dir -Recurse -File | ForEach-Object {
        $h[$_.FullName.Substring($Dir.Length + 1).Replace('\', '/')] = (Get-FileHash $_.FullName -Algorithm SHA256).Hash
    }
    return $h
}

# Export c29f913, apply the dump harness (and for KN one changed constant),
# and check that exactly the expected files changed.
function New-PatchedTree([string]$Name, [bool]$Kn) {
    $dir = Join-Path $Root "target\exp-050\$Name"
    $src = Join-Path $dir 'src'
    if (Test-Path $src) { Remove-Item -Recurse -Force $src }
    New-Item -ItemType Directory -Force $src | Out-Null
    $tar = Join-Path $dir 'src.tar'
    if ((Step "${Name}_archive" 'git' @('archive', '--format=tar', '-o', $tar, $Comparator)) -ne 0) { throw 'git archive' }
    if ((Step "${Name}_untar" (Get-SystemTar) @('-xf', $tar, '-C', $src)) -ne 0) { throw 'tar' }
    $before = Hash-Tree $src
    $main = Join-Path $src 'crates\cosmos-bench\src\main.rs'
    $m = [System.IO.File]::ReadAllText($main)
    $m2 = [regex]::Replace($m, '(?m)^mod svg;(\r?\n)', 'mod svg;$1mod wrapcmp;$1', 1)
    $m2 = [regex]::Replace($m2, '(?m)^(\s*)Some\("seek-stage0"\) => seek_stage0::run\(&args\[1\.\.\]\),(\r?\n)',
        '$1Some("seek-stage0") => seek_stage0::run(&args[1..]),$2$1Some("wrapcmp") => wrapcmp::run(&args[1..]),$2', 1)
    [System.IO.File]::WriteAllText($main, $m2, $Utf8)
    Copy-Item (Join-Path $Root 'crates\cosmos-bench\src\wrapcmp.rs') (Join-Path $src 'crates\cosmos-bench\src\wrapcmp.rs')
    $want = 'crates/cosmos-bench/src/main.rs,crates/cosmos-bench/src/wrapcmp.rs'
    if ($Kn) {
        $wh = Join-Path $src 'crates\cosmos-gpu\src\wh.rs'
        $w = [System.IO.File]::ReadAllText($wh)
        $old = 'let mut hk = 0.5f32 * dt / vc;'
        if (([regex]::Matches($w, [regex]::Escape($old))).Count -ne 1) { throw 'KN patch target not unique' }
        [System.IO.File]::WriteAllText($wh, $w.Replace($old, 'let mut hk = 0.25f32 * dt / vc;'), $Utf8)
        $want = 'crates/cosmos-bench/src/main.rs,crates/cosmos-bench/src/wrapcmp.rs,crates/cosmos-gpu/src/wh.rs'
    }
    $after = Hash-Tree $src
    $changed = @($after.Keys | Where-Object { -not $before.ContainsKey($_) -or $before[$_] -ne $after[$_] } | Sort-Object)
    $removed = @($before.Keys | Where-Object { -not $after.ContainsKey($_) })
    $ok = ($removed.Count -eq 0) -and (($changed -join ',') -eq $want)
    $rec = Join-Path $Run $Name
    New-Item -ItemType Directory -Force $rec | Out-Null
    [System.IO.File]::WriteAllText((Join-Path $rec 'main.rs.orig'), $m, $Utf8)
    [System.IO.File]::WriteAllText((Join-Path $rec 'main.rs.patched'), $m2, $Utf8)
    Copy-Item (Join-Path $src 'crates\cosmos-bench\src\wrapcmp.rs') (Join-Path $rec 'wrapcmp.rs')
    Invoke-Native 'git' @('diff', '--no-index', (Join-Path $rec 'main.rs.orig'), (Join-Path $rec 'main.rs.patched')) (Join-Path $rec 'main-diff') -AllowFail | Out-Null
    $pc = [ordered]@{ base = $Comparator; changed = $changed; removed = $removed; files_in_tree = $after.Count
        expected_changes = $want; patch_ok = $ok
        wrapcmp_sha256 = (Get-FileHash (Join-Path $src 'crates\cosmos-bench\src\wrapcmp.rs')).Hash.ToLower() }
    [System.IO.File]::WriteAllText((Join-Path $rec 'patch-check.json'), ($pc | ConvertTo-Json -Depth 4), $Utf8)
    $steps["${Name}_patch_check"] = if ($ok) { 0 } else { 1 }
    Save-Steps
    if (-not $ok) { throw "$Name patch check failed: $($changed -join ',')" }
    return $src
}
$CmpSrc = New-PatchedTree 'comparator' $false
$CmpTarget = Join-Path $Root 'target\exp-050\comparator\target'
if ((Step 'build_comparator' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench', '--target-dir', $CmpTarget) $CmpSrc) -ne 0) { throw 'comparator build' }
$CmpBench = Join-Path $CmpTarget 'release\cosmos-bench.exe'
$CmpViewer = Join-Path $CmpTarget 'release\cosmos-viewer.exe'
$KnSrc = New-PatchedTree 'kn' $true
$KnTarget = Join-Path $Root 'target\exp-050\kn\target'
if ((Step 'build_kn' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-bench', '--target-dir', $KnTarget) $KnSrc) -ne 0) { throw 'KN build' }
$KnBench = Join-Path $KnTarget 'release\cosmos-bench.exe'
$bins = [ordered]@{}
foreach ($b in @($FixedBench, $FixedViewer, $ValBench, $ValViewer, $CmpBench, $CmpViewer, $KnBench)) { $bins[$b] = (Get-FileHash $b -Algorithm SHA256).Hash.ToLower() }
[System.IO.File]::WriteAllText((Join-Path $Run 'binaries.json'), ($bins | ConvertTo-Json), $Utf8)

# ------------------------------------------- production exclusion (3.3)
# Inverted feature probes on cosmos-core and cosmos-gpu: the release viewer
# and bench must not show the feature; the validation trees must (control).
$probe = [ordered]@{}
foreach ($pkg in @('cosmos-viewer', 'cosmos-bench')) {
    foreach ($dep in @('cosmos-core', 'cosmos-gpu')) {
        $rel = "tree-$pkg-$dep"
        $val = "tree-$pkg-$dep-validation"
        $c1 = Invoke-Native 'cargo' @('tree', '--locked', '-p', $pkg, '-e', 'features', '-i', $dep) (Join-Path $Run "logs\$rel") -AllowFail
        $c2 = Invoke-Native 'cargo' @('tree', '--locked', '-p', $pkg, '-e', 'features', '--features', "$pkg/validation", '-i', $dep) (Join-Path $Run "logs\$val") -AllowFail
        $feat = "$dep feature `"validation`""
        $probe["$pkg/$dep"] = [ordered]@{
            release_exit = $c1; validation_exit = $c2
            release_has_feature = (Get-Content -Raw (Join-Path $Run "logs\$rel.out")).Contains($feat)
            validation_has_feature = (Get-Content -Raw (Join-Path $Run "logs\$val.out")).Contains($feat)
        }
    }
}
[System.IO.File]::WriteAllText((Join-Path $Run 'feature-probes.json'), ($probe | ConvertTo-Json -Depth 4), $Utf8)
$probeCtl = @($probe.Values | Where-Object { $_.release_exit -ne 0 -or $_.validation_exit -ne 0 -or -not $_.validation_has_feature }).Count -eq 0
$probeClean = @($probe.Values | Where-Object { $_.release_has_feature }).Count -eq 0
$steps['feature_probe_control'] = if ($probeCtl) { 0 } else { 1 }
$steps['feature_exclusion'] = if ($probeClean) { 0 } else { 1 }
Step 'binary_scan' 'python' @('-I', (Join-Path $PSScriptRoot 'exp050_kernels.py'), 'scan', '--release', $FixedViewer, $FixedBench,
    '--validation', $ValViewer, $ValBench, '--out', (Join-Path $Run 'binary-scan.json')) | Out-Null
Say "feature probes: control $probeCtl, release clean $probeClean"

# K1 (no GPU): source identity of every kernel against c29f913; KN must fail.
New-Item -ItemType Directory -Force (Join-Path $Run 'k') | Out-Null
$K = Join-Path $PSScriptRoot 'exp050_kernels.py'
Step 'k1' 'python' @('-I', $K, 'k1', '--tree', $Root, '--base', $Comparator, '--out', (Join-Path $Run 'k\k1.json')) | Out-Null
Step 'k1_kn' 'python' @('-I', $K, 'k1', '--tree', $KnSrc, '--base', $Comparator, '--out', (Join-Path $Run 'k\k1-kn.json')) | Out-Null

# ------------------------------------------------------------ GPU stages
$GpuStart = Get-Date
Say 'GPU claimed (ceiling 3.5 h from here)'

if (Want 'K') {
    Gate 'K'
    function K2([string]$Name, [string]$Exe, [string[]]$Extra) {
        $logf = Join-Path $Run "k\$Name.cubecl.log"
        if (Test-Path $logf) { Remove-Item $logf }
        $env:CUBECL_DEBUG_LOG = $logf
        try { Step $Name $Exe (@('wrapcmp', 'k2', '--out', (Join-Path $Run "k\$Name.json")) + $Extra) | Out-Null }
        finally { Remove-Item Env:CUBECL_DEBUG_LOG -ErrorAction SilentlyContinue }
    }
    K2 'k2_candidate' $FixedBench @()
    K2 'k2_comparator' $CmpBench @()
    K2 'k2_refusal' $FixedBench @('--refusals')
    K2 'k2_kn' $KnBench @()
    Step 'k2_compare' 'python' @('-I', $K, 'k2', '--a', (Join-Path $Run 'k\k2_candidate.cubecl.log'), '--b', (Join-Path $Run 'k\k2_comparator.cubecl.log'), '--out', (Join-Path $Run 'k\k2.json')) | Out-Null
    Step 'k2_compare_kn' 'python' @('-I', $K, 'k2', '--a', (Join-Path $Run 'k\k2_kn.cubecl.log'), '--b', (Join-Path $Run 'k\k2_comparator.cubecl.log'), '--out', (Join-Path $Run 'k\k2-kn.json')) | Out-Null
}

if (Want 'G1') {
    Gate 'G1'
    Step 'g1_core' 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-core') | Out-Null
    Step 'g1_gpu' 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-gpu', '--test', 'limit_guards') | Out-Null
    Step 'gn_candidate' $FixedBench @('wrapcmp', 'gn', '--out', (Join-Path $Run 'g1\gn-candidate.json')) | Out-Null
    Step 'gn_comparator' $CmpBench @('wrapcmp', 'gn', '--out', (Join-Path $Run 'g1\gn-comparator.json')) | Out-Null
}

if (Want 'G2') {
    Gate 'G2'
    $Lim = '100003'
    $G2 = Join-Path $Run 'g2'
    New-Item -ItemType Directory -Force $G2 | Out-Null
    $modes = @(@('incumbent', 'incumbent'), @('A2', 'A2'), @('D', 'D'), @('F', 'F'), @('A2,A,B,D,F', 'qualified'))
    $live = [ordered]@{}
    foreach ($n in @('10000', '1000000')) {
        $spacing = if ($n -eq '10000') { 600 } else { 4000 }
        foreach ($sp in @(@('300', 9000), @('100', 16000))) {
            $speed = $sp[0]; $frames = $sp[1]
            $rec = Join-Path $G2 "rec-$n-$speed.cosmosrp"
            $a = @('--tracers', $n, '--validation-limit', $Lim, '--speed', $speed, '--frames', "$frames",
                '--script-edit', "$($frames - 200):2e-5", '--export-report', (Join-Path $G2 "report-$n-$speed.json"), '--save-on-exit', $rec)
            Step "g2_${n}_live$speed" $ValViewer $a | Out-Null
            if ($speed -eq '300') {
                # A screenshot ends the viewer once taken: its own run (D6).
                Step "g2_${n}_screenshot" $ValViewer @('--tracers', $n, '--validation-limit', $Lim, '--speed', $speed,
                    '--frames', "$frames", '--screenshot', (Join-Path $G2 "limit-$n.png"), '--after', "$($frames - 100)") | Out-Null
            }
            $txt = Get-Content -Raw (Join-Path $Run "logs\g2_${n}_live$speed.log")
            $mm = [regex]::Match($txt, 'final state digest (0x[0-9a-f]+) at tick (\d+)')
            if ($mm.Success) { $live[(Split-Path -Leaf $rec)] = $mm.Groups[1].Value }
            if (Test-Path $rec) {
                foreach ($mo in $modes) {
                    Step "g2_${n}_${speed}_reopen_$($mo[1])" $FixedViewer @('--replay', $rec, '--seek-candidates', $mo[0], '--speed', '300',
                        '--frames', '2000000', '--until-finished') | Out-Null
                }
                Step "g2_${n}_${speed}_reopen_validation" $ValViewer @('--validation-limit', $Lim, '--replay', $rec, '--speed', '300',
                    '--frames', '2000000', '--until-finished') | Out-Null
            }
        }
        $rec = Join-Path $G2 "rec-$n-300.cosmosrp"
        if (Test-Path $rec) {
            $s = $spacing
            Step "g2_${n}_seeks" $FixedViewer @('--replay', $rec, '--paused', '--frames', "$(4 * $s + 400)",
                '--script-seek', "10:$Lim", '--script-seek', "$($s):50000", '--script-seek', "$(2 * $s):0",
                '--script-seek', "$(3 * $s):$Lim", '--expect-tick', $Lim) | Out-Null
            Step "g2_${n}_cancel" $FixedViewer @('--replay', $rec, '--paused', '--frames', "$($s + 400)",
                '--script-seek', "10:$Lim", '--script-cancel', '11', '--script-seek', "200:$Lim", '--expect-tick', $Lim) | Out-Null
            Step "g2_${n}_compare" $FixedViewer @('--replay', $rec, '--compare-unedited', '--speed', '300', '--frames', '2000000', '--until-finished') | Out-Null
        }
        Step "g2_${n}_unrecorded" $ValViewer @('--tracers', $n, '--kernel', 'baseline', '--validation-limit', $Lim, '--speed', '300',
            '--frames', '9000', '--export-report', (Join-Path $G2 "report-$n-unrecorded.json"), '--save-on-exit', (Join-Path $G2 "unrecorded-$n.cosmosrp")) | Out-Null
        # Records longer than the limit (D7): the saved G2 record at a limit one
        # tick lower, and an ordinary M3 record at a limit below its end.
        $m3 = "research\archive\EXP-045\inputs\record-$n.cosmosrp"
        foreach ($ol in @(@('g2rec', $rec, "$([int]$Lim - 1)"), @('m3', $m3, '1000'))) {
            Step "g2_${n}_overlong_$($ol[0])_validation" $ValViewer @('--validation-limit', $ol[2], '--replay', $ol[1], '--frames', '5') | Out-Null
            Step "g2_${n}_overlong_$($ol[0])_release" $FixedViewer @('--replay', $ol[1], '--paused', '--frames', '5', '--expect-tick', '0') | Out-Null
        }
    }
    [System.IO.File]::WriteAllText((Join-Path $G2 'live-digests.json'), ($live | ConvertTo-Json), $Utf8)
    $recs = @(Get-ChildItem $G2 -Filter 'rec-*.cosmosrp' | Sort-Object Name | ForEach-Object { $_.FullName })
    if ($recs.Count -gt 0) {
        Step 'g2_seek_verify' $FixedBench @('seek-verify', '--cands', 'A2,A,B,D,F', '--records', ($recs -join ','),
            '--live-digests', (Join-Path $G2 'live-digests.json'), '--require-live', '--out', (Join-Path $G2 'seek-verify.json')) | Out-Null
    }
}

if (Want 'B1B3') {
    Gate 'B1/B3'
    $sets = @(
        @{ name = 'm3'; dir = 'research\archive\EXP-045\inputs'; files = @('record-10000.cosmosrp', 'record-100000.cosmosrp', 'record-1000000.cosmosrp'); live = 'research\archive\EXP-047\stage2\run\live-digests.json' },
        @{ name = 'confirmation'; dir = 'research\archive\EXP-047\inputs'; files = @('record-long-10000.cosmosrp', 'record-long-100000.cosmosrp', 'record-long-1000000.cosmosrp'); live = 'research\archive\EXP-047\stage2\run\live-digests.json' },
        @{ name = 'dev'; dir = 'research\archive\EXP-047\stage0\dev-inputs'; files = @('record-10000.cosmosrp', 'record-100000.cosmosrp', 'record-1000000.cosmosrp'); live = 'research\archive\EXP-047\freeze\dev-live-digests.json' },
        @{ name = 'dev-long'; dir = 'research\archive\EXP-047\stage1\dev-long'; files = @('record-long-10000.cosmosrp', 'record-long-100000.cosmosrp', 'record-long-1000000.cosmosrp'); live = 'research\archive\EXP-047\freeze\dev-live-digests.json' }
    )
    foreach ($s in $sets) {
        $recs = ($s.files | ForEach-Object { Join-Path $s.dir $_ }) -join ','
        Step "records_frozen_$($s.name)" $CmpBench @('wrapcmp', 'records', '--set', $s.name, '--records', $recs, '--live-digests', $s.live, '--out', (Join-Path $Run 'records\frozen')) | Out-Null
        Step "records_fixed_$($s.name)" $FixedBench @('wrapcmp', 'records', '--set', $s.name, '--records', $recs, '--live-digests', $s.live, '--out', (Join-Path $Run 'records\fixed'), '--expect', (Join-Path $Run 'records\frozen')) | Out-Null
    }
}

if (Want 'B2') {
    Gate 'B2'
    Step 'b2_accuracy' $FixedBench @('qualify', 'accuracy', '--out', (Join-Path $Run 'b2\accuracy')) | Out-Null
}

if (Want 'B4') {
    Gate 'B4'
    $s2 = @('research\archive\EXP-045\inputs\record-10000.cosmosrp', 'research\archive\EXP-045\inputs\record-100000.cosmosrp',
        'research\archive\EXP-045\inputs\record-1000000.cosmosrp', 'research\archive\EXP-047\inputs\record-long-10000.cosmosrp',
        'research\archive\EXP-047\inputs\record-long-100000.cosmosrp', 'research\archive\EXP-047\inputs\record-long-1000000.cosmosrp') -join ','
    Step 'b4_seek_verify' $FixedBench @('seek-verify', '--cands', 'A2,A,B,D,F', '--twins', '--records', $s2,
        '--live-digests', 'research\archive\EXP-047\stage2\run\live-digests.json', '--require-live', '--out', (Join-Path $Run 'b4\verify.json')) | Out-Null
    Step 'b4_replay_modes' 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-gpu', '--test', 'replay_modes') | Out-Null
    Step 'b4_core' 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-core') | Out-Null
}

if (Want 'P1') {
    Gate 'P1'
    New-Item -ItemType Directory -Force (Join-Path $Run 'p1') | Out-Null
    for ($r = 1; $r -le 10; $r++) {
        $order = if ($r % 2 -eq 1) { @('fixed', 'frozen') } else { @('frozen', 'fixed') }
        foreach ($b in $order) {
            $exe = if ($b -eq 'fixed') { $FixedBench } else { $CmpBench }
            Step "p1_${b}_r$r" $exe @('wrapcmp', 'time', '--repeats', '3', '--out', (Join-Path $Run "p1\$b-r$r.json")) | Out-Null
        }
    }
}

if (Want 'P2') {
    Gate 'P2'
    $q = Join-Path $PSScriptRoot 'qualify.ps1'
    $ps = Get-WindowsPowerShell
    function P2-Round([int]$k, [string[]]$Cells) {
        $order = if ($k % 2 -eq 1) { @('fixed', 'frozen') } else { @('frozen', 'fixed') }
        foreach ($b in $order) {
            $viewer = if ($b -eq 'fixed') { $FixedViewer } else { $CmpViewer }
            foreach ($scale in @('10000', '1000000')) {
                $w = @($Cells | Where-Object { $_.StartsWith("${scale}:") } | ForEach-Object { $_.Split(':')[1] })
                if ($w.Count -eq 0) { continue }
                $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $q, '-OutDir', (Join-Path $Run "p2\$b\r$k-$scale"),
                    '-Scales', $scale, '-Workloads', ($w -join ','), '-Trials', '1', '-SkipAccuracy', '-RecordDir', 'research\archive\EXP-045\inputs',
                    '-LongRecordDir', 'research\archive\EXP-047\inputs', '-Viewer', $viewer, '-Bench', $FixedBench, '-NoBuild', '-LoadGate', '-Strict')
                Step "p2_${b}_r${k}_$scale" $ps $a | Out-Null
            }
        }
    }
    $all = @('10000:seek', '1000000:live', '1000000:stress300', '1000000:seek-long', '1000000:seek-compare2')
    for ($k = 1; $k -le 3; $k++) { Gate "P2 round $k"; P2-Round $k $all }
    $esc = Invoke-Native 'python' @('-I', (Join-Path $PSScriptRoot 'exp050_check.py'), '--run', $Run, '--p2-escalation') (Join-Path $Run 'logs\p2-escalation') -AllowFail
    $cells = @((Get-Content -Raw (Join-Path $Run 'logs\p2-escalation.out')).Trim().Split(' ', [System.StringSplitOptions]::RemoveEmptyEntries))
    [System.IO.File]::WriteAllText((Join-Path $Run 'p2\escalated.json'), (ConvertTo-Json @($cells)), $Utf8)
    Say "P2 escalation (exit $esc): $($cells -join ', ')"
    if ($cells.Count -gt 0) { for ($k = 4; $k -le 8; $k++) { Gate "P2 escalation round $k"; P2-Round $k $cells } }
}

Say "GPU released after $([math]::Round(((Get-Date) - $GpuStart).TotalMinutes, 1)) min"
$steps['gpu_minutes'] = [math]::Round(((Get-Date) - $GpuStart).TotalMinutes, 1)
Save-Steps

# ------------------------------------------------------------------ check
$checkArgs = @('-I', (Join-Path $PSScriptRoot 'exp050_check.py'), '--run', $Run)
if ($Only.Count -gt 0) { $checkArgs += @('--base', $Base) }
Step 'check' 'python' $checkArgs | Out-Null
Say "EXP-050 run done: $Run"
exit 0
