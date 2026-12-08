#!/bin/sh
# End-to-end check against a running API (default http://127.0.0.1:8080). Exits non-zero on the first mismatch.
set -eu
B="${REGISTRY_URL:-http://127.0.0.1:8080}/api/v1"
N=$(date +%s)
FILES='[{"path":"domain/ledger.nrv","content":"contract Ledger { fn total() -> integer }"}]'

# call METHOD PATH TOKEN BODY -> sets STATUS and BODY_OUT
call() {
  out=$(curl -s -w '\n%{http_code}' -X "$1" "$B$2" ${3:+-H "Authorization: Bearer $3"} ${4:+-d "$4"})
  STATUS=$(printf '%s' "$out" | tail -n 1)
  BODY_OUT=$(printf '%s' "$out" | sed '$d')
}
expect() { # expect WHAT WANTED_STATUS
  [ "$STATUS" = "$2" ] || { echo "FAIL $1: wanted $2, got $STATUS: $BODY_OUT"; exit 1; }
  echo "ok   $1"
}
token_of() { printf '%s' "$1" | sed -n 's/.*"token": "\([a-f0-9]*\)".*/\1/p'; }
has() { printf '%s' "$BODY_OUT" | grep -q "$2" || { echo "FAIL $1: missing $2 in $BODY_OUT"; exit 1; }; echo "ok   $1"; }

