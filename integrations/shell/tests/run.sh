#!/usr/bin/env bash
# 子シェルへ渡すスクリプトは意図して単一引用符で書く（ここでは展開しない）。
# shellcheck disable=SC2016
# KotoScope シェル連携フックのテスト。
#
# 偽の `kotoscope`（受け取った引数を1呼び出し1行でログに追記するだけの代役）を
# 一時ディレクトリに置き、各シェルを非対話で起動してフックを source → cd →
# プロンプト相当の処理を発火させ、バックグラウンド実行の結果をログで検証する。
#
# 使い方: integrations/shell/tests/run.sh
# 失敗が1件でもあれば非0で終わる。
# fish / pwsh はインストールされていれば同じテストを回す（無ければその旨を表示）。

set -u

HERE=$(cd "$(dirname "$0")" && pwd -P)
HOOK_DIR=$(cd "$HERE/.." && pwd -P)
WAIT_TIMEOUT=${KOTOSCOPE_TEST_TIMEOUT:-5}

PASS=0
FAIL=0
FAILED_NAMES=()

# macOS の /tmp や /var は /private 配下へのシンボリックリンクなので、
# 物理パスに揃えて論理パス ($PWD) と一致させる。
ROOT=$(cd "$(mktemp -d "${TMPDIR:-/tmp}/kotoscope-shell-test.XXXXXX")" && pwd -P)
trap 'rm -rf "$ROOT"' EXIT

FAKEBIN="$ROOT/fakebin"
ALTBIN="$ROOT/altbin"
LOG="$ROOT/calls.log"
ALT_LOG="$ROOT/alt-calls.log"
OUT="$ROOT/out"
DIR_A="$ROOT/a"
DIR_B="$ROOT/dir b"
DIR_C="$ROOT/日本語 c"
mkdir -p "$FAKEBIN" "$ALTBIN" "$DIR_A" "$DIR_B" "$DIR_C"

# 偽の kotoscope: 引数を <arg> 形式でつなげて1行にし、1回の write でログへ追記する。
make_fake() {
	local path=$1 log=$2
	cat >"$path" <<EOF
#!/bin/sh
line=
for a in "\$@"; do line="\$line<\$a>"; done
printf '%s\n' "\$line" >>'$log'
EOF
	chmod +x "$path"
}
make_fake "$FAKEBIN/kotoscope" "$LOG"
make_fake "$ALTBIN/kotoscope-alt" "$ALT_LOG"

BASE_PATH=/usr/bin:/bin

# 期待されるログ1行。
expect_line() { # <path> <app>
	printf '<context><hint><--path><%s><--app><%s><--quiet>' "$1" "$2"
}

pass() {
	PASS=$((PASS + 1))
	printf '  ok   %s\n' "$1"
}

fail() {
	FAIL=$((FAIL + 1))
	FAILED_NAMES+=("$1")
	printf '  FAIL %s\n' "$1"
	shift
	local m
	for m in "$@"; do printf '       %s\n' "$m"; done
}

line_count() {
	if [[ -f $1 ]]; then
		wc -l <"$1" | tr -d ' '
	else
		echo 0
	fi
}

# ログが n 行以上になるまで待つ（タイムアウト付き）。その後、遅れて来る余分な
# 呼び出しを拾うために少し待ってから戻る。
wait_lines() { # <file> <n>
	local file=$1 n=$2 waited=0
	while (($(line_count "$file") < n)); do
		if ((waited >= WAIT_TIMEOUT * 10)); then
			return 1
		fi
		sleep 0.1
		waited=$((waited + 1))
	done
	sleep 0.3
	return 0
}

