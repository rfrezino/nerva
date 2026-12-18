---
name: nerva-add-std-lib
description: How to add a new standard library to Nerva (a contract plus a default implementation over Rust host primitives, with checker, docs, tests and website). Use when adding or changing a std module such as std.json, std.datetime, std.url or std.encoding, when someone asks "add std.<name>", or when deciding whether a function belongs in a std contract, the prelude or a capability.
---

# Add a standard library to Nerva

Reference implementation: `Json`, `DateTime`, `Url`, `Encoding` (RFC-043). Copy their shape. Read `docs/rfcs/RFC-043-standard-library.md` first (decisions 1 to 9), and `docs/agent/layers.md` (std classes).

## 0. Decide where it goes (do not skip)

| The thing is... | Put it in | Example |
|---|---|---|
| a domain with replaceable behaviour (a data format, a calendar, an encoding) | a **std contract** + default `infra` class (this skill) | `Json`, `DateTime`, `Url`, `Encoding` |
| any new library function, including list, text and number helpers and ones that take a function name | a **std contract** + default `infra` class (this skill); never a new bare built-in | `ListOps.sort_by`, `TextOps.pad_left`, `NumOps.parse_int` |
| it reaches the machine (clock, disk, network, OS randomness) | a std contract whose ops declare `needs <Capability>` (impure: callers declare `needs <Contract>`) | `TokenOps.random` over `Crypto` |
| the language's own core functions that already exist as built-ins (`map`, `filter`, `fold`, the older text and `json_*` ones) | leave them; moving them is a separate change | |

Rules that apply to every module (RFC-043):
- One canonical way. When a module replaces a built-in, remove the built-in and its docs in the same change (no back-compat before release).
- Errors are values: `Result<T, text>`, never a failure for expected input. Be strict (reject bad escapes, invalid UTF-8, out-of-range).
- No hidden global state; no new dependency unless the toolchain crate already has it (`serde_json`, `hex`, `sha2`, `crc32fast` are in `nerva-interp`).
- Not shipping: no branches, pushes or PRs; commit only when asked. Do not name FreshBooks on the website.
- Rust's `std` and crates are the reference for behaviour and tests (they are under `~/.rustup/toolchains/*/lib/rustlib/src` and `~/.cargo/registry/src`). Port their test cases; keep their licence notice if you copy code. Nerva semantics win: no panics, no references, no ownership words.

**Name the contract so it cannot clash.** Contract, class and type names are program-wide (E0103) and the std ones are always loaded, so a generic noun (`Text`, `Num`, `Path`, `Lists`) breaks any program with a class of that name (a user program may well have `class Text`). Use a domain noun that is unlikely (`Json`, `DateTime`, `Url`, `Encoding`) or the `Ops` suffix (`ListOps`, `TextOps`). Grep the repo for `class <Name>` and `type <Name>` before choosing.

## 1. Write the contract and the default implementation

Files in `language/crates/nerva-cli/std/`:

- `<name>.nrv`: `contract <Name> { fn op(a: text) -> Result<text, text> ... }`. Plain operations, fully typed. `Any` is allowed in std modules only, for type-directed operations.
- `infra/<name>.nrv`: `import std.<name>` then `infra Std<Name> satisfies <Name> { ... }`. Each operation calls a host primitive named `std_<name>_<op>` (or `std_<op>`). Keep the "default implementation" comment line.
- Register both in the `PRELUDE` list in `language/crates/nerva-cli/src/load.rs`.
- Reserved words are not names: `to`, `start`, `needs`, `test`, `match`, `with`, ... (E0001). A parameter called `to` fails: use `first` and `last`.
- A param or result of bare `integer`, `decimal` or `text` in a contract is W0712 for user code; std files are external, so it does not fire.

## 2. Write the host primitives (Rust)

