#Requires -Version 5.1
<#
.SYNOPSIS
    KotoScope の Windows IME（TSF テキストサービス）を手動でインストールする。

.DESCRIPTION
    build.ps1 が集めた成果物（dist\<arch>\）を Program Files にコピーし、
    ALL APPLICATION PACKAGES に読み取り・実行権を付け、regsvr32 で登録し、
    kotoscope-server.exe をログオン時に自動起動するよう HKLM の Run キーに登録する。

    - 管理者権限の 64bit PowerShell で実行すること（Windows PowerShell 5.1 / PowerShell 7 のどちらでもよい）。
    - 64bit 版 DLL と exe は %ProgramFiles%\KotoScope\ に置く。
    - 32bit 版 DLL（dist\x86\kotoscope_tip.dll）があれば %ProgramFiles(x86)%\KotoScope\ に置き、
      同じ CLSID で 32bit 側にも登録する（docs/research/native-ime-platforms.md 1.4。%WINDIR%\IME は使えない）。
    - サーバは管理者のシェルからは起動しない（昇格したまま動いてしまうため）。
      再サインインするか、昇格していないシェルから起動する（README の「サーバの起動」）。

    状態: 作成済み・実機確認待ち（Windows 上で実行していない）。

.PARAMETER SourceDir
    成果物のディレクトリ。既定は platforms\windows\dist（build.ps1 の出力先）。
    <SourceDir>\<Arch>\kotoscope_tip.dll と <SourceDir>\<Arch>\kotoscope-server.exe を必須とし、
    <SourceDir>\x86\kotoscope_tip.dll は任意。

.PARAMETER Arch
    64bit 側のアーキテクチャ（x64 または arm64）。既定は OS のネイティブアーキテクチャ。

.PARAMETER SkipX86
    32bit 版 DLL があってもインストールしない。

.PARAMETER NoAutoStart
    Run キーにサーバの自動起動を登録しない。

.EXAMPLE
    # 管理者の PowerShell で
    powershell -ExecutionPolicy Bypass -File .\platforms\windows\scripts\install.ps1

.EXAMPLE
    .\install.ps1 -SourceDir D:\kotoscope-dist -Arch arm64 -SkipX86
#>
[CmdletBinding()]
param(
    [string]$SourceDir = (Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'),

    [ValidateSet('x64', 'arm64')]
    [string]$Arch,

    [switch]$SkipX86,

    [switch]$NoAutoStart
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

# --- 定数（platforms/windows/crates/kotoscope-tip の実装と一致させる） -----------------------------
$Clsid        = '{C9C9590E-086F-4659-938E-83448A93A5C1}'
$TipDllName   = 'kotoscope_tip.dll'
$ServerName   = 'kotoscope-server'
$ServerExe    = "$ServerName.exe"
$RunKey       = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run'
$RunValueName = 'KotoScopeServer'
# ALL APPLICATION PACKAGES（AppContainer = ストアアプリ等）。TIP は AppContainer のアプリにも読み込まれる。
# ALL RESTRICTED APPLICATION PACKAGES（S-1-15-2-2、LPAC）は IME の読み込み要件が調査で未確認のため付与しない。
# 実機で必要と分かったら、ここと kotoscope-win-ipc の PipeSecurity::allow_lpac を合わせて変える。
$AllAppPackages = '*S-1-15-2-1'

# --- 共通の関数 ---------------------------------------------------------------------------------------
function Assert-Windows {
    if ($env:OS -ne 'Windows_NT') {
        throw 'このスクリプトは Windows 専用です。'
    }
}

function Assert-Administrator {
    $principal = New-Object Security.Principal.WindowsPrincipal ([Security.Principal.WindowsIdentity]::GetCurrent())
    if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw '管理者権限が必要です。「管理者として実行」した PowerShell から実行してください。'
    }
}

function Assert-64BitProcess {
    # 32bit の PowerShell では System32 が SysWOW64 に振り替えられ、64bit 側を登録できない。
    if (-not [Environment]::Is64BitProcess) {
        throw '64bit の PowerShell で実行してください（32bit の PowerShell では 64bit 版 DLL を登録できません）。'
    }
}

function Get-NativeArch {
    # x64 エミュレーション下の PowerShell（ARM64 版 Windows）でも OS 本来の値を得るため、
    # プロセスの環境変数ではなくシステム環境変数（レジストリ）を読む。
    $envKey = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
    $value = (Get-ItemProperty -Path $envKey -Name PROCESSOR_ARCHITECTURE).PROCESSOR_ARCHITECTURE
    switch ($value) {
        'AMD64' { return 'x64' }
        'ARM64' { return 'arm64' }
        default { throw "対応していない OS アーキテクチャです: $value（x64 または ARM64 の Windows 11 が対象）" }
    }
}

function Get-PeMachine {
    param([Parameter(Mandatory)][string]$Path)
    # PE ヘッダの Machine を読む: x64=0x8664, ARM64（ARM64X を含む）=0xAA64, x86=0x014C
    $bytes = [System.IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 0x40 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
        throw "PE ファイルではありません: $Path"
    }
    $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
    if ($peOffset -lt 0 -or $peOffset + 6 -gt $bytes.Length -or
        [BitConverter]::ToUInt32($bytes, $peOffset) -ne 0x00004550) {
        throw "PE ヘッダが読めません: $Path"
    }
    switch ([BitConverter]::ToUInt16($bytes, $peOffset + 4)) {
        0x8664 { return 'x64' }
        0xAA64 { return 'arm64' }
        0x014C { return 'x86' }
        default { return ('unknown(0x{0:X4})' -f $_) }
    }
}

function Assert-PeMachine {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][string]$Expected)
    $actual = Get-PeMachine -Path $Path
    if ($actual -ne $Expected) {
        throw "$Path は $actual 向けのバイナリです（期待: $Expected）。build.ps1 の -Arch と install.ps1 の -Arch を確認してください。"
    }
}

