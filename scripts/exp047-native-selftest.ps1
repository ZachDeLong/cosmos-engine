# Self-test of scripts\exp047-native.psm1 and of qualify-4a.ps1's refusal
# paths. No GPU work; builds only if target\release is stale.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\exp047-native-selftest.ps1 [-Pin <F1>]
#
# Exits 0 only if every case behaves as stated; prints one line per case.

param([string]$Pin = '')

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
Import-Module (Join-Path $PSScriptRoot 'exp047-native.psm1') -Force
$tmp = Join-Path $Root ("target\exp-047\native-selftest\" + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $tmp | Out-Null
$results = New-Object System.Collections.Generic.List[object]
function Case([string]$name, [bool]$ok, [string]$detail = '') {
    $results.Add([pscustomobject]@{ case = $name; pass = $ok; detail = $detail })
    Write-Host ("{0} {1}{2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $(if ($detail) { " - $detail" } else { '' }))
}
$cmd = Join-Path $env:SystemRoot 'System32\cmd.exe'

# 1. Success returns 0.
$c = Invoke-Native $cmd @('/c', 'exit 0') (Join-Path $tmp 'ok')
Case 'exit 0 returns 0' ($c -eq 0) "got $c"

# 2. A failure throws.
$threw = $false
try { Invoke-Native $cmd @('/c', 'exit 3') (Join-Path $tmp 'fail') | Out-Null } catch { $threw = $true }
Case 'exit 3 throws' $threw

# 3. -AllowFail returns the code.
$c = Invoke-Native $cmd @('/c', 'exit 7') (Join-Path $tmp 'allow') -AllowFail
Case '-AllowFail returns the exit code' ($c -eq 7) "got $c"

# 4. Output on stderr with exit 0 is not a failure, and lands in the log.
$c = Invoke-Native $cmd @('/c', 'echo to-stderr 1>&2 & exit 0') (Join-Path $tmp 'stderr')
$err = Get-Content (Join-Path $tmp 'stderr.log') -Raw
Case 'stderr with exit 0 is success and logged' (($c -eq 0) -and ($err -match 'to-stderr')) "got $c"

# 5. The hazards Invoke-Native avoids, for the record. (a) A failing native
# command does not stop a script even under ErrorActionPreference Stop: the
# script runs on unless the exit code is checked.
$continued = $false
& $cmd /c 'exit 5' | Out-Null
$continued = $true
Case 'native exit 5 does not stop a Stop-mode script (unchecked failures pass silently)' $continued "`$LASTEXITCODE = $LASTEXITCODE"
# (b) Under Stop, any stderr line from a redirected native call throws, even
# on exit 0.
$threw = $false
try { & $cmd /c 'echo warn 1>&2 & exit 0' 2>&1 | Out-Null } catch { $threw = $true }
Case 'stderr on exit 0 throws under Stop when redirected (false failure)' $threw

# 6. A real tool failure propagates: cargo research with a bad subcommand.
$threw = $false
try { Invoke-Native 'cargo' @('research', 'no-such-subcommand') (Join-Path $tmp 'research-bad') | Out-Null } catch { $threw = $true }
Case 'cargo research failure throws' $threw

# 7. cargo research check: Invoke-Native returns the same code as a direct call.
$c = Invoke-Native 'cargo' @('research', 'check') (Join-Path $tmp 'research-check') -AllowFail
$ErrorActionPreference = 'Continue'
& cargo research check 2>$null | Out-Null
$direct = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
Case 'cargo research check exit code is its own' ($c -eq $direct) "Invoke-Native $c, direct $direct"

# 8. qualify-4a.ps1 refuses malformed pins with a nonzero exit, before building.
$ps = (Get-Command powershell).Source
$q = Join-Path $PSScriptRoot 'qualify-4a.ps1'
foreach ($bad in @('abc123', 'E10A02C9CFDF45FF24DDED29597A363C13CC44B1')) {
    $c = Invoke-Native $ps @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $q, '-Step', 'verify', '-Pin', $bad) (Join-Path $tmp "q4a-$bad") -AllowFail
    Case "qualify-4a rejects pin $bad" ($c -ne 0) "exit $c"
}

# 9. With a well-formed but wrong pin, verify fails with a nonzero exit.
$c = Invoke-Native $ps @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $q, '-Step', 'verify', '-Pin', '0123456789abcdef0123456789abcdef01234567') (Join-Path $tmp 'q4a-unknown') -AllowFail
Case 'qualify-4a verify fails for an unknown pin' ($c -ne 0) "exit $c"

# 10. With the real pin, verify passes (only when -Pin is given).
if ($Pin) {
    $c = Invoke-Native $ps @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $q, '-Step', 'verify', '-Pin', $Pin) (Join-Path $tmp 'q4a-pin') -AllowFail
    Case "qualify-4a verify passes for pin $Pin" ($c -eq 0) "exit $c"
}

$results | ConvertTo-Json | Set-Content -Path (Join-Path $tmp 'results.json') -Encoding UTF8
$failed = @($results | Where-Object { -not $_.pass })
Write-Host "$($results.Count - $failed.Count)/$($results.Count) cases pass; log $tmp"
if ($failed.Count -gt 0) { exit 1 }
exit 0
