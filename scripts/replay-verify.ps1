# Unattended replay verification on the Windows RTX target (OPUS-REPLAY Run 2).
# See docs/REPLAY-VERIFY.md for what each step checks.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File "$HOME\cosmos-engine\scripts\replay-verify.ps1"
#
# Options:
#   -OutDir DIR     run files, samples and JSON reports (default target\replay-verify)
#   -SkipViewer     skip the windowed viewer leg (needs an interactive desktop session)
#   -SkipResearch   skip `cargo research validate` and `cargo research validate gpu`
#
# Every step runs even if an earlier one fails. Exit status 0 only if all pass.
# A GPU is required (COSMOS_REQUIRE_GPU=1): GPU tests fail instead of skipping.

param(
    [string]$OutDir = "target\replay-verify",
    [switch]$SkipViewer,
    [switch]$SkipResearch
)

$ErrorActionPreference = 'Continue'
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
[System.IO.Directory]::SetCurrentDirectory($Root)
$Out = Join-Path $Root $OutDir
New-Item -ItemType Directory -Force $Out | Out-Null
$Log = Join-Path $Out 'replay-verify.log'
Set-Content -Path $Log -Value "replay-verify $(Get-Date -Format o)"
$env:COSMOS_REQUIRE_GPU = '1'
$Bench = Join-Path $Root 'target\release\cosmos-bench.exe'
$Viewer = Join-Path $Root 'target\release\cosmos-viewer.exe'
$Results = New-Object System.Collections.ArrayList

function Invoke-Step {
    param([string]$Name, [scriptblock]$Body, [int]$Expect = 0)
    Write-Host ""
    Write-Host "== $Name"
    Add-Content -Path $Log -Value "`n== $Name"
    $global:LASTEXITCODE = 0
    & $Body 2>&1 | ForEach-Object {
        $text = "$_"
        Write-Host $text
        Add-Content -Path $Log -Value $text
    }
    $code = $LASTEXITCODE
    $ok = ($code -eq $Expect)
    $line = "{0}  {1} (exit {2}, expected {3})" -f ($(if ($ok) { 'PASS' } else { 'FAIL' }), $Name, $code, $Expect)
    Write-Host $line
    Add-Content -Path $Log -Value $line
    [void]$Results.Add([pscustomobject]@{ Step = $Name; Pass = $ok; Exit = $code })
}

Invoke-Step 'revision' { git rev-parse HEAD; git status --short }
Invoke-Step 'build cosmos-bench and cosmos-viewer (release)' {
    cargo build --release --locked -p cosmos-bench -p cosmos-viewer
}

# Library, golden file (written on the Mac) and backend tests.
Invoke-Step 'cosmos-core tests (record, planner, golden file)' {
    cargo test --release --locked -p cosmos-core
}
Invoke-Step 'cosmos-reference replay tests (CPU backend, preflight)' {
    cargo test --release --locked -p cosmos-reference --lib replay
}
Invoke-Step 'cosmos-gpu ring and session tests (GPU required)' {
    cargo test --release --locked -p cosmos-gpu --test ring --test session -- --test-threads=1
}
Invoke-Step 'cosmos-viewer tests (closest-approach display)' {
    cargo test --release --locked -p cosmos-viewer
}
Invoke-Step 'fresh-process record/check test (CPU and GPU)' {
    cargo test --release --locked -p cosmos-bench --test replay_fresh -- --test-threads=1
}

# Explicit fresh-process legs: one process records, a new one checks.
foreach ($case in 'edit12', 'split11', 'pause12') {
    Invoke-Step "record $case (GPU, process 1)" {
        & $Bench replay record --case $case --backend gpu --out-dir $Out
    }
    Invoke-Step "check $case (GPU, fresh process 2)" {
        & $Bench replay check --case $case --backend gpu --dir $Out
    }
}
$Golden = Join-Path $Root 'crates\cosmos-core\tests\fixtures\replay\seed12-edit150.cosmosrp'
Invoke-Step 'check the Mac-written golden file on this GPU' {
    & $Bench replay check --file $Golden --case edit12 --backend gpu --report (Join-Path $Out 'golden.gpu.check.json')
}

