#!/bin/sh
set -eu
provider=$1 mode=$2
shift 2
printf '%s\n' "$provider $*" >> "$FAKE_LOG"
state="$HOME/$provider-version"
case "$*" in
    --version)
        if [ "$mode" = stall-version ]; then exec /bin/sleep 2; fi
        printf '%s 9.8.7\n' "$provider" ;;
    'plugin list --json')
        if [ "$mode" = unknown ] && [ -f "$state" ]; then exit 42; fi
        item=''
        if [ -f "$state" ]; then
            read -r version < "$state"
            if [ "$provider" = claude ]; then
                item=$(printf '{"id":"u2ac@u2ac-local","version":"%s","scope":"user","enabled":true}' "$version")
            else
                item=$(printf '{"pluginId":"u2ac@u2ac-local","version":"%s","installed":true,"enabled":true}' "$version")
            fi
        fi
        if [ "$mode" = ambiguous ] && [ -f "$state" ]; then item=$FAKE_LIST_ENTRY; fi
        if [ "$provider" = claude ]; then printf '[%s]\n' "$item"
        else printf '{"installed":[%s],"available":[]}\n' "$item"; fi ;;
    'plugin marketplace add '*)
        if [ "$mode" = hang ]; then
            printf '%s\n' "$$" > "$HOME/hung-pid"
            exec /bin/sleep 30
        fi
        printf '%s\n' "$4" > "$HOME/$provider-marketplace"
        if [ "$provider" = claude ] && [ "$mode" = fail ] && [ -n "${CLAUDE_CONFIG_DIR:-}" ]; then
            printf '{}\n' > "$CLAUDE_CONFIG_DIR/settings.json"
        fi
        if [ "$provider" = codex ] && [ "$mode" = fail ]; then
            mkdir -p "$CODEX_HOME"
            printf '# codex changed this file\n' > "$CODEX_HOME/config.toml"
        fi ;;
    'plugin install u2ac@u2ac-local'|'plugin add u2ac@u2ac-local'|'plugin update u2ac@u2ac-local')
        if [ "$mode" = fail ]; then
            printf '%s\n' 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef >&2
            exit 42
        fi
        if [ "$mode" != unchanged ]; then printf '%s\n' "$FAKE_VERSION" > "$state"; fi ;;
    'plugin marketplace update u2ac-local') ;;
    'plugin uninstall u2ac@u2ac-local'|'plugin remove u2ac@u2ac-local') rm -f "$state" ;;
    'plugin marketplace remove u2ac-local') rm -f "$HOME/$provider-marketplace" ;;
    *) exit 99 ;;
esac
