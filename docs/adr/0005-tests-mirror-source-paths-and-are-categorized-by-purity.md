---
status: accepted
---

> The path part is superseded by ADR 0010: test files use the `.nrvt` suffix.

# Tests live under `tests/`, mirror the source path, and are categorized by purity

A `test for X` file lives at `tests/<path of the file that defines X>`: tests for `usecase/create_invoice.nrv` are in `tests/usecase/create_invoice.nrv`. A test file anywhere else is a hard error (E0703). `tests/` sits outside every layer and outside the composition root: it may import any layer, and nothing but another test file may import it (E0501).

`nerva test` labels every test `pure` or `unpure` and can run one category (`--category=pure|unpure`). A test is unpure when anything it reaches, through the functions it calls and the implementations it binds, declares `needs` on a capability. A `needs` on a contract does not count: the test's `bind` supplies it, and the bound implementation's own `needs` are followed. Pure tests need no doubles and no I/O, so they run first and on every change; unpure tests run as their own, slower group.

## Considered Options

- Test files next to their source (`main_test.nrv`, the previous shape, ADR 0004): no stable rule for finding the tests of a file, and tests mixed into layer directories.
- A `tests/` folder with free naming: an agent still has to search for the tests of a file.
- Category as an annotation on each test (`@slow`): drifts from the code. Deriving it from `needs` cannot.

## Consequences

- E0703 is a sixth hard error, added to RFC-000 decision 16. The prelude's own classes (`std/...`) are exempt.
- The category is the compiler's, not the author's, and follows ADR 0002: purity is the absence of `needs`.
- A test that binds an in-memory double (FixedClock, MemFs) is still `unpure`: the code under test depends on something it does not control, and the double is what makes it deterministic. It is a faster kind of unpure test, not a pure one.
- Not yet done: a purity report per layer and class, and warnings for unpure functions in the domain layer. Pure functions are the cheap ones to test, so the pressure to keep unpure functions few is a possible later rule.
