#Requires -Version 5.1
<#
.SYNOPSIS
    KotoScope の Windows IME（TSF テキストサービス）をアンインストールし、残骸が無いことを確かめる。

.DESCRIPTION
    1. 全ユーザーの kotoscope-server.exe を止める。
    2. regsvr32 /u /s で 64bit 版と 32bit 版の登録を解除する（DllUnregisterServer がカテゴリを個別に外し、
       UnregisterProfile し、CLSID キーを消す）。
    3. HKLM の Run キーから自動起動の値を消す。
    4. %ProgramFiles%\KotoScope と %ProgramFiles(x86)%\KotoScope を消す。
       アプリに読み込まれていて消せない DLL は別名に退避し、再起動後の削除を予約する。
    5. 次のキーが残っていないことを確認し、残っていればエラーで止める。
         HKLM\SOFTWARE\Classes\CLSID\{CLSID}
         HKLM\SOFTWARE\WOW6432Node\Classes\CLSID\{CLSID}
         HKLM\SOFTWARE\Microsoft\CTF\TIP\{CLSID}
         HKLM\SOFTWARE\WOW6432Node\Microsoft\CTF\TIP\{CLSID}
         HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run の KotoScopeServer

    終了コード: 0 = 完了、3010 = 完了したが削除の一部が再起動待ち、1 = 失敗（残骸あり）。

    利用者ごとのデータ（%LOCALAPPDATA%\KotoScope のログ、%APPDATA%\KotoScope の辞書・学習データ・設定）は
    既定では消さない。辞書・学習データは CLI（kotoscope）と共有している。
    状態: 作成済み・実機確認待ち（Windows 上で実行していない）。

.PARAMETER RemoveUserData
    このスクリプトを実行しているユーザーの %LOCALAPPDATA%\KotoScope（ログ）と %APPDATA%\KotoScope
    （辞書・学習データ・設定。CLI と共有）も消す。ほかのユーザーの分と、KOTOSCOPE_HOME で指定した場所は消さない。

.PARAMETER ForceRegistryCleanup
    DLL が既に無いなどで regsvr32 /u が使えないとき、残っている CLSID キーと CTF\TIP キーを直接消す。
    通常の登録解除は DllUnregisterServer に任せること（直接消すのは最後の手段）。

.EXAMPLE
    # 管理者の PowerShell で
    powershell -ExecutionPolicy Bypass -File .\platforms\windows\scripts\uninstall.ps1
