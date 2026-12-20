# RFC-007: Native testing

## Summary
Tests are declarations in the language, with one assertion form, compiler-driven discovery, isolation by construction and JSON results. Test doubles come from rebinding contracts, not mocking.

## Motivation
Testing libraries differ per project, and the compiler cannot relate tests to code it does not know about. A native model gives agents one way to write tests and the compiler the data for impact analysis (RFC-008).

## Design
- `test fn name "Why" { ... }` or `test "Why" { ... }` is a declaration; the compiler discovers tests, no registration or naming convention. The description is quoted text (`"""..."""` may span lines), names the test, and must be unique across the program (E0103). Tools address a test by its id, `<file>::<name>` (RFC-026). `fn name` records the function under test and is not checked yet.
- **Setup:** a `setup { ... }` block, first in a `test for` block, holds statements (`bind`, `let`) that `lower` prepends to every test of the block. **Teardown is built** as `teardown { }` (RFC-057; it was deferred by RFC-027): every test gets a fresh `Interp` with in-memory doubles, so there is nothing to clean up; only the three tests that bind `RealNative` and `RealDatabase` touch the outside world, and running a teardown after a failure needs a test-runner change in `run.rs`. Candidate designs: `defer` (or a `teardown { }` block run by the runner after the body, even on failure). Revisit when a test creates a real resource that must not outlive it.
- **Parameterized tests:** `test fn name "Why" each (a, b) { 1, 2; 3, 4; } { ... }` expands at lowering into one independent test per row, named `Why [row N]`, with the row's values `let`-bound to the names. A row with too few values is a parse error (E0001). Each row passes or fails alone and the rows share one body, so the impact graph is unchanged. Names only, no types: they are inferred from the row values.
- One assertion form: `assert expr`. A failed assertion reports its location.
- **Placement:** a test is written in `test for Class|Application { test "Name" { ... } }`, one block per file (ADR 0004). A test anywhere else is E0702; an unknown target is E0101.
- **Location and categories:** test files live at `tests/<source path>` (E0703; the suffix is `.nrvt`, ADR 0010), and each test is `pure` or `unpure` from the `needs` it reaches; `nerva test --category=pure` runs the fast group alone (ADR 0005).
- **Scope:** each test is also `unit`, `integration` or `acceptance`, derived from its `test for` target and the classes it calls; `nerva test --scope=...` runs one group (ADR 0007).
- **Isolation:** a test sees only the capabilities it binds; calling a capability that is not bound is an error (E0401). No state is shared between tests.
- **Test doubles:** the standard environment ships in-memory or fixed implementations of the standard capabilities (FixedClock, MemFs, MemConsole in the prototype). Applications' own doubles are ordinary implementations.
- **Dependencies are compiler-derived** from the code. An optional `uses` declaration may add metadata; it is never the only source.
- **Results:** `nerva test --format=json` returns a result per test (name, status, message).
- Test scopes (direct, transitive, contract, integration, full) and the selection report belong to RFC-008.
- Contract conformance suites (RFC-002) are tests run by the registry and by the implementation's author.

## Examples
```
test "Stamps order" {
  bind Clock to FixedClock(100)
  assert stamp(1) == 101
}
```

## Alternatives considered
- Testing library on top of the language: fragmentation, no compiler knowledge.
- Mocking frameworks: monkey patching and global state; unnecessary when dependencies are contracts.
- Multiple assertion forms: more ways to say the same thing.

## Agent impact
One shape for a test; a missing binding names the capability and gives the `bind` to add.

## Security and performance
A test cannot reach host resources it did not bind, so a test run cannot touch the real filesystem or network by accident. Isolation allows parallel execution.

## Acceptance criteria
Already in the conformance suite: `testing/fixed_clock`, `testing/unbound_capability`. Also in the suite: `structure/test_for_class`, `structure/test_for_composition`, `structure/test_outside_block`, `structure/test_in_class`, `structure/test_for_unknown_target`, `structure/test_file_shape`, `testing/isolation_binding_not_shared`, `testing/isolation_state_not_shared`, `testing/bind_unknown_provider`, `testing/bind_wrong_contract`, `testing/bind_outside_test`.

## Unresolved
- One test binary per module or per application.
- Stateful and nondeterministic tests; distributed tests.
- Property-style or table tests: whether a second form is allowed.
