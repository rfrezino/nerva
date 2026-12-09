# Refactor request

Rename two things in the project you built, everywhere they appear (source, tests and README). Behaviour must not change: keep all your tests passing and `./run.sh` working.

1. Find the type / class / struct that holds the tasks in memory. First write its current name and the current name of the function (or method) that validates a task title into a file `refactor.json` in the project root, exactly like this, before you change anything:
   `{"type": "<current type name>", "function": "<current function name>"}`
   (use the bare names, for a method just the method name).
2. Rename that type to `TaskRepository`.
3. Rename that function to `check_title` (spell it the way your language does: `checkTitle` in Go).

When done, say so.
