# RFC-043: The standard library, as contracts with base implementations

Status: Draft. The open choices below were settled on the owner's instruction to take the best recommendation; the first five (typed JSON, keyed list helpers, dates, URLs, text and number helpers, encodings and tokens) are built as built-ins, the rest is not.

## Summary
Nerva grows a standard library, one module at a time, scoped to Rust's `std` (52 stable modules) plus `json`, `datetime` and `url`. Every module is a contract with a base implementation and, where a test needs one, a double (RFC-032, ADR 0002). Pure modules resolve to their base implementation without a `bind`. The base implementations are Rust host primitives inside the toolchain, so `nerva run` and a built binary behave identically. Importing third-party Rust crates is not part of this RFC (see Rust and the standard library).

## Motivation
The benchmark runs `benchmark/runs/nerva-deepseek-flash-2` and `go-deepseek-flash-1` solve the same task (cells `build`, `change`, `refactor`). Go gets these from its standard library in a handful of calls; the Nerva solution writes them by hand:

| Missing | Nerva solution | Go |
|---|---|---|
| JSON encode/decode of records | `codec.nrv` (233 lines, `change`), `*_json` and `parse_*_record` in `model.nrv` (`refactor`), JSON built by concatenating `"{\"id\":" + to_text(n)` | `encoding/json`, 2 calls |
| Dates | `dates.nrv` (117) and `date_util.nrv` (83): ISO parsing, leap years, padding, add days by recursing one day at a time | `time.Parse`, `AddDate` |
| Query and percent-decoding | about 150 lines of manual UTF-8 decoding in `text_util.nrv` and `rules.nrv` | `url.ParseQuery` |
| Collection helpers | about 30 index-recursive loops in `data.nrv`, again in `events.nrv` (`added_*_loop`) | `sort.Slice`, slices |
| Smaller | `last_slash`, `clean_dir`, token generation, atomic write | `filepath.Join`, `strings.Cut`, `crypto/rand`, `os.Rename` |

Each of these costs tokens and defects: an agent writes the same codec again in every program, and each copy can be wrong. Today the helpers that exist (`json_get`, `json_set`, `json_items`) are a table of built-ins in `docs/agent/syntax.md`, not contracts, so a user cannot replace or double them.

## Design

### 1. Every standard module is a contract plus a base implementation
RFC-032 makes this true for capabilities (functions with `needs`). This RFC applies it to the whole library:

- The **contract** is the public API: operations, types and error kinds (RFC-036). `nerva docs` and `nerva explain` show it.
- The **base implementation** is a Nerva class over a small set of Rust host primitives (RFC-032 option 2). Where an operation is better done wholly in Rust (the JSON parser, calendar maths, percent-decoding), the class is a thin wrapper that calls the primitive.
- A **double** is an ordinary class that satisfies the contract (`MemFs`, a fake `Json` returning canned documents). Tests bind it with `bind`.

**Pure modules need no `bind`.** A module with no `needs` (`json`, `datetime`, `url`, `collections`, `num`) resolves to its base implementation by default; `bind` replaces it in a test. Requiring a `bind` for pure code would charge every program for nothing. This rule is new and extends RFC-032, which covers capabilities only. Effectful modules (`fs`, `time` clock reads, `net`, `process`, `env`) keep RFC-032 and RFC-006/027's rule: no production `bind` (E0607), so parity holds.

### 2. Rust and the standard library
Three meanings of "Rust imports" were considered:

| Meaning | Decision |
|---|---|
| a. Standard modules implemented in Rust inside the toolchain | **Yes.** This is the base implementation above. The built binary already contains the runtime (RFC-014), so parity is automatic. |
| b. A third-party Rust crate used through the C ABI (`cdylib`, `unsafe extern "C"`, RFC-003) | Not part of this RFC. It works only for `integer`, `bool` and borrowed `text` on Unix, and a loaded `.so` is not inside the built binary. A follow-up RFC must settle both and add returned text and owned foreign pointers first. |
| c. `import rust:crate` compiling the crate into a custom runtime | **Rejected for now.** Rust has no stable ABI, so Nerva would run `cargo` at build time. That breaks "`nerva run` has no build step" (CLAUDE.md) and opens an unsandboxed surface to agents. |

