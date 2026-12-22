# Errors and diagnostics

## Two kinds of error

- **Your program's errors are values.** A function that can fail returns `Result<T, E>` (usually `E = text`). There are no exceptions. Handle a `Result` with `match`, or propagate with `?` (only on a `Result`; E0205 otherwise). Ignoring one is E0204. To return a typed error from a call that fails with `text`, convert it before `?`: `ResultOps.map_err(read_file(p), AppErrors.from_io)?`, where `from_io(m: text) -> AppError` is a function name (`?` itself never converts).
- **A runtime error** (overflow, no matching arm, recursion too deep) stops the program: `runtime error[<kind>]: <message>` on stderr, exit 1. `main` returning an `Err` exits 1 too. In a test it fails that test with the same kind.

```text
fn load(path: text) -> Result<integer, text> needs Filesystem {
  let body = read_file(path)?          // Err flows out of load
  match to_integer(trim(body)) {
    Some(n) => Ok(n),
    None => Err(path + ": not a number"),
  }
}
```

### Text versus kind

Use `text` when the caller only shows the error. When the caller must branch on what went wrong, make the error a record whose field is a fieldless enum and `match` that field exhaustively; never search an error's text. Adding a variant is then E0203 at every `match` that must decide.

```nrv codec.nrv
type Kind = Truncated | BadHeader | Mismatch

type CodecError {
  kind: Kind,
  at: integer,
}

class Codec {

  fn decode(line: text) -> Result<integer, CodecError> {
    if line == "" {
      Err(CodecError(kind: Truncated, at: 0))
    } else {
      Ok(length(line))
    }
  }

  fn torn(e: CodecError) -> bool {
    match e.kind {
      Truncated => true,
      BadHeader => false,
      Mismatch => false,
    }
  }

}
```

```nrv tests/codec.nrvt
import codec

test for Codec {
  test "the kind decides, not the text" {
    assert Codec.decode("") == Err(CodecError(kind: Truncated, at: 0))
    assert Codec.decode("ab") == Ok(2)
    assert Codec.torn(CodecError(kind: Truncated, at: 0))
    assert !Codec.torn(CodecError(kind: Mismatch, at: 4))
  }
}
```

### A cause chain

A typed error keeps what caused it in an `Option` field of its own type, the way Rust's `source()` does. `Some(cause)` wraps the lower layer, `None` ends the chain, and a recursive function walks it. For a `text` cause use a `cause: text` field and `ErrorOps.wrap`.

```nrv chain.nrv
type Layer = Io | Parse

type AppError {
  kind: Layer,
  detail: text,
  cause: Option<AppError>,
}

class Chain {

  fn depth(e: AppError) -> integer {
    match e.cause {
      Some(c) => 1 + self.depth(c),
      None => 0,
    }
  }

  fn root(e: AppError) -> AppError {
    match e.cause {
      Some(c) => self.root(c),
      None => e,
    }
  }

}
```

```nrv tests/chain.nrvt
import chain

test for Chain {
  test "the root is the lowest layer" {
    let low = AppError(kind: Io, detail: "disk", cause: None)
    let top = AppError(kind: Parse, detail: "load", cause: Some(low))
    assert Chain.depth(top) == 1
    assert Chain.root(top).detail == "disk"
  }
}
```

## Reading a diagnostic

`nerva check <path>` prints `file:line:col: error[CODE]: message`, the source line and a `fix:` line. `--format=json` gives `{"schema_version": 1, "diagnostics": [{code, severity, file, line, col, message, symbol?, suggested_fix?}], "result": ...}`, sorted by file, line, column, code. Only the code, file, line and column are stable; messages may be reworded. Fix the first error first: later ones often disappear. Exit code 0 means no errors; warnings (`W07xx`) do not fail a build.

```text
main.nrv:3:27: error[E0301]: `Main.stamp` needs Clock, but fn `Main.total` does not declare it
  3 |   fn total() -> integer { Main.stamp() }
    |                           ^
  fix: add `needs Clock` to fn Main.total
```

