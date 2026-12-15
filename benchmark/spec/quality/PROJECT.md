# Team task board service

Build the backend of a small team task board: an HTTP JSON API. Teams create workspaces, invite members with roles, and track tasks through a simple workflow. This is the first version; more features will follow, so build it the way you would build something a team will keep changing.

Write your own tests and run them. Include a README with the exact commands to build, test and run it.

## Running
- Listens on `127.0.0.1`, port from `PORT` (default `8080`).
- Keeps all its data under the directory in `DATA_DIR` (default `./data`; create it if missing). Everything survives a restart: workspaces, members, tokens, tasks, ids, notifications and the activity log.
- Requests and responses are JSON with `Content-Type: application/json`, except `204` responses, which have no body.
- Every error response is `{"error": "<message>"}`.

## Workspaces and members
`POST /workspaces` needs no authentication. Body: `name` (string, 1 to 60 characters) and `owner` (the owner's member name, string, 1 to 40 characters). It answers `201`:
```json
{"workspace": {"id": 1, "name": "Platform", "wipLimit": 3},
 "member": {"name": "alice", "role": "owner", "token": "<secret>"}}
```
- Workspace ids start at 1 and go up by one; they are never reused.
- A token is an opaque, unguessable string, unique across the whole service. Every other endpoint needs `Authorization: Bearer <token>`. The token tells the service who is calling and in which workspace they are a member.

| Request | Who | Success |
|---|---|---|
| `GET /workspaces/{id}` | any member | `200` and the workspace |
| `PATCH /workspaces/{id}` | owner | `200` and the workspace. Body may hold `name` and `wipLimit` (integer, 1 to 20). |
| `POST /workspaces/{id}/members` | owner | `201` and `{"name", "role", "token"}`. Body: `name` (1 to 40 characters, unique in the workspace) and `role` (`"owner"`, `"member"` or `"viewer"`). |
| `GET /workspaces/{id}/members` | any member | `200` and a list of `{"name", "role"}` in the order they were added |

Roles: an **owner** can do everything. A **member** can read everything and create, change and move tasks, run reminders and import. A **viewer** can only read.

## Tasks
```json
{"id": 7, "title": "Rotate keys", "status": "todo", "assignee": "bob", "priority": "normal",
 "due": "2027-03-01", "repeat": "none", "createdBy": "alice"}
```
- `id`: integer, unique across the whole service, starts at 1, never reused.
- `title`: string, 1 to 120 characters.
- `status`: `"todo"`, `"doing"` or `"done"`. A new task is `"todo"`.
- `assignee`: `null` or the name of a member of the workspace whose role is owner or member. A viewer cannot be assigned.
- `priority`: `"low"`, `"normal"` or `"high"`; defaults to `"normal"`.
- `due`: `null` or a real calendar date as `"YYYY-MM-DD"`.
- `repeat`: `"none"`, `"daily"` or `"weekly"`; defaults to `"none"`. A repeating task needs a `due` date.
- `createdBy`: the name of the member who created it.

| Request | Who | Success |
|---|---|---|
| `POST /workspaces/{id}/tasks` | owner, member | `201` and the task. Body: `title` (required), and optionally `assignee`, `priority`, `due`, `repeat`. Unknown fields are ignored. |
| `GET /workspaces/{id}/tasks` | any member | `200` and a page (below). Ordered by id. Optional filters `?status=` and `?assignee=`; together they mean AND. |
| `GET /workspaces/{id}/tasks/{taskId}` | any member | `200` and the task |
| `PATCH /workspaces/{id}/tasks/{taskId}` | owner, member | `200` and the task. Body may hold `title`, `assignee` (a name, or `null` to unassign), `priority`, `due` (a date, or `null`), `repeat`. Sending `status` here is `400`. |
| `POST /workspaces/{id}/tasks/{taskId}/status` | owner, member | `200` and `{"task": <the task>, "next": <the next occurrence, or null>}`. Body: `{"status": "<new status>"}` |
| `DELETE /workspaces/{id}/tasks/{taskId}` | owner | `204` |

A task that belongs to another workspace is `404` in this one.

### The workflow
Allowed moves: `todo → doing`, `doing → todo`, `doing → done`, and `done → todo` (reopening, owner only). Any other move, including moving to the status the task already has, is `409`.
- A task needs an assignee to move to `doing`; without one it is `409`, and a task in `doing` cannot be unassigned (`409`).
- **Work in progress limit:** a person can have at most `wipLimit` tasks in `doing` in a workspace. Moving a task to `doing`, or assigning a task that is in `doing` to someone, is `409` when it would go over the limit. Lowering the limit does not move anything; it applies to the next move.

### Repeating tasks
When a repeating task moves to `done`, the service creates its next occurrence: a new task with the same title, assignee, priority and repeat, status `todo`, created by the member who completed it, and a `due` date one day (`daily`) or seven days (`weekly`) after the completed task's due date. It comes back as `next`. Completing a task that does not repeat gives `"next": null`.

### Pages
`GET /workspaces/{id}/tasks` and `GET /workspaces/{id}/activity` answer:
```json
{"items": [...], "page": 1, "size": 20, "total": 42}
```
`?page=` starts at 1 (default 1) and `?size=` is 1 to 100 (default 20). `total` counts every item that matches the filters, on all pages. A page after the last one has an empty `items`.

## Reminders
- `POST /workspaces/{id}/reminders/run` (owner, member). Body: `{"now": "YYYY-MM-DD"}`. For every task in the workspace that is not `done`, has a `due` date, and is due no later than the day after `now`, it creates one notification, unless that task already has a notification for that same due date. Answers `200` and `{"created": <how many it created>}`.
- `GET /workspaces/{id}/notifications` (any member): `200` and a list of `{"id", "taskId", "assignee", "due"}` ordered by id, where `assignee` and `due` are the task's at the moment the notification was created. Notification ids start at 1, are unique across the service and are never reused.

## Import
`POST /workspaces/{id}/import` (owner, member). Body: `{"tasks": [ ... ]}`, a list of 1 to 100 task bodies, each exactly like the body of `POST /workspaces/{id}/tasks`. Each valid row is created, in order, and an invalid row is skipped without stopping the others. Answers `200`:
```json
{"created": [12, 13], "errors": [{"index": 1, "error": "<message>"}]}
```
`index` is the position of the invalid row in the list (from 0).

## Activity log
`GET /workspaces/{id}/activity` (any member) is a page of `{"id", "actor", "action", "taskId"}`, ordered by id, oldest first. One entry is recorded for each:
- `member.added` (also for the owner, when the workspace is created; `taskId` is `null`)
- `task.created` (including imported tasks and next occurrences of repeating tasks)
- `task.updated` (a successful `PATCH`)
- `task.status` (a successful status change)
- `task.deleted`

`actor` is the name of the member who did it. Activity ids start at 1, are unique across the service and are never reused.

## Errors
Check in this order and answer with the first that applies:
1. `404`: unknown route.
2. `405`: known route, wrong method (for example `DELETE /workspaces/1/members`).
3. `401`: missing or unknown token (every route except `POST /workspaces`).
4. `404`: unknown workspace, or a non-numeric id.
5. `403`: the token belongs to another workspace, or the role is not allowed to do this.
6. `400`: the body is not valid JSON or not an object, a field has the wrong type or an invalid value, or a query parameter is invalid.
7. `404`: unknown task in this workspace.
8. `409`: the request breaks a rule: a workflow move that is not allowed, the work in progress limit, a member name already taken in the workspace.
