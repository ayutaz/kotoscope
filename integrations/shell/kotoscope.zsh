# KotoScope シェル連携（zsh）
#
# ~/.zshrc に次の1行を足す:
#   source /path/to/kotoscope/integrations/shell/kotoscope.zsh
#
# カレントディレクトリが変わったとき（と、この source 時に1回）、
#   kotoscope context hint --path "$PWD" --app <app-id> --quiet
# をバックグラウンドで呼ぶ。プロンプトは待たせない。通信はしない。
#
# 環境変数:
#   KOTOSCOPE_BIN      実行ファイル（既定: kotoscope。名前なら PATH から探す）
#   KOTOSCOPE_DISABLE  1 なら何もしない（呼び出しのたびに見る）

# 端末アプリの識別子。規則は全シェル共通（README の表を参照）。
__kotoscope_app_id() {
  emulate -L zsh
  case ${TERM_PROGRAM-} in
    iTerm.app)      print -r -- iterm2; return ;;
    Apple_Terminal) print -r -- apple-terminal; return ;;
    vscode)         print -r -- vscode; return ;;
  esac
  if [[ -n ${WT_SESSION-} ]]; then
    print -r -- windows-terminal
  else
    print -r -- terminal
  fi
}

# 現ディレクトリを1回送る。kotoscope が無ければ黙って何もしない。
__kotoscope_send() {
  emulate -L zsh
  local bin=${KOTOSCOPE_BIN:-kotoscope}
  if [[ $bin == */* ]]; then
    [[ -f $bin && -x $bin ]] || return 0
  else
    whence -p -- "$bin" >/dev/null 2>&1 || return 0
  fi
  local app
  app=$(__kotoscope_app_id)
  { command -- "$bin" context hint --path "$PWD" --app "$app" --quiet } \
    </dev/null >/dev/null 2>&1 &!
  return 0
}

# PWD が前回送ったものと違うときだけ送る。
__kotoscope_chpwd() {
  emulate -L zsh
  [[ ${KOTOSCOPE_DISABLE-} == 1 ]] && return 0
  [[ $PWD == "${__kotoscope_last_pwd-}" ]] && return 0
  typeset -g __kotoscope_last_pwd=$PWD
  __kotoscope_send
}

autoload -Uz add-zsh-hook
# add-zsh-hook は同じ関数を二重に登録しないので、二重 source でも1回だけ。
add-zsh-hook chpwd __kotoscope_chpwd

# 起動時（source 時）にも現ディレクトリで1回送る。
__kotoscope_chpwd
