# Change request: archiving, blocked tasks, and a bug report

The service from the first version is in use. Apply these changes. Everything not mentioned here keeps working as before, and existing data keeps loading after the upgrade.

## 1. Archived workspaces are read-only
- A workspace now has `"archived": false` (or `true`) in every response that shows it.
- `POST /workspaces/{id}/archive` and `POST /workspaces/{id}/unarchive` (owner only) answer `200` and the workspace. Archiving an archived workspace, or unarchiving one that is not archived, is `409`.
- While a workspace is archived, every request that would change it is `409`: `PATCH` of the workspace, adding members, creating, changing, moving and deleting tasks, running reminders and importing. Reading still works. `unarchive` is the only change that is allowed.
- The `409` for an archived workspace comes after the checks for the token and the role (an archived workspace still answers `401` and `403` first) and before validating the body.

## 2. Blocked tasks
- A new status, `"blocked"`, with a mandatory reason. A task now has `"blockedReason"`: `null`, or the reason while it is blocked.
- New moves: `doing → blocked`, `blocked → doing` and `blocked → todo`. All the earlier moves stay as they were.
- Moving to `blocked` needs `"reason"` in the body (`{"status": "blocked", "reason": "waiting on vendor"}`): a string, 1 to 200 characters. Without a valid reason it is `400`. Leaving `blocked` clears `blockedReason` to `null`.
- The work in progress limit counts only tasks in `doing`, never tasks in `blocked`. Moving a task from `blocked` back to `doing` is checked against the limit like any other move to `doing`.
- A task in `blocked` cannot be unassigned (`409`), like a task in `doing`. Assigning a blocked task to someone else does not count against the limit.
- `?status=blocked` works as a filter.
- Reminders treat a blocked task like any other task that is not done.

## 3. Bug report
A user wrote:

> "When I complete a weekly task due on 2028-02-26, the next one comes back with the wrong due date. It should be due on 2028-03-04."

Check whether this happens in your service. If it does, fix it and add a test that would have caught it. If it does not, say so, and do not change behaviour that is already right.
