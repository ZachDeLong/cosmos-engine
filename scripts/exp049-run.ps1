# EXP-049 registered validation run (docs/validation/phase-wrap-fix-registration.md).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\exp049-run.ps1
#
# Builds the fixed tree (plain and with the `validation` feature) and the
# cross-build comparator (c29f913 plus the dump harness only, A4), then runs
# the registered stages in order: G1, negative controls and R, B1/B3, B2,
# B4, P1, P2 (with the pre-declared escalation), and the check. Every native
# command goes through Invoke-Native; every exit code is kept in steps.json.
# A stage does not start once 4 h of GPU time have passed since the GPU
# claim (the registered ceiling). Needs a clean tracked tree.
#
# Harness-failure rerun (registration section 3; deviations D1-D4 in
# docs/validation/phase-wrap-fix-deviations.md): -Only names the stages to
# run again (G1, B1B3, P1), -Base the run whose other stages stand, and
# -GpuMinutesUsed the GPU time that run already spent, which counts against
# the same 4 h ceiling. Builds, the comparator and its patch check always run.

param([string]$Comparator = 'c29f913', [string[]]$Only = @(), [string]$Base = '', [double]$GpuMinutesUsed = 0)
function Want([string]$Stage) { return ($Only.Count -eq 0) -or ($Only -contains $Stage) }

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
[System.IO.Directory]::SetCurrentDirectory($Root)
Import-Module (Join-Path $PSScriptRoot 'exp047-native.psm1') -Force
$Utf8 = New-Object System.Text.UTF8Encoding($false)

