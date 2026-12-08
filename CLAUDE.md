# Nerva

- Nerva programs run two ways and both must keep working (RFC-000 decision 27, RFC-014):
  - **Interpreter** (`nerva run <path>`): the development mode. No build step, so edits reload instantly (Compose Watch, agents). Never make development depend on producing a binary.
  - **Binary** (`nerva build <path> --out=<file>`): the delivery mode. One self-contained executable that is shipped and deployed. Today it is the runtime plus the checked sources; native backends replace the payload later.
- Both modes must behave identically. Any language or builtin change is verified with `nerva run` and with a built binary.
- Layout: `language/` (Rust crates, conformance), `docs/` (RFCs, ADRs, GLOSSARY.md), `examples/`, `packages/`, `services/registry`.
- Not shipping yet: no Jira, branches, pushes or PRs; commit only when asked.
