# RFC-024: Process I/O and standard built-ins

## Summary
Programs get argv, stdin, stdout without a newline, stderr and an exit status. A set of text, integer, list and filesystem built-ins fills the gaps found by rewriting a subset of the uutils coreutils in Nerva (`examples/coreutils`). No new syntax: library functions only, plus a larger recursion limit.

## Motivation
A real command-line tool could not be written: `main` could not reach its arguments or stdin, could not print without a newline or to stderr, could not choose its exit status, and the language had no text length, trim, substring, list append or index, integer division, directory listing or file removal (research: `.claude/thoughts/investigations/2026-12-08-coreutils-rewrite-in-nerva-readiness.md`).

## Design
Each capability is a built-in function in the style of `read_file`: a signature in `nerva-check/src/ty.rs::builtin`, a runtime arm in `nerva-interp/src/interp/`, a capability in `needs` where it touches the machine, and a test double where a test needs one.

**Process I/O (`Env`, `Console`)**
- `args() -> List<text>` needs `Args` (its own capability since RFC-027, no longer `Env`); `read_stdin() -> Result<text, text>`, `out(text)`, `err(text)` need `Console` (`print` keeps its newline). `env_get(name) -> Option<text>` and `env_list() -> List<text>` need `Env`. In a layered project these raw `env_*` reads and `args()` are composition-only (E0606, RFC-025); layers read configuration through a config contract.
- The value `main` returns is the exit status: an integer, bare or inside `Ok`; `Err` and a runtime error exit 1. There is no `exit` function (no control flow that escapes `main`).
- `nerva run <dir> -- a b` passes `a b`; a built binary passes its own `argv[1..]`. Both fill the same process-wide cell.
- Doubles: `bind Args to FixedArgs("a b")` (arguments split on spaces; a test that only passes arguments no longer needs `Env`) and `bind Console to FixedStdin("text")`; `out` and `err` do nothing under test, as `print` does. Utilities therefore return text from pure functions and call `out` only from `run`.

**Text, integer, list (pure, no capability)**
- Text (characters are Unicode scalar values): `length`, `text_bytes`, `trim`, `upper`, `lower`, `ends_with`, `contains_text`, `find`, `substring` (clamped), `replace`, `chars`, `repeat`, `compare` (-1, 0, 1 by bytes), `char_code`, `char_from`, `translate`, `delete_chars`, `squeeze_chars`. The lexer gains the escapes `\t` and `\r`.
- Integer: `div(a, b)` and `rem(a, b)` return `Result<integer, text>` (zero, overflow), `abs`, `min`, `max`.
- List: `append`, `concat`, `get` (`Option`), `slice` (clamped), `reverse`, `sort_text`, `sort_integer`, `sort_lines(lines, numeric, fold, unique)`, `zip_text(a, b, sep)`, `reject_prefix(list, prefix)`. The checker types `append`, `concat`, `get`, `slice` and `reverse` from their list argument.

**Filesystem (`Filesystem`)**
`append_file`, `remove_file`, `remove_dir`, `create_dir`, `create_dir_all`, `rename`, `copy_file`, `list_dir` (names, byte order), `path_kind` (`file`, `dir`, `symlink`, `none`), `file_size`, `read_link`, `canonicalize`, `current_dir`, `make_link`, `touch`. Each returns `Result<T, text>` with the OS message without the `(os error N)` suffix. Under `bind Filesystem to MemFs` they work on the in-memory store (files are keys, an explicit directory is a key ending in `/`); `read_file` and `write_file` use the same message form on the real disk.

**Randomness (`Random`)**
- `random_int(lo, hi) -> integer` needs `Random`; both ends are included, `lo > hi` is a runtime error ("empty range"). On the host it is std-only (a clock-seeded xorshift with a counter): good for shuffling and temporary names, not cryptographic (`Crypto` is for that). Added for `shuf` and `mktemp` (RFC-027).
- Double: `bind Random to FixedRandom("3 1 2")` hands out its integers in order, then repeats the last; a value outside the range is folded into it, an empty list gives `lo`. The argument is text of integers split on spaces, like `FixedArgs`, because Nerva has no list literal to pass.

