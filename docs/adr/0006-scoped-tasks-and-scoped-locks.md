---
status: accepted
---

# Tasks live in a `scope`, and locks are held by a `with` block

Concurrency follows the Go-style decision in RFC-000 (lightweight tasks, structured concurrency, no async/await) with two departures from Go's habits: every task is started inside a `scope` that waits for it, and a mutex is held by a `with lock { ... }` block that releases it on every way out. There is no `Lock()` and `Unlock()` pair and no unscoped `go`.

The same block form covers a read/write lock: `with read lock` for shared reading and `with write lock` for exclusive writing, on a separate `RwLock` type. A `Mutex` and a `RwLock` are not interchangeable, so a lock cannot be taken in the wrong mode by accident.

## Considered Options

- Go's `go f()` and `sync.Mutex` with `defer Unlock()`: familiar, but allows tasks that outlive their caller and forgotten unlocks.
- Channels first: right for passing values, but a shared file needs a lock, which is what the first application needed.
- async/await: function colouring, and ruled out by RFC-000.

## Consequences

- A function that spawns is not unpure by that fact; the `needs` of what it spawns are what count (ADR 0002, ADR 0005).
- The lock is a value, passed as a parameter, because classes have no fields yet (ADR 0003). The compiler does not check that a resource is only touched under its lock. That gap is recorded in RFC-012.
- The interpreter uses one operating-system thread per task. This is a prototype shortcut, not the runtime model.
- Needs a memory-model answer later for moving values into a task (RFC-011).
