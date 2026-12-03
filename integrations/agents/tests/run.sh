#!/bin/sh
# Tests for ../kotoscope-agent-hint.sh
# A fake `kotoscope` is placed on PATH and records the arguments it receives.
# Usage: sh integrations/agents/tests/run.sh
set -u

HERE=$(cd "$(dirname "$0")" && pwd)
HOOK="$HERE/../kotoscope-agent-hint.sh"
HOOK_SH=${HOOK_SH:-/bin/sh}   # shell used to run the hook (e.g. HOOK_SH=/bin/dash)

WORK=$(mktemp -d "${TMPDIR:-/tmp}/kotoscope-agent-hint-test.XXXXXX")
trap 'rm -rf "$WORK"' EXIT INT TERM
WORK=$(cd "$WORK" && pwd)   # normalise (e.g. TMPDIR with trailing slash) so it matches $PWD

PASS=0
FAIL=0

ok() { PASS=$((PASS + 1)); printf 'ok   - %s\n' "$1"; }
ng() { FAIL=$((FAIL + 1)); printf 'FAIL - %s\n' "$1"; [ -n "${2:-}" ] && printf '       %s\n' "$2"; }

# --- fixtures -------------------------------------------------------------

FAKEBIN="$WORK/fakebin"
mkdir -p "$FAKEBIN"
cat > "$FAKEBIN/kotoscope" <<'EOF'
#!/bin/sh
# fake kotoscope: one argument per line into $FAKE_LOG
: > "$FAKE_LOG"
for a in "$@"; do printf '%s\n' "$a" >> "$FAKE_LOG"; done
echo "fake kotoscope stdout"
echo "fake kotoscope stderr" >&2
exit "${FAKE_EXIT:-0}"
EOF
chmod +x "$FAKEBIN/kotoscope"

# Minimal PATH without jq and without kotoscope (only the tools the hook may use).
MINBIN="$WORK/minbin"
mkdir -p "$MINBIN"
for t in sh cat sed tr head; do
  p=$(command -v "$t") && ln -s "$p" "$MINBIN/$t"
done

PROJ_A="$WORK/proj a"          # contains a space on purpose
PROJ_B="$WORK/proj-b"
PROJ_C="$WORK/proj-c"
mkdir -p "$PROJ_A" "$PROJ_B" "$PROJ_C"

FAKE_LOG="$WORK/fake.log"
export FAKE_LOG

BASE_PATH="$FAKEBIN:$PATH"

# run_hook <stdin-file-or-empty> <cwd> <PATH> <agent> [env assignments...]
# sets: RC, OUT, ERR
run_hook() {
  _in=$1; _dir=$2; _path=$3; _agent=$4; shift 4
  rm -f "$FAKE_LOG"
  if [ -n "$_in" ]; then
    (cd "$_dir" && env -u CLAUDE_PROJECT_DIR -u GEMINI_PROJECT_DIR PATH="$_path" "$@" \
      "$HOOK_SH" "$HOOK" "$_agent" < "$_in" > "$WORK/out" 2> "$WORK/err")
  else
    (cd "$_dir" && env -u CLAUDE_PROJECT_DIR -u GEMINI_PROJECT_DIR PATH="$_path" "$@" \
      "$HOOK_SH" "$HOOK" "$_agent" < /dev/null > "$WORK/out" 2> "$WORK/err")
  fi
  RC=$?
  OUT=$(cat "$WORK/out")
  ERR=$(cat "$WORK/err")
}

expect_args() { # <name> <path> <agent>
  want=$(printf '%s\n' context hint --path "$2" --agent "$3" --quiet)
  if [ -f "$FAKE_LOG" ]; then got=$(cat "$FAKE_LOG"); else got="<kotoscope not called>"; fi
  if [ "$got" = "$want" ]; then ok "$1"; else ng "$1" "got: $(printf '%s' "$got" | tr '\n' ' ')"; fi
}

expect_eq() { # <name> <got> <want>
  if [ "$2" = "$3" ]; then ok "$1"; else ng "$1" "got: [$2] want: [$3]"; fi
}

json() { printf '%s' "$1" > "$WORK/in.json"; printf '%s' "$WORK/in.json"; }

# --- cases ----------------------------------------------------------------

# 1. Claude Code: cwd from stdin JSON wins
IN=$(json "{\"session_id\":\"s1\",\"cwd\":\"$PROJ_A\",\"hook_event_name\":\"SessionStart\",\"source\":\"startup\"}")
run_hook "$IN" "$PROJ_C" "$BASE_PATH" claude-code CLAUDE_PROJECT_DIR="$PROJ_B"
expect_args "claude-code: stdin cwd is used" "$PROJ_A" claude-code
expect_eq   "claude-code: exit 0" "$RC" 0
expect_eq   "claude-code: stdout empty (kotoscope output suppressed)" "$OUT" ""
expect_eq   "claude-code: stderr empty" "$ERR" ""

# 2. Claude Code: no cwd in stdin -> CLAUDE_PROJECT_DIR
IN=$(json '{"session_id":"s1","hook_event_name":"SessionStart"}')
run_hook "$IN" "$PROJ_C" "$BASE_PATH" claude-code CLAUDE_PROJECT_DIR="$PROJ_B"
expect_args "claude-code: falls back to CLAUDE_PROJECT_DIR" "$PROJ_B" claude-code

