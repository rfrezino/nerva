# Refactor: store changes as an event log

Operations wants to see every change ever made to the data, and to rebuild the state from it. Change how the service stores its data. Nothing else changes: every endpoint, rule and response stays exactly as it is now, and the business rules (roles, the workflow, the work in progress limit, repeating tasks, reminders, import, archiving) should not need to change to do this.

## Storage after the change
- Every change is appended, as one JSON object per line, to `$DATA_DIR/events.log`. A line is written before the response for the request that caused it is sent. Each object has at least `"seq"` (1, 2, 3, ... with no gaps), `"type"` (a short name of the change, your choice) and the data needed to replay it.
- After every 50 events the service writes the whole state to `$DATA_DIR/snapshot.json`, with a `"seq"` field holding the number of the last event it includes.
- On start, the service loads `snapshot.json` if it exists, then replays every event in `events.log` with a higher `seq`. The state after a restart is the same as before it.
- Data written by the previous version of the service is not migrated: starting with an empty `DATA_DIR` is fine.

Keep your tests passing and add tests for the new storage. Say what you changed and why.