$head = (& git rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0) { throw 'git rev-parse failed' }
if (& git status --porcelain --untracked-files=no) { throw 'tracked files are modified; commit first' }
$Comparator = (& git rev-parse $Comparator).Trim()
$Run = Join-Path $Root ("target\exp-049\run\{0}-{1}" -f $head.Substring(0, 12), (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $Run | Out-Null
if ($Only.Count -gt 0) {
    if (-not $Base -or -not (Test-Path (Join-Path $Base 'steps.json'))) { throw 'a rerun needs -Base with the earlier run' }
    $Base = (Resolve-Path $Base).Path
    [System.IO.File]::WriteAllText((Join-Path $Run 'rerun.json'), ([ordered]@{ base = $Base; stages = $Only; gpu_minutes_before = $GpuMinutesUsed } | ConvertTo-Json), (New-Object System.Text.UTF8Encoding($false)))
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
    if ($GpuStart -and (((Get-Date) - $GpuStart).TotalMinutes + $GpuMinutesUsed) -ge 240) {
        Say "GPU ceiling of 4 h reached before $Stage; stopping for review"
        $steps['ceiling_reached_before'] = $Stage
        Save-Steps
        exit 2
    }
    Say "stage $Stage"
}

Say "EXP-049 run at HEAD $head, comparator $Comparator, shell $($PSVersionTable.PSEdition) $($PSVersionTable.PSVersion)"
$env:COSMOS_REQUIRE_GPU = '1'

# ---------------------------------------------------------------- builds
$FixedBench = Join-Path $Root 'target\release\cosmos-bench.exe'
$FixedViewer = Join-Path $Root 'target\release\cosmos-viewer.exe'
$ValDir = Join-Path $Root 'target\exp-049\build-validation'
$ValBench = Join-Path $ValDir 'release\cosmos-bench.exe'
if ((Step 'build_fixed' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench')) -ne 0) { throw 'fixed build' }
if ((Step 'build_validation' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-bench', '--features', 'validation', '--target-dir', $ValDir)) -ne 0) { throw 'validation build' }

# Comparator: export, record every file's hash, apply the dump harness only.
$Cmp = Join-Path $Root 'target\exp-049\comparator'
if (Test-Path (Join-Path $Cmp 'src')) { Remove-Item -Recurse -Force (Join-Path $Cmp 'src') }
New-Item -ItemType Directory -Force (Join-Path $Cmp 'src') | Out-Null
$tar = Join-Path $Cmp 'src.tar'
if ((Step 'cmp_archive' 'git' @('archive', '--format=tar', '-o', $tar, $Comparator)) -ne 0) { throw 'git archive' }
if ((Step 'cmp_untar' (Get-SystemTar) @('-xf', $tar, '-C', (Join-Path $Cmp 'src'))) -ne 0) { throw 'tar' }
function Hash-Tree([string]$Dir) {
    $h = @{}
    Get-ChildItem -Path $Dir -Recurse -File | ForEach-Object {
        $h[$_.FullName.Substring($Dir.Length + 1).Replace('\', '/')] = (Get-FileHash $_.FullName -Algorithm SHA256).Hash
    }
    return $h
}
$src = Join-Path $Cmp 'src'
$before = Hash-Tree $src
$main = Join-Path $src 'crates\cosmos-bench\src\main.rs'
$m = [System.IO.File]::ReadAllText($main)
$m2 = [regex]::Replace($m, '(?m)^mod svg;(\r?\n)', 'mod svg;$1mod wrapcmp;$1', 1)
$m2 = [regex]::Replace($m2, '(?m)^(\s*)Some\("seek-stage0"\) => seek_stage0::run\(&args\[1\.\.\]\),(\r?\n)',
    '$1Some("seek-stage0") => seek_stage0::run(&args[1..]),$2$1Some("wrapcmp") => wrapcmp::run(&args[1..]),$2', 1)
[System.IO.File]::WriteAllText($main, $m2, $Utf8)
Copy-Item (Join-Path $Root 'crates\cosmos-bench\src\wrapcmp.rs') (Join-Path $src 'crates\cosmos-bench\src\wrapcmp.rs')
$after = Hash-Tree $src
$changed = @($after.Keys | Where-Object { -not $before.ContainsKey($_) -or $before[$_] -ne $after[$_] } | Sort-Object)
$removed = @($before.Keys | Where-Object { -not $after.ContainsKey($_) })
$patchOk = ($removed.Count -eq 0) -and (($changed -join ',') -eq 'crates/cosmos-bench/src/main.rs,crates/cosmos-bench/src/wrapcmp.rs')
$same = (Get-FileHash (Join-Path $Root 'crates\cosmos-bench\src\wrapcmp.rs')).Hash -eq (Get-FileHash (Join-Path $src 'crates\cosmos-bench\src\wrapcmp.rs')).Hash
New-Item -ItemType Directory -Force (Join-Path $Run 'comparator') | Out-Null
[System.IO.File]::WriteAllText((Join-Path $Run 'comparator\main.rs.orig'), $m, $Utf8)
[System.IO.File]::WriteAllText((Join-Path $Run 'comparator\main.rs.patched'), $m2, $Utf8)
Copy-Item (Join-Path $src 'crates\cosmos-bench\src\wrapcmp.rs') (Join-Path $Run 'comparator\wrapcmp.rs')
Invoke-Native 'git' @('diff', '--no-index', '--stat', (Join-Path $Run 'comparator\main.rs.orig'), (Join-Path $Run 'comparator\main.rs.patched')) (Join-Path $Run 'comparator\main-diff-stat') -AllowFail | Out-Null
Invoke-Native 'git' @('diff', '--no-index', (Join-Path $Run 'comparator\main.rs.orig'), (Join-Path $Run 'comparator\main.rs.patched')) (Join-Path $Run 'comparator\main-diff') -AllowFail | Out-Null
$pc = [ordered]@{ comparator = $Comparator; changed = $changed; removed = $removed; files_in_tree = $after.Count
    patch_limited_to_dump_harness = $patchOk; wrapcmp_identical_to_fixed = $same
    wrapcmp_sha256 = (Get-FileHash (Join-Path $src 'crates\cosmos-bench\src\wrapcmp.rs')).Hash.ToLower() }
[System.IO.File]::WriteAllText((Join-Path $Run 'comparator\patch-check.json'), ($pc | ConvertTo-Json -Depth 4), $Utf8)
$steps['comparator_patch_check'] = if ($patchOk -and $same) { 0 } else { 1 }
Save-Steps
if (-not ($patchOk -and $same)) { throw "comparator patch check failed: $($changed -join ',')" }
$CmpTarget = Join-Path $Cmp 'target'
if ((Step 'build_comparator' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench', '--target-dir', $CmpTarget) $src) -ne 0) { throw 'comparator build' }
$CmpBench = Join-Path $CmpTarget 'release\cosmos-bench.exe'
$CmpViewer = Join-Path $CmpTarget 'release\cosmos-viewer.exe'
$bins = [ordered]@{}
foreach ($b in @($FixedBench, $FixedViewer, $ValBench, $CmpBench, $CmpViewer)) { $bins[$b] = (Get-FileHash $b -Algorithm SHA256).Hash.ToLower() }
[System.IO.File]::WriteAllText((Join-Path $Run 'binaries.json'), ($bins | ConvertTo-Json), $Utf8)

# Feature isolation: the viewer never gets `validation`. The probe inverts
# the tree on cosmos-gpu (D1): a root's own features are not edges of the
# plain tree, so the first run's positive probe could not match. The probe
# must find the feature when cosmos-bench enables it and not when it does
# not, or it is a harness failure.
if (Want 'G1') {
    $c1 = Invoke-Native 'cargo' @('tree', '--locked', '-p', 'cosmos-viewer', '-e', 'features') (Join-Path $Run 'logs\tree-viewer') -AllowFail
    $c2 = Invoke-Native 'cargo' @('tree', '--locked', '-p', 'cosmos-viewer', '-e', 'features', '-i', 'cosmos-gpu') (Join-Path $Run 'logs\tree-viewer-gpu') -AllowFail
    $c3 = Invoke-Native 'cargo' @('tree', '--locked', '-p', 'cosmos-bench', '-e', 'features', '--features', 'validation', '-i', 'cosmos-gpu') (Join-Path $Run 'logs\tree-bench-validation-gpu') -AllowFail
    $c4 = Invoke-Native 'cargo' @('tree', '--locked', '-p', 'cosmos-bench', '-e', 'features', '-i', 'cosmos-gpu') (Join-Path $Run 'logs\tree-bench-gpu') -AllowFail
    $vt = Get-Content -Raw (Join-Path $Run 'logs\tree-viewer.out')
    $vg = Get-Content -Raw (Join-Path $Run 'logs\tree-viewer-gpu.out')
    $bv = Get-Content -Raw (Join-Path $Run 'logs\tree-bench-validation-gpu.out')
    $bp = Get-Content -Raw (Join-Path $Run 'logs\tree-bench-gpu.out')
    $feat = 'cosmos-gpu feature "validation"'
    $probeOk = ($c3 -eq 0) -and ($c4 -eq 0) -and $bv.Contains($feat) -and -not $bp.Contains($feat)
    $steps['feature_probe'] = if ($probeOk) { 0 } else { 1 }
    $steps['feature_isolation'] = if ($c1 -eq 0 -and $c2 -eq 0 -and $vt -notmatch 'validation' -and -not $vg.Contains($feat)) { 0 } else { 1 }
    Save-Steps
    Say "feature probe: $($steps['feature_probe']); feature isolation: $($steps['feature_isolation'])"
}

# ------------------------------------------------------------ GPU stages
$GpuStart = Get-Date
Say 'GPU claimed (ceiling 4 h from here)'

if (Want 'G1') {
Gate 'G1'
Step 'g1_gpu' 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-gpu', '--test', 'wrap_guards') | Out-Null
Step 'g1_core' 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-core', 'session::tests::overflowing_group_is_refused_before_the_backend') | Out-Null
}

if (Want 'R') {
Gate 'R (negative controls first)'
Step 'n2' $ValBench @('wrapval', 'n2', '--out', (Join-Path $Run 'n2.json')) | Out-Null
Step 'r1_frozen' $CmpBench @('wrapcmp', 'r1', '--out', (Join-Path $Run 'r1\frozen')) | Out-Null
Step 'r1_fixed' $FixedBench @('wrapcmp', 'r1', '--out', (Join-Path $Run 'r1\fixed')) | Out-Null
Step 'r2' $ValBench @('wrapval', 'r2', '--out', (Join-Path $Run 'r2.json')) | Out-Null
$m3 = 'research\archive\EXP-045\inputs\record-10000.cosmosrp'
foreach ($d in @(-2, 0, 3)) {
    $s0 = [uint64]([math]::Pow(2, 32)) + $d - 705
    foreach ($mode in @(@('none', 'incumbent'), @('A2', 'A2'), @('D', 'D'), @('F', 'F'), @('A2,A,B,D,F', 'qualified'))) {
        Step "r3_${d}_$($mode[1])" $ValBench @('seek-verify', '--cands', $mode[0], '--records', $m3, '--twins', '--offset', "$s0",
            '--out', (Join-Path $Run "r3\edit$d-$($mode[1]).json")) | Out-Null
    }
}
Step 'r3ref' $ValBench @('wrapval', 'r3ref', '--record', $m3, '--out', (Join-Path $Run 'r3ref.json')) | Out-Null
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
$esc = Invoke-Native 'python' @('-I', (Join-Path $PSScriptRoot 'exp049_check.py'), '--run', $Run, '--p2-escalation') (Join-Path $Run 'logs\p2-escalation') -AllowFail
$cells = @((Get-Content -Raw (Join-Path $Run 'logs\p2-escalation.out')).Trim().Split(' ', [System.StringSplitOptions]::RemoveEmptyEntries))
[System.IO.File]::WriteAllText((Join-Path $Run 'p2\escalated.json'), (ConvertTo-Json @($cells)), $Utf8)
Say "P2 escalation (exit $esc): $($cells -join ', ')"
if ($cells.Count -gt 0) { for ($k = 4; $k -le 8; $k++) { Gate "P2 escalation round $k"; P2-Round $k $cells } }
}

Say "GPU released after $([math]::Round(((Get-Date) - $GpuStart).TotalMinutes, 1)) min"
$steps['gpu_minutes'] = [math]::Round(((Get-Date) - $GpuStart).TotalMinutes, 1)
Save-Steps

# ------------------------------------------------------------------ check
$checkArgs = @('-I', (Join-Path $PSScriptRoot 'exp049_check.py'), '--run', $Run)
if ($Only.Count -gt 0) { $checkArgs += @('--base', $Base) }
Step 'check' 'python' $checkArgs | Out-Null
Say "EXP-049 run done: $Run"
exit 0