function Invoke-Native {
    # 外部コマンドを実行し、終了コードが 0 以外なら止める（set -e 相当）。
    param([Parameter(Mandatory)][string]$FilePath, [string[]]$Arguments = @())
    & $FilePath @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$FilePath $($Arguments -join ' ') が終了コード $LASTEXITCODE で失敗しました。"
    }
}

function Invoke-Regsvr32 {
    param(
        [Parameter(Mandatory)][string]$Regsvr32,
        [Parameter(Mandatory)][string]$DllPath,
        [switch]$Unregister
    )
    # regsvr32 は GUI アプリなので & では終了を待たない。Start-Process -Wait で終了コードを取る。
    $argList = @('/s')
    if ($Unregister) { $argList += '/u' }
    $argList += "`"$DllPath`""
    $p = Start-Process -FilePath $Regsvr32 -ArgumentList $argList -Wait -PassThru -NoNewWindow
    if ($p.ExitCode -ne 0) {
        # regsvr32 の終了コード: 1=引数不正 2=OleInitialize 失敗 3=LoadLibrary 失敗
        #                       4=エントリポイントが無い 5=DllRegisterServer/DllUnregisterServer が失敗
        $hint = switch ($p.ExitCode) {
            3 { 'DLL を読み込めません（アーキテクチャ違い、依存 DLL の不足、ファイルの破損）。' }
            4 { 'DllRegisterServer / DllUnregisterServer が見つかりません。' }
            5 { 'DllRegisterServer / DllUnregisterServer がエラーを返しました。' }
            default { '' }
        }
        $verb = if ($Unregister) { '登録解除' } else { '登録' }
        throw "regsvr32 による$verb に失敗しました（$Regsvr32、終了コード $($p.ExitCode)）: $DllPath $hint"
    }
}

function Add-MoveFileExType {
    if (-not ('KotoScope.NativeMethods' -as [type])) {
        Add-Type -Namespace KotoScope -Name NativeMethods -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
public static extern bool MoveFileEx(string lpExistingFileName, string lpNewFileName, int dwFlags);
'@
    }
}

function Register-DeleteOnReboot {
    param([Parameter(Mandatory)][string]$Path)
    Add-MoveFileExType
    $MOVEFILE_DELAY_UNTIL_REBOOT = 0x4
    if (-not [KotoScope.NativeMethods]::MoveFileEx($Path, $null, $MOVEFILE_DELAY_UNTIL_REBOOT)) {
        $err = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw "再起動後の削除を予約できませんでした（Win32 エラー $err）: $Path"
    }
}

function Copy-ReplacingInUse {
    # 読み込み中の DLL・実行中の exe は上書きも削除もできないが、同じボリューム内での名前変更はできる。
    # 古いファイルを別名に退避して再起動後の削除を予約し、新しいファイルを置く。
    param([Parameter(Mandatory)][string]$Source, [Parameter(Mandatory)][string]$Destination)
    try {
        Copy-Item -LiteralPath $Source -Destination $Destination -Force
        return
    } catch {
        if (-not (Test-Path -LiteralPath $Destination)) { throw }
    }
    $stamp = Get-Date -Format 'yyyyMMddHHmmss'
    $old = "$Destination.$stamp.old"
    Write-Warning "$Destination は使用中のため上書きできません。$old に退避し、再起動後に削除します。"
    Rename-Item -LiteralPath $Destination -NewName (Split-Path -Leaf $old)
    Register-DeleteOnReboot -Path $old
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
    $script:RebootRecommended = $true
}

function Grant-AppContainerReadExecute {
    param([Parameter(Mandatory)][string]$Path, [switch]$Directory)
    $perm = if ($Directory) { "${AllAppPackages}:(OI)(CI)(RX)" } else { "${AllAppPackages}:(RX)" }
    Invoke-Native -FilePath "$env:WINDIR\System32\icacls.exe" -Arguments @($Path, '/grant', $perm, '/Q')
}

function Stop-KotoScopeServer {
    # 全ユーザーのサーバを止める（exe を置き換えるため）。各ユーザーは再サインインで新しいサーバが起動する。
    $procs = @(Get-Process -Name $ServerName -ErrorAction SilentlyContinue)
    if ($procs.Count -eq 0) { return }
    Write-Host "実行中の $ServerExe を停止します（$($procs.Count) 個）。"
    $procs | Stop-Process -Force
    $procs | Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
    if (@(Get-Process -Name $ServerName -ErrorAction SilentlyContinue).Count -gt 0) {
        throw "$ServerExe を停止できませんでした。タスクマネージャーで終了してから再実行してください。"
    }
}

function Assert-ClsidRegistered {
    param([Parameter(Mandatory)][string]$ClassesRoot, [Parameter(Mandatory)][string]$ExpectedDll)
    $key = "$ClassesRoot\CLSID\$Clsid\InprocServer32"
    if (-not (Test-Path -LiteralPath $key)) {
        throw "登録を確認できません: $key がありません。"
    }
    $default = (Get-Item -LiteralPath $key).GetValue('')
    if ($default -ne $ExpectedDll) {
        throw "登録を確認できません: $key の既定値が '$default' です（期待: '$ExpectedDll'）。"
    }
}

# --- 本体 ----------------------------------------------------------------------------------------------
$script:RebootRecommended = $false
try {
    Assert-Windows
    Assert-Administrator
    Assert-64BitProcess

    $nativeArch = Get-NativeArch
    if (-not $Arch) { $Arch = $nativeArch }
    if ($Arch -eq 'arm64' -and $nativeArch -ne 'arm64') {
        throw 'ARM64 版は ARM64 の Windows にしかインストールできません。'
    }
    if ($Arch -eq 'x64' -and $nativeArch -eq 'arm64') {
        # ARM64 版 Windows では、x64 アプリは x64 DLL しか、ARM64 アプリは ARM64 DLL しか読めない。
        # 両方に読ませるには ARM64X が必要だが、まだ作っていない（README「32bit / ARM64 / ARM64X」）。
        Write-Warning 'ARM64 の Windows に x64 版を入れます。ARM64 ネイティブのアプリでは KotoScope が読み込まれません。'
    }

    $SourceDir = (Resolve-Path -LiteralPath $SourceDir).ProviderPath
    $src64Dir  = Join-Path $SourceDir $Arch
    $srcDll64  = Join-Path $src64Dir $TipDllName
    $srcServer = Join-Path $src64Dir $ServerExe
    foreach ($f in @($srcDll64, $srcServer)) {
        if (-not (Test-Path -LiteralPath $f -PathType Leaf)) {
            throw "成果物がありません: $f（先に build.ps1 -Arch $Arch を実行してください）"
        }
    }
    Assert-PeMachine -Path $srcDll64 -Expected $Arch
    Assert-PeMachine -Path $srcServer -Expected $Arch

    $srcDll32 = Join-Path (Join-Path $SourceDir 'x86') $TipDllName
    $install32 = $false
    if (-not $SkipX86) {
        if (Test-Path -LiteralPath $srcDll32 -PathType Leaf) {
            Assert-PeMachine -Path $srcDll32 -Expected 'x86'
            $install32 = $true
        } else {
            Write-Warning "32bit 版 DLL（$srcDll32）が無いため、32bit アプリでは KotoScope が使えません。build.ps1 -Arch x86 で作れます。"
        }
    }

    $dir64 = Join-Path $env:ProgramFiles 'KotoScope'
    $dir32 = Join-Path ${env:ProgramFiles(x86)} 'KotoScope'
    $dll64 = Join-Path $dir64 $TipDllName
    $dll32 = Join-Path $dir32 $TipDllName
    $server = Join-Path $dir64 $ServerExe

    Stop-KotoScopeServer

    # 64bit 側（x64 または ARM64）
    Write-Host "コピー: $dir64"
    New-Item -ItemType Directory -Path $dir64 -Force | Out-Null
    Copy-ReplacingInUse -Source $srcDll64 -Destination $dll64
    Copy-ReplacingInUse -Source $srcServer -Destination $server
    Grant-AppContainerReadExecute -Path $dir64 -Directory
    Grant-AppContainerReadExecute -Path $dll64
    Grant-AppContainerReadExecute -Path $server

    # 32bit 側（同じ CLSID で WOW64 のレジストリにも登録する）
    if ($install32) {
        Write-Host "コピー: $dir32"
        New-Item -ItemType Directory -Path $dir32 -Force | Out-Null
        Copy-ReplacingInUse -Source $srcDll32 -Destination $dll32
        Grant-AppContainerReadExecute -Path $dir32 -Directory
        Grant-AppContainerReadExecute -Path $dll32
    }

    # 登録（DllRegisterServer が CLSID・TSF プロファイル・カテゴリを登録する。レジストリへは直接書かない）
    Write-Host "登録: $dll64"
    Invoke-Regsvr32 -Regsvr32 "$env:WINDIR\System32\regsvr32.exe" -DllPath $dll64
    Assert-ClsidRegistered -ClassesRoot 'HKLM:\SOFTWARE\Classes' -ExpectedDll $dll64
    if ($install32) {
        Write-Host "登録: $dll32"
        Invoke-Regsvr32 -Regsvr32 "$env:WINDIR\SysWOW64\regsvr32.exe" -DllPath $dll32
        Assert-ClsidRegistered -ClassesRoot 'HKLM:\SOFTWARE\WOW6432Node\Classes' -ExpectedDll $dll32
    }
    $tipKey = "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$Clsid"
    if (-not (Test-Path -LiteralPath $tipKey)) {
        throw "TSF への登録を確認できません: $tipKey がありません（DllRegisterServer の RegisterProfile が失敗した可能性）。"
    }

    # サーバの自動起動: HKLM の Run キー。全ユーザーのログオン時に、そのユーザーの通常（中整合性・非昇格）の
    # トークンで起動する。理由と代替（タスクスケジューラ）は README「サーバの自動起動」。
    if ($NoAutoStart) {
        if (Get-ItemProperty -Path $RunKey -Name $RunValueName -ErrorAction SilentlyContinue) {
            Remove-ItemProperty -Path $RunKey -Name $RunValueName
        }
        Write-Host 'サーバの自動起動は登録しません（-NoAutoStart）。'
    } else {
        New-ItemProperty -Path $RunKey -Name $RunValueName -PropertyType String -Value "`"$server`"" -Force | Out-Null
        Write-Host "自動起動を登録しました: $RunKey\$RunValueName"
    }

    Write-Host ''
    Write-Host 'インストールが完了しました。' -ForegroundColor Green
    Write-Host '次の手順:'
    Write-Host '  1. サインアウトして再サインインする（Run キーからサーバが起動する）。'
    Write-Host '     すぐに試すときは、管理者ではない普通の PowerShell から次を実行する（このウィンドウからは起動しない）:'
    Write-Host "       Start-Process '$server'"
    Write-Host '  2. 設定 > 時刻と言語 > 言語と地域 > 日本語 > 言語のオプション > キーボードの追加 で KotoScope を追加する。'
    Write-Host '  注意: 変換できるのは KotoScope 辞書の語・かな・英数だけです（一般の文の漢字変換はまだできません）。'
    Write-Host '  サーバのログ: %LOCALAPPDATA%\KotoScope\logs\server.log'
    if ($script:RebootRecommended) {
        Write-Warning '使用中だった古いファイルを退避しました。すべてのアプリで新しい DLL を使うには再起動してください。'
    }
} catch {
    Write-Host ''
    Write-Host "インストールに失敗しました: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host '途中まで入ったものは uninstall.ps1 で取り除けます。'
    exit 1
}
