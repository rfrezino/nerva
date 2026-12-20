# RFC-014: Backends (interpreter, dev, release)

## Summary
Execution targets, in order of arrival: a tree-walking interpreter (prototype and bootstrap), a fast dev backend (Cranelift-like), and an optimizing release backend (LLVM).

## Motivation
The effects and diagnostics thesis does not depend on native code. Building native backends before the memory model (RFC-011) is accepted would let an undecided model shape the IR (ADR 0001).

## Design
- **Interpreter:** written in Rust, runs typed IR from RFC-013. It is the stage-0 executor for bootstrap: the seed compiler's interpreter runs the Nerva-written compiler. Capabilities are implemented as host-provided interfaces.
- **Dev backend:** fast compile, modest code; dynamic dispatch allowed where it saves time.
- **Release backend:** LLVM with whole-program optimization and devirtualization of statically bound capabilities (zero-cost abstractions via composition).
- **Backend contract:** all backends consume the same typed IR and must pass the same compiler conformance suite for `run` and `test`; observable behavior is identical, only speed differs.
- Native backends start after RFC-011 is accepted.
- **Two modes, both required (RFC-000 decision 27):** `nerva run` stays an interpreter for development (instant reload, no artifact), and `nerva build` always produces a single executable for delivery. A backend never removes either mode.
- **Prototype `nerva build`:** copies the `nerva` runtime and appends the checked program's sources plus a trailer (`NERVAPK1`); a binary that finds the trailer runs that program. It is portable and needs no Nerva install, but it is the interpreter inside, not native code. Native backends swap the payload and keep the container.

- **Native path by transpiling (decision, 2026-12-20).** The first native backend generates Rust from the checked program and compiles it with `rustc`, instead of a Cranelift or LLVM backend of our own (Nerva is experimental: it will not own multi-OS and multi-architecture native support, so it rides on Rust's for now): the checker already has every type, `rustc` does the optimising, and the std primitives become a runtime crate shared with the interpreter. The command says so: `nerva build --transpile`. Plain `nerva build` stays the runtime-plus-sources executable. The conformance suite is the parity oracle (every case runs through the compiled output). Costs: `rustc` is needed where `--transpile` runs, and a rustc error on generated code must be mapped back to the Nerva source (the reason "Transpile to Rust" was rejected below, now accepted with that mapping as a requirement). A spike (2026-12-20) builds a small subset and keeps the dynamic `Value`; its timings are below.
- **Spike result (2026-12-20).** `nerva build --transpile` generates a Cargo project (`nerva-codegen`) that calls `nerva-runtime`, builds it with the cargo it found or installed, and copies the binary. Subset: functions, `let`/`var`/assignment, `if`, `for`, `break`/`continue`, `return`, `match` over fieldless enums, `Option` and `Result`, `?`, integer and text arithmetic, records and record update, list literals, `map`/`filter`/`all`/`any`/`fold` over plain function names, and a few pure built-ins; anything else exits 2 naming the construct and its position (no newtypes, enums with payloads, tasks, generics, `bytes`, `teardown` or capabilities beyond `print`). Best of 5 on one machine, ms: fib interpreter 234, transpiled 31, Python 46, hand-written Rust 14; lists 169, 27, 71, 10; text 91, 95, 115, 16; records 147, 76, 402, 15. Compile time: 11 s cold (the runtime's dependencies), 0.5 s warm (shared target directory). The dynamic `Value` still costs: `text` is no faster than the interpreter because every use of a variable clones it, and `records` pays for cloned field names; typed integers and ownership analysis would be the next steps. Phase 5 added: the conformance suite has `run` cases (`cases/execution`, stdout and exit code) and `nerva-conformance --transpile` builds each natively and compares it with the interpreter (10 `run` cases, all supported, 0 mismatching; a test keeps it at 0 mismatches); a rustc error on generated code is reported with the Nerva `file:line:col` it came from (marker comments, `cargo --message-format=json`); the runtime sources are embedded in the toolchain, so `--transpile` works outside a checkout (`NERVA_RUNTIME_PATH` overrides). Slice 3 added classes that only hold functions (usecase, host, infra), contracts, implementations and `composition` with `bind` and `start`: a contract call is resolved at generation time to the bound implementation. Later slices added newtypes, lazy generation (only functions reachable from `main` are generated), std default implementations, generics (erased: the generated code keeps the dynamic `Value`), classes with fields (construction with initialisers, `extends`, `override`, method calls dispatched on the instance's class, field assignment), `scope`/`spawn`/`join` on real threads, `http_serve` and `tcp_serve` (one server loop in `nerva-runtime::net`, shared with the interpreter; the handler is a plain function name), `mutex`/`rwlock` with `with`, unary minus, `??`, decimal and dictionary literals, and the host primitives `env_or`, `env_get`, `args`, `count`, `state_*`, `config_*`, `reveal`, `now`, `monotonic_ms`, `pause`, `random_int`, `read_stdin`, `out`, `err`, `env_list`, the file and bytes built-ins, logging, `ProcessOps`, the HTTP client (behind a runtime cargo feature, so only programs that call it compile an HTTP library), untyped and typed JSON (`Json.encode`/`decode`, from a type table generated into the program), the typed router and the built-ins that call a function by name (`ListOps.sort_by`, `RouteOps.get(..., handler: X.y)`: a generated `__dyn_call` table), `temp_path`, `read_file` and `write_file` (shared with the interpreter through `nerva-runtime`). Measured on the existing programs that exit 0 under the interpreter (the conformance inputs and `examples/`, 34 of them, plus the 7 that only serve): all build natively and print the same output and exit code, none differ; 13 `run` cases of the conformance suite are checked the same way. Also native: tail calls (a function that tail-calls runs as a trampoline, so 300 million tail calls use no stack), `unsafe extern` foreign functions (`nerva-runtime::ffi`, shared with the interpreter), `assert`, `s3_presign` and `row_fields`. Enums whose variants carry a value (RFC-036) run natively as well. Functions over `integer` only compile to plain `i64` code (`benchmark/perf/PROFILE.md`). Not done: the test-only statements (`teardown`, `when`, test `bind`), which a delivered binary does not contain. Test doubles are not part of a native build: `state_*`, `config_*`, `now`, logging and the other capabilities use the real machine. `examples/website_solution` builds natively and answers the same requests with the same bytes as `nerva run`; the conformance suite has 21 `run` cases checked this way (0 mismatching).

## Examples
Illustrative CLI.
```
nerva run app.nrv                  # interpreter in the prototype
nerva build app --out=app          # prototype: self-contained executable (runtime + program)
nerva build --release              # LLVM, after the memory model is accepted
```

## Alternatives considered
- LLVM first: best performance, slowest path to testing the thesis.
- Transpile to Rust or C: reuses toolchains, loses error mapping and diagnostics control.
- Bytecode VM instead of a tree-walker: faster, more design before the language settles.

## Agent impact
The same program behaves the same on every backend, so an agent need not know which one runs it.

## Unresolved
- Dev backend choice (Cranelift or a purpose-built one).
- Plugin dynamic dispatch under whole-program optimization.
- Targets and platforms for the first native release.