Std modules written in Rust must not add dependencies outside the standard library of the toolchain's own crates; the design rule "no dependencies outside the standard library" applies to the Nerva std, not to the Rust implementation language.

### 3. Scope, naming and how the work proceeds
The reference is Rust's `std` for *what* a module covers; its syntax and APIs are not copied. Names follow the Rust module unless they clash with Nerva (`std.json`, `std.time`). A rename is recorded in `STDLIB_TODO.md`.

`STDLIB_TODO.md` (repository root) is the source of truth for progress. Markers: `[ ]` not started, `[~]` in progress, `[x]` done, `[n/a]` with a one-line reason. Per item: a design note at the top of the module (purpose, public API, difference from Rust and why), the implementation, tests for normal use, edge cases and error paths, a doc comment with a runnable example on every public item (checked by `nerva check` and `nerva test`, as for `docs/agent`), and one line in the TODO with the Nerva module path and decisions. Work is done in tier order, except where this RFC says otherwise. Any step that would change the language itself (a keyword, a type-system feature, a new syntax form) stops for the owner's decision.

**Design rules** (every module):
- One canonical way per task. When a module lands, the built-in it replaces is removed, not kept beside it (`json_get` and the other `json_*` built-ins go when `std.json` lands). No back-compat before 1.0.
- Errors are values: a fallible operation returns `Result` with a kind enum (RFC-036); no panic for an expected failure.
- No hidden global state: clocks, randomness and the environment are capabilities, replaceable in tests.
- Stability: from 1.0 every public API is permanent and a breaking change goes through a versioned path (`json/v2`). Until then the project's pre-release rule applies and the final language state wins over compatibility.
- No dependencies outside the standard library.

### 3a. Rust's source as the reference
Rust's `std` and the crates behind the additions are open source (MIT or Apache-2.0, dual licensed), so they are the working reference for each module: the algorithms, the edge cases and, above all, the tests.

- **Where to read:** the toolchain already ships `library/{core,alloc,std}` (and `coretests`, `alloctests`) under `~/.rustup/toolchains/*/lib/rustlib/src/rust/library`; the cargo registry already holds `serde_json`, `percent-encoding`, `itoa`, `ryu`, `time` and `chrono` sources for `json`, `url`, numbers and `datetime`. Nothing needs to be downloaded.
- **Port the tests first.** Rust's unit tests and the `serde_json` and `percent-encoding` suites are a ready list of edge cases (escapes, surrogate pairs, number limits, leap years, invalid UTF-8). Each ported case becomes a Nerva test or conformance case with the expected value taken from Rust's test, so the behaviour is checked against an independent implementation.
- **Reuse code, with care.** The Rust-side host primitives may call the toolchain's own Rust crates where the toolchain may depend on them, or adapt their code. Copied or adapted code keeps its original copyright and licence notice, and a `THIRD_PARTY_NOTICES` file at the repository root lists each source, version and licence. The repository's own `LICENSE` is MIT, which is compatible with both. Check each crate's licence before taking code from it; do not assume.
- **Nerva semantics win over Rust's.** The reference tells us what a module must cover, not how it looks. Rust-isms do not come across: `&str` and `String`, lifetimes, `Iterator` adapters, panics on expected failure, `Option<&T>`. Where Rust panics or returns a reference, the Nerva operation returns a `Result` or `Option` (design rule: errors are values), and `text` is UTF-8 by construction. A divergence from Rust is recorded on the module's line in `STDLIB_TODO.md`.
- **Do not copy blindly.** Rust's APIs are written around ownership, traits and generics Nerva does not have; a line-for-line port would import that complexity and fail the "one canonical way" rule.

### 4. Proposed disposition of the modules
The owner decides each row; this is a starting point. "Built-in" means it stays in the language or prelude, not a module.

**Tier 1, foundations.** Most already exist as language features.

