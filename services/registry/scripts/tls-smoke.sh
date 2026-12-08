#!/bin/sh
# HTTPS check of the CLI: nginx with a private CA in front of a running API, then `nerva publish` and `nerva fetch`
# through https://localhost:8443 with and without NERVA_CA_BUNDLE. Needs docker, openssl, `target/debug/nerva`
# and the API on REGISTRY_URL (default http://127.0.0.1:8080, e.g. `make up`).
# Proves: a private CA is refused by default (with the hint) and accepted through NERVA_CA_BUNDLE; another CA is refused.
# Does not prove: redirects, proxies, client certificates, public CAs beyond the bundled roots, TLS in `http_serve`.
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NERVA="$ROOT/target/debug/nerva"
UPSTREAM="${REGISTRY_URL:-http://127.0.0.1:8080}"
for t in docker openssl; do
  command -v "$t" >/dev/null 2>&1 || { echo "SKIP: $t is not installed"; exit 0; }
done
docker info >/dev/null 2>&1 || { echo "SKIP: the docker daemon is not running"; exit 0; }
W=$(mktemp -d)
NAME="nerva-tls-smoke-$$"
trap 'docker rm -f "$NAME" >/dev/null 2>&1; rm -rf "$W"' EXIT
ok() { echo "ok   $1"; }
die() { echo "FAIL $1"; exit 1; }

# a CA, a server certificate for localhost signed by it, and a second CA that signed nothing
ca() { openssl req -x509 -newkey rsa:2048 -nodes -keyout "$W/$1.key" -out "$W/$1.pem" -days 2 -subj "/CN=nerva smoke $1" >/dev/null 2>&1; }
ca ca; ca other
openssl req -newkey rsa:2048 -nodes -keyout "$W/server.key" -out "$W/server.csr" -subj "/CN=localhost" >/dev/null 2>&1
printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=CA:FALSE\n' > "$W/ext.cnf"
openssl x509 -req -in "$W/server.csr" -CA "$W/ca.pem" -CAkey "$W/ca.key" -CAcreateserial -out "$W/server.pem" -days 2 -extfile "$W/ext.cnf" >/dev/null 2>&1
PROXY_TARGET=$(printf '%s' "$UPSTREAM" | sed 's/127\.0\.0\.1/host.docker.internal/; s/localhost/host.docker.internal/')
cat > "$W/nginx.conf" <<EOF
server {
  listen 443 ssl;
  ssl_certificate /certs/server.pem;
  ssl_certificate_key /certs/server.key;
  client_max_body_size 8m;
  location / { proxy_pass ${PROXY_TARGET}; }
}
EOF
docker run -d --rm --name "$NAME" -p 127.0.0.1:8443:443 --add-host host.docker.internal:host-gateway \
  -v "$W/nginx.conf:/etc/nginx/conf.d/default.conf:ro" -v "$W/server.pem:/certs/server.pem:ro" -v "$W/server.key:/certs/server.key:ro" nginx:alpine >/dev/null
for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
  curl -s --cacert "$W/ca.pem" https://localhost:8443/api/v1/healthz >/dev/null 2>&1 && break
  sleep 0.5
done
curl -s --cacert "$W/ca.pem" https://localhost:8443/api/v1/healthz | grep -q '"ok"' || die "the proxy does not reach the API"
ok "nginx serves the API over TLS"

N=$(date +%s)
export NERVA_REGISTRY=https://localhost:8443
NERVA_TOKEN=$(curl -s --cacert "$W/ca.pem" -X POST "$NERVA_REGISTRY/api/v1/signup" -d "{\"handle\":\"tls$N\",\"email\":\"tls$N@x.io\",\"password\":\"longpassword$N\"}" | sed -n 's/.*"token": "\([a-f0-9]*\)".*/\1/p')
[ -n "$NERVA_TOKEN" ] || die "signup through TLS"
export NERVA_TOKEN
NERVA_CA_BUNDLE="$W/ca.pem" "$NERVA" publish "$ROOT/packages/mysql" --owner="tls$N" >/dev/null && ok "publish through HTTPS with the CA bundle"

mkdir -p "$W/app"
printf '[dependencies]\nmysql = "tls%s.mysql@0.1.0"\n' "$N" > "$W/app/nerva.toml"
if env -u NERVA_CA_BUNDLE "$NERVA" fetch "$W/app" >/dev/null 2>"$W/err"; then die "a private CA must be refused without the bundle"; fi
grep -q "NERVA_CA_BUNDLE" "$W/err" || { cat "$W/err"; die "the refusal must hint at NERVA_CA_BUNDLE"; }
ok "refused without the bundle, with the hint"
NERVA_CA_BUNDLE="$W/other.pem" "$NERVA" fetch "$W/app" >/dev/null 2>&1 && die "another CA must be refused"
ok "refused with a different CA"
NERVA_CA_BUNDLE="$W/ca.pem" "$NERVA" fetch "$W/app" >/dev/null || die "fetch with the right bundle"
[ -f "$W/app/.nerva/deps/tls$N.mysql/nerva.toml" ] && ok "fetch through HTTPS with the CA bundle"
NERVA_CA_BUNDLE="$W/missing.pem" "$NERVA" fetch "$W/app" 2>&1 | grep -q "cannot read" && ok "a missing bundle is reported"
echo "tls smoke passed"
