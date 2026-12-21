# Tests

Tests are part of the language. They live beside the code in a mirrored path and run with `nerva test <path>`.

## Placement and shape

- The tests of `usecase/invoice.nrv` are in `tests/usecase/invoice.nrvt`; of `main.nrv`, in `tests/main.nrvt`. Anywhere else is E0703. A `test` outside a `test for` block is E0702.
- One `test for Class { ... }` block per file, and nothing else besides imports (W0709). Import the module under test and anything the test names directly (a `bind` provider class, a type).
- Test names are unique program-wide (E0103). Their id is `<file>::<name>`.
- A test body is statements plus `assert <expr>`. A failed assert stops that test only. `assert e "why"` attaches a message (plain string literal, no interpolation).
- `teardown { ... }` (after `setup`, before the tests) runs after each test of the block even when an assert failed; use it to release something a test made outside the process (a real `Native` or `Database` provider). A test double needs none: each test starts with fresh ones. The test's own result wins over a failing teardown.
- `bind Capability to Double` replaces an effect for that test only (`nerva docs effects`); `bind Contract to Class` replaces a contract (`nerva docs layers`). An infra is tested through its contract after `bind`, never by `Infra.op(...)` (E0505).

## Blocks

```text
test for Main {
  setup {
    let base = 10                 // visible in every test of the block
  }

  teardown {
    print("done")                 // runs after every test of the block, also a failed one; sees `setup`'s names
  }

  test "Plain test" { assert Main.inc(base) == 11 }

  test fn inc "Names the function it covers" { assert Main.inc(1) == 2 }

  test fn inc "Table test" each (n, want) {
    0, 11;
    5, 16;
  } {
    assert Main.inc(base + n) == want
  }
}
```

`test fn <name>` states which function of the class the test is about; a name the class does not have is E0405. A row with the wrong number of values is E0001. A row's id is `<name> [row N]`.

## Running

| Command | Does |
|---|---|
| `nerva test <path>` | all tests; `PASS|FAIL <id>`, then `N passed, M failed` |
| `nerva test <path> --test='<id>,<id>'` | only these ids (an unknown id exits 2). An id that itself contains a comma: pass it alone, whole |
| `nerva test <path> --affected --changed=Class.fn` | only tests whose call graph reaches that symbol |
| `nerva test <path> --category=pure` | `pure` (no capability bound) or `unpure`; the default implementation of an unbound `std` contract counts |
| `nerva test <path> --scope=unit` | `unit`, `integration` or `acceptance`: `acceptance` when the `test for` target is a composition; `integration` when the test binds a real provider (`RealNative`, `RealDatabase`), which crosses a real boundary and is what covers code that reaches outside; `unit` otherwise, doubles (`Mem*`, `Fixed*`) and stubs included. Keep integration tests thin and use stubs in every other flow |
| `nerva test <path> --coverage[=<N>]` | after the results, `coverage:` functions, branches and statements as `hit/total (pct%)`, one line per file and an `uncovered:` list (`file:line:col branch|statement`, `file:line fn Class.fn`, first 50; a function needing a capability that has no test double reads `fn Class.fn (needs Process, no test double)`). With `=<N>` (0 to 100) it exits 1 and prints `coverage: <metric> <pct>% is under <N>%` for each metric below N; a bad N exits 2 |
| `nerva test <path>` | after the results (stdout ends with the `N passed, M failed` line) stderr gets `coverage:` and the first 20 `uncovered:` items, so an untested branch is never hidden: each one is a rule or error path no test reached, so cover it or delete it. A filtered run (`--test`, `--affected`, `--category`, `--scope`) and `--format=json` print none |
| `nerva test <path> --format=json` | `result` lists one object per test: `id`, `file`, `line`, `name`, `category`, `scope`, `status` and, on failure, `failure.kind`, `failure.message` |

Coverage covers the functions of your own files (not packages or the standard modules) and only the tests that ran, so it composes with `--test`, `--affected`, `--category` and `--scope`. Branches are each `match` arm and each side of an `if`; statements are `let`, expression, `for`, `assert` and `bind` statements, not tail expressions. A function reached only through `spawn` counts. With `--format=json` and `--coverage`, `result` becomes `{ "tests": [...], "coverage": { "functions": {hit,total}, "branches", "statements", "files": [{ file, functions, branches, statements, uncovered: [{line, col, kind, name?, needs?}] }] } }`. Coverage exists only in `nerva test`, never in `nerva run` or a built binary.

`nerva rename` also updates `test for` targets and `test fn` names. `nerva explain <path> Class.fn` lists the tests `declared` for, `reaching` and `covering` a function, and the `run:` line to execute them.

## Reading a failure

A failed assertion prints its location, the source of the expression and the two sides of `==`. When one side is an `Err`, lines follow naming where it was created and each function it passed through with `?`. `failure.kind` is `assertion`, or the kind of the runtime error that stopped the test (`overflow`, `no_match`, `stack_overflow`, `config`, `capability`, `io`, `task`, `internal`).

## Example

```nrv main.nrv
class Main {

  fn half(n: integer) -> Result<integer, text> { div(a: n, b: 2) }

  fn inc(n: integer) -> integer { n + 1 }

}
```

```nrv tests/main.nrvt
import main

test for Main {
  setup {
    let base = 10
  }

  test fn inc "Adds one to base plus n" each (n, want) {
    0, 11;
    5, 16;
  } {
    assert Main.inc(base + n) == want
  }

  test "Setup values are visible without rows" {
    assert Main.inc(base) == 11 "base plus one"
  }

  test fn half "Halves an even number" {
    assert Main.half(8) == Ok(4)
  }
}
```
