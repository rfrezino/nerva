#!/bin/sh
# Local mode against a running API (default http://127.0.0.1:8080) started with REGISTRY_LOCAL_MODE=true, which `make start` does.
# Without a token a request acts as the user `local`, a wrong token is still refused, and no limit is imposed. Exits non-zero on a mismatch.
set -eu
B="${REGISTRY_URL:-http://127.0.0.1:8080}/api/v1"
N=$(date +%s)
FILES='[{"path":"domain/x.nrv","content":"contract X {}"}]'
status() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
expect() { [ "$2" = "$3" ] || { echo "FAIL $1: wanted $3, got $2"; exit 1; }; echo "ok   $1"; }

expect "me acts as the local user" "$(status "$B/me")" 200
expect "publish without a token" "$(status -X POST "$B/accounts/local/contracts/try$N/versions" -d "{\"version\":\"1\",\"files\":$FILES}")" 201
expect "a wrong token is still refused" "$(status -X POST "$B/accounts/local/contracts/try$N/versions" -H "Authorization: Bearer wrong" -d "{\"version\":\"2\",\"files\":$FILES}")" 401
i=0
while [ $i -lt 700 ]; do i=$((i + 1)); [ "$(status "$B/search/try")" = 200 ] || { echo "FAIL search $i was refused: limits are on"; exit 1; }; done
echo "ok   700 searches in a row (the limit is 600 per hour when limits are on)"
echo "local smoke passed"
