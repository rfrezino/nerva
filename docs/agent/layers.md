# Layers, contracts and composition

## Layers

A file's layer is its top-level folder. Inner to outer: `domain`, `usecase`, `infra`, `host`, then `composition` (outside the layers) and `tests`. A file at the project root, or in any other folder, has no layer and is not constrained, except the old folder names `application/`, `infrastructure/` and `delivery/`: a file there is E0614 (move it to `usecase/`, `infra/` or `host/`).

| Rule | Code |
|---|---|
| An import may point to the same layer or an inner one, never outward (`domain` imports only `domain`, `usecase` imports `domain` and `usecase`, `infra` imports `domain`, `usecase` and `infra`, and so on) | E0501 |
| Contracts are declared in `domain`; classes that `satisfies` a contract live in `infra` or `host` (a `host` declaration satisfies none: E0513) | E0502 |
| `composition Name { ... }` appears only under `composition/` | E0605 |
| Two modules may not import each other (directly or through others) | E0504 |
| A function in `domain/`, `usecase/`, `infra/` or `host/` never calls a plain class of a package, the prelude (`std`) or an unlayered module: reach it through a contract (`needs`, `bind`); a class of its own module or a helper in a layer folder stays callable | E0616 |
| `class`, `usecase`, `infra` or `host` may declare `needs A, B` after its header (after `satisfies`): contracts every function of it depends on, so the functions do not repeat them; a capability there is E0620, capabilities stay per function | E0620 |
| A contract and a class that `satisfies` it never share a file: whoever imports the contract would import the implementation's imports too (`domain/` and `infra/` already separate them) | E0617 |
| a `usecase` has one public function, `run` (E0625), and takes and returns domain values: no `HttpResponse`, no `needs HttpReply` (E0624); the `host` routes a request to `run` and gives the result a status | E0624, E0625 |
| `env_or`, `env_get`, `env_list`, `args`, `config_load`, `needs Env`, `needs Args` are for a `host` (the process entry point) and the composition root only: usecase, infra and plain layered classes get E0606, the host passes values on as parameters | E0606 |
| `http_serve` and `tcp_serve` (starting a server) are called only from a `host`: a usecase, infra, plain layered class or composition class gets E0623; code outside the layers (a flat `main.nrv`) is free | E0623 |

When an inner layer needs something an outer one provides, declare a contract in the inner layer and bind the implementation in `composition/` (the `suggested_fix` says so). `nerva new <path>` creates all folders plus `composition/main.nrv`.

## Domain

`domain/` is the innermost layer: the types, enums, records, contracts (the ports an `infra` implements) and pure plain classes the usecases speak in. It imports `domain` only and holds no `usecase`, `infra` or `host` (E0510). `usecase/` is a layer of its own for usecases, which may use everything inward of them.

| Rule | Code |
|---|---|
| a type, record, contract or plain class in `usecase/` | E0520 |
| a `usecase`, `infra` or `host` in `domain/` | E0510 |
| a contract in `infra/` or `host/` | E0502 |

`nerva check <path>` moves a `usecase/` file that holds no usecase to `domain/` (importers and mirrored test included, all or nothing); a file that holds a usecase and a type is not moved: split it.

## Usecases

Rules and orchestration stay free of the edge (E0633): a `domain` or `usecase` file does not import `std.json`, `jsonlines`, `csv`, `url`, `encoding`, `regex`, `hash`, `config`, `webclient`, `http` or `route`. Compute with the logic modules (`list`, `map`, `set`, `text`, `num`, `option`, `result`, `char`, `fmt`, `duration`, `datetime`, `path`, `error`); a usecase takes and returns domain values (a document from a store is plain text), and the `host` encodes, decodes and picks statuses, so a CLI host can serve the same usecase.

A `usecase` is business logic with a name and a description, in `usecase/`: `usecase Name "what it does" { ... }` (a multi-line description uses `"""`). It imports `domain` and `usecase`. `usecase/` holds usecases only: types, enums, contracts and plain classes go in `domain/` (E0520; `nerva check` moves a file that holds no usecase there and fixes its importers, a file that mixes both is split by hand).

A plain `class` is a pure helper: in `domain/` it may hold fields (an entity) but no function with `needs`; in `infra/` or `host/` it has neither fields nor `needs` and sits beside its callers. Any other plain class there is W0711: make it a `usecase`, `infra` or `host`, or remove the needs and fields. A plain class in `usecase/` is E0520: move it to `domain/`.

| Rule | Code |
|---|---|
| a usecase outside `usecase/` | E0510 |
| the description is mandatory and not blank | E0511 |
| a public `run` is mandatory; other public functions are allowed | E0512 |
| no fields, no `extends`, no `satisfies`, no `protected`; never a `bind` target | E0513 |
| called only by another usecase, a composition function or a test; a plain class in a layer folder calling it is E0514 | E0514 |
| a composition function, the `start` function or a host calls only `run` of a usecase | E0515 |
| usecases that call each other, directly or through others (recursion inside one usecase is fine) | E0518 |
| a package declares a `usecase` or a `host`: packages export `infra`, `contract` and `type` only | E0519 |

