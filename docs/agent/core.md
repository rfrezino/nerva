# Nerva {{version}} agent docs

Nerva is a typed, effect-tracked language for programs written and maintained by agents. One canonical format, one way per construct, errors with stable codes. This page is enough to write, check and test a program. This page is enough to start. Read another page when you reach what it covers, not all of them first:

| You need | Run |
|---|---|
| every statement, expression and built-in function | `nerva docs syntax` |
| a standard library (json, list, text, url, csv, regex, time ...) | `nerva docs std` (an index), then `nerva docs std <name>` |
| types, records, `Option`, `Result`, `match` | `nerva docs types` |
| `needs`, capabilities, test doubles, serving HTTP | `nerva docs effects` |
| layers, contracts, composition | `nerva docs layers` |
| test files, blocks, coverage | `nerva docs tests` |
| an error code or the `Result` idiom | `nerva docs errors` |
| every command and flag | `nerva docs commands` |

`nerva docs all` prints every page at once, for reference rather than for starting.

## The loop

After you write or edit files, the first thing to run is `nerva check <path>`, before reading or testing anything: it rewrites layout, places files and fixes imports by itself, so do not format by hand or write imports from memory. Work in small steps: write one module and its test, run `nerva check`, fix what it reports, then move on. Never write a second module before the first one checks.

```text
nerva check <path> --format=json   # types, effects, layers; rewrites layout itself. Fix every error, then
nerva test <path> --coverage[=N]  # run the tests; stderr ends with what no test reached (uncovered branches: untested rules); --coverage lists all (exit 1 if any metric is under N%)
nerva run <path>                   # run the program (the `start` function, or the one `main`)
```

`<path>` is a project directory (or one file). `check` and `build` rewrite every own file into the canonical format before analysing (it prints `formatted: <files>`; `--format=json` has `result.formatted`), so write code in any layout (lines break at 100 columns: a call or list that does not fit takes one argument per line; a record type has one field per line; a class, usecase, infra or host has a blank line after `{`, between functions and before `}`; an `if`/`else` always takes several lines). A call with two or more arguments names each one, `Price.total(net: 100, tax: 13)`: write them in any order or positionally and `check` writes the names in parameter order (`net:` alone is `net: net`; E0634 to E0637 for a mix, an unknown, a repeated or a missing name). They also add the `import` a name needs (when one module defines it) and remove an import that is never used, and print `imports: <file>: +std.text -std.list`, so leave imports to the toolchain. `check` also moves a file holding a `usecase` or `infra` into `usecase/` or `infra/` and fixes its importers (`nerva docs commands`). CI uses `nerva check <path> --read-only`: no writes, E0901 for a file not canonical. A diagnostic has a `code`, `file`, `line`, `col`, `message` and often a `suggested_fix`. Explain any symbol with `nerva explain <path> Class.fn`.

## Starting a service

A program that serves HTTP is layered from its first file, not restructured later (W0713): `nerva new <dir> --service` creates a working layered service with tests and an executable `run.sh` (a hit counter: keep the layout, replace its types and rules), and `nerva new <dir>` only the folders `usecase/`, `infra/`, `host/`, `composition/` and `tests/`. The handler is a `usecase`, storage is a contract in `usecase/` with an `infra` over `State`, the `http_serve` call is a `host`, and `composition/` binds and starts it. A complete working service, with its tests, is in `nerva docs effects` under "Serving HTTP". Name your own types freely: the only reserved names are the built-ins (`Handle`, `List`, `Option`, ...).

## A minimal project

A module is a file; its name is its path (`main.nrv` is module `main`, `usecase/invoice.nrv` is `usecase.invoice`). Every `fn` lives in a `class`. Calls are always qualified: `Main.greet("x")`. Tests live in the mirrored path under `tests/`.

```nrv main.nrv
type Point {
  x: integer,
  y: integer,
}

class Main {

  fn double_age(s: text) -> Result<integer, text> {
    let n = self.parse_age(s)?
    Ok(n * 2)
  }

  fn greet(name: text) -> text { "hello, " + name }

  fn main() needs Console { print(self.greet("world")) }

  fn parse_age(s: text) -> Result<integer, text> {
    match to_integer(s) {
      Some(n) => Ok(n),
      None => Err("not a number: " + s),
    }
  }

  fn shift(p: Point, dx: integer) -> Point { Point(x: p.x + dx, y: p.y) }

}
```

```nrv tests/main.nrvt
import main

test for Main {
  test "Greets by name" {
    assert Main.greet("ada") == "hello, ada"
  }

  test "Bad age is an error" {
    assert Main.double_age("x") == Err("not a number: x") "must say what was wrong"
  }

  test "Prints through the console" {
    bind Console to MemConsole
    Main.main()
    assert Main.double_age("4") == Ok(8)
  }

  test "Moves a point" {
    assert Main.shift(p: Point(x: 1, y: 2), dx: 3).x == 4
  }
}
```

