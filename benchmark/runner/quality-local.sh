#!/bin/sh
# Run quality cells on this machine through opencode, with a clean opencode config (no plugins or MCP servers, edits and
# commands allowed) so the agents do not inherit your personal settings. Logins stay where they are (opencode's data dir).
# usage: runner/quality-local.sh "nerva go" "anthropic/claude-haiku-5-5" 1
# Prefer `make quality-docker` when you can: there the broad permissions only reach a container.
cd "$(dirname "$0")/.." || exit 1
CONF=$(mktemp -d)
mkdir -p "$CONF/opencode"
printf '{"$schema": "https://opencode.ai/config.json", "permission": {"edit": "allow", "bash": "allow"}}\n' > "$CONF/opencode/opencode.json"
export XDG_CONFIG_HOME="$CONF"
exec runner/quality-cells.sh "${1:-nerva go}" "${2:-anthropic/claude-haiku-5-5}" "${3:-1}" opencode
