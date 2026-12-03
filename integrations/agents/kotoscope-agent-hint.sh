#!/bin/sh
# kotoscope-agent-hint.sh -- tell KotoScope which project a coding agent is working in.
#
# Usage (from an agent hook):  kotoscope-agent-hint.sh <claude-code|codex|gemini-cli>
#
# Directory resolution (first existing directory wins):
#   1. "cwd" field of the hook JSON on stdin (jq if available, otherwise sed)
#   2. the agent's own project-dir env var
#        claude-code: CLAUDE_PROJECT_DIR / gemini-cli: GEMINI_PROJECT_DIR / codex: none
#   3. $PWD
#
# Then runs:  kotoscope context hint --path <dir> --agent <agent> --quiet
#
# Never blocks or fails the agent: always exits 0, prints nothing
# (except "{}" for gemini-cli, whose hooks must print JSON on stdout),
# and does nothing when kotoscope is not installed. No network access.
set -u

agent=${1:-}

finish() {
  [ "$agent" = "gemini-cli" ] && printf '{}\n'
  exit 0
}

case "$agent" in
  claude-code) env_dir=${CLAUDE_PROJECT_DIR:-} ;;
  gemini-cli)  env_dir=${GEMINI_PROJECT_DIR:-} ;;
  codex)       env_dir= ;;
  *)           exit 0 ;;
esac

# Read the hook payload (bounded) unless stdin is a terminal.
input=
if [ ! -t 0 ]; then
  input=$(head -c 65536 2>/dev/null) || input=
fi

stdin_dir=
if [ -n "$input" ]; then
  if command -v jq >/dev/null 2>&1; then
    stdin_dir=$(printf '%s' "$input" | jq -r 'if type == "object" then (.cwd // empty) else empty end' 2>/dev/null) || stdin_dir=
  else
    stdin_dir=$(printf '%s' "$input" | tr '\n\r' '  ' |
      sed -n 's/.*"cwd"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' 2>/dev/null) || stdin_dir=
  fi
fi

dir=
for cand in "$stdin_dir" "$env_dir" "${PWD:-}"; do
  if [ -n "$cand" ] && [ -d "$cand" ]; then
    dir=$cand
    break
  fi
done
[ -n "$dir" ] || finish

command -v kotoscope >/dev/null 2>&1 || finish

kotoscope context hint --path "$dir" --agent "$agent" --quiet </dev/null >/dev/null 2>&1 || :
finish
