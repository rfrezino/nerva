# RFC-017: Embedded documentation (`nerva docs`)

## Status
Draft. Fills the reserved number; `docs` is named in RFC-000 decision 2.

## Summary
`nerva docs` prints a short, agent-facing description of the language, compiled into the toolchain binary from curated Markdown in `docs/agent/`. An agent runs it once before working instead of reading the RFCs. The text matches the toolchain version because it ships inside it.

## Motivation
The RFCs hold rationale, alternatives and open questions; an agent that only wants to write a correct program has to dig the how-to out of 28 of them. Customer impact (the customer is the coding agent and the human who delegates to it): an agent that knows the real language writes correct Nerva the first time, and the text can never describe a different version than the one running (RFC-019 resolves the version, the docs ride inside it).

The docs derive from the language (RFCs, `examples/`, what `nerva check` accepts), never from any benchmark or task spec.

## Design
- **Source:** `docs/agent/core.md` plus one file per topic: `syntax`, `types`, `effects`, `layers`, `tests`, `errors`, `commands` (`docs/agent/<topic>.md`). Core is a self-sufficient summary of all of them; topics go deeper. Terse imperative style, tables and short examples, no rationale, no history. The first line of every file is `# <title>`; core's is `# Nerva {{version}} agent docs`.
- **Embedding:** `nerva-cli/src/commands/docs.rs` holds a constant table of `include_str!` of those files. No `build.rs`, no new dependency. `{{version}}` is replaced by the toolchain version when printed.
- **Command surface:** `nerva docs` prints core; `nerva docs <topic>` prints a topic; `nerva docs --list` prints `<name>  <description>` per topic. An unknown topic is `nerva docs: no topic named `X` (topics: ...)` on stderr, exit 1. Two topics or an unknown flag is `usage: nerva docs [<topic>|--list]`, exit 2. The command needs no path and no project. Output is plain text; `--format=json` is accepted and ignored (it is prose, there is no consumer for a structure).
- **Versioning by embedding:** `nerva +<version> docs` reaches that version's binary through the launcher (RFC-019), which does not look at the command word, so no launcher change is needed.
- **Budget:** the unit is bytes (no tokenizer in the dependency set; about 4 characters per token). Core is at most 16,000 bytes (about 4k tokens), each topic at most 24,000. The limits are constants in `tests/docs.rs`; raising one is a deliberate edit reviewed with this RFC.
- **No drift:**
  - Every fence whose info string starts with `nrv` is a complete file written as ` ```nrv <relative path> `. Each Markdown file is one project: its blocks are written to a temporary directory and must pass `nerva check --read-only` (so they are canonically formatted, E0901) and, when the project has a `tests/` path, `nerva test`. Fragments and deliberately wrong code use a `text` fence and are not checked.
  - Every `E####` code named in the docs must exist as a literal in the compiler sources, so docs cannot invent codes.
  - Every `--flag` named in the docs must appear in the usage string.
- **Interpreter and binary parity (RFC-000 decision 27):** the text is a compile-time constant, so there is one code path: a debug build and the release toolchain print the same bytes. A built application binary has no CLI (RFC-014), so the docs ride along unreachable; `nerva docs` is a toolchain command only.
- **Known limit:** the sources live outside the crate directory, so the crate cannot be published with `cargo package` as is. The crate is not published; if that changes the docs move into the crate.

## Examples
```
$ nerva docs
# Nerva 0.1.0 agent docs
...
$ nerva docs --list
core      the language in one page (default)
syntax    ...
$ nerva docs nope
nerva docs: no topic named `nope` (topics: core, syntax, ...)
$ nerva +0.1.0 docs
```

## Alternatives considered
- **Reading the RFCs:** too long, and they carry rationale rather than how-to.
- **Generating the text from code:** yields signatures, no prose and no idioms.
- **A separate documentation site:** not per-version and needs the network.
- **`--format=json`:** prose has no structure to give; no consumer.

## Agent impact
One command, no setup, correct for the exact toolchain the project pins. The drift tests keep every example and error code real.

## Security and performance
Static text in the binary: no I/O, no network, a few tens of kilobytes of binary size.

## Acceptance criteria
CLI tests in `nerva-cli/tests/docs.rs`: core heading carries the version, `--list`, every topic, unknown topic (exit 1), bad usage (exit 2), no project needed, byte budgets, examples check and test, error codes exist, flags in usage, `+version docs` through the launcher. Debug and release output are identical. Conformance does not apply (the command takes no input directory).

## Unresolved
- Token counting if a tokenizer is ever added (the byte budget is a proxy).
- Packaging the docs inside the crate (see the known limit).
- Where the checker rejects idioms the RFCs call illustrative, the docs follow the checker; such gaps are listed here when found.
- Related: RFC-019 (toolchain resolution), RFC-026 (agent-facing toolchain), RFC-000 decision 2.