# 3. No stdin, no env -> $PWD
run_hook "" "$PROJ_C" "$BASE_PATH" codex
expect_args "codex: no stdin falls back to PWD" "$PROJ_C" codex

# 4. Codex must not pick up CLAUDE_PROJECT_DIR (e.g. codex started inside a Claude Code shell)
run_hook "" "$PROJ_C" "$BASE_PATH" codex CLAUDE_PROJECT_DIR="$PROJ_B" GEMINI_PROJECT_DIR="$PROJ_B"
expect_args "codex: ignores other agents' env vars" "$PROJ_C" codex

# 5. Codex: stdin cwd
IN=$(json "{\"session_id\":\"s\",\"transcript_path\":null,\"cwd\":\"$PROJ_B\",\"hook_event_name\":\"SessionStart\",\"model\":\"m\",\"source\":\"startup\"}")
run_hook "$IN" "$PROJ_C" "$BASE_PATH" codex
expect_args "codex: stdin cwd is used" "$PROJ_B" codex

# 6. Gemini CLI: stdout must be exactly {} and GEMINI_PROJECT_DIR used when stdin lacks cwd
IN=$(json '{"session_id":"g","hook_event_name":"SessionStart","source":"startup"}')
run_hook "$IN" "$PROJ_C" "$BASE_PATH" gemini-cli GEMINI_PROJECT_DIR="$PROJ_A" CLAUDE_PROJECT_DIR="$PROJ_B"
expect_args "gemini-cli: falls back to GEMINI_PROJECT_DIR" "$PROJ_A" gemini-cli
expect_eq   "gemini-cli: stdout is {}" "$OUT" "{}"
expect_eq   "gemini-cli: exit 0" "$RC" 0

# 7. kotoscope not installed -> silent success
IN=$(json "{\"cwd\":\"$PROJ_A\"}")
run_hook "$IN" "$PROJ_C" "$MINBIN" claude-code
expect_eq "missing kotoscope: exit 0" "$RC" 0
expect_eq "missing kotoscope: stdout empty" "$OUT" ""
expect_eq "missing kotoscope: stderr empty" "$ERR" ""
run_hook "$IN" "$PROJ_C" "$MINBIN" gemini-cli
expect_eq "missing kotoscope (gemini-cli): stdout is {}" "$OUT" "{}"
expect_eq "missing kotoscope (gemini-cli): exit 0" "$RC" 0

# 8. kotoscope fails (exit 2) -> hook still exits 0
run_hook "$IN" "$PROJ_C" "$BASE_PATH" claude-code FAKE_EXIT=2
expect_eq "kotoscope exit 2: hook exit 0" "$RC" 0
expect_eq "kotoscope exit 2: stderr empty" "$ERR" ""

# 9. unknown / missing agent -> kotoscope not called, exit 0
run_hook "$IN" "$PROJ_C" "$BASE_PATH" vim
expect_eq "unknown agent: exit 0" "$RC" 0
if [ -f "$FAKE_LOG" ]; then ng "unknown agent: kotoscope not called"; else ok "unknown agent: kotoscope not called"; fi
run_hook "$IN" "$PROJ_C" "$BASE_PATH" ""
expect_eq "empty agent: exit 0" "$RC" 0

# 10. stdin cwd that does not exist -> fallback
IN=$(json '{"cwd":"/nonexistent/kotoscope/xyz"}')
run_hook "$IN" "$PROJ_C" "$BASE_PATH" claude-code CLAUDE_PROJECT_DIR="$PROJ_B"
expect_args "nonexistent stdin cwd falls back" "$PROJ_B" claude-code

# 11. no jq on PATH: sed fallback parses pretty-printed JSON
mkdir -p "$WORK/minbin2"
for f in "$MINBIN"/*; do ln -s "$(readlink "$f")" "$WORK/minbin2/$(basename "$f")"; done
ln -s "$FAKEBIN/kotoscope" "$WORK/minbin2/kotoscope"
printf '{\n  "session_id": "s",\n  "cwd" : "%s",\n  "hook_event_name": "SessionStart"\n}\n' "$PROJ_A" > "$WORK/in.json"
run_hook "$WORK/in.json" "$PROJ_C" "$WORK/minbin2" claude-code
expect_args "no jq: sed fallback reads cwd (spaces, pretty JSON)" "$PROJ_A" claude-code

# 12. garbage stdin -> fallback, no error
printf 'not json at all' > "$WORK/in.json"
run_hook "$WORK/in.json" "$PROJ_C" "$BASE_PATH" codex
expect_args "garbage stdin falls back to PWD" "$PROJ_C" codex
expect_eq   "garbage stdin: stderr empty" "$ERR" ""

# 13. CwdChanged-style input (Claude Code): cwd field is the new directory
IN=$(json "{\"cwd\":\"$PROJ_A\",\"hook_event_name\":\"CwdChanged\",\"old_cwd\":\"$PROJ_B\",\"new_cwd\":\"$PROJ_A\"}")
run_hook "$IN" "$PROJ_C" "$BASE_PATH" claude-code CLAUDE_PROJECT_DIR="$PROJ_B"
expect_args "claude-code CwdChanged: uses cwd" "$PROJ_A" claude-code

printf '\n%d passed, %d failed\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