## Codes

Ranges: E00xx syntax, E01xx names, E02xx types, E03xx effects, E04xx tests, E05xx layers, E06xx contracts and composition, E07xx structure, E08xx concurrency, E09xx format, E10xx foreign calls, E11xx `nerva rename` and the other code changes (`nerva docs commands`).

| Code | Meaning | Fix |
|---|---|---|
| E0001 | unexpected token; an `each` row with the wrong number of values | fix the syntax at that position; `x.f(...)` is a method call: Nerva has no methods, call a plain function or a std op, e.g. `OptionOps.unwrap_or(x, d)` instead of `x.unwrap_or(d)` |
| E0002 | unterminated string | close the `"` |
| E0003 | unexpected character | remove it |
| E0004 | integer literal too large | use a smaller value |
| E0005 | file cannot be read | check the path |
| E0101 | unknown name or function (a bare variant name included), or its module is not imported (`check` and `build` add that import themselves; `--read-only` only reports it) | qualify `Class.fn`; add `import a.b` |
| E0102 | unknown type, or wrong number of type arguments | declare the type; `List<T>` takes one |
| E0103 | duplicate definition (type, class, fn or test name), or an enum variant that clashes with another type or fn name, or a name reserved for a built-in (`Handle`, `List`, `Option`, `Result`, `Mutex`, `RwLock`, `Secret`, `integer`, `decimal`, `text`, `bool`, `unit`, `Some`, `None`, `Ok`, `Err`), or a capability name (`Http`, `Console`, ...) given to a class, infra or host that satisfies a contract | rename one, for example `TaskItem` |
| E0201 | type mismatch, or a pattern that does not match the matched type (a variant of another enum, a variant with a value) (for an `Option` or a `bool` where text is expected the diagnostic names the fix) | change the expression or the declared type; `match` an `Option`; `map`/`filter`/`all`/`any` need a function name as the second argument |
| E0202 | wrong number of arguments, or a field named twice in a record update `T(..x, f: 1, f: 2)` | match the signature; name each field once |
| E0203 | `match` not exhaustive; for an enum the message lists the missing variants | add the missing arms or `_` |
| E0204 | a `Result` is ignored | `match` it or `?` it |
| E0205 | `?` misused: applied to a non-`Result` (such as an `Option`), or the enclosing fn returns a different error type (`?` never converts) | `match` the `Option`; use `?` only on a `Result` with the same error type; otherwise `ResultOps.map_err(r, AppErrors.from_text)?` converts the error first, or match the `Err` and wrap it by hand |
| E0206 | malformed enum: fewer than two variants, a lowercase or repeated variant | write `type K = A \| B` with two or more distinct uppercase names |
| E0301 | call needs a capability the fn does not declare | add `needs X` |
| E0302 | ambient authority access | use the built-in, declare the capability |
| E0303 | unknown capability | use a listed capability or a contract |
| E0401 | test calls something needing an unbound capability | `bind X to <double>`; the message lists what `X` can bind to |
| E0402 | `bind` target does not provide that capability | use a real double |
| E0404 | `bind` outside a test | move it into a test |
| E0405 | `test fn` names a function the class lacks | fix the name |
| E0501 | import points outward across layers | add a contract in the inner layer, bind in `composition/` |
| E0502 | declaration in the wrong layer: contracts belong in `domain`, implementations in `infra` or `host` | move the contract inward or the implementation outward |
| E0504 | modules import each other | break the cycle with a contract |
| E0520 | a type, record, contract or plain class in `usecase/`, which holds usecases only | run `nerva check <path>`: it moves a file with no usecase to `domain/`; split a file that mixes both |
| E0510 | `usecase` outside `usecase/`, `infra` outside `infra/`, `host` outside `host/` | run `nerva check <path>`: it moves the file, its importers and its test; `not moved: <reason>` says what to fix |
| E0511 | `usecase` without a description, or a blank one | write `usecase Name "what it does" {` |
| E0512 | `usecase` without a public `run` | add `fn run(...)` |
| E0513 | `usecase` with a field, `extends`, `satisfies`, a `protected` function, or named in `bind`; `infra` or `host` with a field, `extends` or a `protected` function; `host` with `satisfies` | compose instead; a usecase is not a contract; an infra keeps state behind a contract |
| E0505 | an `infra` called directly (`Name.op(...)`) | bind its contract and call `Contract.op(...)` |
| E0506 | an `infra` calls another `infra` | go through the other's contract |
| E0514 | a usecase called from a plain class in a layer folder; a host called by anything but `start`, composition or a test | call it from another usecase, a composition function or a test; start a host from composition |
| E0515 | composition, `start` or a host calls a usecase function other than `run`; a host calls a plain class function that needs a capability (helpers that reach one declare it too, E0301), or names anything but a usecase's `run` as a `tcp_serve`/`http_serve` handler; `start` names a non-host or a host function other than `run` | call `run`; start a host by name |
| E0517 | `host` with no public `run`, or another public function | add `fn run()`; make the others `private` |
| E0516 | `infra` that satisfies no contract | declare a contract in `domain/` and add `satisfies` |
| E0518 | usecases call each other in a cycle | move the shared logic into a third usecase function |
| E0519 | a package (a project whose `[project] type` is `package` or `contract`, or one you import) declares a `usecase` or a `host`; packages export `infra`, `contract` and `type` | export a `contract` and an `infra` that satisfies it |
| E0601 | contract needed but never bound | add `bind C to Impl` to the `composition` (or the test) |
| E0602 | contract bound twice | keep one |
| E0603 | class does not match its contract | align operation names and signatures |
| E0604 | binding cycle | split the dependency |
| E0605 | `composition` outside `composition/` | move it |
| E0606 | raw environment access inside a layer other than a `host` | read it in a `host` or `composition/` |
| E0607 | `composition` binds a capability | bind a contract of your own instead |
| E0608 | contract listed twice in `satisfies` | remove the duplicate |
| E0609 | `private` or `protected` function used outside its class | make it public or call it from its class |
| E0610 | `private` or `protected` on a function of a class that satisfies a contract (not an `infra`) | remove the modifier |
| E0611 | second `start` in one composition | keep one `start` |
| E0612 | no `start`, and more than one `main` function | add `start Class.main` to a `composition`, or leave one `main` |
| E0613 | server handler given as text (`"Class.fn"`) | pass `Class.fn` without quotes |
| E0614 | a file in `application/`, `infrastructure/` or `delivery/`: not layer folders | move it to `usecase/`, `infra/` or `host/` and fix its imports |
| E0615 | a second `composition` that declares `start` or `bind` | keep one composition; swap its `bind` line to change implementations |
| E0616 | a function in `usecase/`, `infra/` or `host/` calls a plain class of a package, `std` or an unlayered module | declare a contract in `usecase/`, implement it in an `infra`, `needs` it and `bind` it |
| E0617 | a contract and a class that satisfies it in one file | move the implementation to its own file (an `infra` goes in `infra/`) |
| E0618 | an implementation of a `std` contract needs a capability its operation does not declare | declare it on the contract operation or stop using it |
| E0619 | a contract operation `needs` something that is not a capability | name capabilities only |
| E0620 | a class-level `needs` names a capability | declare `needs <Capability>` on the functions that use it |
| E0621 | a comment on its own line sits outside every scope | put it inside the function, or in the first lines after the class `{`; or delete it |
| E0622 | an app that adopted a solution (`[solutions]`) has a slot (listed by that solution) that no class fills: a contract slot needs an `infra` class that satisfies the contract and says `fills <name.slot>`, a usecase slot a `usecase` class of that name that says `fills <id>` with the functions the solution's host calls; the message gives the class and the signatures | write `infra <Name> satisfies <Contract> fills <id>` in `infra/`, or `usecase <Name> fills <id>` with the listed functions in `usecase/` |
| E0628 | a solution the app adopted cannot be read: `nerva.lock` has no `[[solution]]` for it, `.nerva/solutions/<name>/SOLUTION.json` is missing or differs from the lock, or the `[solutions]` key is not its package name | `nerva fetch <path>` restores it; `nerva solution detach <name>` stops being based on it |
| E0626 | `fills <id>` names no slot, or is a bare id (the id is `<solution>.<slot class in snake_case>`) | name one of the listed slots, or drop `fills` |
| E0627 | two declarations fill the same slot | a slot has one filler: drop `fills` from one |
| E0629 | a solution `requires` a contract no adopted solution provides | adopt one that does (`nerva solution add`) |
| E0638 | two solutions provide one contract and `[bind]` does not pick | `[bind] Contract = "<name>"` in `nerva.toml` (or `--bind=Contract`) |
| E0639 | two solutions own one path | adopt only one, or have the solution authors split the file |
| E0640 | a solution `includes` another that is not adopted | `nerva solution add <ref>` for it |
| E0630 | a `RouteOps` path is not a text literal | write the path as a literal: `RouteOps.get(path: "/items/:id", handler: Api.get, description: "...", status: 200, raw: false)` |
| E0631 | a `:name` path segment has no handler parameter of that name | add the parameter, or fix the path |
| E0632 | a path parameter is not text or integer, or the handler has more than one body parameter | take the body as one record; a `Token` parameter is the bearer token |
| E0633 | a `domain` or `usecase` file imports an edge module (`std.json`, `jsonlines`, `csv`, `url`, `encoding`, `regex`, `hash`, `config`, `webclient`, `http`, `route`) | return domain values and let the `host` (delivery) or an `infra` (formats, config, services) do it; a usecase reaches it through a domain contract |
| E0623 | `http_serve` or `tcp_serve` called in a layered file or in `composition/` outside a `host` | move the serving into a `host` in `host/` and `start` it; `infra` calls other servers with `needs HttpClient` |
| E0624 | a `usecase` function takes or returns `HttpResponse`, or declares `needs HttpReply` | the `host` routes the request and builds the response; the usecase takes and returns domain values |
| E0625 | a `usecase` has a public function other than `run` | make it `private fn`, or move it to its own usecase |
| E0701 | function outside a class | move it into a class |
| E0702 | test outside a `test for` block | wrap it |
| E0703 | test file not at `tests/<source path>.nrvt` | move it |
| E0707 | bad field: in a satisfying class, forbidden type, name clash, or initialiser uses `self`/another field or has the wrong type | fix the field |
| E0708 | constructor arguments do not match the fields without an initialiser | pass one value per such field, in order |
| E0704 | `extends`: unknown parent, cycle, parent is not a class, a second parent, a parent that satisfies a contract | remove or fix `extends` |
| E0705 | a function replaces an inherited one without `override` | write `override` before `fn`, or rename it |
| E0706 | `override` with nothing to override, a private parent function, or a different signature | match the inherited signature, or remove `override` |
| E0709 | constructor of a class with a `private`/`protected` field without an initialiser used outside it | add a public factory or an initialiser |
| E0710 | assignment to a `readonly` field | remove `readonly` or build a new instance |
| E0711 | assignment target is not a `var` local or a field of a class instance (a `let`, a parameter, a record field, a list element) | declare it with `var`, or build a changed copy |
| E0715 | `continue` or `break` outside a `for` body (a function, a test, a `scope` or `with` block) | use `return`, or move the code into the loop |
| E0712 | instance with a mutable field in a `spawn` argument or task result | make fields `readonly` or use `State` |
| E0714 | `return` outside a function (in a test) | a test has no function to leave: assert instead |
| E0713 | `.nrv` file under `tests/` (test files use `.nrvt`) | rename it to `.nrvt` |
| E0801 | `spawn` outside a `scope` | wrap it in `scope { }` |
| E0802 | `write_file` inside a `with read` block | use `with write` |
| E0634 | a call mixes named and positional arguments | write `name: value` for every argument, or none |
| E0635 | a named argument is not a parameter of the callee | use a parameter name; the fix lists them |
| E0636 | an argument name is written twice | remove one |
| E0637 | a parameter has no argument | add `name: value` for it |
| E0901 | file not canonically formatted (`--read-only`) | `nerva check <path>` (rewrites) |
| E1001 | `unsafe extern` in a class that does not satisfy a contract | satisfy a contract |
| E1002 | foreign fn declares no `needs` | add a `needs` |
| E1003 | foreign fn uses a type that cannot cross the C boundary | use a plain type |
| E1101 | `rename`: symbol not found, or ambiguous | qualify it (`Class.fn`, `Class.fn#x`) |
| E1102 | `rename`: new name invalid or already declared | choose another name |
| E1103 | `rename`: package, prelude or foreign symbol | rename only your own symbols |
| E1104 | `rename` cannot be applied safely (project failing, handler string, result fails check) | follow the `fix:` and retry |
| E1105 | `rename` of a function that overrides another | rename the root function it names; the whole override family follows |

