#!/bin/sh
# Builds the service into one binary, then runs it in the foreground on the port in $PORT (default 8080).
set -e
cd "$(dirname "$0")"
nerva build . --out=service
exec ./service
