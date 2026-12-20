# Native command runner for the EXP-047 scripts (qualify.ps1, qualify-4a.ps1).
#
# In Windows PowerShell 5.1 a native command's nonzero exit never stops a
# script, even under `$ErrorActionPreference = 'Stop'`: unless every call's
# exit code is checked, the script runs on. Under Stop, a stderr line from a
# redirected native call (`2>&1`) throws even on exit 0. (A shell pipeline
# such as Bash's `cargo research check 2>&1 | tail -1`, without pipefail,
# reports the last command's status instead: the earlier masked failure.)
# Invoke-Native never pipes: it runs the command with Start-Process, sends
# stdout and stderr to files and returns the command's own exit code. A
# nonzero code throws unless -AllowFail is given.

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [string[]]$ArgList = @(),
        [Parameter(Mandatory = $true)][string]$LogBase,
        [switch]$AllowFail,
        [string]$WorkDir = ''
    )
    $dir = Split-Path -Parent $LogBase
    if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
    $quoted = @($ArgList | ForEach-Object { if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ } })
    $sp = @{ FilePath = $Exe; NoNewWindow = $true; PassThru = $true; Wait = $true
        RedirectStandardOutput = "$LogBase.out"; RedirectStandardError = "$LogBase.log" }
    if ($quoted.Count -gt 0) { $sp.ArgumentList = $quoted }
    if ($WorkDir) { $sp.WorkingDirectory = $WorkDir }
    $p = Start-Process @sp
    $code = $p.ExitCode
    if ($null -eq $code) { throw "$Exe $($ArgList -join ' '): no exit code" }
    if ($code -ne 0 -and -not $AllowFail) {
        throw "$(Split-Path -Leaf $Exe) $($ArgList -join ' ') failed with exit $code (see $LogBase.log)"
    }
    return [int]$code
}

Export-ModuleMember -Function Invoke-Native