- A new file `language/crates/nerva-interp/src/interp/<name>.rs` with `impl Interp { pub(super) fn <name>(&self, name: &str, args: &[Value]) -> R }`, declare `mod <name>;` in `interp.rs`, and add a dispatch arm in `interp/call.rs` (`"std_x" | "std_y" if !self.fns.contains_key(name) => return self.<name>(name, &args)`).
- `Value`s: `Str`, `Int`, `Bool`, `Dec(mantissa, scale)` (use `ops::dec_norm`), `List`, `SomeV`/`NoneV`, `OkV`/`ErrV`, `Rec(name, fields)` (an enum variant is `Rec(variant, [])`), a newtype is transparent.
- The dispatch in `call.rs` is an explicit name list: a primitive missing from it fails with "unknown fn" at run time, not at check time. Add each new `std_*` name.
- Put every pure function in a small free function and unit-test it in a `#[cfg(test)]` module in the same file (edge cases and error paths; port tests from the Rust reference).
- Register each primitive's signature in `nerva-check/src/ty.rs` `builtin()` under its `std_*` name. A capability goes in the `&[...]` needs slot; a test double goes in `provider()` and `has_double()` and the `Stmt::Bind` match in `interp.rs`.

## 3. Make the contract ambient if it is pure

If no operation has a `needs`, a caller must not have to write `needs <Name>`:
- add the module to `PURE_STD` in `nerva-check/src/checker/scope.rs` (e.g. `"std.json"`); the array has a fixed length (`[&str; N]`), bump N.
- callers still write `import std.<name>`; a test may `bind <Name> to MyImpl` with a user `infra` in `infra/`, and its test file must `import infra.<file>`.
- an impure contract (some op has `needs`) is NOT ambient: callers declare `needs <Name>`, and tests bind or use the std default.

## 4. Type-directed and function-name operations (only if you cannot type them)

`Json.encode(v: Any)` and `Json.decode(raw, Card)` are special-cased in `nerva-check/src/checker/call.rs` (the contract branch) and `type_arg_index` in `nerva-parser/src/visit.rs` (a bare type name argument, passed to the implementation as text). `ListOps.sort_by(xs, Task.id_of)` takes a function name: add `"<Contract>.<op>"` to `FN_ARG_BUILTINS` (and `fn_arg_arity` if it takes a third argument) in `nerva-parser/src/visit.rs`, and the checker types it through `fn_arg.rs`; the implementation receives the name as text and the primitive calls it with `self.call`. A new keyed op returning a new shape (e.g. `group_by` returning `Map`) also needs its return type in `fn_arg.rs` and its run in `interp/hof.rs` `keyed()`; reuse `key_type` (`checker/call.rs`) to validate map keys. Avoid adding more: prefer ordinary typed operations. If you must, extend those two places and nothing else, and add a negative test (E0201, E0102).

## 4b. A new value type (only for a real collection)

`Map` and `Set` show the cost: `Ty::Map`/`Ty::Set` in `ty.rs` (`Display`, `compat`, `join`), `resolve` in `scope.rs`, the reserved-name list in `decls.rs`, `holds_mutable_instance` in `class.rs`, `json_blocker` in `call.rs`; `Value::Map`/`Value::Set` and `show` in `value.rs`; the host primitives in `collections.rs`; JSON in `json.rs`; docs in `types.md`. Do this only when no existing type can carry the data, and type each contract call from its arguments in the checker (a contract op cannot be generic).

## 5. Tests (all three, in `language/crates/nerva-cli/tests/`)

