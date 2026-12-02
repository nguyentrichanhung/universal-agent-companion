#!/usr/bin/env bash
# Usage: run-headless.sh <dir with u2ac-hook and u2ac-listen> [claude|codex|both]
set -euo pipefail
umask 077
BIN=$(cd "${1:?dir with u2ac-hook and u2ac-listen}" && pwd)
WHICH=${2:-both}
case "$WHICH" in claude|codex|both) ;; *) exit 2 ;; esac
HERE=$(cd "$(dirname "$0")" && pwd)
# mktemp -d directly under sticky /tmp: created 0700 by us, no shared parent to swap.
OUT=$(mktemp -d /tmp/u2ac-headless.XXXXXXXX)
PROMPT='Read calc.py, find the add function, fix the bug so test_calc.py passes, run python3 -m pytest -q, then stop.'

run() (
  p=$1; shift
  SCRATCH=$(mktemp -d "$OUT/project.XXXXXXXX")
  listener=
  cleanup() {
    if [ -n "$listener" ]; then
      kill "$listener" 2>/dev/null || true
      wait "$listener" 2>/dev/null || true
    fi
    rm -rf -- "$SCRATCH"
  }
  trap 'status=$?; cleanup; exit "$status"' EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  cd "$SCRATCH"
  git init -q
  printf 'def add(a, b):\n    return a - b\n' > calc.py
  printf 'from calc import add\n\n\ndef test_add():\n    assert add(2, 3) == 5\n' > test_calc.py
  git add calc.py test_calc.py
  git -c user.name=u2ac -c user.email=u2ac@local commit -qm scratch
  mkdir -p .claude .codex
  sed "s#@U2AC_HOOK@#$BIN/u2ac-hook#" "$HERE/claude-settings.json" > .claude/settings.json
  sed "s#@U2AC_HOOK@#$BIN/u2ac-hook#" "$HERE/codex-hooks.json" > .codex/hooks.json
  export U2AC_SOCKET=$SCRATCH/capture.sock
  "$BIN/u2ac-listen" "$OUT/$p-headless.jsonl" &
  listener=$!
  for ((i=0; i<50; i++)); do
    if [ -S "$U2AC_SOCKET" ]; then break; fi
    kill -0 "$listener" || exit 1
    sleep .1
  done
  [ -S "$U2AC_SOCKET" ]
  if [ "$p" = codex ]; then
    # Codex loads project hooks only for trusted projects; never bypass trust.
    printf 'Trust this project in Codex first (run `codex` in %s, trust it, review /hooks, exit), then press Enter.\n' "$SCRATCH" >&2
    read -r _ </dev/tty
  fi
  status=0
  "$@" || status=$?
  # Let the listener consume the provider's final hook writes before cleanup.
  sleep .5
  if [ "$status" -eq 0 ]; then
    n=$(wc -l < "$OUT/$p-headless.jsonl")
    if [ "$n" -eq 0 ]; then
      echo "$p: no events captured (project or hooks not trusted?) - no fixture" >&2
      status=3
    else
      echo "$p: $n events"
    fi
  fi
  exit "$status"
)

printf 'Normalized diagnostics: %s\n' "$OUT"
if [ "$WHICH" != codex ]; then
  run claude claude -p "$PROMPT"
fi
if [ "$WHICH" != claude ]; then
  run codex codex exec "$PROMPT"
fi
