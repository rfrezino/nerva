# Layers, contracts and composition

## Layers

A file's layer is its top-level folder. Inner to outer: `usecase` (the old `domain` and `application` folders have its rank), `infra` (the old `infrastructure` has its rank), `host` (the old `delivery` has its rank), then `composition` (outside the layers) and `tests`. A file at the project root, or in any other folder, has no layer and is not constrained.

| Rule | Code |
|---|---|
| An import may point to the same layer or an inner one, never outward (`usecase` imports only `usecase`, `infra` imports `usecase` and `infra`, and so on) | E0501 |
| Contracts are declared in `usecase`; classes that `satisfies` a contract live in `infra`, `infrastructure` or `delivery` (a `host` satisfies none: E0513) | E0502 |
| `composition Name { ... }` appears only under `composition/` | E0605 |
| Two modules may not import each other (directly or through others) | E0504 |
| `env_or`, `env_get`, `env_list`, `args`, `config_load`, `needs Env`, `needs Args` are for a `host` (the process entry point) and the composition root only: usecase, infra and plain layered classes get E0606, the host passes values on as parameters | E0606 |

When an inner layer needs something an outer one provides, declare a contract in the inner layer and bind the implementation in `composition/` (the `suggested_fix` says so). `nerva new <path>` creates all folders plus `composition/main.nrv`.

## Usecases

A `usecase` is business logic with a name and a description, in `usecase/`: `usecase Name "what it does" { ... }` (a multi-line description uses `"""`). It imports `usecase` only (and the old `domain`, `application`). Types, enums and contracts live in `usecase/` too: a file in `domain/` or `application/` that holds only those (no class of any kind) is W0713 and `nerva check` moves it to `usecase/`; a file with a plain `class` stays where it is.

A plain `class` in `usecase/`, `infra/` or `host/` is legal only as a pure helper: no fields and no function with `needs`; it may sit in any folder, beside its callers. Any other plain class there is W0711: make it a `usecase`, `infra` or `host`, or remove the needs and fields.

| Rule | Code |
|---|---|
| a usecase outside `usecase/` (a usecase in `application/` is only warned, W0713) | E0510 |
| the description is mandatory and not blank | E0511 |
| a public `run` is mandatory; other public functions are allowed | E0512 |
| no fields, no `extends`, no `satisfies`, no `protected`; never a `bind` target | E0513 |
| called only by another usecase, a composition function or a test; a plain class in a layer folder calling it is E0514 | E0514 |
| a composition function, the `start` function or a host calls only `run` of a usecase | E0515 |
| usecases that call each other, directly or through others (recursion inside one usecase is fine) | E0518 |
| a package declares a `usecase` or a `host`: packages export `infra`, `contract` and `type` only | E0519 |

`nerva check <path>` moves the file for E0510 and W0713 (importers and mirrored test included, all or nothing; see `nerva docs commands`); with `--read-only` it only names the target. Unlayered files are not constrained.

`nerva review` routes by kind: a `usecase` and the types, records, contracts and plain classes of `usecase/`, `domain/`, `application/` (or an unknown folder) are read in full; an `infra`, a `host`, a composition and plain classes of `infra/`, `host/`, `composition/` collapse to one line unless their signature, `needs` or `bind` changed (see `nerva docs commands`).

## Infra

An `infra` is plumbing that implements a contract, in `infra/`: `infra Name ["what it does"] satisfies Contract[, Contract] { ... }`. The description is optional. It has the rank of `infrastructure`. The contract lives in `usecase/`; callers reach the infra through `needs` and `bind`.

| Rule | Code |
|---|---|
| an infra outside `infra/` (one in `infrastructure/` is only warned, W0713; `infrastructure/` stays legal) | E0510 |
| no field, no `extends`, no `protected` function | E0513 |
| it satisfies at least one contract | E0516 |
| called directly (`Name.op(...)`) from anything but itself: use the contract | E0505 |
| called directly from another infra | E0506 |

Private functions are allowed as helpers (`Name.helper()` from its own operations); public ones are the contract operations. A plain `class ... satisfies` in `infrastructure/` is unchanged. `nerva check <path>` moves the file for E0510 and W0713 like a usecase.

