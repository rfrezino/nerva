# Nerva: Code with intent

A tour of Nerva by example, for people. Every snippet below was checked with `nerva check` and `nerva test`, so you can copy it. The pages agents read are in `docs/agent/` (`nerva docs`); this guide explains the same ideas for a human reader and shows how agents work with the toolchain.

Nerva is experimental and focused on backend solutions: services, APIs and the code behind them.

## 1. Say what the code is for

Code lives in folders named by role. A file's folder tells you, and the toolchain, what it is for:

| Folder | Holds |
|---|---|
| `usecase/` | business logic, plus the types and contracts it speaks in |
| `infra/` | plumbing that implements a contract (database, files, clock) |
| `host/` | an entry point (CLI, HTTP handler) that calls a usecase |
| `composition/` | the one place that chooses which implementation is used |
| `tests/` | tests, in the same path as the code they cover |

A project is a folder of `.nrv` files. Start one with `nerva new <path>`, or make a folder with a `main.nrv`.

## 2. A usecase: business logic with a name and a description

```nrv usecase/invoice.nrv
type CustomerId = integer
type Cents = integer
type InvoiceId = integer

contract InvoiceRepository {
  fn save(customer: CustomerId, amount: Cents) -> Result<InvoiceId, text>
}
```

```nrv usecase/create_invoice.nrv
import usecase.invoice

usecase CreateInvoice "Saves an invoice through the repository" {
  fn run(customer: CustomerId, amount: Cents) -> Result<InvoiceId, text> needs InvoiceRepository {
    InvoiceRepository.save(customer, amount)
  }
}
```

- The description is part of the language. It shows up in `nerva explain`, `nerva graph` and `nerva review`, so a person or an agent learns what a usecase does without reading its body.
- `type Cents = integer` gives a bare number a meaning. The compiler suggests it (W0712) when a usecase signature uses a plain `integer`.
- `needs InvoiceRepository` says what the function depends on. The usecase never names a database.

## 3. Infra: the implementation behind a contract

```nrv infra/fixed_repository.nrv
import usecase.invoice

infra FixedRepository satisfies InvoiceRepository {
  fn save(customer: CustomerId, amount: Cents) -> Result<InvoiceId, text> { Ok(InvoiceId(raw(amount))) }
}
```

A second implementation (`PostgresRepository`, say) satisfies the same contract and the usecase does not change.

## 4. Composition: one place to choose implementations

```nrv composition/app.nrv
import usecase.create_invoice
import usecase.invoice
import infra.fixed_repository

class App {
  fn main() -> Result<unit, text> needs InvoiceRepository, Console {
    let id = CreateInvoice.run(CustomerId(7), Cents(1500))?
    print("saved: " + to_text(raw(id)))
    Ok(())
  }
}

composition Billing {
  bind InvoiceRepository to FixedRepository
  start App.main
}
```

```text
$ nerva run .
saved: 1500
```

Swapping the database is a change to one `bind` line.

## 5. Tests live beside the code

```nrv tests/usecase/create_invoice.nrvt
import usecase.create_invoice
import usecase.invoice
import infra.fixed_repository

test for CreateInvoice {
  test "Run saves through the bound repository" {
    bind InvoiceRepository to FixedRepository
    assert CreateInvoice.run(CustomerId(1), Cents(500)) == Ok(InvoiceId(500))
  }
}
```

```text
$ nerva test .
PASS tests/usecase/create_invoice.nrvt::Run saves through the bound repository
1 passed, 0 failed
```

The test for `usecase/create_invoice.nrv` sits at `tests/usecase/create_invoice.nrvt`. A test replaces a contract with `bind` for that test only, so no mock library is needed.

## 6. The compiler points the way back

When code drifts from the structure, `nerva check` says where and what to do. A usecase that reaches into an infra:

```nrv usecase/bad.nrv
import infra.fixed_repository

usecase Bad "calls infra directly" {
  fn run() -> Result<InvoiceId, text> { FixedRepository.save(CustomerId(1), Cents(1)) }
}
```

```text
usecase/bad.nrv:1:8: error[E0501]: usecase module `usecase.bad` cannot depend on infra module `infra.fixed_repository`
  fix: declare a contract in the inner layer and bind the implementation in the composition root
usecase/bad.nrv:4:41: error[E0505]: `FixedRepository.save` calls infra `FixedRepository` directly: an infra is reached through its contract
  fix: bind the contract and call `Contract.op(...)`; an infra is reached through `needs` and `bind`
```

Every diagnostic has a stable code and a `fix:`. A new joiner and an agent get the same guidance, at the moment they write the code, without having to know the house rules first. Add `--format=json` for the same data as JSON.

## 7. Publish interfaces and packages

Nerva has a package manager and a registry (`services/registry`), and what you can publish is different from most ecosystems: **a package can be a contract (an interface), not only an implementation.**

- `kind = "contract"`: publishes the interface alone (a `contract` and its `type`s). Anyone can write an implementation that satisfies it, and consumers depend on the interface, not on one vendor's code.
- `kind = "package"`: publishes ready-made implementations (an `infra` that satisfies a contract, with the types and contracts it needs). Packages export `infra`, `contract` and `type`; a package that declares a `usecase` or a `host` is E0519, because business logic and entry points belong to the application.

The manifest is the `[package]` table of `nerva.toml` (the optional `satisfies` key names the contracts a package implements):