# ---------------------------------------------------------------------------
# シェルごとのスクリプト生成
# 操作: cd:A|B|C  cdsame  prompt  source  disable  enable
# ---------------------------------------------------------------------------
gen_script() { # <shell> <ops...>
	local sh=$1
	shift
	local op
	case $sh in
	bash)
		printf '%s\n' 'cd "$KT_A" || exit 90' \
			'source "$KT_HOOK" || exit 91' \
			'__kt_prompt() { local __kt_c; for __kt_c in "${PROMPT_COMMAND[@]}"; do eval "$__kt_c"; done; }'
		for op in "$@"; do
			case $op in
			cd:*) printf 'cd "$KT_%s" || exit 92\n' "${op#cd:}" ;;
			cdsame) printf '%s\n' 'cd . || exit 93' ;;
			prompt) printf '%s\n' '__kt_prompt' ;;
			source) printf '%s\n' 'source "$KT_HOOK" || exit 94' ;;
			disable) printf '%s\n' 'export KOTOSCOPE_DISABLE=1' ;;
			enable) printf '%s\n' 'unset KOTOSCOPE_DISABLE' ;;
			*) echo "unknown op $op" >&2 && return 1 ;;
			esac
		done
		;;
	zsh)
		printf '%s\n' 'cd "$KT_A" || exit 90' \
			'source "$KT_HOOK" || exit 91' \
			'__kt_prompt() { local f; for f in $precmd_functions; do $f; done; }'
		for op in "$@"; do
			case $op in
			cd:*) printf 'cd "$KT_%s" || exit 92\n' "${op#cd:}" ;;
			cdsame) printf '%s\n' 'cd . || exit 93' ;;
			prompt) printf '%s\n' '__kt_prompt' ;;
			source) printf '%s\n' 'source "$KT_HOOK" || exit 94' ;;
			disable) printf '%s\n' 'export KOTOSCOPE_DISABLE=1' ;;
			enable) printf '%s\n' 'unset KOTOSCOPE_DISABLE' ;;
			*) echo "unknown op $op" >&2 && return 1 ;;
			esac
		done
		;;
	fish)
		printf '%s\n' 'cd $KT_A; or exit 90' \
			'source $KT_HOOK; or exit 91'
		for op in "$@"; do
			case $op in
			cd:*) printf 'cd $KT_%s; or exit 92\n' "${op#cd:}" ;;
			cdsame) printf '%s\n' 'cd .; or exit 93' ;;
			prompt) printf '%s\n' 'emit fish_prompt' ;;
			source) printf '%s\n' 'source $KT_HOOK; or exit 94' ;;
			disable) printf '%s\n' 'set -gx KOTOSCOPE_DISABLE 1' ;;
			enable) printf '%s\n' 'set -e KOTOSCOPE_DISABLE' ;;
			*) echo "unknown op $op" >&2 && return 1 ;;
			esac
		done
		;;
	pwsh)
		printf '%s\n' '$ErrorActionPreference = "Stop"' \
			'Set-Location -LiteralPath $env:KT_A' \
			'. $env:KT_HOOK'
		for op in "$@"; do
			case $op in
			cd:*) printf 'Set-Location -LiteralPath $env:KT_%s\n' "${op#cd:}" ;;
			cdsame) printf '%s\n' 'Set-Location -LiteralPath .' ;;
			prompt) printf '%s\n' '$null = prompt' ;;
			source) printf '%s\n' '. $env:KT_HOOK' ;;
			disable) printf '%s\n' '$env:KOTOSCOPE_DISABLE = "1"' ;;
			enable) printf '%s\n' 'Remove-Item Env:KOTOSCOPE_DISABLE' ;;
			*) echo "unknown op $op" >&2 && return 1 ;;
			esac
		done
		;;
	esac
}

hook_file() {
	case $1 in
	bash) echo "$HOOK_DIR/kotoscope.bash" ;;
	zsh) echo "$HOOK_DIR/kotoscope.zsh" ;;
	fish) echo "$HOOK_DIR/kotoscope.fish" ;;
	pwsh) echo "$HOOK_DIR/kotoscope.ps1" ;;
	esac
}

