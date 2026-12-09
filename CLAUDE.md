# Nerva

- Nerva programs run two ways and both must keep working (RFC-000 decision 27, RFC-014):
  - **Interpreter** (`nerva run <path>`): the development mode. No build step, so edits reload instantly (Compose Watch, agents). Never make development depend on producing a binary.
  - **Binary** (`nerva build <path> --out=<file>`): the delivery mode. One self-contained executable that is shipped and deployed. Today it is the runtime plus the checked sources; native backends replace the payload later.
- Both modes must behave identically. Any language or builtin change is verified with `nerva run` and with a built binary.
- Layout: `language/` (Rust crates, conformance), `docs/` (RFCs, ADRs, GLOSSARY.md), `examples/`, `packages/`, `services/registry`.
- Agent docs (`nerva docs`, RFC-017): the sources are `docs/agent/*.md`, embedded in the toolchain binary and versioned with it. Any new or changed language feature, builtin, diagnostic code, CLI command or flag, or behaviour change must update those files in the same change. Keep the core page small (size limits are enforced by `language/crates/nerva-cli/tests/docs.rs`), write only what an agent needs, and keep every code example valid: the tests run `nerva check` and `nerva test` on them. Never write them around a benchmark or task (`benchmark/`).
- Not shipping yet: no Jira, branches, pushes or PRs; commit only when asked.
