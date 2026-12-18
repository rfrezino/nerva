#!/bin/sh
# Prints a session token for a test user, creating the user if needed: `session.sh SUBJECT EMAIL`.
# Sign-in is by Google only and a smoke test has no Google token, so this calls registry.sign_in in the database,
# as the API does after it has verified a token. Connection comes from the standard PG* variables (Tilt defaults).
set -eu
export PGHOST="${PGHOST:-127.0.0.1}" PGPORT="${PGPORT:-5433}" PGUSER="${PGUSER:-postgres}" PGPASSWORD="${PGPASSWORD:-registry}" PGDATABASE="${PGDATABASE:-registry}"
# The query goes on standard input because `psql -c` does not expand :'variables', which quote the values safely.
echo "select registry.sign_in('google', :'subject', :'email') ->> 'token'" | psql -X -qAt -v ON_ERROR_STOP=1 -v subject="$1" -v email="$2"
