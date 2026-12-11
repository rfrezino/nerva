#!/bin/sh
# End-to-end check of the CLI against a running API: publish a package, depend on it, fetch, build, publish the dependent.
# Needs `target/debug/nerva` (cargo build -p nerva-cli). REGISTRY_URL defaults to http://127.0.0.1:8080.
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NERVA="$ROOT/target/debug/nerva"
URL="${REGISTRY_URL:-http://127.0.0.1:8080}"
N=$(date +%s)
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
ok() { echo "ok   $1"; }
die() { echo "FAIL $1"; exit 1; }

NERVA_TOKEN=$(curl -s -X POST "$URL/api/v1/signup" -d "{\"handle\":\"cli$N\",\"email\":\"cli$N@x.io\",\"password\":\"longpassword$N\"}" | sed -n 's/.*"token": "\([a-f0-9]*\)".*/\1/p')
[ -n "$NERVA_TOKEN" ] || die "signup"
export NERVA_TOKEN NERVA_REGISTRY="$URL"

"$NERVA" publish "$ROOT/packages/mysql" --owner="cli$N" >/dev/null && ok "publish a package"
if "$NERVA" publish "$ROOT/packages/mysql" --owner="cli$N" >/dev/null 2>&1; then die "a second publish must fail"; fi; ok "versions are immutable"

mkdir -p "$W/app/composition"
cat > "$W/app/composition/app.nrv" <<'EOF'
import usecase.mysql_client
import infrastructure.fixed_mysql_client

class Main {
  fn main() -> unit needs MysqlClient, Console {
    print("client version " + to_text(MysqlClient.mysql_get_client_version()))
  }
}

composition Demo {
  bind MysqlClient to FixedMysqlClient
  start Main.main
}
EOF
printf '[package]\nname = "app"\nversion = "0.1.0"\nowner = "cli%s"\n\n[dependencies]\nmysql = "cli%s.mysql@0.1.0"\n' "$N" "$N" > "$W/app/nerva.toml"

if "$NERVA" check "$W/app" >/dev/null 2>&1; then die "check must fail before fetch"; fi; ok "unfetched dependency is an error"
"$NERVA" fetch "$W/app" >/dev/null && ok "fetch"
grep -q "cli$N" "$W/app/nerva.lock" && grep -q 'sha256 = ' "$W/app/nerva.lock" && ok "lock file written"
"$NERVA" check "$W/app" >/dev/null && ok "check with the dependency"
[ "$("$NERVA" run "$W/app")" = "client version 90000" ] && ok "run"
"$NERVA" build "$W/app" --out="$W/bin" >/dev/null
rm -rf "$W/app/.nerva"
[ "$(cd / && env -i "$W/bin")" = "client version 90000" ] && ok "built binary carries the dependency"
"$NERVA" fetch "$W/app" >/dev/null
"$NERVA" publish "$W/app" >/dev/null && ok "publish the dependent"
curl -s "$URL/api/v1/accounts/cli$N/packages/mysql" | grep -q '"name": "app"' && ok "dependent is listed on the dependency"
# fetches above ran with NERVA_TOKEN: one signed-in user counts once, however many fetches
curl -s "$URL/api/v1/accounts/cli$N/packages/mysql" | grep -q '"downloads": 1' && ok "downloads counted once per signed-in user"
rm -rf "$W/app/.nerva"; env -u NERVA_TOKEN "$NERVA" fetch "$W/app" >/dev/null
curl -s "$URL/api/v1/accounts/cli$N/packages/mysql" | grep -q '"downloads": 1' && ok "an anonymous fetch is not counted"

# archive transport: the registry serves the published bytes
API="$URL/api/v1/accounts/cli$N/packages"
H=$(curl -sD- -o "$W/a.nrvpkg" "$API/mysql/versions/0.1.0/archive")
printf '%s' "$H" | grep -qi '^content-type: application/gzip' || die "archive content type"
printf '%s' "$H" | grep -qi '^content-disposition: attachment; filename="mysql-0.1.0.nrvpkg"' || die "archive disposition"
tar tzf "$W/a.nrvpkg" | grep -q '^mysql-0.1.0/nerva.toml$' || die "archive listing"
SHA=$(shasum -a 256 "$W/a.nrvpkg" | cut -d' ' -f1)
curl -s "$API/mysql/versions/0.1.0" | grep -q "\"archive_sha256\": \"$SHA\"" && ok "archive bytes match archive_sha256"

