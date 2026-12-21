# EXP-050 addendum 1, deviation A1: the one rerun of the production-exclusion
# stage, on the run's own binaries (nothing is rebuilt; no GPU stage).
#
#   pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\exp050-addendum1-exclusion.ps1 -RunDir DIR

param([Parameter(Mandatory = $true)][string]$RunDir)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
[System.IO.Directory]::SetCurrentDirectory($Root)
Import-Module (Join-Path $PSScriptRoot 'exp047-native.psm1') -Force
$Utf8 = New-Object System.Text.UTF8Encoding($false)
if (& git status --porcelain --untracked-files=no) { throw 'tracked files are modified; commit first' }
$Run = (Resolve-Path $RunDir).Path
$first = Join-Path $Run 'exclusion-first'
if (Test-Path $first) { throw 'the exclusion stage has already been rerun once' }

$FixedBench = Join-Path $Root 'target\release\cosmos-bench.exe'
$FixedViewer = Join-Path $Root 'target\release\cosmos-viewer.exe'
$ValBench = Join-Path $Root 'target\exp-050\build-validation\release\cosmos-bench.exe'
$ValViewer = Join-Path $Root 'target\exp-050\build-validation\release\cosmos-viewer.exe'
$bins = Get-Content -Raw (Join-Path $Run 'binaries.json') | ConvertFrom-Json
foreach ($b in @($FixedBench, $FixedViewer, $ValBench, $ValViewer)) {
    if ((Get-FileHash $b -Algorithm SHA256).Hash.ToLower() -ne $bins.$b) { throw "$b is not the binary the run used" }
}
New-Item -ItemType Directory -Force $first | Out-Null
foreach ($f in @('feature-probes.json', 'binary-scan.json', 'flag-scan.json', 'steps.json', 'check.json', 'check.md')) { Copy-Item (Join-Path $Run $f) $first }

$Log = Join-Path $Run 'run.log'
$steps = [ordered]@{}
(Get-Content -Raw (Join-Path $Run 'steps.json') | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $steps[$_.Name] = $_.Value }
$Reg = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot 'exp050-run.ps1'))
$tokens = $null; $errs = $null
$ast = [System.Management.Automation.Language.Parser]::ParseInput($Reg, [ref]$tokens, [ref]$errs)
foreach ($f in $ast.FindAll({ param($x) $x -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $false)) {
    . ([scriptblock]::Create($f.Extent.Text))
}
Say "deviation A1: rerun of the production-exclusion stage at HEAD $((& git rev-parse HEAD).Trim()), same binaries"
$a = $Reg.IndexOf('# ------------------------------------------- production exclusion (3.3)')
$b = $Reg.IndexOf('# K1 (no GPU)')
if ($a -lt 0 -or $b -le $a) { throw 'registered script markers not found' }
. ([scriptblock]::Create($Reg.Substring($a, $b - $a).Replace('$PSScriptRoot', "'$PSScriptRoot'")))
Step 'scan_flag' 'python' @('-I', (Join-Path $PSScriptRoot 'exp050_addendum1.py'), 'scan', '--release', $FixedViewer, '--validation', $ValViewer, '--out', (Join-Path $Run 'flag-scan.json')) | Out-Null
Say 'deviation A1: rerun done'
