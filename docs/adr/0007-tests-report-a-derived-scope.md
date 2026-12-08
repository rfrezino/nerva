---
status: accepted
---

# Tests report a scope derived from their target and what they reach

`nerva test` labels every test `unit`, `integration` or `acceptance`, next to `pure`/`unpure` (ADR 0005), and `--scope=unit|integration|acceptance` runs one group. The label is derived, never written by the author:

- `acceptance`: the `test for` target is an application, so the test goes through the composition root and its real binds.
- `integration`: the target is a class and the test calls into a function of another class.
- `unit`: the target is a class and the test reaches no other class.

Implementations bound with `bind` are not classes for this purpose, so binding a double does not make a test an integration test. `--format=json` carries `scope` on every result. An integration test lives under the class it calls into (its `test for` target), like any other test.

## Considered Options

- An annotation (`@integration`): drifts from the code, the argument of ADR 0005.
- A new target form `test for A, B`: breaks one-target-per-file and the path rule (E0703).
- `test for Class.fn`: not added; the call graph already says which functions a test reaches. Revisit if a test needs to declare a narrower intent.

## Consequences

- Scope follows the call graph, so it is as complete as `nerva impact` (RFC-008): a call the graph cannot see is not counted.
- A test that calls only a class's own functions through a bound contract stays `unit`; the double hides the collaborator on purpose.
- Not yet done: per-test list of the functions reached in the report, and scope-aware selection in `nerva impact`.