#>
[CmdletBinding()]
param(
    [switch]$RemoveUserData,
    [switch]$ForceRegistryCleanup
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

# --- 定数（platforms/windows/crates/kotoscope-tip の実装と一致させる） -----------------------------
$Clsid        = '{C9C9590E-086F-4659-938E-83448A93A5C1}'
$ProfileGuid  = '{B34EE3C8-8809-42D9-ADA8-91DA94B86129}'
$TipDllName   = 'kotoscope_tip.dll'
$ServerName   = 'kotoscope-server'
$ServerExe    = "$ServerName.exe"
$RunKey       = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run'
$RunValueName = 'KotoScopeServer'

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
    if (-not [Environment]::Is64BitProcess) {
        throw '64bit の PowerShell で実行してください（32bit の PowerShell では 64bit 側の登録を解除できません）。'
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
        # 1=引数不正 2=OleInitialize 失敗 3=LoadLibrary 失敗 4=エントリポイントが無い 5=関数がエラーを返した
        $verb = if ($Unregister) { '登録解除' } else { '登録' }
        throw "regsvr32 による$verb に失敗しました（$Regsvr32、終了コード $($p.ExitCode)）: $DllPath"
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

function Stop-KotoScopeServer {
    $procs = @(Get-Process -Name $ServerName -ErrorAction SilentlyContinue)
    if ($procs.Count -eq 0) { return }
    Write-Host "実行中の $ServerExe を停止します（$($procs.Count) 個）。"
    $procs | Stop-Process -Force
    $procs | Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
    if (@(Get-Process -Name $ServerName -ErrorAction SilentlyContinue).Count -gt 0) {
        throw "$ServerExe を停止できませんでした。タスクマネージャーで終了してから再実行してください。"
    }
}

function Remove-InstallDirectory {
    # ディレクトリの中身を消す。消せない（読み込み中の）ファイルは別名に退避して再起動後の削除を予約し、
    # 最後にディレクトリ自体も（空になっていなければ）再起動後の削除を予約する。
    # 予約は登録順に処理されるので、ファイル → ディレクトリの順に予約する。
    param([Parameter(Mandatory)][string]$Dir)
    if (-not (Test-Path -LiteralPath $Dir)) { return }
    Write-Host "削除: $Dir"
    $pending = $false
    foreach ($item in @(Get-ChildItem -LiteralPath $Dir -Recurse -Force -File)) {
        try {
            Remove-Item -LiteralPath $item.FullName -Force
        } catch {
            $target = $item.FullName
            if ($item.Name -notlike '*.old') {
                $target = "$($item.FullName).$(Get-Date -Format 'yyyyMMddHHmmss').old"
                try {
                    Rename-Item -LiteralPath $item.FullName -NewName (Split-Path -Leaf $target)
                } catch {
                    $target = $item.FullName
                }
            }
            Write-Warning "$($item.FullName) は使用中のため、再起動後に削除します。"
            Register-DeleteOnReboot -Path $target
            $pending = $true
        }
    }
    if ($pending) {
        # 空のサブディレクトリを深い順に予約し、最後に本体を予約する
        foreach ($sub in @(Get-ChildItem -LiteralPath $Dir -Recurse -Force -Directory | Sort-Object { $_.FullName.Length } -Descending)) {
            Register-DeleteOnReboot -Path $sub.FullName
        }
        Register-DeleteOnReboot -Path $Dir
        $script:RebootRequired = $true
    } else {
        Remove-Item -LiteralPath $Dir -Recurse -Force
    }
}

function Unregister-View {
    # 1 つのレジストリビュー（64bit または 32bit）の登録を解除する。
    param(
        [Parameter(Mandatory)][string]$Label,
        [Parameter(Mandatory)][string]$ClassesRoot,
        [Parameter(Mandatory)][string]$Regsvr32,
        [Parameter(Mandatory)][string]$DefaultDll
    )
    $inproc = "$ClassesRoot\CLSID\$Clsid\InprocServer32"
    $dll = $DefaultDll
    if (Test-Path -LiteralPath $inproc) {
        # 登録されている DLL のパスを優先する（既定と違う場所に入れた場合にも外せるように）
        $registered = (Get-Item -LiteralPath $inproc).GetValue('')
        if ($registered) { $dll = [Environment]::ExpandEnvironmentVariables($registered) }
    } elseif (-not (Test-Path -LiteralPath $DefaultDll)) {
        return  # 登録も DLL も無い
    }
    if (Test-Path -LiteralPath $dll -PathType Leaf) {
        Write-Host "登録解除（$Label）: $dll"
        Invoke-Regsvr32 -Regsvr32 $Regsvr32 -DllPath $dll -Unregister
    } else {
        $msg = "$Label の DLL（$dll）が無いため regsvr32 /u で登録を解除できません。"
        if ($ForceRegistryCleanup) {
            Write-Warning "$msg -ForceRegistryCleanup によりレジストリを直接消します。"
        } else {
            throw "$msg 同じ版の DLL を元の場所に戻して再実行するか、-ForceRegistryCleanup を付けて再実行してください。"
        }
    }
}

# --- 本体 ----------------------------------------------------------------------------------------------
$script:RebootRequired = $false
try {
    Assert-Windows
    Assert-Administrator
    Assert-64BitProcess

    $dir64 = Join-Path $env:ProgramFiles 'KotoScope'
    $dir32 = Join-Path ${env:ProgramFiles(x86)} 'KotoScope'

    # 1. サーバ停止
    Stop-KotoScopeServer

    # 2. 登録解除（DLL を消す前に行う。regsvr32 /u は DLL を読み込んで DllUnregisterServer を呼ぶ）
    Unregister-View -Label '64bit' -ClassesRoot 'HKLM:\SOFTWARE\Classes' `
        -Regsvr32 "$env:WINDIR\System32\regsvr32.exe" -DefaultDll (Join-Path $dir64 $TipDllName)
    Unregister-View -Label '32bit' -ClassesRoot 'HKLM:\SOFTWARE\WOW6432Node\Classes' `
        -Regsvr32 "$env:WINDIR\SysWOW64\regsvr32.exe" -DefaultDll (Join-Path $dir32 $TipDllName)

    $leftoverKeys = @(
        "HKLM:\SOFTWARE\Classes\CLSID\$Clsid",
        "HKLM:\SOFTWARE\WOW6432Node\Classes\CLSID\$Clsid",
        "HKLM:\SOFTWARE\Microsoft\CTF\TIP\$Clsid",
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\CTF\TIP\$Clsid"
    )
    if ($ForceRegistryCleanup) {
        foreach ($k in $leftoverKeys) {
            if (Test-Path -LiteralPath $k) {
                Write-Warning "直接削除: $k"
                Remove-Item -LiteralPath $k -Recurse -Force
            }
        }
    }

    # 3. 自動起動の値を消す
    if (Get-ItemProperty -Path $RunKey -Name $RunValueName -ErrorAction SilentlyContinue) {
        Write-Host "自動起動を削除: $RunKey\$RunValueName"
        Remove-ItemProperty -Path $RunKey -Name $RunValueName
    }

    # 4. ファイル削除
    Remove-InstallDirectory -Dir $dir64
    Remove-InstallDirectory -Dir $dir32
    if ($RemoveUserData) {
        Write-Warning '利用者データを消します（CLI の kotoscope と共有している辞書・学習データを含む）。'
        Remove-InstallDirectory -Dir (Join-Path $env:LOCALAPPDATA 'KotoScope')
        Remove-InstallDirectory -Dir (Join-Path $env:APPDATA 'KotoScope')
    }

    # 5. 完全削除の確認
    $problems = New-Object System.Collections.Generic.List[string]
    foreach ($k in $leftoverKeys) {
        if (Test-Path -LiteralPath $k) { $problems.Add("レジストリキーが残っています: $k") }
    }
    if (Get-ItemProperty -Path $RunKey -Name $RunValueName -ErrorAction SilentlyContinue) {
        $problems.Add("自動起動の値が残っています: $RunKey\$RunValueName")
    }
    if (-not $script:RebootRequired) {
        foreach ($d in @($dir64, $dir32)) {
            if (Test-Path -LiteralPath $d) { $problems.Add("ディレクトリが残っています: $d") }
        }
    }
    if (@(Get-Process -Name $ServerName -ErrorAction SilentlyContinue).Count -gt 0) {
        $problems.Add("$ServerExe が動いています。")
    }
    if ($problems.Count -gt 0) {
        throw ("アンインストール後に残骸があります:`n  " + ($problems -join "`n  "))
    }

    # 利用者ごとの入力方式の一覧（HKCU 側）は管理者のスクリプトからは全ユーザー分を消せない。
    # 実行中のユーザーの分だけ確認し、残っていれば手順を案内する（エラーにはしない）。
    try {
        $tipId = "0411:$Clsid$ProfileGuid"
        $langs = Get-WinUserLanguageList
        $hit = @($langs | Where-Object { $_.InputMethodTips -contains $tipId })
        if ($hit.Count -gt 0) {
            Write-Warning ("このユーザーの言語設定に KotoScope（$tipId）が残っています。" +
                '設定 > 時刻と言語 > 言語と地域 > 日本語 > 言語のオプション から削除してください。')
        }
    } catch {
        Write-Verbose "言語一覧を確認できませんでした: $($_.Exception.Message)"
    }

    Write-Host ''
    if ($script:RebootRequired) {
        Write-Host 'アンインストールしました。使用中だったファイルは再起動後に削除されます。' -ForegroundColor Yellow
        exit 3010
    }
    Write-Host 'アンインストールしました（登録・自動起動・ファイルの残骸なし）。' -ForegroundColor Green
    exit 0
} catch {
    Write-Host ''
    Write-Host "アンインストールに失敗しました: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
