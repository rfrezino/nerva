# RFC-012: Concurrency and structured tasks (prototype subset)

## Summary
Go-style lightweight tasks with structured concurrency and no async/await (RFC-000 decision 7). The prototype has `scope`, `spawn`, `join`, a scoped `Mutex` (`with`) and a scoped read/write lock (`RwLock`, `with read`, `with write`). Tasks run on operating-system threads in the interpreter; a scheduler of lightweight tasks is a backend concern (RFC-014). Channels are not built.

## Motivation
Programs that read and write one external resource from several tasks need a way to start tasks, wait for them, and keep them from interleaving on the resource. Nerva values are immutable, so there is no shared mutable memory to race on. The races left are on things outside the language: files, connections. A lock around those is the missing piece.

## Design
- **`scope { ... }`**: tasks started inside finish before the scope ends. The scope reports a task that failed, and a task that returned `Err` that nobody joined. There are no tasks that outlive their scope.
- **`spawn Class.fn(args)`**: starts the function as a task and yields a `Handle<T>`. It is only legal inside a `scope` (E0801). The spawned function's `needs` are checked like any call, so the spawner must hold them (E0301), and a test must bind them (E0401). A task sees the same bindings and the same filesystem as its spawner.
- **`join(task)`**: waits and yields what the function returned. A task can be joined once.
- **`mutex()` and `with lock { ... }`**: `Mutex` is a value that tasks share. `with` holds it for the block and releases it on every way out, including `?`. There is no separate lock and unlock, so a lock cannot be forgotten. Locking the same mutex again inside its own `with` blocks forever.
- **`rwlock()`, `with read lock { ... }` and `with write lock { ... }`**: a `RwLock` allows any number of readers at once, or one writer and no readers. Use it when reads far outnumber writes. `with read` and `with write` need a `RwLock`, and plain `with` needs a `Mutex` (E0201 otherwise). Inside a `with read` block, a direct call to `write_file` is E0802; a function called from the block that writes is not caught.
- **`pause(ms)`**: waits on the real machine and does nothing in a test; it needs `Clock`.
- **No async/await and no function colouring**: a spawned function is an ordinary function.
- **Purity:** spawning does not make a function unpure; the `needs` of what it spawns do (RFC-001). A test that spawns only pure functions is a pure test (ADR 0005).

## Examples
```
class LogFile {
  fn append(lock: Mutex, path: text, line: text) -> Result<unit, text> needs Filesystem {
    with lock {
      let current = match read_file(path) { Ok(t) => t, Err(_) => "" }
      write_file(path, current + line + "\n")
    }
  }
}

scope {
  for worker in range(4) {
    spawn Workers.writer(lock, path, worker, 25)
  }
}
```
`examples/shared_log` runs four writers and a reader on one real file. With the lock it always ends with 100 lines. With the `with` removed from `append` it ended with 3 to 8 lines in five runs.

Measured on eight tasks that each hold the lock for 150 ms (`read_locks_let_readers_run_together`): a `Mutex` took 1.32 s, a read lock 0.18 s.

## Alternatives considered
- Go's `sync.Mutex` with `Lock()` and `Unlock()` and `defer`: forgetting the unlock is the classic bug; a scoped block removes it.
- Channels only ("share memory by communicating"): the right tool for passing values between tasks, and still to come. A single shared file is a shared resource, and a lock is the direct answer.
- Unstructured `go` statements: tasks that outlive the code that started them, and errors nobody sees.
- Making a function that spawns carry a `Tasks` capability: tasks that are pure stay pure, and the capabilities that matter are the ones the tasks use.

## Agent impact
`spawn` outside a scope, `with` on a non-mutex and `join` on a non-task are compile errors with the position of the mistake. The lock and the scope are visible in the source, so an agent can see which resource access is guarded.

## Unresolved
- **A read lock does not stop writes.** Only a direct `write_file` in the block is rejected (E0802). Nothing checks that a function called inside `with read` only reads.
- Upgrading a read lock to a write lock, and fairness between readers and writers (a steady stream of readers can delay a writer).
- **The lock is not tied to the resource.** The compiler does not check that every access to the file goes through `with lock`; a function that forgets it is accepted, as in Go. A type that owns the resource and only hands it out inside `with` would close this (RFC-011).
- Channels, select, and cancellation of a task.
- Deadlock detection, lock ordering, and read/write locks.
- Whether unjoined `Err` results should fail the scope (done here) or be a type error.
- Task lifetimes for binding scopes (RFC-006), and moving values into a task (RFC-011).
- The interpreter starts one operating-system thread per task; a native scheduler and a limit on tasks come with the backend.
