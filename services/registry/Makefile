# Registry service tasks. Connection defaults match the Tilt stack (Postgres 16 in Docker on 5433).
export PGHOST ?= 127.0.0.1
export PGPORT ?= 5433
export PGUSER ?= postgres
export PGPASSWORD ?= registry
export PGDATABASE ?= registry
DIR := $(patsubst %/,%,$(dir $(abspath $(lastword $(MAKEFILE_LIST)))))
ROOT := $(abspath $(DIR)/../..)

.PHONY: db-up db-migrate db-reset test-package

db-up:
	docker inspect nerva-registry-db >/dev/null 2>&1 || docker run -d --name nerva-registry-db -e POSTGRES_PASSWORD=$(PGPASSWORD) -e POSTGRES_DB=$(PGDATABASE) -p 127.0.0.1:$(PGPORT):5432 postgres:16 >/dev/null
	docker start nerva-registry-db >/dev/null
	@until docker exec nerva-registry-db pg_isready -U $(PGUSER) -d $(PGDATABASE) >/dev/null 2>&1 && psql -X -qAt -c 'select 1' >/dev/null 2>&1; do sleep 1; done

db-migrate:
	db/apply.sh

db-reset:
	-docker rm -f nerva-registry-db >/dev/null 2>&1
	$(MAKE) db-up db-migrate

test-package: db-reset
	cd $(ROOT) && cargo run -q -p nerva-cli -- test registry_items/packages/postgres && cargo run -q -p nerva-cli -- test registry_items/packages/pg_calls && cargo run -q -p nerva-cli -- test registry_items/packages/google_sign_in
	psql -X -q -v ON_ERROR_STOP=1 -f db/tests/functions.sql

.PHONY: test-api
test-api:
	cd $(ROOT) && cargo run -q -p nerva-cli -- check services/registry && cargo run -q -p nerva-cli -- test services/registry

.PHONY: smoke cli-smoke tls-smoke
# CLI end to end (publish, fetch, build) against a running API: `make up` first.
cli-smoke:
	cd $(ROOT) && cargo build -q -p nerva-cli
	REGISTRY_URL=$${REGISTRY_URL:-http://127.0.0.1:8080} scripts/cli-smoke.sh

# HTTPS end to end (nginx with a private CA, NERVA_CA_BUNDLE) against a running API: `make up` first. Needs docker and openssl.
tls-smoke:
	cd $(ROOT) && cargo build -q -p nerva-cli
	REGISTRY_URL=$${REGISTRY_URL:-http://127.0.0.1:8080} scripts/tls-smoke.sh

# Fresh database, API in the background, scripts/smoke.sh, then stop the API.
smoke: db-reset
	psql -X -q -v ON_ERROR_STOP=1 -c "update registry.limit_rules set max = max * 100"
	cd $(ROOT) && cargo build -q -p nerva-cli
	cd $(ROOT) && { PG_HOST=$(PGHOST) PG_PORT=$(PGPORT) PG_USER=$(PGUSER) PG_PASSWORD=$(PGPASSWORD) PG_DBNAME=$(PGDATABASE) PORT=8080 target/debug/nerva run services/registry > $(CURDIR)/.smoke-api.log 2>&1 & echo $$! > $(CURDIR)/.smoke-api.pid; }
	@for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do curl -sf http://127.0.0.1:8080/healthz >/dev/null && break; sleep 0.5; done
	scripts/smoke.sh; rc=$$?; kill `cat .smoke-api.pid` 2>/dev/null; rm -f .smoke-api.pid; exit $$rc

# The dev stack under Tilt: Postgres in Docker, migrations, the API on 8080 and the web app on http://localhost:5173.
# Local mode is on here (no limits, no login: a request without a token acts as the user `local`), so scripts and acceptance tests
# can publish at once; `LOCAL_MODE=false make start` runs it like production.
# `GOOGLE_CLIENT_ID=<id> make start` for real Google sign-in; without it a placeholder id is used and the button will not work.
.PHONY: start stop
start:
	tilt up -f $(DIR)/Tiltfile

stop:
	tilt down -f $(DIR)/Tiltfile

# Docker Compose stack (db, migrate, api, web). `watch` starts it and rebuilds/restarts on file changes.
COMPOSE := docker compose -f $(DIR)/compose.yaml

.PHONY: watch up down logs migrate
watch:
	$(COMPOSE) up -d --build
	$(COMPOSE) watch

up:
	$(COMPOSE) up -d --build

down:
	$(COMPOSE) down

logs:
	$(COMPOSE) logs -f api

# The one-shot migrate service is not watched: run this after adding a migration.
migrate:
	$(COMPOSE) run --rm migrate