With any error present, text output hides recommendations (R-codes) behind one count line; fix errors first. Warnings: W0712 a bare `integer`, `decimal` or `text` parameter or result (also inside `List`, `Option` or the `Ok` side of a `Result`) in a contract operation or a public usecase or host function: declare `type Age = integer` and use it (an `HttpResponse` handler is exempt); W0713 the project calls `http_serve` but every file is at the top level: use `usecase/`, `infra/`, `host/`, `composition/`; W0716 code after a `return` in the same block never runs: remove it; W0717 a `match` arm an earlier arm already covers (after `_`, a bare name, or the same constructor with a catch-all payload) can never run: remove it or move it first; W0718 a parameter of a `private fn` is never used: remove it and its arguments, or prefix `_`; W0719 a `let` hides a parameter or an earlier `let` of the same block: give it its own name; W0720 a function name with a capital letter (`AddTodo`, `doubleIt`): `check` and `build` rename it to snake_case at every use (`nerva rename`), `--read-only` only warns; W0714 a function whose body (3 or more statements) is the same as another's: keep one and call it; W0715 a function never called, or called only from tests, in a program that has a `main` or a `start` (delete it; skipped in packages, overrides, contract implementations and when a handler is chosen at run time); W0711 a plain class with needs or fields in `usecase/`, `infra/` or `host/` (use usecase, infra or host), W0701 nesting too deep, W0702 function too long, W0703 too many parameters, W0704 complexity too high, W0705 unused `let`, W0706 unused import (`check` and `build` remove it), W0707 more than one class in a file, W0709 test file holds more than a `test for` block, W0710 unused dependency.

R0701 fires on a parameter, field or `let` named `id`, `*_id` or a money word (`price`, `amount`, `total` ...) whose type is `integer`, `decimal` or `text`. It skips an `integer` named `total` (usually a count), the counters `next_id`, `last_id`, `max_id`, and a record field named exactly `id` (the record scopes it); a parameter or `let` named `id` and fields such as `order_id` still fire. Clear it with a domain type (`type CustomerId = integer`, built with `CustomerId(x)`, unwrapped with `raw(x)`) or a more specific name. Recommendations are advice, not errors; a project that gates on zero recommendations must act on them.

W0701 counts `if`, `for`, `match` arm bodies, `scope` and `with` as one level each, and they add up when nested: a `match` inside a `match` arm is two levels. Nested patterns such as `Ok(Some(x))` do not count. The limit is 3. A router (a function that picks one of many branches from an input, such as a command dispatcher) wants helper functions: keep it a flat `match` whose arms are single calls to helpers of the same class, one helper per branch. That keeps W0701, W0702 (40 statements) and W0704 (complexity 10) green.
