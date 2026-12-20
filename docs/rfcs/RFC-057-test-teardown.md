# RFC-057: `teardown { }` in a `test for` block

## Status
Built (owner direction, 2026-12-20). Closes the "teardown is deferred" item of RFC-007 and RFC-027. No new diagnostic code.

## Summary
A `test for` block may hold one `teardown { ... }` block, after `setup` and before the tests. It runs after every test of the block, also when an assert failed. It sees the names `setup` and an `each` row made.

## Motivation
Every test starts with a fresh interpreter and in-memory doubles, so a test that uses doubles has nothing to clean up. A test that binds `RealNative` or `RealDatabase` reaches the machine: a row it inserted, a file a foreign call wrote. Without a teardown the cleanup is the last line of the test body, and a failed assert above it skips the cleanup, leaving state behind for the next run.

Customer impact: an integration test of a service that writes to a real database cleans up after itself even when it fails, so a failing run does not poison the next one.

## Design
- Syntax: `teardown { stmt; ... }`, at most one per block, only before the first test. The statements are those of a test body; a last call is a statement, not a value.
- `lower` makes it a `Stmt::Defer` placed after `setup` and the `each` row names in every expanded test. The runner executes a test body statement by statement and runs deferred blocks when the body ends, last first, in the body's scope, whether it passed or failed.
- The test's own failure wins. A failing teardown changes the result only when the body passed.
- A teardown must satisfy the same capability checks as a test body: a `bind` it needs goes in `setup`.
- `AST_VERSION` 22 to 23 (`TestForDecl.teardown`, `Stmt::Defer`). `Stmt::Defer` is made only by `lower`; there is no `defer` keyword, so there is one way to write it.

## Examples
```
test for Orders {
  setup {
    bind Database to RealDatabase
    let id = 7
  }

  teardown {
    Orders.remove(id)
  }

  test "Saves an order" {
    assert Orders.save(id) == Ok(id)
  }
}
```

## Alternatives considered
- **A `defer` statement inside a test.** More flexible, but the common need is "after every test of this block", and a statement invites cleanup scattered through bodies. Not added.
- **A teardown that runs only on failure.** A teardown that skips passing tests hides the same leaks.

## Agent impact
Agents writing an integration test get one place to release resources. A unit test with doubles needs none, and `nerva docs tests` says so.

## Security and performance
None. The deferred block runs with the capabilities the test bound; it cannot reach more.

## Acceptance criteria
- `tests/teardown.rs`: the teardown output (a real `puts` call) appears once per test, for a passing and a failing test; the formatter places it between `setup` and the tests.
- `language/conformance/cases/testing/teardown_sees_setup`: names from `setup` are visible, a failing test still reports its own failure.

## Unresolved
- A teardown that needs the test's own `let` values is not possible (it runs in the scope but is checked before the body's names exist).
