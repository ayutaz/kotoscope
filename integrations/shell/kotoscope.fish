# KotoScope シェル連携（fish 3.0+）
#
# ~/.config/fish/config.fish に次の1行を足す:
#   source /path/to/kotoscope/integrations/shell/kotoscope.fish
#
# カレントディレクトリが変わったとき（と、この source 時に1回）、
#   kotoscope context hint --path "$PWD" --app <app-id> --quiet
# をバックグラウンドで呼ぶ。プロンプトは待たせない。通信はしない。
#
# 環境変数:
#   KOTOSCOPE_BIN      実行ファイル（既定: kotoscope。名前なら PATH から探す）
#   KOTOSCOPE_DISABLE  1 なら何もしない（呼び出しのたびに見る）

# 端末アプリの識別子。規則は全シェル共通（README の表を参照）。
function __kotoscope_app_id
    set -l tp
    set -q TERM_PROGRAM; and set tp $TERM_PROGRAM
    switch "$tp"
        case iTerm.app
            echo iterm2
        case Apple_Terminal
            echo apple-terminal
        case vscode
            echo vscode
        case '*'
            if set -q WT_SESSION; and test -n "$WT_SESSION"
                echo windows-terminal
            else
                echo terminal
            end
    end
end

# 現ディレクトリを1回送る。kotoscope が無ければ黙って何もしない。
function __kotoscope_send
    set -l bin kotoscope
    if set -q KOTOSCOPE_BIN; and test -n "$KOTOSCOPE_BIN"
        set bin $KOTOSCOPE_BIN
    end
    if string match -q -- '*/*' $bin
        test -f $bin; and test -x $bin; or return 0
    else
        # 関数ではなく実行ファイルだけを探す。
        command -s -- $bin >/dev/null 2>&1; or return 0
    end
    set -l app (__kotoscope_app_id)
    command $bin context hint --path $PWD --app $app --quiet </dev/null >/dev/null 2>&1 &
    # ジョブ表から外し、完了通知を出さない。
    disown $last_pid 2>/dev/null
    return 0
end

# PWD が前回送ったものと違うときだけ送る。
function __kotoscope_on_pwd --on-variable PWD
    if set -q KOTOSCOPE_DISABLE; and test "$KOTOSCOPE_DISABLE" = 1
        return 0
    end
    if set -q __kotoscope_last_pwd; and test "$__kotoscope_last_pwd" = "$PWD"
        return 0
    end
    set -g __kotoscope_last_pwd $PWD
    __kotoscope_send
end

# 起動時（source 時）にも現ディレクトリで1回送る。
# 関数は定義し直しになるだけなので、二重 source でも二重登録にならない。
__kotoscope_on_pwd
