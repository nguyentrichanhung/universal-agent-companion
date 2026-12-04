#!/bin/sh
set -eu
provider=$1 mode=$2
shift 2
printf '%s\n' "$provider $*" >> "$FAKE_LOG"
state="$HOME/$provider-version"
market="$HOME/$provider-marketplace"
claude_config=${CLAUDE_CONFIG_DIR:-$HOME/.claude}
register() {
    printf '%s\n' "$1" > "$market"
    if [ "$provider" = claude ]; then
        mkdir -p "$claude_config/plugins"
        printf '{"u2ac-local":{"source":{"source":"directory","path":"%s"},"installLocation":"%s"}}\n' "$1" "$1" > "$claude_config/plugins/known_marketplaces.json"
    else
        mkdir -p "$CODEX_HOME"
        printf '[marketplaces.u2ac-local]\nsource_type = "local"\nsource = "%s"\n' "$1" > "$CODEX_HOME/config.toml"
    fi
}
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
                item=$(printf '{"id":"u2ac@u2ac-local","version":"%s","scope":"user","enabled":true,"readFromFolder":"%s"}' "$version" "${FAKE_CLAUDE_PLUGIN_ROOT:-}")
            else
                item=$(printf '{"pluginId":"u2ac@u2ac-local","version":"%s","installed":true,"enabled":true}' "$version")
            fi
        fi
        if [ "$mode" = ambiguous ] && [ -f "$state" ]; then item=$FAKE_LIST_ENTRY; fi
        if [ "$provider" = claude ]; then printf '[%s]\n' "$item"
        else printf '{"installed":[%s],"available":[]}\n' "$item"; fi ;;
    'plugin marketplace add '*)
        if [ "$mode" = add-race ] || [ "$mode" = add-foreign-success ]; then
            register "$HOME/other market"
            if [ "$mode" = add-race ]; then exit 42; fi
            exit 0
        fi
        if [ -f "$market" ]; then exit 42; fi
        if [ "$mode" = hang ]; then
            printf '%s\n' "$$" > "$HOME/hung-pid"
            exec /bin/sleep 30
        fi
        register "$4"
        if [ "$provider" = claude ] && [ "$mode" = fail ] && [ -n "${CLAUDE_CONFIG_DIR:-}" ]; then
            printf '{}\n' > "$CLAUDE_CONFIG_DIR/settings.json"
        fi
        ;;
    'plugin install u2ac@u2ac-local'|'plugin add u2ac@u2ac-local'|'plugin update u2ac@u2ac-local')
        if [ "$mode" = fork-worker ]; then
            ( /bin/sleep 1; printf 'late write\n' > "$HOME/late-worker" ) &
            wait
        fi
        if [ "$mode" = fail ]; then
            printf '%s\n' 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef >&2
            exit 42
        fi
        if [ "$mode" != unchanged ]; then printf '%s\n' "$FAKE_VERSION" > "$state"; fi ;;
    'plugin marketplace update u2ac-local') ;;
    'plugin uninstall u2ac@u2ac-local'|'plugin remove u2ac@u2ac-local')
        if [ "$mode" = uninstall-fail ]; then exit 42; fi
        rm -f "$state" ;;
    'plugin marketplace remove u2ac-local')
        if [ "$mode" = marketplace-remove-fail ]; then exit 42; fi
        if [ "$provider" = claude ] && [ ! -f "$market" ]; then
            printf "Marketplace 'u2ac-local' not found\n" >&2
            exit 1
        fi
        rm -f "$market"
        if [ "$mode" = marketplace-remove-bad-config ]; then
            printf '%s\n' '[invalid' > "$CODEX_HOME/config.toml"
        elif [ "$provider" = claude ]; then
            printf '{}\n' > "$claude_config/plugins/known_marketplaces.json"
        else
            printf '# codex changed this file\n' > "$CODEX_HOME/config.toml"
        fi ;;
    *) exit 99 ;;
esac
