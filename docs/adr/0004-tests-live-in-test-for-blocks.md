---
status: accepted
---

# Tests live in `test for` blocks, one test file per class

Every test is written in a `test for Target { test "Name" { ... } }` block, in a file of its own. `Target` is a class or an application. The target must exist (E0101). A `test` outside such a block, including one inside a class, is a hard error (E0702). A test file holds one `test for` block and nothing but imports; breaking that is the advisory W0709.

The aim is the same as ADR 0003: an agent working on a class and an agent writing its tests never edit the same file, and "the tests of X" is a thing the compiler knows.

## Considered Options

- Tests inside the class (the first version of ADR 0003): one agent owns class and tests, but a test-writing agent has to edit the class file.
- Tests anywhere, `test for` as a preferred form with a warning: weaker, the old forms would linger.
- Only classes as targets: a composition-root test that binds several implementations would need a throwaway class.

## Consequences

- Supersedes the "a `test` may live inside a class or at the top level" line in ADR 0003. E0702 is a fifth hard error, added to RFC-000 decision 16.
- A test file imports the module of its target (visibility rules are unchanged, except that a test may call the `private` functions of its own `test for` target, RFC-028), so the target's module appears as a dependency of the test.
- Test names stay globally unique (E0103). Tools address a test by its id, `<file>::<name>`, which sits beside E0103 (RFC-026).
- The file location is now fixed by ADR 0005 (`tests/` mirroring the source path). Not enforced: that the tests in a `test for X` block actually call X. The target is a declaration of intent, not a coverage proof.
- `nerva impact` does not yet add an edge from a `test for X` block to X; a test is selected through the functions it calls.