# ranges, the lock and yank
cp -R "$ROOT/packages/mysql" "$W/mysql2"
sed -i.bak 's/^version = "0.1.0"/version = "0.1.1"/' "$W/mysql2/nerva.toml" && rm -f "$W/mysql2/nerva.toml.bak"
"$NERVA" publish "$W/mysql2" --owner="cli$N" >/dev/null && ok "publish 0.1.1"
proj() { mkdir -p "$W/$1"; printf '[dependencies]\nmysql = "%s"\n' "$2" > "$W/$1/nerva.toml"; }
locked() { sed -n 's/^version = "\(.*\)"/\1/p' "$W/$1/nerva.lock"; }
yank() { curl -s -o /dev/null -w '%{http_code}' -X POST "$API/mysql/versions/0.1.1/$1" -H "Authorization: Bearer $NERVA_TOKEN"; }
proj rng "cli$N.mysql@^0.1"
"$NERVA" fetch "$W/rng" >/dev/null; [ "$(locked rng)" = "0.1.1" ] && ok "a range picks the highest version"
[ "$(yank yank)" = 200 ] || die "yank"
"$NERVA" fetch "$W/rng" 2>"$W/err" >/dev/null; [ "$(locked rng)" = "0.1.1" ] && grep -q yanked "$W/err" && ok "the lock keeps a yanked version, with a warning"
"$NERVA" fetch "$W/rng" --update >/dev/null; [ "$(locked rng)" = "0.1.0" ] && ok "--update skips the yanked version"
[ "$(yank unyank)" = 200 ] || die "unyank"
"$NERVA" fetch "$W/rng" --update >/dev/null; [ "$(locked rng)" = "0.1.1" ] && ok "--update takes the unyanked version"
proj exact "cli$N.mysql@=0.1.0"; "$NERVA" fetch "$W/exact" >/dev/null; [ "$(locked exact)" = "0.1.0" ] && ok "an =exact requirement"
proj bare "cli$N.mysql@0.1.0"; "$NERVA" fetch "$W/bare" >/dev/null; [ "$(locked bare)" = "0.1.0" ] && ok "a bare version is exact"
proj none "cli$N.mysql@^9"
if "$NERVA" fetch "$W/none" 2>"$W/err" >/dev/null; then die "an unsatisfiable range must fail"; fi
grep -q "no version of cli$N.mysql satisfies" "$W/err" && ok "an unsatisfiable range names the package"
sed -i.bak 's/^sha256 = .*/sha256 = "00"/' "$W/rng/nerva.lock" && rm -f "$W/rng/nerva.lock.bak"
if "$NERVA" fetch "$W/rng" 2>"$W/err" >/dev/null; then die "a tampered lock must be refused"; fi
grep -q "changed on the registry" "$W/err" && ok "a lock sha mismatch is refused"
printf '[package]\nname = "badrange"\nversion = "0.1.0"\nowner = "cli%s"\n\n[dependencies]\nmysql = "cli%s.mysql@^9"\n' "$N" "$N" > "$W/none/nerva.toml"
mkdir -p "$W/none/domain"; printf 'type Id = integer\n' > "$W/none/domain/id.nrv"
if "$NERVA" publish "$W/none" >/dev/null 2>"$W/err"; then die "publish with an unsatisfiable range must fail"; fi
grep -q "cannot be resolved" "$W/err" && ok "publish refuses an unsatisfiable dependency range"

# two packages that each ship domain/ and infrastructure/ files, used together
"$NERVA" publish "$ROOT/packages/postgres" --owner="cli$N" >/dev/null && ok "publish postgres"
mkdir -p "$W/both/composition"
cat > "$W/both/composition/app.nrv" <<'EOF'
import usecase.mysql_client
import usecase.postgres_client
import infrastructure.fixed_mysql_client
import infrastructure.fixed_postgres_client

class Main {
  fn main() -> unit needs MysqlClient, PostgresClient, Console {
    print("both " + to_text(MysqlClient.mysql_get_client_version()) + " " + to_text(PostgresClient.PQstatus(1)))
  }
}

composition Demo {
  bind MysqlClient to FixedMysqlClient
  bind PostgresClient to FixedPostgresClient
  start Main.main
}
EOF
printf '[dependencies]\nmysql = "cli%s.mysql@^0.1"\npostgres = "cli%s.postgres@0.1.0"\n' "$N" "$N" > "$W/both/nerva.toml"
"$NERVA" fetch "$W/both" >/dev/null && "$NERVA" check "$W/both" >/dev/null && ok "mysql and postgres check together"
[ "$("$NERVA" run "$W/both")" = "both 90000 0" ] && ok "run with both"
"$NERVA" build "$W/both" --out="$W/bothbin" >/dev/null; rm -rf "$W/both/.nerva"
[ "$(cd / && env -i "$W/bothbin")" = "both 90000 0" ] && ok "built binary with both, from another directory"
echo "cli smoke passed"
