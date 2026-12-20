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

#
# Three defects found in EXP-047 Stage 2 (deviation D-S2-1,
# docs/validation/seek-performance-stage2.md) are handled here:
# - Resolve-RunPath: a path option that is already absolute is used as it is
#   (qualify.ps1 used to join an absolute -OutDir onto the repository root).
# - Get-WindowsPowerShell and Invoke-Native: child runners are started in
#   Windows PowerShell 5.1, the shell every Stage 2 trial ran in, by its
#   System32 path. When the caller is PowerShell 7 (pwsh), the child gets the
#   user and machine PSModulePath instead of pwsh's, whose PowerShell 7
#   module folders break 5.1 cmdlets such as Get-FileHash.
# - Get-SystemTar: Windows' own tar.exe. A bare `tar` can resolve to Git's
#   /usr/bin/tar, which reads `C:\...` as host `C` and fails.

function Resolve-RunPath {
    param([Parameter(Mandatory = $true)][string]$Root, [Parameter(Mandatory = $true)][string]$Path)
    if ([System.IO.Path]::IsPathRooted($Path)) { return [System.IO.Path]::GetFullPath($Path) }
    return [System.IO.Path]::GetFullPath((Join-Path $Root $Path))
}

function Get-WindowsPowerShell {
    $p = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    if (-not (Test-Path $p)) { throw "Windows PowerShell not found at $p" }
    return $p
}

function Get-WindowsPowerShellModulePath {
    $parts = @([Environment]::GetEnvironmentVariable('PSModulePath', 'User'),
        [Environment]::GetEnvironmentVariable('PSModulePath', 'Machine')) |
        Where-Object { $_ } | ForEach-Object { $_ -split ';' } | Where-Object { $_ }
    return (@($parts | Select-Object -Unique) -join ';')
}

function Get-SystemTar {
    $p = Join-Path $env:SystemRoot 'System32\tar.exe'
    if (-not (Test-Path $p)) { throw "Windows tar not found at $p" }
    return $p
}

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
    # A Windows PowerShell child of pwsh must not inherit pwsh's module path.
    $savedModulePath = $null
    $swapModulePath = ($PSVersionTable.PSEdition -eq 'Core') -and ((Split-Path -Leaf $Exe) -ieq 'powershell.exe')
    if ($swapModulePath) {
        $savedModulePath = $env:PSModulePath
        $env:PSModulePath = Get-WindowsPowerShellModulePath
    }
    try { $p = Start-Process @sp }
    finally { if ($swapModulePath) { $env:PSModulePath = $savedModulePath } }
    $code = $p.ExitCode
    if ($null -eq $code) { throw "$Exe $($ArgList -join ' '): no exit code" }
    if ($code -ne 0 -and -not $AllowFail) {
        throw "$(Split-Path -Leaf $Exe) $($ArgList -join ' ') failed with exit $code (see $LogBase.log)"
    }
    return [int]$code
}

Export-ModuleMember -Function Invoke-Native, Resolve-RunPath, Get-WindowsPowerShell, Get-WindowsPowerShellModulePath, Get-SystemTar