call GET /healthz; expect healthz 200
call POST /signup "" "{\"handle\":\"ann$N\",\"email\":\"ann$N@x.io\",\"password\":\"longpassword1\"}"; expect signup 201
ANN=$(token_of "$BODY_OUT")
[ -n "$ANN" ] || { echo "FAIL signup: no token"; exit 1; }
call POST /signup "" "{\"handle\":\"bob$N\",\"email\":\"bob$N@x.io\",\"password\":\"longpassword1\"}"; expect "second signup" 201
BOB=$(token_of "$BODY_OUT")
call POST /signup "" "{\"handle\":\"ann$N\",\"email\":\"other$N@x.io\",\"password\":\"longpassword1\"}"; expect "duplicate handle" 409
call POST /login "" "{\"email\":\"ann$N@x.io\",\"password\":\"wrong password\"}"; expect "wrong password" 401
call GET /me "$ANN"; expect me 200; has "me lists the account" "ann$N"
call GET /me; expect "me without token" 401
call POST /orgs "$ANN" "{\"handle\":\"acme$N\",\"name\":\"Acme\"}"; expect "create org" 201
call POST "/accounts/acme$N/contracts/ledger/versions" "$ANN" "{\"version\":\"1\",\"description\":\"d\",\"files\":$FILES}"; expect "publish contract" 201
call POST "/accounts/acme$N/packages/pg-ledger/versions" "$ANN" "{\"version\":\"1.0\",\"files\":$FILES,\"satisfies\":[\"acme$N.ledger@1\"]}"; expect "publish package" 201
call POST "/accounts/acme$N/contracts/ledger/versions" "$ANN" "{\"version\":\"1\",\"files\":$FILES}"; expect "duplicate version" 409
call POST "/accounts/acme$N/packages/bad/versions" "$ANN" "{\"version\":\"1\",\"files\":$FILES,\"satisfies\":[\"acme$N.nope@1\"]}"; expect "unknown contract claimed" 422
call POST "/accounts/acme$N/contracts/ledger/versions" "" "{\"version\":\"2\",\"files\":$FILES}"; expect "publish without token" 401
call POST "/accounts/acme$N/contracts/ledger/versions" "$BOB" "{\"version\":\"2\",\"files\":$FILES}"; expect "publish by a non-member" 403
call POST "/accounts/acme$N/packages/meta/versions" "$ANN" "{\"version\":\"1\",\"files\":$FILES,\"license\":\"MIT OR Apache-2.0\",\"repository\":\"https://example.com/r\",\"keywords\":[\"db\",\"ffi\"]}"; expect "publish with metadata" 201
call GET "/accounts/acme$N/packages/meta/versions/1"; expect "read metadata" 200; has "license is returned" "MIT OR Apache-2.0"; has "size is returned" "\"size_bytes\": 41"
call GET "/accounts/acme$N/packages/meta"; expect "package page" 200; has "version_info lists the size" "\"size_bytes\": 41"
call POST "/accounts/acme$N/packages/badmeta/versions" "$ANN" "{\"version\":\"1\",\"files\":$FILES,\"repository\":\"javascript:alert(1)\"}"; expect "non-http repository" 422
call POST "/accounts/acme$N/packages/badmeta/versions" "$ANN" "{\"version\":\"1\",\"files\":$FILES,\"keywords\":[\"a\",\"b\",\"c\",\"d\",\"e\",\"f\"]}"; expect "too many keywords" 422
call POST "/accounts/acme$N/packages/app/versions" "$ANN" "{\"version\":\"1\",\"files\":$FILES,\"dependencies\":[\"acme$N.meta@1\"]}"; expect "publish with a dependency" 201
call GET "/accounts/acme$N/packages/app/versions/1"; expect "read dependencies" 200; has "dependency is listed" "acme$N.meta@1"; has "publisher is a handle" "\"published_by\": \"ann$N\""
call GET "/accounts/acme$N/packages/meta"; expect "dependents" 200; has "dependent is listed" "\"name\": \"app\""
call POST "/accounts/acme$N/packages/bad2/versions" "$ANN" "{\"version\":\"1\",\"files\":$FILES,\"dependencies\":[\"acme$N.nope@1\"]}"; expect "unknown dependency" 422
call POST "/accounts/acme$N/contracts/ledger/versions" "$ANN" "{\"version\":\"9\",\"files\":$FILES,\"dependencies\":[\"acme$N.meta@1\"]}"; expect "contracts have no dependencies" 422
HEX=1f8b0800ff00deadbeef
call POST "/accounts/acme$N/packages/arch/versions" "$ANN" "{\"version\":\"1.0.0\",\"files\":$FILES,\"archive\":\"$HEX\",\"dependencies\":[\"acme$N.meta@^1\"]}"; expect "publish with an archive and a range" 201
call GET "/accounts/acme$N/packages/arch/versions/1.0.0"; expect "read archive metadata" 200; has "has_archive" "\"has_archive\": true"; has "requirement is kept" "acme$N.meta@^1"
SHA=$(printf '%s' "$HEX" | xxd -r -p | shasum -a 256 | cut -d' ' -f1); has "archive_sha256" "$SHA"
call POST "/accounts/acme$N/packages/bad3/versions" "$ANN" "{\"version\":\"1\",\"files\":$FILES,\"archive\":\"zz\"}"; expect "bad archive hex" 422
# archive TOKEN -> sets STATUS, writes the response headers to $TMP/h and the body to $TMP/b
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
archive() { STATUS=$(curl -s -o "$TMP/b" -D "$TMP/h" -w '%{http_code}' ${1:+-H "Authorization: Bearer $1"} "$B/accounts/acme$N/packages/${2:-arch}/versions/${3:-1.0.0}/archive"); }
archive ""; expect "anonymous archive" 200
grep -qi '^content-type: application/gzip' "$TMP/h" || { echo "FAIL archive content type"; cat "$TMP/h"; exit 1; }
grep -qi "^content-disposition: attachment; filename=\"arch-1.0.0.nrvpkg\"" "$TMP/h" || { echo "FAIL archive disposition"; cat "$TMP/h"; exit 1; }
[ "$(shasum -a 256 < "$TMP/b" | cut -d' ' -f1)" = "$SHA" ] || { echo "FAIL archive bytes differ from the published ones"; exit 1; }
echo "ok   archive headers and bytes"
archive ""; expect "second anonymous archive" 200
call GET "/accounts/acme$N/packages/arch"; has "anonymous is not counted" "\"downloads\": 0"
archive "$ANN"; archive "$ANN"; expect "archive with a token" 200
call GET "/accounts/acme$N/packages/arch"; has "one user counts once" "\"downloads\": 1"
archive "$BOB"; call GET "/accounts/acme$N/packages/arch"; has "a second user counts" "\"downloads\": 2"
archive "$ANN" meta 1; expect "version without an archive" 404
call POST "/accounts/acme$N/packages/meta/versions/1/yank" "$BOB"; expect "yank by a non-member" 403
call POST "/accounts/acme$N/packages/meta/versions/1/yank" "$ANN"; expect yank 200
call POST "/accounts/acme$N/packages/arch/versions/1.0.0/yank" "$ANN"; expect "yank the archived version" 200
archive ""; expect "yanked version still downloads" 200
call POST "/accounts/acme$N/packages/arch/versions/1.0.0/unyank" "$ANN"; expect "unyank the archived version" 200
call GET "/accounts/acme$N/packages/meta/versions/1"; expect "yanked version is readable" 200; has "flagged as yanked" "\"yanked\": true"
call GET "/recent"; expect "recent after yank" 200; printf '%s' "$BODY_OUT" | grep -q "\"name\": \"meta\", \"owner\": \"acme$N\"" && { echo "FAIL yanked version still in recent"; exit 1; } || echo "ok   yanked version leaves recent"
call POST "/accounts/acme$N/packages/meta/versions/1/unyank" "$ANN"; expect unyank 200; has "no longer yanked" "\"yanked\": false"
call PUT "/accounts/acme$N/contracts/ledger/versions/1" "$ANN" "{}"; expect "no update route" 405
call DELETE "/accounts/acme$N/contracts/ledger/versions/1" "$ANN"; expect "no delete route" 405
call GET "/accounts/acme$N/contracts/ledger/versions/1"; expect "read a version" 200; has "files are returned" "contract Ledger"
call GET "/accounts/acme$N/contracts/ledger"; expect "contract page" 200; has "satisfied_by lists the package" "pg-ledger"
call GET "/search/ledger"; expect search 200; has "search finds the contract" "\"contracts\": \[{"
call GET "/search/pg-ledger"; expect "search packages" 200; has "search finds the package" "\"name\": \"pg-ledger\""
call GET "/recent"; expect recent 200; has "recent lists the new package" "pg-ledger"
call POST /tokens "$ANN" '{"name":"ci"}'; expect "create token" 201
CI=$(token_of "$BODY_OUT")
call GET /me "$CI"; expect "new token works" 200
call GET /tokens "$ANN"; expect "list tokens" 200
ID=$(printf '%s' "$BODY_OUT" | sed -n 's/.*"id": \([0-9]*\), "name": "ci".*/\1/p;s/.*"name": "ci".*"id": \([0-9]*\).*/\1/p' | head -n 1)
[ -n "$ID" ] || { echo "FAIL list tokens: no id for ci in $BODY_OUT"; exit 1; }
call DELETE "/tokens/$ID" "$ANN"; expect "revoke token" 204
call GET /me "$CI"; expect "revoked token" 401
echo "smoke passed"
