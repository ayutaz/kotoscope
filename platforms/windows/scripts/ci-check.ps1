<#
.SYNOPSIS
  Windows CI checks for platforms/windows (build, tests, DLL exports, optional regsvr32 cycle).

.DESCRIPTION
  Intended for GitHub Actions (windows-latest / windows-11-arm). Every failing step throws;
  nothing is skipped silently.

  1. rustup target add <triple>
  2. cargo test --workspace (only when the target matches the runner architecture,
     because test binaries of another architecture cannot run)
  3. cargo build --release --workspace --target <triple>
  4. dumpbin /exports kotoscope_tip.dll must list DllGetClassObject, DllCanUnloadNow,
     DllRegisterServer, DllUnregisterServer
  5. (-RegisterCycle, needs an elevated shell) regsvr32 register -> registry keys exist ->
     regsvr32 /u -> registry keys are gone

.EXAMPLE
  pwsh -File platforms/windows/scripts/ci-check.ps1 -Arch x64 -RegisterCycle
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'arm64', 'x86')]
    [string]$Arch = 'x64',
    [switch]$RegisterCycle
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$Clsid = '{C9C9590E-086F-4659-938E-83448A93A5C1}'
$Triples = @{
    x64   = 'x86_64-pc-windows-msvc'
    arm64 = 'aarch64-pc-windows-msvc'
    x86   = 'i686-pc-windows-msvc'
}
$Triple = $Triples[$Arch]
$Root = Split-Path -Parent $PSScriptRoot

function Invoke-Checked {
    param([string]$File, [string[]]$Arguments)
    Write-Host "> $File $($Arguments -join ' ')"
    & $File @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$File $($Arguments -join ' ') failed with exit code $LASTEXITCODE"
    }
}

function Get-RunnerArch {
    switch ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
        'X64' { 'x64' }
        'Arm64' { 'arm64' }
        default { throw "unsupported runner architecture $_" }
    }
}

function Find-Dumpbin {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) { throw "vswhere.exe not found at $vswhere" }
    $found = & $vswhere -latest -products * -find 'VC\Tools\MSVC\**\bin\Host*\*\dumpbin.exe'
    if ($LASTEXITCODE -ne 0 -or -not $found) { throw 'dumpbin.exe not found (MSVC tools missing?)' }
    @($found)[0]
}

Push-Location $Root
try {
    Invoke-Checked 'rustup' @('target', 'add', $Triple)

    $runner = Get-RunnerArch
    $native = ($Arch -eq $runner) -or ($Arch -eq 'x86' -and $runner -eq 'x64')
    if ($native) {
        Invoke-Checked 'cargo' @('test', '--workspace', '--target', $Triple)
    }
    else {
        Write-Host "cargo test not run: $Arch binaries cannot execute on a $runner runner (build only)."
    }

    Invoke-Checked 'cargo' @('build', '--release', '--workspace', '--target', $Triple)

    $dll = Join-Path $Root "target\$Triple\release\kotoscope_tip.dll"
    $exe = Join-Path $Root "target\$Triple\release\kotoscope-server.exe"
    foreach ($f in @($dll, $exe)) {
        if (-not (Test-Path $f)) { throw "build output missing: $f" }
    }

    $dumpbin = Find-Dumpbin
    $exports = & $dumpbin /nologo /exports $dll
    if ($LASTEXITCODE -ne 0) { throw "dumpbin failed with exit code $LASTEXITCODE" }
    foreach ($name in 'DllGetClassObject', 'DllCanUnloadNow', 'DllRegisterServer', 'DllUnregisterServer') {
        if (-not ($exports | Select-String -SimpleMatch -Pattern " $name")) {
            throw "kotoscope_tip.dll does not export $name"
        }
    }
    Write-Host 'exports OK'

    if ($RegisterCycle) {
        if (-not $native) { throw '-RegisterCycle needs a DLL of the runner architecture' }
        $principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
        if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
            throw '-RegisterCycle requires an elevated shell'
        }
        # x86 DLLs are registered by the 32-bit regsvr32 and land in the WOW6432Node view.
        $regsvr = if ($Arch -eq 'x86') { "$env:WINDIR\SysWOW64\regsvr32.exe" } else { "$env:WINDIR\System32\regsvr32.exe" }
        $classes = if ($Arch -eq 'x86') { 'HKLM:\SOFTWARE\WOW6432Node\Classes\CLSID' } else { 'HKLM:\SOFTWARE\Classes\CLSID' }
        $comKey = "$classes\$Clsid\InprocServer32"
        $tipKey = "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$Clsid"

        Invoke-Checked $regsvr @('/s', $dll)
        foreach ($k in @($comKey, $tipKey)) {
            if (-not (Test-Path $k)) { throw "registration did not create $k" }
        }
        $inproc = (Get-ItemProperty -Path $comKey).'(default)'
        if ($inproc -ne $dll) { throw "InprocServer32 is '$inproc', expected '$dll'" }
        $model = (Get-ItemProperty -Path $comKey).ThreadingModel
        if ($model -ne 'Apartment') { throw "ThreadingModel is '$model', expected 'Apartment'" }
        Write-Host 'register OK'

        Invoke-Checked $regsvr @('/u', '/s', $dll)
        $left = @(@("$classes\$Clsid", $tipKey) | Where-Object { Test-Path $_ })
        if ($left.Count -gt 0) {
            # Show what is left (values and subkeys) so that the cause can be found from the log.
            foreach ($k in $left) {
                Write-Host "--- left behind: $k"
                Get-Item -Path $k | Format-List | Out-String | Write-Host
                Get-ChildItem -Path $k -Recurse -ErrorAction SilentlyContinue | Format-List | Out-String | Write-Host
            }
            throw "unregistration left $($left -join ', ') behind"
        }
        Write-Host 'unregister OK (no registry leftovers)'
    }
}
finally {
    Pop-Location
}
