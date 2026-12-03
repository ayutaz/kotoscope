# KotoScope シェル連携（PowerShell 7+ / Windows PowerShell 5.1）
#
# $PROFILE に次の1行を足す:
#   . /path/to/kotoscope/integrations/shell/kotoscope.ps1
#
# prompt 関数を包み、カレントディレクトリが前回送ったものと違うとき（と、この
# 読み込み時に1回）だけ
#   kotoscope context hint --path <PWD> --app <app-id> --quiet
# を非同期に起動する（終了を待たない）。プロンプトは待たせない。通信はしない。
# 元の prompt の結果をそのまま返す。
#
# 環境変数:
#   KOTOSCOPE_BIN      実行ファイル（既定: kotoscope。名前なら PATH から探す）
#   KOTOSCOPE_DISABLE  1 なら何もしない（呼び出しのたびに見る）

# 端末アプリの識別子。規則は全シェル共通（README の表を参照）。
function global:__KotoscopeAppId {
    switch -CaseSensitive ("$env:TERM_PROGRAM") {
        'iTerm.app'      { return 'iterm2' }
        'Apple_Terminal' { return 'apple-terminal' }
        'vscode'         { return 'vscode' }
    }
    if ("$env:WT_SESSION" -ne '') { return 'windows-terminal' }
    return 'terminal'
}

# Windows PowerShell 5.1（.NET Framework）には ArgumentList が無いので、
# 1つの文字列に組み立てるときの引用（MSVCRT の規則）。
function global:__KotoscopeQuoteArg([string]$a) {
    if ($a -ne '' -and $a -notmatch '[\s"]') { return $a }
    $escaped = ($a -replace '(\\*)"', '$1$1\"') -replace '(\\+)$', '$1$1'
    return '"' + $escaped + '"'
}

# 現ディレクトリを1回送る。kotoscope が無ければ黙って何もしない。
function global:__KotoscopeSend([string]$Path) {
    $bin = if ("$env:KOTOSCOPE_BIN" -ne '') { $env:KOTOSCOPE_BIN } else { 'kotoscope' }
    $cmd = Get-Command -Name $bin -CommandType Application -ErrorAction Ignore |
        Select-Object -First 1
    if ($null -eq $cmd) { return }

    $argv = @('context', 'hint', '--path', $Path, '--app', (__KotoscopeAppId), '--quiet')
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $cmd.Path
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    # 出力は端末に出さず、非同期に読み捨てる（パイプが詰まって止まらないように）。
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    if ($null -ne $psi.PSObject.Properties['ArgumentList']) {
        foreach ($a in $argv) { $psi.ArgumentList.Add($a) }
    } else {
        $psi.Arguments = ($argv | ForEach-Object { __KotoscopeQuoteArg $_ }) -join ' '
    }
    $p = [System.Diagnostics.Process]::Start($psi)
    $p.StandardInput.Close()
    $p.BeginOutputReadLine()
    $p.BeginErrorReadLine()
    # WaitForExit はしない。
}

# PWD が前回送ったものと違うときだけ送る。ファイルシステム以外の場所では送らない。
function global:__KotoscopeOnPrompt {
    if ("$env:KOTOSCOPE_DISABLE" -eq '1') { return }
    $loc = Get-Location
    if ($loc.Provider.Name -ne 'FileSystem') { return }
    $path = $loc.ProviderPath
    if ($path -ceq $global:__KotoscopeLastPwd) { return }
    $global:__KotoscopeLastPwd = $path
    # 黙るのは仕様（kotoscope が無い・起動できないときにプロンプトを汚さない）。
    try { __KotoscopeSend $path } catch { }
}

# 元の prompt を1回だけ保存して包む（二重読み込みで二重に包まない）。
if (-not (Test-Path Variable:global:__KotoscopeOriginalPrompt)) {
    $global:__KotoscopeOriginalPrompt = $function:prompt
    function global:prompt {
        # 元の prompt が $LASTEXITCODE を表示に使えるよう、先に元の prompt を呼ぶ。
        $orig = $global:__KotoscopeOriginalPrompt
        $result = if ($null -ne $orig) {
            & $orig
        } else {
            "PS $($executionContext.SessionState.Path.CurrentLocation)$('>' * ($nestedPromptLevel + 1)) "
        }
        $savedExit = $global:LASTEXITCODE
        __KotoscopeOnPrompt
        $global:LASTEXITCODE = $savedExit
        return $result
    }
}

# 読み込み時にも現ディレクトリで1回送る。
__KotoscopeOnPrompt