```nrv usecase/time_source.nrv
contract TimeSource {
  fn now() -> integer
}
```

```nrv infra/fixed_time.nrv
import usecase.time_source

infra FixedTime "A clock that never moves" satisfies TimeSource {
  fn now() -> integer { FixedTime.base() + 1 }

  private fn base() -> integer { 100 }
}
```

## Host

A `host` is an entry point, in `host/`: `host Name ["what it does"] { fn run() ... }`. It has the rank of `delivery`. `run` is its only public function; other functions are `private` helpers. It reads input and calls a usecase's `run` (a server handler is named the same way: `tcp_serve(port, Usecase.run, 0)`); it declares the capabilities it needs (`needs Console`, and `Env`/`Args` for its own configuration, the only layer besides composition that may read them), holds no logic of its own, and is started by `start Name` in the composition, which runs `Name.run`. A composition has one `start` (a second is E0611).

| Rule | Code |
|---|---|
| a host outside `host/` (one in `delivery/` is only warned, W0713; a plain class in `delivery/` is unchanged) | E0510 |
| no field, no `extends`, no `satisfies`, no `protected` function | E0513 |
| called from anything but `start`, a composition function or a test (another host, a usecase, a plain class) | E0514 |
| calls only a usecase's `run`, and no plain class function that declares `needs`; `start` names a host or `Class.fn`, never another name, and a host only through `run` | E0515 |
| no public `run`, or another public function | E0517 |
| calls an infra directly: use its contract | E0505 |

`nerva check <path>` moves the file for E0510 and W0713 like a usecase.

```nrv usecase/total.nrv
usecase Total "Adds two numbers" {
  fn run(a: integer, b: integer) -> integer { a + b }
}
```

```nrv host/cli.nrv
import usecase.total

host Cli "Prints a total" {
  fn run() needs Console { print(to_text(Total.run(20, 22))) }
}
```

```nrv composition/cli_app.nrv
import host.cli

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
- A user of the contract declares `needs InvoiceRepository` and calls `InvoiceRepository.save(...)`. A contract needed but never bound is E0601; bound twice is E0602; bindings that need each other are E0604.
- An implementation's functions are all public: `private` or `protected` on a class that satisfies a contract is E0610 (an `infra` may have private helpers).
- Classes have no fields (E0707; E0513 for an `infra`): an implementation's state lives behind the capability it needs.

## Composition

`composition Name { bind Contract to Class  start Host }` (or `start Class.fn`) is the one place that picks implementations (`application` is the old spelling: W0712, `nerva check` rewrites it). `nerva run <path>` starts `start`'s function (`start Host` runs `Host.run`) (with no `start`, the one `main` function; two or more is E0612). Tests do not use the `composition`: they `bind` inside the test.

## Example

```nrv usecase/invoice.nrv
type CustomerId = integer

contract InvoiceRepository {
  fn save(customer: CustomerId, cents: integer) -> Result<integer, text>
}
```

```nrv application/invoice_service.nrv
import usecase.invoice

class InvoiceService {
  fn create(customer: CustomerId, cents: integer) -> Result<integer, text> needs InvoiceRepository {
    InvoiceRepository.save(customer, cents)
  }
}
```

```nrv infrastructure/fixed_repository.nrv
import usecase.invoice

class FixedRepository satisfies InvoiceRepository {
  fn save(customer: CustomerId, cents: integer) -> Result<integer, text> { Ok(cents) }
}
```

```nrv composition/app.nrv
import application.invoice_service
import usecase.invoice
import infrastructure.fixed_repository

class App {
  fn main() -> Result<unit, text> needs InvoiceRepository, Console {
    let cents = InvoiceService.create(CustomerId(7), 1500)?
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

```nrv tests/application/invoice_service.nrv
import application.invoice_service
import usecase.invoice
import infrastructure.fixed_repository

test for InvoiceService {
  test "Create saves through the bound repository" {
    bind InvoiceRepository to FixedRepository
    assert InvoiceService.create(CustomerId(1), 500) == Ok(500)
  }
}
```