## Several files

A project is every `.nrv` and `.nrvt` (test file) in the folder. A file lists `import <module>` at the top for every other module whose names it uses (classes, types, aliases, records); imports are not transitive, and a test file needs its own. `import std.http` is needed to name or build `HttpResponse` (likewise `std.money`, `std.config`). An import none of whose names is used is warning W0706 (exit code still 0): delete it. A missing one is E0101 with the fix `add import <module>`, reported once per use: add it once, then re-check.

```nrv notes.nrv
type NoteId = integer

class Notes {

  fn title(id: NoteId) -> text { "note " + to_text(raw(id)) }

}
```

```nrv reply.nrv
import std.http
import notes

class Reply {

  fn show(id: NoteId) -> HttpResponse { HttpResponse(status: 200, body: Notes.title(id)) }

}
```

```nrv tests/reply.nrvt
import reply
import notes
import std.http

test for Reply {
  test "Shows the title" {
    assert Reply.show(NoteId(3)) == HttpResponse(status: 200, body: "note 3")
  }
}
```

```text
reply.nrv:4:15: error[E0101]: `NoteId` is defined in module `notes`, which is not imported
  fix: add `import notes`
tests/reply.nrvt:3:8: warning[W0706]: import `std.http` is never used
  fix: remove the import
```

## Language in one screen

| Thing | Form |
|---|---|
| Types | `integer` (64 bit), `decimal`, `text`, `bool`, `unit` (value `()`), `List<T>`, `Option<T>` (`Some(x)`, `None`), `Result<T, E>` (`Ok(x)`, `Err(e)`) |
| Record | `type Point { x: integer, y: integer }`; build `Point(1, 2)`, read `p.x` |
| Alias | `type CustomerId = integer` (a distinct type; `raw(id)` unwraps it) |
| Binding | `let n = expr` (fixed), `var n = expr` (a local you change with `n = expr`, same type), or `let xs: List<integer> = []` (the type names an empty `[]` or `MapOps.new()`). No `while`: `for x in xs { ... }` is the loop, with `continue` and `break`; for a pure accumulation use `fold`, to stop at the first `Err` use `ListOps.try_fold(xs, init, Class.step)`, or recurse |
| Conditional | `if c { a } else { b }` is an expression; `else if` chains. `if c { return v }` is a guard that leaves early; an `if` with no `else` runs for effect |
| Match | `match v { Some(n) => n, None => 0 }`; must be exhaustive (E0203, an enum lists its missing variants); `_` matches anything; patterns nest (`Ok(Some(n))`) and accept text and integer literals |
| Operators | `+ - *`, `== != < > <= >=`, `&& || !`; `+` joins text. No division operator: `div(a, b)` and `rem(a, b)` return `Result` |
| Result | `expr?` returns the `Err` early from a function that returns `Result`; an ignored `Result` is E0204. `?` never converts the error: `ResultOps.map_err(r, Class.convert)?` turns a `text` error into a typed one |
| Visibility | no keyword is public; `protected fn` and `private fn` are callable only inside the class and its tests (E0609). The formatter orders class functions public, protected, private, then by name, tests last |
| Fields | a class may declare `field`s (mutable unless `readonly`); instances are shared references (`t.n = e`, `t.add(1)`); see `nerva docs syntax` |
| Comments | `// to end of line`; on its own line only inside a function body or right after a class `{`, never above a class or between functions (E0621) |
| Files | `.nrv`, UTF-8, 2-space indent, no tabs. The last expression of a block is its value |

A file holds one class (W0707). A function that returns something ends with its value expression; `return v` is for an early exit (guards at the top). Text helpers are the `TextOps` contract (`import std.text`: `TextOps.trim`, `TextOps.words`, `TextOps.split`, `TextOps.join`, `TextOps.replace`, `TextOps.substring` and more). List helpers are plain functions: `count`, `get(xs, i)` (an `Option`; `ListOps.get_or(xs, i, d)` takes a default), `append`, `concat`, `slice`, `reverse`, `range(n)`, `length(t)`, `to_text(n)`, `to_integer(t)` (an `Option`), and `map`, `filter`, `all`, `any` (the second argument is a function name, no lambdas). Argument order, clamping and sign rules (`slice`, `TextOps.substring`, `to_integer`) and the reserved-word list (E0001) are in `nerva docs syntax`; the standard library contracts (text, lists, dates, JSON, regex and more) are in `nerva docs std`, an index with every operation name; `nerva docs std json` prints one library's details.

## Effects: `needs`