```toml nerva.toml
[package]
name = "mysql"
version = "0.1.0"
kind = "package"
description = "MySQL over libmysqlclient (FFI), with an in-memory fake for tests."
license = "MIT"
keywords = ["mysql", "database", "ffi"]
```

Publish it:

```text
nerva package .     # check, then write mysql-0.1.0.nrvpkg (a reproducible archive of the sources)
nerva publish .     # check, then upload to the registry (NERVA_TOKEN, NERVA_REGISTRY)
```

Use it from another project, from a registry or from a local folder:

```toml nerva.toml
[dependencies]
mysql = "owner.mysql@^0.1"

# or a folder in the same repository
[packages]
mysql = "../../packages/mysql"
```

```text
nerva fetch .       # installs into .nerva/deps and writes nerva.lock, verified by checksum
```

Then bind the package's implementation to its contract, like any other:

```text
composition App {
  bind MysqlRows to ClientMysqlRows
  start Main.run
}
```

Why this matters:

- Packages are shipped as **source** with a registry-computed checksum, so what you fetch is what you can read, and an agent can read it too.
- Because contracts are published on their own, two teams can agree on an interface first and implement it separately.
- A project may use two versions of one package at once: `import usecase.x from owner.name version "^1.0" as v1`.
- Native libraries (FFI) are declared by the package, not shipped; the machine that runs the program needs them.

## 8. Working with agents

Nerva is built so that an agent spends tokens on the work only a model can do, and asks the toolchain for everything that has a definite answer. The toolchain is the agent's reference: it answers with the same output every time, and it never guesses.

The rule of thumb: **before reading files to answer a question about structure, ask a command.**

### Give the agent its manual

```text
nerva docs            # the language in one page (small, made for an agent's context)
nerva docs layers     # one topic; `nerva docs --list` shows them
nerva docs all        # every page at once
```

The docs are embedded in the toolchain binary and versioned with it, so they always match the compiler the agent is using. A good first instruction in an agent's prompt or project instructions file is: *"Run `nerva docs` before writing Nerva code."*

### The loop

```text
nerva check . --format=json     # fix every diagnostic; it also formats and places files
nerva test .                    # run the tests; --coverage=80 to require coverage
nerva run .                     # run the program
```

`check` does not only report. It rewrites layout into the canonical format and moves a file into the right layer folder, so the agent does not spend turns on formatting or placement. `nerva check . --watch` keeps running and re-checks on every save.

### Ask, don't search

| The agent wants to know | It runs | Instead of |
|---|---|---|
| what a function does, who calls it, which tests cover it | `nerva explain . CreateInvoice.run` | reading every file that might call it |
| every place a symbol is used | `nerva explain . CreateInvoice.run --refs` | grep |
| the shape of a declaration | `nerva inspect . CreateInvoice.run` | opening the file |
| how the program fits together | `nerva graph .` | reading the whole tree |
| which tests a change can break | `nerva impact . --changed=CreateInvoice.run` | running every test |
| rename something everywhere | `nerva rename . CreateInvoice MakeInvoice` | find and replace |

`explain` on the usecase above prints, with no model involved:

```text
CreateInvoice.run (function) usecase/create_invoice.nrv:4:6  module usecase.create_invoice
  signature: (customer: CustomerId, amount: Cents) -> Result<InvoiceId, text> needs InvoiceRepository
  callers: App.main
  tests declared (1):
    tests/usecase/create_invoice.nrvt::Run saves through the bound repository (tests/usecase/create_invoice.nrvt:6)
  run: nerva test <path> --affected --changed=CreateInvoice.run
```

`impact` answers "what do I need to re-run?" as JSON:

```text
$ nerva impact . --changed=CreateInvoice.run
{ "confidence": "complete", "recommended": 1,
  "tests": ["tests/usecase/create_invoice.nrvt::Run saves through the bound repository"] }
```

Run only those tests with `nerva test . --affected --changed=CreateInvoice.run`. `rename` edits exactly the places the compiler recorded, re-checks in memory, and writes nothing if the result would not pass, so it is safe to let an agent use it.

### Review what the agent changed

`nerva review . <base-commit>` compares the working tree with a commit and sorts the change for a human reviewer:

- **Business**: changed usecases, types and contracts, shown in full.
- **Plumbing**: infra, host and composition changes, one line each (for example `body changed, contract signature unchanged`).
- **Needs a human**: a contract changed, a new `needs`, a new read of env, args or config, a `bind` changed.

This is the answer to review fatigue: the reviewer reads the few lines that carry a decision, not the whole diff.

### Machine-readable output

Add `--format=json` to any command for `{"schema_version": 1, "diagnostics": [...], "result": ...}`. Exit code 0 is success, 1 is errors or failures, 2 is bad usage. An agent can branch on these without parsing prose.

### A prompt that works

```text
You are working in a Nerva project. Run `nerva docs` first.
After every edit run `nerva check . --format=json` and fix each diagnostic.
To find out what a function does or who uses it, run `nerva explain`, not grep.
Before finishing, run `nerva impact` for what you changed and `nerva test . --affected`.
```

### Two ways to run

`nerva run <path>` interprets the program: no build step, so edits take effect at once while you and the agent iterate. `nerva build <path> --out=<file>` produces one self-contained executable to deploy. Both behave the same.
