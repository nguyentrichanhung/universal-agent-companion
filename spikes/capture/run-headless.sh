#!/usr/bin/env bash
# Phase 0 capture: one small headless Claude Code and Codex session in a scratch
# project with project-scoped U2AC hooks. Never touches ~/.claude or ~/.codex.
# Usage: run-headless.sh <dir with u2ac-hook and u2ac-listen> [claude|codex|both]
set -euo pipefail
BIN=${1:?release dir with u2ac-hook and u2ac-listen}
WHICH=${2:-both}
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=/tmp/u2ac-p0
SCRATCH=$OUT/scratch
mkdir -p "$OUT/raw"
if [ ! -d "$SCRATCH/.git" ]; then
  mkdir -p "$SCRATCH"
  cd "$SCRATCH"
  git init -q
  printf 'def add(a, b):\n    return a - b\n' > calc.py
  printf 'from calc import add\n\n\ndef test_add():\n    assert add(2, 3) == 5\n' > test_calc.py
  git add calc.py test_calc.py
  git -c user.name=u2ac -c user.email=u2ac@local commit -qm scratch
fi
cd "$SCRATCH"
mkdir -p .claude .codex
sed "s#@U2AC_HOOK@#$BIN/u2ac-hook#" "$HERE/claude-settings.json" > .claude/settings.json
sed "s#@U2AC_HOOK@#$BIN/u2ac-hook#" "$HERE/codex-hooks.json" > .codex/hooks.json
export U2AC_SOCKET=$OUT/capture.sock U2AC_RAW_DIR=$OUT/raw
PROMPT='Read calc.py, find the add function, fix the bug so test_calc.py passes, run python3 -m pytest -q, then stop.'

run() { # $1 provider, rest = command line
  local p=$1; shift
  rm -f "$U2AC_SOCKET"
  "$BIN/u2ac-listen" "$OUT/$p-headless.jsonl" &
  local listener=$!
  sleep 0.5
  "$@" || echo "$p exited with $?"
  sleep 1
  kill "$listener" 2>/dev/null || true
  wait "$listener" 2>/dev/null || true
  git checkout -q -- calc.py  # reset scratch for the next provider
}

if [ "$WHICH" != codex ]; then
  run claude claude -p "$PROMPT" --permission-mode acceptEdits --allowedTools 'Bash(python3 -m pytest*)'
fi
if [ "$WHICH" != claude ]; then
  run codex codex exec --sandbox workspace-write "$PROMPT"
fi
wc -l "$OUT"/*-headless.jsonl