if (-not $SkipViewer) {
    # The viewer's own Clock: record with scripted edits, save on exit; check
    # headlessly; replay in a fresh viewer and re-save; refuse a bad file.
    $Live = Join-Path $Out 'viewer-live.cosmosrp'
    $Resaved = Join-Path $Out 'viewer-resaved.cosmosrp'
    $Bad = Join-Path $Out 'viewer-bad.cosmosrp'
    Remove-Item -ErrorAction SilentlyContinue $Live, $Resaved, $Bad
    # Scripted runs print a one-time exit digest of the raw GPU state bits.
    $Digests = @{}
    function Get-Digest([string]$Key) {
        $line = Get-Content $Log | Where-Object { $_ -match '^final state digest' } | Select-Object -Last 1
        if ($line -match '^final state digest (0x[0-9a-f]+) at tick (\d+)') { $Digests[$Key] = "$($Matches[1]) @ $($Matches[2])" }
    }
    Invoke-Step 'viewer: live run with scripted edits, save on exit' {
        & $Viewer --tracers 100000 --speed 20 --frames 600 --script-edit 100:6e-5 --script-edit 250:0 --script-edit 400:1e-5 --save-on-exit $Live
    }
    Get-Digest 'live'
    Invoke-Step 'check the viewer-written file (GPU, CPU control reported)' {
        & $Bench replay check --file $Live --backend gpu --control --report (Join-Path $Out 'viewer-live.gpu.check.json')
    }
    Invoke-Step 'viewer: replay the file in a fresh process to the end, re-save' {
        & $Viewer --replay $Live --speed 8 --frames 3000 --save-on-exit $Resaved
    }
    Get-Digest 'replay speed 8'
    Invoke-Step 'viewer: replay at speed 300 (many batches per frame)' {
        & $Viewer --replay $Live --speed 300 --frames 300
    }
    Get-Digest 'replay speed 300'
    Invoke-Step 'viewer: replays at both speeds end at the live state, bit for bit' {
        $Digests.GetEnumerator() | Sort-Object Name | ForEach-Object { Write-Output "$($_.Name): $($_.Value)" }
        $vals = @($Digests.Values | Select-Object -Unique)
        if ($Digests.Count -eq 3 -and $vals.Count -eq 1) { $global:LASTEXITCODE = 0 } else { $global:LASTEXITCODE = 1 }
    }
    Invoke-Step 'load -> write preserves every byte' {
        $a = (Get-FileHash $Live -Algorithm SHA256).Hash
        $b = (Get-FileHash $Resaved -Algorithm SHA256).Hash
        Write-Output "live $a"
        Write-Output "resaved $b"
        if ($a -eq $b) { $global:LASTEXITCODE = 0 } else { $global:LASTEXITCODE = 1 }
    }
    Invoke-Step 'viewer: a corrupted file is refused at startup' -Expect 2 {
        $bytes = [System.IO.File]::ReadAllBytes($Live)
        $bytes[67] = $bytes[67] -bxor 1
        [System.IO.File]::WriteAllBytes($Bad, $bytes)
        & $Viewer --replay $Bad --frames 5
    }
}

if (-not $SkipResearch) {
    Invoke-Step 'cargo research validate' { cargo research validate }
    Invoke-Step 'cargo research validate gpu' { cargo research validate gpu }
}
Invoke-Step 'cargo research check' { cargo research check }

Write-Host ""
Write-Host "== Summary"
$table = $Results | Format-Table -AutoSize | Out-String
Write-Host $table
Add-Content -Path $Log -Value $table
$failed = @($Results | Where-Object { -not $_.Pass })
if ($failed.Count -eq 0) {
    Write-Host "ALL PASS · log $Log"
    exit 0
}
Write-Host "$($failed.Count) step(s) FAILED · log $Log"
exit 1