# シェルを「まっさらな環境」で起動する。TERM_PROGRAM 等は呼び出し側で明示する。
# 追加の VAR=value は既定値より後ろに置くので、PATH なども上書きできる。
# 結果: $OUT.stdout $OUT.stderr $OUT.rc
run_raw() { # <shell> <script> [VAR=value...]
	local sh=$1 script=$2
	shift 2
	local bin
	bin=$(command -v "$sh")
	local -a cmd
	case $sh in
	bash) cmd=("$bin" --norc --noprofile -c "$script") ;;
	zsh) cmd=("$bin" -f -c "$script") ;;
	fish) cmd=("$bin" --no-config -c "$script") ;;
	pwsh) cmd=("$bin" -NoProfile -NonInteractive -Command "$script") ;;
	esac
	rm -f "$LOG" "$ALT_LOG"
	env -i HOME="$HOME" LANG=en_US.UTF-8 PATH="$FAKEBIN:$BASE_PATH" \
		KT_A="$DIR_A" KT_B="$DIR_B" KT_C="$DIR_C" KT_HOOK="$(hook_file "$sh")" \
		"$@" "${cmd[@]}" >"$OUT.stdout" 2>"$OUT.stderr"
	echo $? >"$OUT.rc"
}

run_ops() { # <shell> <env-assignments (space separated, may be empty)> <ops...>
	local sh=$1 envs=$2
	shift 2
	local script
	script=$(gen_script "$sh" "$@") || return 1
	local -a envarr=()
	if [[ -n $envs ]]; then
		read -r -a envarr <<<"$envs"
	fi
	run_raw "$sh" "$script" ${envarr[@]+"${envarr[@]}"}
}

# 終了コード 0、標準出力・標準エラーとも空であることを確認する。
# 問題があれば説明を stdout に1行ずつ出して 1 を返す。
check_quiet() {
	local rc ok=0
	rc=$(cat "$OUT.rc")
	if [[ $rc != 0 ]]; then
		echo "終了コード: $rc"
		ok=1
	fi
	if [[ -s $OUT.stderr ]]; then
		echo "標準エラー: $(head -c 400 "$OUT.stderr")"
		ok=1
	fi
	if [[ -s $OUT.stdout ]]; then
		echo "標準出力: $(head -c 400 "$OUT.stdout")"
		ok=1
	fi
	return $ok
}