| Module | Proposal |
|---|---|
| `option`, `result` | built-in (`Option<T>`, `Result<T, E>`, `?`); a module only for helper operations (`map`, `unwrap_or`) if they are missing |
| `ops`, `marker`, `clone` | `ops`: built-in operators, no `Drop` until RFC-011 is accepted; `marker`, `clone`: `[n/a]` while values are immutable and copy semantically |
| `cmp` | module: `compare` exists, add `min`/`max` over any ordered type and ordering for records |
| `convert`, `default` | module: fallible `parse` and `try_from` as `Result`; `default` only if a contract needs it (owner decision: a language feature) |
| `iter` | built-in (`for`, `map`, `filter`, `fold`); extend with the list helpers from Tier 2 |
| `prelude` | built-in; filled last, and it lists the pure modules that need no `import` |

**Tier 2, core data.** `string` and `str` merge into one `std.text` (Nerva has one `text` type, so Rust's `String`/`&str` split has no meaning here; one canonical way). `vec`, `slice` and `array` merge into `std.list`. `collections` adds `Map<K, V>`, `Set<T>`, an ordered map, a deque and a priority queue, with `find`, `sort_by` and `index_of` (this removes the index-recursive loops). `fmt` covers display and debug text. `error` is the shared error contract with a `source` chain (RFC-036). `char`, `num` (checked, wrapping, saturating arithmetic; `parse_int(t, lo, hi)`) and `hash` (seeded default hasher) are modules. `boxed` is `[n/a]` unless a heap type is needed (RFC-011).

**Tier 3, OS access.** These are capabilities and follow RFC-032: `io` and `fs` (`Console`, `Filesystem`, plus `write_atomic`), `path`, `env` (`Env`, `Args`), `time` (`Clock`, `Duration`, `Instant`), `net` (`Net`), `process` (new `Process` capability), `thread` and `sync` mapped onto `scope`, `spawn`, `mutex` and `rwlock` (RFC-012; channels and atomics are an open question).

**Tier 4, advanced.** `rc`, `cell`, `borrow`, `pin`: `[n/a]` (values are immutable; no shared mutable references). `mem`, `alloc`, `ptr`, `panic`, `backtrace`, `hint`: `[n/a]` until a native backend (RFC-014) needs them; `ffi` belongs to RFC-003. `any`: `[n/a]` (static nominal types, RFC-004). `range`: module (`range(n)` exists). `future`, `task`: `[n/a]`, concurrency is structured tasks (RFC-012); this is a language decision, so owner. `os`: `[n/a]` (no platform-specific API in the contract).

**Tier 5.** `f32`, `f64` constants only once a float type exists (`decimal` is the current type); `ascii` is folded into `text`; `arch`, `primitive`: `[n/a]`.

### 5. Additions beyond Rust's std
- **`std.json`**: parse, generate, pretty-print, and typed `Json.encode` / `Json.decode` to Nerva records, `List`, `Option` (null) and enums. Strict by default: invalid UTF-8 and duplicate keys are errors (`JsonError` with a kind and the position). A whole-document API and a token-level streaming API. Depends on `text`, `collections`, `error` and `io`, all of which already exist as built-ins, so it does not wait for those tiers. Typed decode is a type-directed operation with a bare type name (decision 1).
- **`std.datetime`**: a `Date` type with `parse`, `format` (ISO 8601), `add_days`, `days_between` and comparison, over `Clock.now`. Rust's `std::time` has no calendar, so this is an addition. `parse` returns `Result`, replacing hand-written `valid_date`.
- **`std.url`**: query-string parsing, percent-encoding and decoding with correct UTF-8, and path joining.

### 6. Order
The benchmark evidence, not the tier order, picks the first modules. Typed JSON is built. Then:

1. **List helpers** (built: `sort_by`, `sort_by_desc`, `find_by`, `filter_by`, `remove_by`, `replace_by`, `index_of`): keyed by a bare function name like `map`, so no language change. `group_by` waits for `Map`.
2. **`Map<K, V>` and `Set<T>`**: two more built-in generic type constructors beside `List` and `Option` (not user-defined generics). Keys are `integer`, `text`, `bool`, enums and aliases of those. They are ordered by key, so iteration is deterministic and the same in `nerva run` and the binary (no hash order, so no hash-flooding surface). They are immutable: `map_set(m, k, v)` returns a new map. Builtins, no literal syntax: `map_new()`, `map_of(pairs)`, `map_get` (`Option`), `map_set`, `map_remove`, `map_keys`, `map_values`, `map_count`; likewise `set_*`. Typed JSON maps a `Map<text, V>` to an object. A change shares the unchanged part of the tree (the `im` persistent ordered map and set), so an update is O(log n). This is a type-system addition and is recorded here as decided by the owner's instruction to implement it.
3. **`std.datetime`.**
4. **`std.url`.**
5. **`std.text` and `num` gaps** (`parse_int(t, lo, hi)`, `split_once`, `pad_left`, `pad_right`, `truncate`, `strip_prefix`, `strip_suffix`, `count`, `lines`, `words`, `title_case`, `replace_first`, `is_blank`, `eq_ignore_case`).
6. **`std.random` and `encoding`** (`random_token`, hex, base64).
7. **JSON completion**: `json_pretty` first (small), then a value tree that replaces the untyped `json_*` helpers (which are then removed), then token-level streaming (needs `io` readers, so after Tier 3 `io`).
8. **Tiers 1 to 5 in order**, skipping `[n/a]` rows, with `deque`, `priority queue` and `ordered map` variants of `collections` after `Map` and `Set` prove out.

Each module ships with its docs and conformance in the same change (CLAUDE.md): `docs/agent/*.md`, the website station and tests, and the removal of the built-in it replaces.

## Decisions
Settled from the project's premises (agent-first, one canonical way, errors as values, `nerva run` and the binary identical, no back-compat before release), on the owner's instruction to take the best recommendation:

1. **Typed JSON is type-directed built-ins with a bare type name, no new keyword or syntax form.** `Json.encode(v)` needs no type. `Json.decode(raw, Card)` and `Json.decode_list(raw, Card)` take the type as a bare name in the second argument, the same way `map(xs, Class.fn)` takes a bare function name: the checker resolves it (E0102 if unknown, E0201 if it is not a name) and the result is `Result<Card, text>`. A derive and generics were rejected: each adds language surface that agents would have to learn, for what a name argument already does. `decode_list` exists because a list type is not a bare name.
2. **The toolchain depends on crates directly** (`serde_json`, `hex` are already dependencies of `nerva-interp`), because the built binary already embeds the runtime, so parity costs nothing. Code is adapted only where a crate lacks a behaviour (duplicate-key rejection, base64 without a new dependency).
3. **`std.time` and `std.datetime` stay separate**: `time` is `Clock`, `Duration`, `Instant`; `datetime` is the calendar.
4. **Errors are `Result<T, text>` for now**, with a path or position in the message. A structured error record with a kind enum waits for RFC-036-style errors across std.
5. **Strict by default**: duplicate keys, unknown fields, missing non-`Option` fields, wrong types, bad escapes and invalid UTF-8 are errors.
6. **Every library with replaceable behaviour is a contract with a default `infra` class, as `std.http` and `std.config` already are.** `Json`, `DateTime`, `Url` and `Encoding` live in `language/crates/nerva-cli/std/` (`json.nrv` plus `infra/json.nrv`, and so on) and are always loaded. The default classes call Rust host primitives named `std_*`, which are not for programs. They are **pure and ambient**: a caller needs no `needs Json` (the checker's `PURE_STD` list), and a test or composition may still `bind Json to MyJson`. The earlier plan to wait for RFC-032 was wrong: the mechanism exists. Type-directed operations (`Json.encode(v)`, `Json.decode(raw, Card)`) use a std-only type `Any` in the contract and a bare type name at the call, which the checker resolves; an implementation of `decode` receives the type's name as text.
7. **List helpers are keyed, not predicate-based, and are the `ListOps` contract.** The key function is a bare function name, so the checker types the call (as for `map`), and the implementation receives the name as text. Nerva has no closures, so a predicate cannot capture the value being looked up; `find_by(xs, Task.id_of, 7)` can.
8. **A date is validated ISO text, not a new `Date` type.** It sorts and serializes as text, matches the benchmark's data, and needs no new type; a program that wants a domain type writes `type DueDate = text`.
10. **`Map<K, V>` and `Set<T>` are two built-in generic types** (`Ty::Map`, `Ty::Set`, `Value::Map`, `Value::Set`), reserved names, operated through the `MapOps` and `SetOps` contracts. Ordered by key (an enum by variant name), so iteration is deterministic in `nerva run` and the binary; immutable, persistent (an update shares the unchanged part: O(log n)). Keys are integer, text, bool, enum or an alias of one. A contract operation cannot be generic, so the checker types each `MapOps` and `SetOps` call from its arguments (`collection_op` in `checker/call.rs`), as it does for `Json.decode`. `Json` maps a `Map` to an object and a `Set` to an array.
11. **No loose library functions.** The `std_*` host primitives are callable only from std modules; a program calling one gets E0101. Everything a program uses is a method of a contract class.
9. **Secure randomness is `Crypto`, not `Random`.** `random_token(n)` reads the OS source; `random_int` stays a non-cryptographic generator. `FixedToken("aa bb")` is the test double.

## Built so far
Tested end to end by `language/crates/nerva-cli/tests/json_typed.rs` and `std_batch1.rs` (run, `nerva test` including a test that binds its own `Encoding`, built binary), plus unit tests in the Rust modules; documented in `docs/agent/syntax.md`, `layers.md`, `effects.md` and `core.md`.

- **Contracts with default implementations** (every library built so far; `language/crates/nerva-cli/std/<name>.nrv` plus `infra/<name>.nrv`, host primitives `std_*` in `nerva-interp/src/interp/`): `Json` (`at`, `text_at`, `integer_at`, `decimal_at`, `bool_at`, `length_at`, `keys_at`, `set_at`, `remove_at`, `merge`, `compact`, `encode`, `decode`, `decode_list`, `get`, `kind`, `items`, `kinds`, `array`, `valid`, `set`), `DateTime` (`valid`, `make`, `add_days`, `diff_days`, `weekday`, `year`, `month`, `day`, `from_unix`, `to_unix`, `format_timestamp`, `parse_timestamp`, `add_seconds`, `seconds_between`, `is_leap_year`, `days_in_month`, `end_of_month`, `add_months`, `day_of_year`, `quarter`, `start_of_month`, `months_between`, `is_weekend`, `iso_week`, `add_business_days`, `parse_offset`, `format_offset`, `parse_rfc3339`, `format_rfc3339`, `local_date`, `local_time`, `zone_valid`, `zone_offset`, `zone_to_unix`), `TextOps.parse_bool`, `NumOps.sum_decimal`/`min_decimal`/`max_decimal`, `ProcessOps` (`run`, `run_within`; over the `Process` capability, double `FixedProcess`), `monotonic_ms` (a `Clock` builtin for elapsed time), `LogOps` (`debug`, `info`, `warn`, `error`, `lines`; over the `Logging` capability, double `MemLog`), `ListOps.get_or`, `OptionOps` (`unwrap_or`, `is_some`, `is_none`), `ResultOps` (`unwrap_or`, `is_ok`, `is_err`, `ok`, `error`, `map_err`), `DurationOps` (`format`, `parse`; nanoseconds, like Rust's `Duration`), `Url` (`percent_encode`, `percent_decode`, `query_get`, `query_keys`, `scheme`, `host`, `port`, `path`, `query`, `fragment`, `query_encode`), `Encoding` (`hex_encode`, `hex_decode`, `base64_encode`, `base64_decode`, `base64url_encode`, `base64url_decode`), `ListOps` (`try_fold`, `map_with`, `sort_by`, `find_by`, `filter_by`, `remove_by`, `replace_by`, `index_of`, `group_by`, `count_by`), `TextOps` (`before`, `after`, `pad_left`, `eq_ignore_case`, `last_index_of`), `NumOps` (`parse_int`, `parse_decimal`, `clamp`, `checked_add`, `checked_sub`, `checked_mul`, `checked_div`, `checked_rem`, `div_euclid`, `rem_euclid`, `gcd`, `sum`, `min_of`, `max_of`, `sign`, `isqrt`, `lcm`, `pow`, `saturating_add`, `saturating_sub`), `JsonLines` (`parse`, `write`, `to_array`, `from_array`), `ErrorOps` (`wrap`, `chain`, `outer`, `root`, `unwrap`), `RegexOps` (`valid`, `matches`, `find`, `find_all`, `captures`, `replace`, `split`, `escape`), `CharOps` (`is_digit`, `is_alpha`, `is_alphanumeric`, `is_upper`, `is_lower`, `is_space`, `is_punctuation`, `digit_value`), `HashOps` (`sha256`, `sha512`, `crc32`, `hmac_sha256`, `secure_equals`, and the `bytes` forms `sha256_bytes`, `sha512_bytes`, `crc32_bytes`, `hmac_sha256_bytes`), `PathOps` (`join`, `parent`, `file_name`, `extension`, `normalize`), `FmtOps` (`fixed`, `thousands`, `bytes`, `ordinal`, `percent`), `CsvOps` (`parse`, `write`), `MapOps` (`new`, `set`, `get`, `has`, `remove`, `keys`, `values`, `count`), `SetOps` (`new`, `add`, `has`, `remove`, `items`, `count`, `union`, `difference`), `Json.pretty`, `TokenOps` (`random`, `uuid`, impure: `needs TokenOps`, default needs `Crypto`; the double is `FixedToken`).
- **Bytes** (`std.bytes`, `BytesOps`; pure, RFC-058): the `bytes` type, conversions to and from text, lists, hex and base64, `read_bytes`/`write_bytes`/`append_bytes` on `Filesystem`, `HttpClientOps.get_bytes`/`post_bytes`, `HttpReply.bytes(data: bytes)` and the `bytes` forms of `HashOps`.
- **Typed routes** (`std.route`, `RouteOps`, `RouterOps`; pure): a route table is a list of `RouteOps.get|post|put|patch|delete(path, handler, description, status, raw)` rows; the handler's signature binds path, `Token` and body (E0630 to E0632), `RouterOps.handle` dispatches (404, 405, 422, `Err` to status). Tested by `tests/route_table.rs`.
- The pure ones need no `needs` (`PURE_STD`); `TokenOps` does. A test can bind its own implementation of either kind (`std_batch1.rs` binds a fake `Encoding` and a fake `TokenOps`).
- **Names**: a generic noun would clash with a user class (E0103, names are program-wide; a user program may have `class Text` and `type Num`), so those contracts carry the `Ops` suffix like `HttpReply` and the rest: `ListOps`, `TextOps`, `NumOps`, `PathOps`, `TokenOps`. The domain names `Json`, `DateTime`, `Url`, `Encoding` stay.
- Only `map`, `filter`, `all`, `any`, `fold` and the older text, list and `json_*` built-ins are still plain prelude functions.

Incremental reading: there is no stream type, so a large JSON-lines file is read in chunks with the `read_lines(path, offset, count)` built-in (`Filesystem`) and each line decoded with `Json`. Not built: token-level JSON streaming, the Tier 1 to 5 modules. `Map`/`Set` accept record keys (every field a key); a `Map` keyed by a record has no JSON object form. The older prelude text built-ins are now contract operations and the bare names are gone: `TextOps` (`trim`, `upper`, `lower`, `replace`, `substring`, `find`, `starts_with`, `ends_with`, `contains`, `chars`, `repeat`, `compare`, `remove_prefix`, `byte_length`, `split`, `join`, `words`, `lines`, `translate`, `delete_chars`, `squeeze_chars`, `zip`, `sort_lines`, `reject_prefix`, `sort`), `CharOps.code`/`from_code` and `NumOps.sort`. What stays a plain function is the generic, language-level set (like Go's `len` and `append`): `length`, `count`, `get`, `append`, `concat`, `slice`, `reverse`, `range`, `contains` (list), `map`, `filter`, `all`, `any`, `fold`, `abs`, `min`, `max`, `div`, `rem`, `to_text`, `to_integer`, `to_decimal`. The untyped `json_*` built-ins are gone: `Json.get`, `set`, `kind`, `items`, `kinds`, `array` and `valid` are the only spelling, and `Json.at`, `text_at`, `integer_at`, `decimal_at`, `bool_at`, `length_at`, `keys_at`, `set_at`, `remove_at`, `merge` and `compact` read and edit a document by path (the document stays text; there is no tree type because an enum carries no payload).

## Examples
Illustrative syntax only.

```nrv
type Card { id: integer, title: text, due: Option<text> }

import std.json

class Cards {
  fn load(raw: text) -> Result<Card, text> { Json.decode(raw, Card) }
  fn store(c: Card) -> text { Json.encode(c) }
}
```

A test of the round trip, valid today:

```
test for Cards {
  test "round trip" {
    assert Cards.load(Cards.store(Card(1, "x", None))) == Ok(Card(1, "x", None))
  }
}
```

A test can also `bind Json to` its own implementation (decision 6).

## Alternatives considered
- **More built-ins in the table** (status quo, RFC-024 style): cheapest, but nothing can be replaced or doubled, `docs/agent/syntax.md` grows past its size limit, and every addition is a Rust change in the checker and interpreter.
- **Std written entirely in Nerva**: parity is trivial, but a JSON or calendar library in recursive Nerva is the slow, long code this RFC exists to remove.
- **Std outside the repository as packages** (`nerva.toml`, RFC-015): packages are for third parties; a language whose users cannot depend on `json` existing is not agent-first.
- **Direct Rust crate imports**: rejected above.

## Agent impact
An agent no longer writes a codec, date maths or percent-decoding; the Go solution's calls become one import and one call each. Contracts are readable with `nerva explain`, and one canonical way per task means nothing to choose between. Risk: `nerva docs` has size limits, so each module needs a short page and the core page must stay small. The token saving is a bet until measured: do not state a number on the website before a benchmark run shows it (the `nerva-loop` skill can measure it).

## Security and performance
Parsers written in Rust carry limits by default: maximum nesting depth, maximum document size, and no unbounded recursion on hostile JSON or URLs. Strict duplicate-key rejection avoids parser-differential bugs. Randomness (`random_token`) comes from the OS and is behind `Random`. A Nerva wrapper adds a call layer over a Rust primitive; measure before moving hot paths. No new ambient authority: pure modules reach nothing outside their arguments.

## Acceptance criteria
- `std.json`, `std.datetime` and `std.url` exist as contracts with base implementations; a test can `bind` a double for each.
- The `nerva-deepseek-flash` task, rerun with these modules available, needs no hand-written codec, date or percent-decoder, and its `build`, `change` and `refactor` cells still pass.
- `nerva run` and a built binary agree on every conformance case for the new modules.
- Every public item has a doc example that `nerva check` and `nerva test` accept.
- Replaced built-ins are removed and no old spelling remains.
- `STDLIB_TODO.md` lists every module with a status, a Nerva path and its decisions; `[n/a]` rows have a reason.
- No program that passes `nerva check` today (outside replaced built-ins) stops passing.

## Unresolved
- Typed JSON of a type named by a bare identifier cannot name `List<Card>` or `Option<Card>` at the top level (decision 1); a generics RFC could replace `decode_list`.
- RFC-032 should adopt the pure-and-ambient rule (decision 6) for capability contracts that have no effect.
- Production selection of a non-default implementation (RFC-032's open question); this RFC avoids it by shipping only defaults.
- Third-party Rust through the C ABI: returned text, owned pointers, Unix only, and embedding the `.so` in a built binary.
- Whether `std.time` and `std.datetime` stay two modules.
- Channels and atomics under structured concurrency (RFC-012).
- Float type: `f32`/`f64` constants wait for a decision on floats.
- Versioned paths (`json/v2`): the package and import form for them is not decided; it applies from 1.0 only.
