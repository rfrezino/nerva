# Task list API

Build a small HTTP JSON API for a task list. Everything is kept in memory; nothing is persisted.

## Run
- Listens on `127.0.0.1`, port from the `PORT` environment variable (default `8080`).
- Requests and responses are JSON. Responses carry `Content-Type: application/json`, except `204`.
- Include a short README with the exact commands to build, test and run it.
- Write your own tests and run them. Keep the code small and clear.

## A task
`{"id": 1, "title": "write docs", "priority": "normal", "done": false}`
- `id`: integer, starts at 1, goes up by one per created task, never reused (not even after a delete).
- `title`: string, 1 to 100 characters.
- `priority`: `"low"`, `"normal"` or `"high"`. Defaults to `"normal"`.
- `done`: boolean, starts `false`.

## Endpoints
| Request | Success | Notes |
|---|---|---|
| `POST /tasks` | `201` and the task | Body: `title` (required), `priority` (optional). Unknown fields are ignored. |
| `GET /tasks` | `200` and a list | Ordered by `id`, ascending. Optional filters `?done=true\|false` and `?priority=low\|normal\|high`; both together mean AND. |
| `GET /tasks/{id}` | `200` and the task | |
| `PATCH /tasks/{id}` | `200` and the updated task | Body may hold any of `title`, `priority`, `done`. `{}` changes nothing and is `200`. |
| `DELETE /tasks/{id}` | `204`, empty body | |
| `GET /stats` | `200` | `{"total": n, "done": n, "byPriority": {"low": n, "normal": n, "high": n}}` |

## Errors
Every error response is `{"error": "<message>"}`.
- `400`: body is not valid JSON or not an object; a field has the wrong type or an invalid value (including `done` in the body that is not a boolean); a query filter has an invalid value.
- `404`: unknown task id (a non-numeric id counts as unknown), or unknown route.
- `405`: known route, wrong method (for example `DELETE /tasks`).