`nerva check <path>` moves the file for E0510 (importers and mirrored test included, all or nothing; see `nerva docs commands`); with `--read-only` it only names the target. Unlayered files are not constrained.

`nerva review` routes by kind: a `usecase` and the types, records, contracts and plain classes of `domain/` (or an unknown folder) are read in full; an `infra`, a `host`, a composition and plain classes of `infra/`, `host/`, `composition/` collapse to one line unless their signature, `needs`, `bind` or a read of env, args or config changed (see `nerva docs commands`).

## Infra

An `infra` is plumbing that implements a contract, in `infra/`: `infra Name ["what it does"] satisfies Contract[, Contract] { ... }`. The description is optional. It ranks between `usecase` and `host`. The contract lives in `domain/`; callers reach the infra through `needs` and `bind`.

| Rule | Code |
|---|---|
| an infra outside `infra/` | E0510 |
| no field, no `extends`, no `protected` function | E0513 |
| it satisfies at least one contract | E0516 |
| called directly (`Name.op(...)`) from anything but itself: use the contract | E0505 |
| called directly from another infra | E0506 |

Private functions are allowed as helpers (`Name.helper()` from its own operations); public ones are the contract operations. A host that serves HTTP stays readable by keeping its route table (`RouteOps` rows naming a usecase's `run`, `nerva docs std`) and its error-to-status mapping in plain pure classes beside it in `host/` (no fields, no `needs`), so `Server` only loads, guards and serves through `RouterOps.handle`; the registry service shows it (`host/routes.nrv`, `host/replies.nrv`; `nerva routes .` lists the table).

`nerva check <path>` moves the file for E0510 like a usecase.

```nrv domain/time_source.nrv
contract TimeSource {
  fn now() -> integer
}
```

```nrv infra/fixed_time.nrv
import domain.time_source

infra FixedTime "A clock that never moves" satisfies TimeSource {

  fn now() -> integer { self.base() + 1 }

  private fn base() -> integer { 100 }

}
```

## Host

A `host` is an entry point, in `host/`: `host Name ["what it does"] { fn run() ... }`. It is the outermost layer. `run` is its only public function; other functions are `private` helpers. It reads input and calls a usecase's `run` (an HTTP handler is one of its own private functions, `http_serve(port, Server.handle, 0)`: it routes the request to a usecase's `run` and gives the result a status; a `tcp_serve` handler may name a usecase's `run`); it declares the capabilities it needs (`needs Console`, and `Env`/`Args` for its own configuration, the only layer besides composition that may read them), holds no business logic (routing and status mapping are its job), and is started by `start Name` in the composition, which runs `Name.run`. A composition has one `start` (a second is E0611), and a program has one composition that starts or binds (another is E0615).

| Rule | Code |
|---|---|
| a host outside `host/` | E0510 |
| no field, no `extends`, no `satisfies`, no `protected` function | E0513 |
| called from anything but `start`, a composition function or a test (another host, a usecase, a plain class) | E0514 |
| calls only a usecase's `run`, and no plain class function that declares `needs` (a helper that reaches `needs` must declare them, E0301, so there is no way around it); `start` names a host or `Class.fn`, never another name, and a host only through `run` | E0515 |
| no public `run`, or another public function | E0517 |
| calls an infra directly: use its contract | E0505 |

`nerva check <path>` moves the file for E0510 like a usecase.

```nrv usecase/total.nrv
usecase Total "Adds two numbers" {

  fn run(a: integer, b: integer) -> integer { a + b }

}
```

```nrv host/cli.nrv
import usecase.total

host Cli "Prints a total" {

  fn run() needs Console { print(to_text(Total.run(a: 20, b: 22))) }

}
```

```text
composition CliApp {
  start Cli
}
```

## Contracts

```text
contract InvoiceRepository {
  fn save(customer: integer, cents: integer) -> Result<integer, text>
}
class FileRepo satisfies InvoiceRepository { fn save(...) -> Result<integer, text> needs Filesystem { ... } }
```

- The class implements every operation with the same name and signature (E0603 for an unknown, missing or mismatched operation). `satisfies A, B` takes several contracts; a contract twice is E0608.
- A bare `integer`, `decimal` or `text` parameter or result of an operation (or of a public usecase or host function) is warning W0712: declare a domain type (`type Age = integer`) and use it. Aliases are distinct types, so `Age` and `PersonId` cannot be mixed up.
- An operation may declare the capabilities it can use: `fn read(path: text) -> text needs Filesystem`. That is a ceiling for implementations, not an obligation for callers: a caller declares only `needs Reader`, and whether a test is `pure` follows what it binds (an implementation that needs a capability makes it `unpure`). Only capabilities may be named (E0619). The implementation of a `std` contract may use fewer capabilities than the operation declares, never more (E0618); other contracts are not checked yet.
- A user of the contract declares `needs InvoiceRepository` and calls `InvoiceRepository.save(...)`. A contract needed but never bound is E0601; bound twice is E0602; bindings that need each other are E0604.
- An implementation's functions are all public: `private` or `protected` on a class that satisfies a contract is E0610 (an `infra` may have private helpers).
- Classes have no fields (E0707; E0513 for an `infra`): an implementation's state lives behind the capability it needs.

## Standard library

Each `std` class is a contract plus a default `infra` (`HttpReply` and `StdHttpReply`, `ConfigSources` and `StdConfigSources`, `Json` and `StdJson`, `DateTime` and `StdDateTime`, `Url` and `StdUrl`, `Encoding` and `StdEncoding`, `ListOps` and `StdListOps`, `TextOps` and `StdTextOps`, `NumOps` and `StdNumOps`, `PathOps` and `StdPathOps`, `FmtOps` and `StdFmtOps`, `CharOps` and `StdCharOps`, `HashOps` and `StdHashOps`, `DurationOps` and `StdDurationOps`, `RegexOps` and `StdRegexOps`, `ErrorOps` and `StdErrorOps`, `JsonLines` and `StdJsonLines`, `CsvOps` and `StdCsvOps`, `MapOps` and `StdMapOps`, `SetOps` and `StdSetOps`, `TokenOps` and `StdTokenOps` (impure: `needs TokenOps`; the others pure: no `needs` to call them, `import std.json` etc., and a test can `bind` its own), whose operations declare `needs Env` and `needs Filesystem` as their ceiling; `MoneyOps.add` and `HttpReply.bytes` declare none; the contract and its types are in `std.money`, the infra in `std.infra.money`, and so on). Import the module, declare `needs MoneyOps` and call `MoneyOps.add(...)`. The default is bound for you, in a program and in a test, so nothing needs a `bind`; `bind MoneyOps to Mine` in the composition or in a test replaces it, and the replacement is the implementation used. Calling `StdMoneyOps.add` directly is E0505. A contract the composition does not bind never gives E0601 when it is a `std` one.

## Composition

`composition Name { bind Contract to Class  start Host }` (or `start Class.fn`) is the one place that picks implementations (`application Name {` is a parse error, E0001). `nerva run <path>` starts `start`'s function (`start Host` runs `Host.run`) (with no `start`, the one `main` function; two or more is E0612). Tests do not use the `composition`: they `bind` inside the test.

## Example

```nrv domain/invoice.nrv
type CustomerId = integer

contract InvoiceRepository {
  fn save(customer: CustomerId, cents: integer) -> Result<integer, text>
}
```

```nrv usecase/create_invoice.nrv
import domain.invoice

usecase CreateInvoice "Saves an invoice through the repository" {

  fn run(customer: CustomerId, cents: integer) -> Result<integer, text> needs InvoiceRepository {
    InvoiceRepository.save(customer: customer, cents: cents)
  }

}
```

```nrv infra/fixed_repository.nrv
import domain.invoice

infra FixedRepository satisfies InvoiceRepository {

  fn save(customer: CustomerId, cents: integer) -> Result<integer, text> { Ok(cents) }

}
```

```nrv composition/app.nrv
import usecase.create_invoice
import domain.invoice
import infra.fixed_repository

class App {

  fn main() -> Result<unit, text> needs InvoiceRepository, Console {
    let cents = CreateInvoice.run(customer: CustomerId(7), cents: 1500)?
    print("saved: " + to_text(cents))
    Ok(())
  }

}

composition Billing {
  bind InvoiceRepository to FixedRepository
  start App.main
}
```

```nrv usecase/greet_customer.nrv
usecase GreetCustomer "Greets a customer by name" {

  fn run(name: text) -> text { "Hello, " + name }

}
```

```nrv main.nrv
import usecase.greet_customer

class Main {

  fn main() needs Console { print(GreetCustomer.run("Ada")) }

}
```

```nrv tests/usecase/create_invoice.nrvt
import usecase.create_invoice
import domain.invoice
import infra.fixed_repository

test for CreateInvoice {
  test "Run saves through the bound repository" {
    bind InvoiceRepository to FixedRepository
    assert CreateInvoice.run(customer: CustomerId(1), cents: 500) == Ok(500)
  }
}
```

A class-level `needs` shares a contract between the functions of a class:

```nrv usecase/count_invoices.nrv
import domain.invoice

usecase CountInvoices "Counts stored invoices through the repository" needs InvoiceRepository {

  fn run(customer: CustomerId) -> Result<integer, text> {
    InvoiceRepository.save(customer: customer, cents: 0)
  }

  private fn again(customer: CustomerId) -> Result<integer, text> {
    InvoiceRepository.save(customer: customer, cents: 1)
  }

}
```