# ログの中身が期待行の集合（順不同・重複も数える）と一致するか。
assert_log() { # <name> <logfile> <expected lines...>
	local name=$1 file=$2
	shift 2
	local n=$#
	local -a msgs=()
	local m
	while IFS= read -r m; do msgs+=("$m"); done < <(check_quiet)
	if ! wait_lines "$file" "$n"; then
		msgs+=("${WAIT_TIMEOUT}s 待っても ${n} 行に達しない（$(line_count "$file") 行）")
	fi
	local expected actual
	expected=$(printf '%s\n' "$@" | LC_ALL=C sort)
	actual=$(if [[ -f $file ]]; then LC_ALL=C sort "$file"; fi)
	if [[ $expected != "$actual" ]]; then
		msgs+=("期待:" "$expected" "実際:" "$actual")
	fi
	if ((${#msgs[@]} == 0)); then
		pass "$name"
	else
		fail "$name" "${msgs[@]}"
	fi
}

# ---------------------------------------------------------------------------
# 全シェル共通のテスト
# ---------------------------------------------------------------------------
common_tests() { # <shell>
	local sh=$1
	local A B C
	A=$(expect_line "$DIR_A" terminal)
	B=$(expect_line "$DIR_B" terminal)
	C=$(expect_line "$DIR_C" terminal)

	run_ops "$sh" ""
	assert_log "$sh: source 時に現ディレクトリで1回送る" "$LOG" "$A"

	run_ops "$sh" "" cd:B prompt
	assert_log "$sh: cd したとき正しい引数で1回だけ呼ぶ（空白入りパス）" "$LOG" "$A" "$B"

	run_ops "$sh" "" cd:B prompt cdsame prompt cd:B prompt prompt cd:C prompt
	assert_log "$sh: 同じディレクトリへの cd・プロンプト再表示では呼ばない" "$LOG" "$A" "$B" "$C"

	run_ops "$sh" "" cd:B prompt cd:A prompt
	assert_log "$sh: 別のディレクトリへ移って戻ったら、戻り先でも呼ぶ" "$LOG" "$A" "$B" "$A"

	run_ops "$sh" "" source cd:B prompt source prompt
	assert_log "$sh: 二重 source しても二重に呼ばない" "$LOG" "$A" "$B"

	# kotoscope が PATH に無い。
	local m msgs=()
	if PATH=$BASE_PATH command -v kotoscope >/dev/null 2>&1; then
		fail "$sh: kotoscope が PATH に無いとき黙る" "前提違反: $BASE_PATH に kotoscope がある"
	else
		run_ops "$sh" "PATH=$BASE_PATH" cd:B prompt cd:C prompt
		msgs=()
		while IFS= read -r m; do msgs+=("$m"); done < <(check_quiet)
		if ((${#msgs[@]} == 0)); then
			pass "$sh: kotoscope が PATH に無いとき、出力も非0終了も無い"
		else
			fail "$sh: kotoscope が PATH に無いとき、出力も非0終了も無い" "${msgs[@]}"
		fi
	fi

	run_ops "$sh" "KOTOSCOPE_BIN=$ROOT/no-such-dir/kotoscope" cd:B prompt
	msgs=()
	while IFS= read -r m; do msgs+=("$m"); done < <(check_quiet)
	sleep 0.3
	if [[ -s $LOG ]]; then msgs+=("PATH 上の kotoscope が使われた: $(cat "$LOG")"); fi
	if ((${#msgs[@]} == 0)); then
		pass "$sh: KOTOSCOPE_BIN が存在しないパスなら黙る（PATH 上のものに落ちない）"
	else
		fail "$sh: KOTOSCOPE_BIN が存在しないパスなら黙る（PATH 上のものに落ちない）" "${msgs[@]}"
	fi

	run_ops "$sh" "KOTOSCOPE_BIN=$ALTBIN/kotoscope-alt" cd:B prompt
	assert_log "$sh: KOTOSCOPE_BIN（絶対パス）で指定したものを使う" "$ALT_LOG" "$A" "$B"
	if [[ -s $LOG ]]; then
		fail "$sh: KOTOSCOPE_BIN 指定時は PATH 上の kotoscope を呼ばない" "$(cat "$LOG")"
	else
		pass "$sh: KOTOSCOPE_BIN 指定時は PATH 上の kotoscope を呼ばない"
	fi

	# コマンド名で指定した場合は PATH から探す。
	run_ops "$sh" "PATH=$ALTBIN:$BASE_PATH KOTOSCOPE_BIN=kotoscope-alt" cd:B prompt
	assert_log "$sh: KOTOSCOPE_BIN（コマンド名）を PATH から探す" "$ALT_LOG" "$A" "$B"

	run_ops "$sh" "TERM_PROGRAM=iTerm.app"
	assert_log "$sh: TERM_PROGRAM=iTerm.app で --app iterm2" "$LOG" "$(expect_line "$DIR_A" iterm2)"
	run_ops "$sh" "TERM_PROGRAM=Apple_Terminal"
	assert_log "$sh: TERM_PROGRAM=Apple_Terminal で --app apple-terminal" "$LOG" "$(expect_line "$DIR_A" apple-terminal)"
	run_ops "$sh" "TERM_PROGRAM=vscode"
	assert_log "$sh: TERM_PROGRAM=vscode で --app vscode" "$LOG" "$(expect_line "$DIR_A" vscode)"
	run_ops "$sh" "WT_SESSION=0d1e2f3a-0000-4000-8000-000000000000"
	assert_log "$sh: WT_SESSION 設定時は --app windows-terminal" "$LOG" "$(expect_line "$DIR_A" windows-terminal)"
	run_ops "$sh" "TERM_PROGRAM=vscode WT_SESSION=0d1e2f3a-0000-4000-8000-000000000000"
	assert_log "$sh: TERM_PROGRAM は WT_SESSION より優先" "$LOG" "$(expect_line "$DIR_A" vscode)"
	run_ops "$sh" "TERM_PROGRAM=WezTerm"
	assert_log "$sh: 未知の TERM_PROGRAM は --app terminal" "$LOG" "$(expect_line "$DIR_A" terminal)"

	run_ops "$sh" "KOTOSCOPE_DISABLE=1" cd:B prompt enable cd:C prompt
	assert_log "$sh: KOTOSCOPE_DISABLE=1 の間は呼ばない" "$LOG" "$C"

	run_ops "$sh" "" disable cd:B prompt enable cd:C prompt
	assert_log "$sh: KOTOSCOPE_DISABLE は呼び出しのたびに見る" "$LOG" "$A" "$C"
}

# ---------------------------------------------------------------------------
# bash 固有: PROMPT_COMMAND の扱い
# ---------------------------------------------------------------------------
bash_tests() {
	local A B m msgs
	A=$(expect_line "$DIR_A" terminal)
	B=$(expect_line "$DIR_B" terminal)

	# 既存の文字列 PROMPT_COMMAND を保ち、末尾に1回だけ足す。
	run_raw bash '
PROMPT_COMMAND="echo pre >>\"$KT_MARK\";"
cd "$KT_A" || exit 90
source "$KT_HOOK" || exit 91
source "$KT_HOOK" || exit 91
cd "$KT_B" || exit 92
eval "$PROMPT_COMMAND"
eval "$PROMPT_COMMAND"
printf "%s\n" "$PROMPT_COMMAND" >"$KT_DUMP"
' KT_MARK="$ROOT/mark" KT_DUMP="$ROOT/dump"
	assert_log "bash: 既存の文字列 PROMPT_COMMAND があっても動く" "$LOG" "$A" "$B"
	msgs=()
	if [[ $(cat "$ROOT/mark" 2>/dev/null) != $'pre\npre' ]]; then
		msgs+=("既存のコマンドが2回実行されていない: $(cat "$ROOT/mark" 2>/dev/null)")
	fi
	if [[ $(head -n 1 "$ROOT/dump") != "echo pre >>\"$ROOT/mark\";" ]]; then
		msgs+=("既存の内容が先頭に残っていない: $(cat "$ROOT/dump")")
	fi
	local occurrences
	occurrences=$(grep -o '__kotoscope_prompt_hook' "$ROOT/dump" | wc -l | tr -d ' ')
	if [[ $occurrences != 1 ]]; then
		msgs+=("フックの登録数が $occurrences（期待 1）")
	fi
	if ((${#msgs[@]} == 0)); then
		pass "bash: 文字列 PROMPT_COMMAND を壊さず、二重 source でも1回だけ登録"
	else
		fail "bash: 文字列 PROMPT_COMMAND を壊さず、二重 source でも1回だけ登録" "${msgs[@]}"
	fi
	rm -f "$ROOT/mark" "$ROOT/dump"

	# 配列形式（bash 5.1+）: 要素として末尾に1回だけ足し、既存の要素を保つ。
	run_raw bash '
PROMPT_COMMAND=("echo one" "echo two")
cd "$KT_A" || exit 90
source "$KT_HOOK" || exit 91
source "$KT_HOOK" || exit 91
declare -p PROMPT_COMMAND >"$KT_DUMP"
printf "%s\n" "${#PROMPT_COMMAND[@]}" "${PROMPT_COMMAND[@]}" >>"$KT_DUMP"
' KT_DUMP="$ROOT/dump"
	msgs=()
	while IFS= read -r m; do msgs+=("$m"); done < <(check_quiet)
	if ! head -n 1 "$ROOT/dump" | grep -q '^declare -a'; then
		msgs+=("配列でなくなった: $(head -n 1 "$ROOT/dump")")
	fi
	if [[ $(tail -n 4 "$ROOT/dump") != $'3\necho one\necho two\n__kotoscope_prompt_hook' ]]; then
		msgs+=("要素が期待と違う:" "$(tail -n +2 "$ROOT/dump")")
	fi
	if ((${#msgs[@]} == 0)); then
		pass "bash: 配列 PROMPT_COMMAND に要素として1回だけ追加"
	else
		fail "bash: 配列 PROMPT_COMMAND に要素として1回だけ追加" "${msgs[@]}"
	fi
	rm -f "$ROOT/dump"

	# 直前のコマンドの終了コード ($?) を後続の PROMPT_COMMAND に引き継ぐ。
	run_raw bash '
cd "$KT_A" || exit 90
source "$KT_HOOK" || exit 91
cd "$KT_B" || exit 92
(exit 7)
__kotoscope_prompt_hook
echo "rc=$?" >"$KT_DUMP"
' KT_DUMP="$ROOT/dump"
	assert_log "bash: 終了コードを保ちつつ呼び出しは行う" "$LOG" "$A" "$B"
	if [[ $(cat "$ROOT/dump") == rc=7 ]]; then
		pass "bash: フックは直前の終了コード (\$?) を変えない"
	else
		fail "bash: フックは直前の終了コード (\$?) を変えない" "$(cat "$ROOT/dump")"
	fi
	rm -f "$ROOT/dump"

	# set -u（nounset）の下でも未定義変数エラーを出さない。
	run_raw bash '
set -u
cd "$KT_A" || exit 90
source "$KT_HOOK" || exit 91
cd "$KT_B" || exit 92
eval "$PROMPT_COMMAND"
'
	assert_log "bash: set -u の下でもエラーを出さない" "$LOG" "$A" "$B"
}

zsh_tests() {
	local A B
	A=$(expect_line "$DIR_A" terminal)
	B=$(expect_line "$DIR_B" terminal)
	run_raw zsh '
setopt nounset
cd "$KT_A" || exit 90
source "$KT_HOOK" || exit 91
cd "$KT_B" || exit 92
'
	assert_log "zsh: setopt nounset の下でもエラーを出さない" "$LOG" "$A" "$B"

	run_raw zsh '
setopt ksh_arrays sh_word_split
cd "$KT_A" || exit 90
source "$KT_HOOK" || exit 91
cd "$KT_B" || exit 92
'
	assert_log "zsh: ksh_arrays / sh_word_split 下でも引数が崩れない" "$LOG" "$A" "$B"

	run_raw zsh '
cd "$KT_A" || exit 90
source "$KT_HOOK" || exit 91
source "$KT_HOOK" || exit 91
print -r -- ${#chpwd_functions} >"$KT_DUMP"
' KT_DUMP="$ROOT/dump"
	if [[ $(cat "$ROOT/dump" 2>/dev/null) == 1 ]]; then
		pass "zsh: 二重 source でも chpwd_functions への登録は1回"
	else
		fail "zsh: 二重 source でも chpwd_functions への登録は1回" "$(cat "$ROOT/dump" 2>/dev/null)"
	fi
	rm -f "$ROOT/dump"
}

# ---------------------------------------------------------------------------
main() {
	printf 'hooks: %s\n' "$HOOK_DIR"
	local sh
	for sh in zsh bash fish pwsh; do
		if ! command -v "$sh" >/dev/null 2>&1; then
			printf '\n== %s: 未インストールのため実行しない ==\n' "$sh"
			continue
		fi
		if [[ ! -f $(hook_file "$sh") ]]; then
			printf '\n== %s ==\n' "$sh"
			fail "$sh: フックファイルがある" "$(hook_file "$sh") が無い"
			continue
		fi
		printf '\n== %s (%s) ==\n' "$sh" "$(command -v "$sh")"
		common_tests "$sh"
		case $sh in
		bash) bash_tests ;;
		zsh) zsh_tests ;;
		esac
	done

	printf '\n%d passed, %d failed\n' "$PASS" "$FAIL"
	if ((FAIL > 0)); then
		local n
		for n in "${FAILED_NAMES[@]}"; do printf '  - %s\n' "$n"; done
		exit 1
	fi
}

main "$@"
