#!/bin/sh
# Applies every migrations/*.sql once, in name order. Connection comes from the standard PG* variables.
set -eu
cd "$(dirname "$0")"
psql -X -q -v ON_ERROR_STOP=1 -c "create schema if not exists registry; create table if not exists registry.migrations (name text primary key)"
for f in migrations/*.sql; do
  n=$(basename "$f")
  if [ "$(psql -X -At -c "select 1 from registry.migrations where name = '$n'")" != 1 ]; then
    echo "applying $n"
    psql -X -q -v ON_ERROR_STOP=1 --single-transaction -f "$f" -c "insert into registry.migrations values ('$n')"
  fi
done