A function that touches the outside world declares the capability after its return type: `fn main() needs Console, Filesystem`. Calling something that needs a capability from a function that does not declare it is E0301; the fix is to add the `needs`. A `needs` must be declared by every caller up to `main`, and every test that reaches it needs a `bind` for each one, so add them all in one edit before re-checking. Capabilities: `Console` (`print`, `out`, `err`, `read_stdin`), `Filesystem` (`read_file`, `write_file`, `list_dir`, ...), `Clock` (`now`, `pause`), `Crypto` (behind `TokenOps.random`), `Env`, `Args`, `Random`, `Config`, `Http` (`http_serve`), `Net` (`tcp_serve`, line-oriented TCP), `State` (`state_get`, `state_set`, `state_delete`, `state_keys`: in-memory values that last as long as the program, e.g. across served requests; tests `bind State to MemState()`). A pure function (no `needs`) can be tested with no setup. Capabilities come from the host at run time; there is nothing to bind in a program.

In a test, replace a capability with a double using `bind`; every capability has one (list: `nerva docs effects`, including `MemHttp` for `Http`); an unbound capability is E0401:

```text
bind Console to MemConsole
bind Filesystem to MemFs
bind Clock to FixedClock(100)
```

## Your own contracts and composition

A `contract` lists operations; a class `satisfies` it; a `composition` in `composition/` binds the implementation. Callers say `needs ContractName` and call `ContractName.op(...)`. Tests rebind with `bind Contract to OtherClass`.

```text
contract Repo { fn save(id: integer) -> Result<integer, text> }
class FileRepo satisfies Repo { fn save(id: integer) -> Result<integer, text> needs Filesystem { ... } }
composition Billing { bind Repo to FileRepo  start App.main }
```

## Layers

With the folders `usecase`, `infra`, `host`, `composition`, a file's layer is its top folder (`domain/`, `application/`, `infrastructure/` and `delivery/` are E0614). Imports point inward only (E0501): `usecase` imports nothing outward, `infra` may import `usecase`. Contracts live in `usecase` (E0502 otherwise), their implementations in `infra` (or `host`), the `composition` block only in `composition` (E0605). A small program with files at the project root has no layers and needs none. `nerva new <path>` makes the folders, so for a small project skip it and put `main.nrv` at the root. Details: `nerva docs layers`.

## Tests

One `test for Class { ... }` block per file, in `tests/<source path>` (E0703 elsewhere, E0702 for a loose test). Start the file with `import <module>` of the code under test. `assert <expr>` takes an optional message string after it. Table tests and shared setup:

```text
test for Main {
  setup { let base = 10 }
  test fn inc "Adds one" each (n, want) {
    0, 11;
    5, 16;
  } {
    assert Main.inc(base + n) == want
  }
}
```

`test fn inc "..."` names the function a test covers (E0405 when it does not exist). Run one test with `nerva test <path> --test='tests/main.nrvt::Greets by name'`; ids are `<file>::<name>`. A failure prints the failing expression, both sides and its kind. More: `nerva docs tests`.

## Errors an agent hits

| Code | Meaning | Fix |
|---|---|---|
| E0901 | file not canonically formatted (`--read-only`) | `nerva check <path>` (rewrites) |
| E0101 | unknown name or function, or a missing `import` | qualify (`Class.fn`), add `import a.b` |
| E0201 | type mismatch | change the expression or the declared type |
| E0203 | match not exhaustive | add the missing arms or `_` |
| E0204 | a `Result` is ignored | `match` it or use `?` |
| E0301 | call needs a capability the fn does not declare | add `needs X` to the fn |
| E0401 | test calls something needing an unbound capability | add `bind X to <double>` in the test |
| E0701 | fn outside a class | move it into a class |
| E0703 | test file in the wrong place | move it to `tests/<source path>.nrvt` |
| E0713 | `.nrv` file under `tests/` | rename it to `.nrvt` |

All codes: `nerva docs errors`. Read one failing test with `nerva test <path>`; add `--format=json` for fields (`id`, `file`, `line`, `failure.kind`, `failure.message`).

## Other commands

`nerva explain <path> <symbol> --refs` lists every use of a symbol and `nerva rename <path> <symbol> <new>` renames it everywhere or refuses (E1101 to E1105); use them instead of grep and manual edits, and `add-param`, `add-field`, `remove` and friends for signature changes (`nerva docs commands`). `nerva build <path> --out=<file>` makes one self-contained executable with the same behaviour as `nerva run`. `nerva +<version> <command>` runs a specific toolchain. `nerva new <path>` starts a project; `nerva fetch`, `package`, `publish` manage dependencies and the registry; `nerva docs solutions` explains solutions (capability-level, adopted several per app: `new --from a --from b`, slots). `nerva graph|impact|inspect` answer structure questions as JSON. `nerva usecases` lists the business cases (description, inputs, who uses it, tests). `nerva check <path> --watch` re-checks on every change. Ask `nerva explain`, `graph` and `impact` before reading files to answer a structure question, and publish a `contract` or an `infra` package with `nerva package` and `publish`: examples in `nerva docs commands`.

Topics: `nerva docs --list`.
