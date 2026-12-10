# Tests

Tests are part of the language. They live beside the code in a mirrored path and run with `nerva test <path>`.

## Placement and shape

- The tests of `domain/invoice.nrv` are in `tests/domain/invoice.nrv`; of `main.nrv`, in `tests/main.nrv`. Anywhere else is E0703. A `test` outside a `test for` block is E0702.
- One `test for Class { ... }` block per file, and nothing else besides imports (W0709). Import the module under test and anything the test names directly (a `bind` provider class, a type).
- Test names are unique program-wide (E0103). Their id is `<file>::<name>`.
- A test body is statements plus `assert <expr>`. A failed assert stops that test only. `assert e "why"` attaches a message (plain string literal, no interpolation).
- `bind Capability to Double` replaces an effect for that test only (`nerva docs effects`); `bind Contract to Class` replaces a contract (`nerva docs layers`).

## Blocks

```text
test for Main {
  setup {
    let base = 10                 // visible in every test of the block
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
| `nerva test <path> --category=pure` | `pure` (no capability bound) or `unpure` |
| `nerva test <path> --scope=unit` | `unit`, `integration` or `acceptance` |
| `nerva test <path> --format=json` | `result` lists one object per test: `id`, `file`, `line`, `name`, `category`, `scope`, `status` and, on failure, `failure.kind`, `failure.message` |

`nerva rename` also updates `test for` targets and `test fn` names. `nerva explain <path> Class.fn` lists the tests `declared` for, `reaching` and `covering` a function, and the `run:` line to execute them.

## Reading a failure

A failed assertion prints its location, the source of the expression and the two sides of `==`. When one side is an `Err`, lines follow naming where it was created and each function it passed through with `?`. `failure.kind` is `assertion`, or the kind of the runtime error that stopped the test (`overflow`, `no_match`, `stack_overflow`, `config`, `capability`, `io`, `task`, `internal`).

## Example

```nrv main.nrv
class Main {
  fn inc(n: integer) -> integer { n + 1 }

  fn half(n: integer) -> Result<integer, text> { div(n, 2) }
}
```

```nrv tests/main.nrv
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
