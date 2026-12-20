# Interpreter profile (phase 1 of transpile-to-rust)

Machine: the dev laptop, release build, best of 5 ms (`make perf`). Output is checked against Python-computed answers.

## How it was profiled
`fib(33)` (a larger copy of `benchmark/perf/fib`, so the run lasts seconds) under `nerva run`, sampled with macOS `sample <pid> 2`.
Only `fib` was sampled; `lists`, `text` and `records` were not profiled separately, they only share the fixes.

## Top self time before (fib, samples, idle main-thread wait excluded)
| samples | function |
|---|---|
| 148 | `Interp::dispatch` (a ~100-arm string `match` on every call, even for user methods) |
| 172 | SipHash (`Hasher::write`, `hash_one`): the per-call `HashMap` frame and name lookups |
| 101 | `Interp::eval` |
| 132 | malloc/free (frames, argument vectors, values) |

## Changes
1. Locals: `Vec<HashMap<String, Value>>` became `Vec<Scope>`, a small `Vec<(String, Value)>` scanned linearly (no hashing, no allocation for an empty frame).
2. `dispatch`: a name with a `.` (`Class.method`, `Record.field`) is never a built-in, so it skips the long list of name comparisons.

## Result (`nerva run` ms; the built binary is the same within noise, it still embeds the interpreter)
| program | before | after |
|---|---|---|
| fib | 331 | 230 |
| lists | 222 | 167 |
| text | 102 | 102 |
| records | 194 | 150 |

Python for reference: fib 49, lists 80, text 127, records 421. fib is still about 4.7x Python, so the interpreter alone does not close that gap.

## Not done
Remaining in the profile: malloc/free of argument vectors and cloned `Value`s, `Interp::eval`, and `fns` lookups by `String` (SipHash). A second round was not attempted; the transpiler (RFC-014) is the route to native speed.

## Transpiled (phase 4 spike)
`nerva build --transpile` for the same four programs (generated Rust over the dynamic `Value`, release build), best of 5, ms; output checked against the same answers:

| program | run | binary | transpiled | python | rust (hand-written) |
|---|---|---|---|---|---|
| fib | 234 | 237 | 31 | 46 | 14 |
| lists | 169 | 174 | 27 | 71 | 10 |
| text | 91 | 93 | 95 | 115 | 16 |
| records | 147 | 153 | 76 | 402 | 15 |

Compile time of the transpiled build: 11 s cold (compiles the runtime's dependencies), 0.5 s warm.
`text` and `records` gain little: every variable read clones its `Value` (a growing string is copied each step), record fields carry `String` names.
Not measured: memory use, other machines, programs outside the subset.

## Transpiled, round 2 (moves instead of clones)
Two changes in the generated Rust, best of 5 ms, same machine, output checked:
1. A parameter read exactly once, in a body with no loop or closure, is moved, not cloned (`acc + x` no longer copies the growing text on every call).
2. A field read goes through a reference (`core::fieldr`), cloning the field and not the whole record.

| program | transpiled before | transpiled after | python | rust (hand-written) |
|---|---|---|---|---|
| fib | 31 | 30 | 44 | 14 |
| lists | 27 | 29 | 68 | 13 |
| text | 98 | 18 | 106 | 9 |
| records | 76 | 46 | 388 | 14 |

Still open: `fib` pays for the dynamic `Value` on every integer operation, and `records` allocates a `String` per field name on each update. Fixing those means typed integers and shared field names, which touch the interpreter as well.

## Transpiled, round 3 (shared records, typed integers)
1. `Value::Rec` holds `Arc<str>` names and an `Arc` field list, so cloning a record is two reference-count bumps and an update of an unshared record is in place. This also speeds up the interpreter.
2. A function whose parameters and result are `integer`, with a body of `let`s, `+ - *`, comparisons, `&&`/`||`, `if` and calls of other such functions, compiles to plain `i64` Rust (`i_*`) with checked arithmetic (same overflow error as the interpreter) and a `Value` wrapper for the other callers. A function that tail-calls stays on the trampoline.

| program | run | transpiled before round 3 | transpiled after | python | rust (hand-written) |
|---|---|---|---|---|---|
| fib | 215 | 30 | 9 | 44 | 12 |
| lists | 160 | 29 | 21 | 69 | 12 |
| text | 89 | 18 | 10 | 114 | 7 |
| records | 95 | 46 | 35 | 379 | 12 |

Not typed: integers inside functions that also take text, lists or records, and `/` and `%` (the language has neither on integers). Interpreter `records` went from 142 to about 100 ms.
