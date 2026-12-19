# Nerva

An agent-native, strongly typed language. This repository holds everything around it.

| Folder | What it is |
|---|---|
| `language/` | the language implementation |
| `language/crates/` | the Rust seed compiler: lexer, parser, checker, interpreter, formatter, `nerva` CLI |
| `language/conformance/` | the language-neutral conformance suite and its runner; any compiler must pass it |
| `docs/` | RFCs (`docs/rfcs`), decisions (`docs/adr`), experiments, and the glossary (`docs/GLOSSARY.md`) |
| `examples/` | runnable Nerva projects: `hello`, `words`, `billing`, `shared_log`, `native`, `items_api`, `coreutils` (33 Unix utilities, one multicall program) |
| `registry_items/` | `packages/` (reusable Nerva packages: `mysql`, `postgres`, `pg_calls`, `google_sign_in`) used from a project through `nerva.toml`, and `blueprints/` (capabilities: `api_shell`, `postgres_storage`, `google_identity`; `simple_api_backend_pg` includes all three) |
| `services/` | deployable services: `registry`, the package registry (Nerva API, Postgres, TypeScript web app) |

## Working here

```
cargo build                          # the compiler: target/debug/nerva
cargo test --workspace               # unit tests, conformance suite, examples
target/debug/nerva run examples/shared_log
```

Rust code builds from one Cargo workspace at the root. Nerva code is independent of it: a project is a
folder of `.nrv` files (test files are `.nrvt`) named by layer (`usecase/`, `infra/`, `host/`, `composition/`, `tests/`).

## License

MIT, see [LICENSE](LICENSE).
