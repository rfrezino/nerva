# Change request

Apply these to the project you built. Keep your existing tests passing, or update them where the rules changed, and add tests for the new behaviour.

1. **New endpoint** `POST /tasks/{id}/duplicate`: creates a copy of the task with a new id, the same title and priority, and `done` false. `201` and the new task. Unknown id: `404`.

2. **Title rules change.** Leading and trailing whitespace is removed before validation and before storing. After that the title must be 1 to 80 characters (was 100). A title that is empty after trimming is `400`. This applies to `POST /tasks` and `PATCH /tasks/{id}`.

3. **Reported problem.** A user says: "`GET /tasks?done=maybe` and `GET /tasks?priority=urgent` return a list instead of an error." The spec says they must be `400`. Reproduce it against your code first; if it is real, fix it. If it is not, say so and change nothing for this item.

When done, say so.