**Runtime**
- The main and test threads run on a 3 GiB reserved stack with a call cap of 20 000 (was 1 000). Nerva has no `while`, so a loop over unbounded data is recursion; 1 000 calls limited every tool to a thousand lines. Spawned tasks keep 1 000.
- Tail calls are eliminated: a call in tail position (the function's tail expression, an `if` branch, a `match` arm body) to a user function or bound contract operation reuses the caller's frame and depth, so a loop over unbounded data is tail recursion and has no size limit. Other recursion keeps the cap.
- Lists are shared (`Arc`), so passing or reading one costs nothing; a 5 000-line recursion went from 10 s to 0.5 s.

**RFC-022 check**
- Principle 5 (deliberate simplicity) and 11 (deterministic): one way to do each thing, so each helper is a function and none is syntax. Rejected feature 14 (features only because other languages have them) is answered by need: each built-in is used by a shipped utility.
- `/` and `%` are not operators: integer division can fail, so `div` and `rem` return a `Result`, which an operator cannot do without a second error path (RFC-010).
- No `while`, mutation or maps (rejected by RFC-021/022): the example works with `for`, recursion and the list built-ins; `sort_lines`, `translate`, `zip_text` and `reject_prefix` exist because without lambdas a loop that builds a list from another is quadratic.
- `exit` is not a function: the return value is the status, so there is one way to finish.
- Ambient authority stays out: every built-in that reaches the machine declares `Env`, `Console` or `Filesystem`, and has a double for tests (E0401 otherwise).

**Answer to the open point of RFC-022.** Is the rejected-feature list binding for the standard library? Yes for syntax and for ambient authority; the standard library may add functions, never constructs.

## Examples
```
class Main {
  fn main() -> integer needs Args, Console {
    out(join_text(args(), " ") + "\n")
    count(args())
  }
}
```
`nerva run app -- a b` prints `a b` and exits 2.

## Alternatives considered
- FFI to libc: limited to eight integer or text registers, no stdin or argv story, no test doubles.
- An `exit(n)` function: needs a new control-flow channel through the interpreter; the return value does the job.
- Operators `/` and `%`: error handling, see above.
- Raising the recursion cap only on demand: a flag every tool must pass; a fixed generous cap is simpler.

## Agent impact
A program that reads arguments, filters stdin and sets its status is now writable and testable (`FixedArgs`, `FixedStdin`) with the same single canonical form.

## Security and performance
All new calls are capability-gated; under test nothing reaches the machine. The larger stack is address space reserved up front and committed only when touched (about 30 KB per call level in a debug build, less in release). `sort_lines`, `translate` and the other list built-ins are linear or n log n in Rust.

## Acceptance criteria
- `language/crates/nerva-cli/tests/process_io.rs`, `fs_builtins.rs`, `coreutils.rs`.
- Conformance cases `types/tail_calls`, `types/match_literals`, `types/match_literal_non_exhaustive`, `types/match_literal_type_mismatch`, `effects/process_io_test`, `effects/process_io_missing_needs`, `effects/fs_builtins`, `effects/fs_builtins_unbound`, `types/text_builtins`.
- `nerva test examples/coreutils`.

## Literal patterns
`match` accepts text and integer literals as patterns (`"cat" => ...`, `0 => ...`, `-1 => ...`). A literal matches an equal value and covers nothing for exhaustiveness, so a match over `text` or `integer` needs a `_` arm (E0203). A literal of the wrong type is E0201. `ast_version` is 3. Enums stay with RFC-004.

## Unresolved
- Bytes, hashing, time formatting, users and processes (see the coreutils README).
- Streaming reads (`read_stdin` returns everything), a tty check, `exit` from inside nested calls.
- Whether `text` should become a rope or shared string; reading a variable still copies it.
