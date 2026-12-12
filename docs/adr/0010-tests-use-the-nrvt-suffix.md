---
status: accepted
---

# Tests use the `.nrvt` suffix

A test file is `tests/<path of the file that defines X>` with the suffix `.nrvt`: the tests for `usecase/create_invoice.nrv` are in `tests/usecase/create_invoice.nrvt`. The toolchain loads both `.nrv` and `.nrvt`; imports and module names do not change (`tests.usecase.create_invoice`). A `.nrv` file under `tests/` is E0713. A test file anywhere else, or at the wrong mirrored path, stays E0703 (the wanted path now ends in `.nrvt`).

## Considered Options

- Keep `.nrv` under `tests/`: a tool or agent cannot tell a test file from its name alone, only from its folder.
- A `_test.nrv` name: tests would mix into layer folders again (ADR 0004).
- A `.nrvt` suffix under the mirrored `tests/` path (taken): the name says what the file is, the folder rule is unchanged.

## Consequences

- Supersedes only the path part of ADR 0005; the purity categories are unchanged.
- No compatibility reading of `tests/*.nrv`: every project renamed its test files in the same change.
- A `.nrvt` outside `tests/` that holds a `test for` is E0703; one with no `test for` is not flagged.
