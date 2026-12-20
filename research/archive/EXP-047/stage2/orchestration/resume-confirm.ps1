# EXP-047 Stage 2, deviation D-S2-1: completes qualify-4a.ps1 -Step confirm
# after its first attempt stopped on runner defects (absolute -OutDir joined
# onto the repo root by qualify.ps1; pwsh-parent PSModulePath breaking the
# Windows PowerShell 5.1 children). Same commands and arguments as
# qualify-4a.ps1 lines 165-211 at the pin, with -OutDir relative and the 5.1
# children started from a 5.1 parent. Untracked (target/); every trial,
# analyzer and decision step runs the pinned code.
param([Parameter(Mandatory = $true)][string]$RunRel)
$ErrorActionPreference = 'Stop'
$Root = 'C:\Users\zachd\cosmos-engine'
Set-Location $Root
[System.IO.Directory]::SetCurrentDirectory($Root)
Import-Module (Join-Path $Root 'scripts\exp047-native.psm1') -Force
$Pin = 'ace3e5438604d39b75ff6350d4452910c9df043d'
$RC = 'A2,A,B,D,F'
$Incumbent = 'e10a02c9cfdf45ff24dded29597a363c13cc44b1'
$Inputs = 'research\archive\EXP-047\inputs'
$Run = Join-Path $Root $RunRel
$Bench = Join-Path $Root 'target\release\cosmos-bench.exe'
$Log = Join-Path $Run 'resume.log'
$Utf8 = New-Object System.Text.UTF8Encoding($false)
function Say([string]$m) { $l = "$(Get-Date -Format o)  $m"; Write-Host $l; Add-Content -Path $Log -Value $l -Encoding UTF8 }
function Run([string]$Exe, [string[]]$A, [string]$LogBase, [string]$WorkDir = '') {
    $c = Invoke-Native -Exe $Exe -ArgList $A -LogBase $LogBase -AllowFail -WorkDir $WorkDir
    Say "$(Split-Path -Leaf $Exe) $($A -join ' ') -> exit $c"
    return $c
}
$ps = (Get-Command powershell).Source
Say "resume (deviation D-S2-1) in $ps $($PSVersionTable.PSVersion); HEAD $((& git rev-parse HEAD).Trim())"

# Freeze re-check at the same HEAD; the run meta must equal the original.
$c = Run $Bench @('freeze', 'verify', '--pin', $Pin, '--stage', 'confirm', '--meta-out', (Join-Path $Run 'freeze-meta-resume.json')) (Join-Path $Run 'freeze-verify-resume')
if ($c -ne 0) { throw 'freeze verify failed' }
$a = (Get-Content -Raw (Join-Path $Run 'freeze-meta.json') | ConvertFrom-Json).exp047 | ConvertTo-Json -Depth 12 -Compress
$b = (Get-Content -Raw (Join-Path $Run 'freeze-meta-resume.json') | ConvertFrom-Json).exp047 | ConvertTo-Json -Depth 12 -Compress
if ($a -ne $b) { throw 'freeze meta changed since the first attempt' }
Say 'freeze meta identical to the first attempt'

$steps = [ordered]@{ v6_v8 = 0; core = 0; v1_v3 = 0 }  # from qualify-4a.log of the first attempt
$q = Join-Path $Root 'scripts\qualify.ps1'
$rcArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $q, '-OutDir', "$RunRel\rc",
    '-Workloads', 'live,playback,compare1,compare2,edited,seek,stress100,stress300,seek-long,seek-cold,seek-compare2,seek-evict',
    '-Trials', '5', '-SeekCandidates', $RC, '-RecordDir', 'research\archive\EXP-045\inputs', '-LongRecordDir', $Inputs,
    '-LoadGate', '-InputSums', (Join-Path $Run 'input-sums.json'), '-FreezeMeta', (Join-Path $Run 'freeze-meta.json'),
    '-NoBuild', '-Strict')
$steps.rc = Run $ps $rcArgs (Join-Path $Run 'rc-runner-resume')
if ($steps.rc -ne 0) { throw "release-candidate runner failed: exit $($steps.rc)" }

$inc = Join-Path $Root 'target\exp-047\incumbent'
if (Test-Path (Join-Path $inc 'src')) { Remove-Item -Recurse -Force (Join-Path $inc 'src') }
New-Item -ItemType Directory -Force (Join-Path $inc 'src') | Out-Null
$tar = Join-Path $inc 'src.tar'
if ((Run 'git' @('archive', '--format=tar', '-o', $tar, $Incumbent) (Join-Path $Run 'incumbent\archive')) -ne 0) { throw 'git archive' }
if ((Run 'tar' @('-xf', $tar, '-C', (Join-Path $inc 'src')) (Join-Path $Run 'incumbent\untar')) -ne 0) { throw 'tar' }
if ((Run 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '--target-dir', (Join-Path $inc 'target')) (Join-Path $Run 'incumbent\build') (Join-Path $inc 'src')) -ne 0) { throw 'incumbent build' }
$incViewer = Join-Path $inc 'target\release\cosmos-viewer.exe'
$fm = Get-Content -Raw (Join-Path $Run 'freeze-meta.json') | ConvertFrom-Json
$cm = [ordered]@{}
foreach ($p in $fm.PSObject.Properties) { $cm[$p.Name] = $p.Value }
$cm.control = [ordered]@{ incumbent = $Incumbent; viewer = $incViewer
    viewer_sha256 = (Get-FileHash $incViewer -Algorithm SHA256).Hash.ToLower()
    note = 'Control, not a re-qualification: incumbent viewer, frozen 4A analyzer, historical estimator only.' }
[System.IO.File]::WriteAllText((Join-Path $Run 'control-meta.json'), ($cm | ConvertTo-Json -Depth 12), $Utf8)
foreach ($set in @(@{ name = 'archived'; dir = 'research\archive\EXP-045\inputs'; pattern = '' },
        @{ name = 'confirmation'; dir = $Inputs; pattern = 'record-long-{0}.cosmosrp' })) {
    $a2 = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $q, '-OutDir', "$RunRel\control-$($set.name)",
        '-Workloads', 'seek', '-Trials', '3', '-SkipAccuracy', '-RecordDir', $set.dir, '-Viewer', $incViewer, '-Bench', $Bench,
        '-NoBuild', '-LoadGate', '-InputSums', (Join-Path $Run 'input-sums.json'), '-FreezeMeta', (Join-Path $Run 'control-meta.json'), '-Strict')
    if ($set.pattern) { $a2 += @('-RecordName', $set.pattern) }
    $steps["control_$($set.name)"] = Run $ps $a2 (Join-Path $Run "control-$($set.name)-runner")
    if ($steps["control_$($set.name)"] -ne 0) { throw "control $($set.name) failed" }
}
[System.IO.File]::WriteAllText((Join-Path $Run 'steps.json'), ($steps | ConvertTo-Json), $Utf8)
$c = Run 'python' @('-I', (Join-Path $Root 'scripts\exp047_stage2_decide.py'), '--run', $Run, '--pin', $Pin) (Join-Path $Run 'decide')
if ($c -ne 0) { throw "decide exit $c" }
Get-ChildItem -Path $Run -Recurse -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | ForEach-Object {
    "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.FullName.Substring($Run.Length + 1).Replace('\', '/'))"
} | Set-Content -Path (Join-Path $Run 'SHA256SUMS.txt') -Encoding UTF8
Say "Stage 2 done: $Run"
exit 0