Copy `std_batch1.rs` or `json_typed.rs`:
- a program that calls every operation, run with `nerva run`, then `nerva test`, then `nerva build` and run the binary; all three outputs must match. Assert exact output that you verified by hand against a known answer (RFC vectors, leap days), never output you merely observed.
- a test that binds a user implementation of the contract (the point of the design).
- checker negatives (an E-code per refused use).
- Run `cargo test -q -p nerva-cli --test <yours> --test docs`, then the whole `cargo test` (it takes minutes: run it in the background and wait on its output file, not on `pgrep`).
- Edit files with Python or the Edit tool, not `sed -i` (BSD sed on macOS needs a suffix argument and silently breaks `&&` chains).
- Text/path/number primitives that only take text or integers: text ops fall through a catch-all in `interp/text.rs` (no `call.rs` entry), others need the explicit entry.
- Adding an operation to an existing contract breaks every user implementation of it (E0603 "does not implement"): grep the tests for `satisfies <Contract>` (e.g. the fakes in `std_batch1.rs`) and add the new methods.
- Run the full suite with `cargo test --no-fail-fast`; plain `cargo test` stops at the first failing test binary and hides later ones.
- Moving an old plain built-in into a contract: rename its primitive to `std_<name>` in `ty.rs`, `call.rs` and `interp/text.rs`, add the contract methods, then rewrite every caller (`.nrv`, `.nrvt`, Nerva code inside Rust test strings, fenced `nrv` blocks in `docs/agent`) to `Contract.method(` and add the `import std.<module>`. A scripted regex rewrite worked (skip `.`/`::` prefixes and `fn name(`); the import line shifts line numbers, so refresh `conformance` expected results (`results.json` and `diagnostics.json`) and any test that pins `file:line`. Never run a conformance `check` command in place to regenerate: some cases rewrite their input.
- Avoid reserved words as parameter names (`to`, `start`) and generic nouns as contract names (names clash program-wide, E0103: use an `Ops` suffix).

## 6. Docs, RFC, website (same change; CLAUDE.md requires it)

- `docs/agent/std.md` (the `nerva docs std` topic, moved out of `syntax.md` when that hit its 24000-byte budget): a row `<name> (import std.<name>)` with the contract, default class and every operation; keep it short, the size limits in `nerva-cli/tests/docs.rs` are enforced. Update `layers.md` (std classes list) and `core.md`/`effects.md` for a capability. Every `nrv` example must pass `nerva check` and `nerva test`.
- `docs/rfcs/RFC-043-standard-library.md`: update "Built so far" and add a decision if you chose something. A new RFC needs its station in `tools/website/gen.py` (`st(...)`, a `SPIN` entry and a `WHY` entry), then `python3 tools/website/gen.py`. Website code and output must have been run; no benchmark or saving numbers until measured; do not say "enforce".
- After editing the RFC, check its headings (`grep '^## '`): a scripted edit once deleted sections.
- Keep this skill current when the recipe changes.

## 7. Checklist before saying done

- [ ] contract and default infra exist, registered in `load.rs`; no `needs` for pure contracts (`PURE_STD`)
- [ ] a program cannot call a `std_*` primitive (E0101); everything is a method of a contract class
- [ ] primitives named `std_*`, signatures in `ty.rs`, unit tests in the Rust file
- [ ] run, test and built binary agree; a user implementation can be bound
- [ ] the built-in it replaces is deleted (and its docs, examples, tests)
- [ ] docs/agent, RFC-043 and the website station updated; `cargo test` fully green
- [ ] said plainly what is not built or not verified

- Generic helpers over `Option`/`Result` (`OptionOps`, `ResultOps`): the contract signatures use `Any`, and the checker types them from the argument types in `wrapper_op` (`checker/call.rs`), like `collection_op`; the primitives share the `collections` dispatch in `interp/collections.rs` (prefix match in `call.rs`). Add the module to `PURE_STD` and fix its length.
- A contract over a capability (`LogOps` over `Logging`, like `TokenOps` over `Crypto`): ops and the infra carry `needs <Capability>`, callers write `needs <Contract>`, the module is NOT in `PURE_STD`, the double is a provider in `ty.rs` `provider()`/`has_double()` bound in `interp.rs` `Stmt::Bind`, state lives in `Caps`, and a test file needs its own `import std.<name>` to name the contract.
- Anything that starts a program or touches the outside world must have a `Fixed*`/`Mem*` double that a test binds, and the contract must take arguments directly (no shell string). Add the double to `has_double()` too.

## A wrapper op that takes a function name (`ResultOps.map_err`)

A type-directed op that also takes a callback is a hof: add its full name to `FN_ARG_BUILTINS` in `nerva-parser/src/visit.rs`, handle it in `checker/fn_arg.rs` (its first argument is not a list, so branch on the name before the list match), and run it from `interp/hof.rs`, routed in `call.rs` `dispatch`. The contract parameter is `convert: text` and the infra passes it straight to the `std_*` primitive.
