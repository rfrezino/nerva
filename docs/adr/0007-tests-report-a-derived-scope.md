---
status: accepted
---

# Tests report a scope derived from their target and what they reach

`nerva test` labels every test `unit`, `integration` or `acceptance`, next to `pure`/`unpure` (ADR 0005), and `--scope=unit|integration|acceptance` runs one group. The label is derived, never written by the author:

- `acceptance`: the `test for` target is an application, so the test goes through the composition root and its real binds.
- `integration`: the test binds a real provider (`RealNative`, `RealDatabase`): it crosses a real boundary, so it is what covers a class that reaches outside the program (changed 2026-12-14; it used to mean "calls into another class").
- `unit`: everything else, including tests that cross classes or bind doubles and stubs (`Mem*`, `Fixed*`, an `infra` stub).

The aim is thin integration tests: each class that reaches outside gets one, and every other flow uses stubs. `--format=json` carries `scope` on every result. An integration test lives under the class it calls into (its `test for` target), like any other test.

## Considered Options

- An annotation (`@integration`): drifts from the code, the argument of ADR 0005.
- A new target form `test for A, B`: breaks one-target-per-file and the path rule (E0703).
- `test for Class.fn`: not added; the call graph already says which functions a test reaches. Revisit if a test needs to declare a narrower intent.

## Consequences

- Scope follows the `bind` lines of the test, so a real provider reached some other way is not counted.
- A test of a flow through a bound stub stays `unit`; the stub hides the collaborator on purpose.
- Not yet done: per-test list of the functions reached in the report, and scope-aware selection in `nerva impact`.
