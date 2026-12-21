# Nerva

An experimental backend language built for AI agents to write, change and review code in. The design
lives in the compiler: where business logic lives, how it reaches a database, where a test goes and
what a function may touch are part of the language, so the toolchain can say where code drifts and how
to fix it. Agents ask the toolchain (`nerva docs`, `explain`, `impact`, `review`) instead of reading the
repository.

Nerva is an experiment, not a product. It is pre-release: things change, and old forms are removed
rather than kept for compatibility.

## A small taste

```
nerva new my_service          # a project with the layer folders
nerva check my_service        # types, effects, layers; fixes layout and format
nerva test my_service         # run the tests
nerva run my_service          # interpret it, no build step
```

Every diagnostic has a stable code, a position and a suggested fix, also as JSON
(`--format=json`). `nerva docs` prints the manual for the exact toolchain version in use.

## Running and shipping

There is no native compiler of our own yet, so these are the ways to run a program today. All three
behave identically (the conformance suite checks it).

| Command | What it is |
|---|---|
| `nerva run <path>` | The interpreter. No build step, so edits take effect at once. The development mode: live reload, `nerva test` and agents use it. |
| `nerva build <path> --out=<file>` | One self-contained executable: the runtime plus the checked sources, with the interpreter inside. Not compiled code. |
| `nerva build <path> --out=<file> --transpile` | Experimental. Generates Rust and compiles it with `cargo` (it asks before downloading Rust). Covers a subset of the language: anything else exits with the construct and its position. |

`--transpile` exists because Nerva has no binary generation of its own yet. It is not a selling point.
See [RFC-014](docs/rfcs/RFC-014-backends.md).

## Install

Release builds of `nerva` are on the [releases page](https://github.com/rfrezino/nerva/releases) for
Linux (x64, arm64) and macOS (arm64). `nerva` on the PATH is a small launcher: a project pins its
version in `nerva.toml` and the launcher runs it from a cache. Or build from source (below).

## Repository layout

| Folder | What it is |
|---|---|
| `language/crates/` | the Rust seed compiler: lexer, parser, checker, interpreter, formatter, code generator, runtime, `nerva` CLI |
| `language/conformance/` | the language-neutral conformance suite and its runner; any compiler must pass it |
| `docs/` | RFCs (`docs/rfcs`), decisions (`docs/adr`), experiments, the glossary (`docs/GLOSSARY.md`), and the agent manual sources (`docs/agent`) |
| `examples/` | runnable Nerva projects: `shared_log`, `rosedb`, `website_solution` |
| `registry_items/` | `packages/` (reusable packages: `mysql`, `postgres`, `pg_calls`, `google_sign_in`) and `solutions/` (whole platforms with slots: `api_shell`, `postgres_storage`, `google_identity`, `simple_api_backend_pg`) |
| `services/registry` | the package registry: a Nerva API, Postgres and a TypeScript web app |
| `benchmark/` | the benchmark and performance harnesses |
| `tools/website/` | the generator for the public website (`public-website/`) |

## Working here

```
cargo build --release -p nerva-cli   # the compiler: target/release/nerva
cargo test --workspace               # unit tests, conformance suite, examples
target/release/nerva run examples/shared_log
```

Rust code builds from one Cargo workspace at the root. Nerva code is independent of it: a project is a
folder of `.nrv` files (test files are `.nrvt`) named by layer (`usecase/`, `infra/`, `host/`,
`composition/`, `tests/`).

Language, builtin and CLI changes update `docs/agent/*.md` in the same change. The website is generated
by `python3 tools/website/gen.py`; do not edit `public-website/*.html` by hand. See [CLAUDE.md](CLAUDE.md)
for the full working rules.

## License

MIT, see [LICENSE](LICENSE).
