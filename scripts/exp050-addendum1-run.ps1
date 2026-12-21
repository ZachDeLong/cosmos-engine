# EXP-050 corrective addendum 1 run (docs/validation/phase-wrap-guard-addendum-1.md).
#
#   pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\exp050-addendum1-run.ps1
#
# Order: builds, the carry gate (stops before the GPU if it fails),
# production exclusion and K1, then on the GPU the supplementary test, the
# V3 unit tests, G2, the V captures and P2. The production-exclusion, K1,
# G2 and P2 commands and the helper functions are the text of the registered
# scripts\exp050-run.ps1, executed from that file, which the carry gate
# requires to be unchanged since run 1. The verdict needs the visual
# inspection record afterwards (exp050_addendum1.py check).

param([double]$GpuMinutesUsed = 65.5)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
[System.IO.Directory]::SetCurrentDirectory($Root)
Import-Module (Join-Path $PSScriptRoot 'exp047-native.psm1') -Force
$Utf8 = New-Object System.Text.UTF8Encoding($false)
$CeilingMin = 210
$Only = @()
$steps = [ordered]@{}
$GpuStart = $null

$head = (& git rev-parse HEAD).Trim()
if (& git status --porcelain --untracked-files=no) { throw 'tracked files are modified; commit first' }
$Comparator = (& git rev-parse c29f913).Trim()
$Run = Join-Path $Root ("target\exp-050\run\addendum1-{0}-{1}" -f $head.Substring(0, 12), (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $Run | Out-Null
$Log = Join-Path $Run 'run.log'

# Pieces of the registered script, by their own text.
$Reg = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot 'exp050-run.ps1'))
$tokens = $null; $errs = $null
$ast = [System.Management.Automation.Language.Parser]::ParseInput($Reg, [ref]$tokens, [ref]$errs)
if ($errs) { throw 'cannot parse exp050-run.ps1' }
foreach ($f in $ast.FindAll({ param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $false)) {
    . ([scriptblock]::Create($f.Extent.Text))
}
function Get-Between([string]$From, [string]$To) {
    $a = $Reg.IndexOf($From); $b = $Reg.IndexOf($To)
    if ($a -lt 0 -or $b -le $a) { throw "registered script markers not found: $From" }
    return $Reg.Substring($a, $b - $a)
}
function Get-Stage([string]$Name) {
    $s = @($ast.EndBlock.Statements | Where-Object { $_ -is [System.Management.Automation.Language.IfStatementAst] -and $_.Clauses[0].Item1.Extent.Text -eq "Want '$Name'" })
    if ($s.Count -ne 1) { throw "registered stage $Name not found" }
    return $s[0].Extent.Text
}

Say "EXP-050 addendum 1 at HEAD $head, comparator $Comparator, shell $($PSVersionTable.PSEdition) $($PSVersionTable.PSVersion)"
$env:COSMOS_REQUIRE_GPU = '1'
Remove-Item Env:CUBECL_DEBUG_LOG -ErrorAction SilentlyContinue
$A1 = Join-Path $PSScriptRoot 'exp050_addendum1.py'
$FixedBench = Join-Path $Root 'target\release\cosmos-bench.exe'
$FixedViewer = Join-Path $Root 'target\release\cosmos-viewer.exe'
$ValDir = Join-Path $Root 'target\exp-050\build-validation'
$ValBench = Join-Path $ValDir 'release\cosmos-bench.exe'
$ValViewer = Join-Path $ValDir 'release\cosmos-viewer.exe'
$CmpViewer = Join-Path $Root 'target\exp-050\comparator\target\release\cosmos-viewer.exe'
if ((Step 'build_fixed' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench')) -ne 0) { throw 'fixed build' }
if ((Step 'build_validation' 'cargo' @('build', '--release', '--locked', '-p', 'cosmos-viewer', '-p', 'cosmos-bench',
            '--features', 'cosmos-viewer/validation cosmos-bench/validation', '--target-dir', $ValDir)) -ne 0) { throw 'validation build' }
if ((Step 'build_tests' 'cargo' @('test', '--release', '--locked', '--no-run', '-p', 'cosmos-viewer', '-p', 'cosmos-gpu')) -ne 0) { throw 'test build' }
$bins = [ordered]@{}
foreach ($b in @($FixedBench, $FixedViewer, $ValBench, $ValViewer, $CmpViewer)) { $bins[$b] = (Get-FileHash $b -Algorithm SHA256).Hash.ToLower() }
[System.IO.File]::WriteAllText((Join-Path $Run 'binaries.json'), ($bins | ConvertTo-Json), $Utf8)

if ((Step 'carry_gate' 'python' @('-I', $A1, 'carry', '--out', (Join-Path $Run 'carry.json'))) -ne 0) {
    Say 'carry gate failed: nothing is carried; stopping for review before any GPU stage'
    exit 2
}
$KnSrc = New-PatchedTree 'kn' $true
. ([scriptblock]::Create((Get-Between '# ------------------------------------------- production exclusion (3.3)' '# ------------------------------------------------------------ GPU stages').Replace('$PSScriptRoot', "'$PSScriptRoot'")))
Step 'scan_flag' 'python' @('-I', $A1, 'scan', '--release', $FixedViewer, '--validation', $ValViewer, '--out', (Join-Path $Run 'flag-scan.json')) | Out-Null

$GpuStart = Get-Date
Say "GPU claimed ($GpuMinutesUsed min of the $CeilingMin min ceiling already used by run 1)"
Gate 'S and V3'
Step 's_standalone_d' 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-gpu', '--test', 'limit_skip_draw') | Out-Null
Step 'v3_viewer_tests' 'cargo' @('test', '--release', '--locked', '-p', 'cosmos-viewer') | Out-Null

. ([scriptblock]::Create((Get-Stage 'G2')))

Gate 'V captures'
function Capture([string]$Name, [string]$N, [string]$Size, [string[]]$Extra) {
    Step "v_$Name" $ValViewer (@('--tracers', $N, '--validation-limit', '100003', '--speed', '300', '--window', $Size,
            '--frames', '5600', '--after', '5500', '--screenshot', (Join-Path $Run "g2\v-$Name.png")) + $Extra) | Out-Null
}
foreach ($size in @('1600x960', '1280x720')) {
    foreach ($n in @('10000', '1000000')) {
        Capture "$n-recorded-$size" $n $size @()
        Capture "$n-unrecorded-$size" $n $size @('--kernel', 'baseline')
    }
    Capture "10000-inspect-$size" '10000' $size @('--inspect', '--script-edit', '5000:2e-5')
    Capture "10000-hidden-$size" '10000' $size @('--validation-hide-limit-notice')
}

. ([scriptblock]::Create((Get-Stage 'P2').Replace('$PSScriptRoot', "'$PSScriptRoot'")))

Say "GPU released after $([math]::Round(((Get-Date) - $GpuStart).TotalMinutes, 1)) min"
$steps['gpu_minutes'] = [math]::Round(((Get-Date) - $GpuStart).TotalMinutes, 1)
Save-Steps
Step 'v1_visible' 'python' @('-I', $A1, 'visible', '--dir', (Join-Path $Run 'g2'), '--out', (Join-Path $Run 'g2\visible.json')) | Out-Null
Step 'check' 'python' @('-I', $A1, 'check', '--run', $Run) | Out-Null
Say "EXP-050 addendum 1 run done, pending visual inspection: $Run"
exit 0
