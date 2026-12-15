# Task board service

Python 3.11+, standard library only.

- Run: `PORT=8080 DATA_DIR=./data ./run.sh` (state is kept in `DATA_DIR` as `events.log` plus `snapshot.json`).
- Test: `python3 -m unittest` from this folder.

Layout: `board/rules.py` holds the business rules and the order of checks, `board/store.py` the event log and
snapshot, `board/api.py` the HTTP routes and JSON shapes.
