# shellcheck shell=bash
# KotoScope シェル連携（bash）
#
# ~/.bashrc に次の1行を足す:
#   source /path/to/kotoscope/integrations/shell/kotoscope.bash
#
# プロンプト表示のたびに PWD を確かめ、前回送ったものと違うとき（と、この
# source 時に1回）だけ
#   kotoscope context hint --path "$PWD" --app <app-id> --quiet
# をバックグラウンドで呼ぶ。プロンプトは待たせない。通信はしない。
#
# 環境変数:
#   KOTOSCOPE_BIN      実行ファイル（既定: kotoscope。名前なら PATH から探す）
#   KOTOSCOPE_DISABLE  1 なら何もしない（呼び出しのたびに見る）

# 端末アプリの識別子。規則は全シェル共通（README の表を参照）。
__kotoscope_app_id() {
	case ${TERM_PROGRAM-} in
	iTerm.app) echo iterm2 ;;
	Apple_Terminal) echo apple-terminal ;;
	vscode) echo vscode ;;
	*)
		if [[ -n ${WT_SESSION-} ]]; then
			echo windows-terminal
		else
			echo terminal
		fi
		;;
	esac
}

# 現ディレクトリを1回送る。kotoscope が無ければ黙って何もしない。
__kotoscope_send() {
	local bin=${KOTOSCOPE_BIN:-kotoscope}
	if [[ $bin == */* ]]; then
		[[ -f $bin && -x $bin ]] || return 0
	else
		# 関数やエイリアスではなく実行ファイルだけを探す。
		type -P -- "$bin" >/dev/null 2>&1 || return 0
	fi
	local app
	app=$(__kotoscope_app_id)
	# サブシェルの中で & すると、対話シェルのジョブ表にも完了通知にも出ない。
	(command -- "$bin" context hint --path "$PWD" --app "$app" --quiet \
		</dev/null >/dev/null 2>&1 &)
	return 0
}

# PROMPT_COMMAND から呼ぶ。直前のコマンドの終了コードは変えない。
__kotoscope_prompt_hook() {
	local __kotoscope_status=$?
	if [[ ${KOTOSCOPE_DISABLE-} != 1 && $PWD != "${__kotoscope_last_pwd-}" ]]; then
		__kotoscope_last_pwd=$PWD
		__kotoscope_send
	fi
	return "$__kotoscope_status"
}

# PROMPT_COMMAND に1回だけ登録する。既存の内容は保つ。
# bash 5.1+ の配列形式なら要素として、文字列なら改行区切りで末尾に足す。
__kotoscope_register() {
	local hook=__kotoscope_prompt_hook decl c
	decl=$(declare -p PROMPT_COMMAND 2>/dev/null)
	if [[ $decl == "declare -a"* ]]; then
		for c in "${PROMPT_COMMAND[@]}"; do
			[[ $c == "$hook" ]] && return 0
		done
		PROMPT_COMMAND+=("$hook")
	else
		case $'\n'"${PROMPT_COMMAND-}"$'\n' in
		*[$'\n'\;\ ]"$hook"[$'\n'\;\ ]*) return 0 ;;
		esac
		if [[ -n ${PROMPT_COMMAND-} ]]; then
			PROMPT_COMMAND=${PROMPT_COMMAND}$'\n'$hook
		else
			PROMPT_COMMAND=$hook
		fi
	fi
}

__kotoscope_register
unset -f __kotoscope_register

# 起動時（source 時）にも現ディレクトリで1回送る。
# source 自体の終了コードは 0 にする（直前の $? を持ち越さない）。
__kotoscope_prompt_hook || true
