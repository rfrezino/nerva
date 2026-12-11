# Layers, contracts and composition

## Layers

A file's layer is its top-level folder. Inner to outer: `domain`, `application` and `usecase` (equal rank), `infrastructure`, `delivery`, then `composition` (outside the layers) and `tests`. A file at the project root, or in any other folder, has no layer and is not constrained.

| Rule | Code |
|---|---|
| An import may point to the same layer or an inner one, never outward (`domain` imports only `domain`, `application` imports `domain` and `application`, and so on) | E0501 |
| Contracts are declared in `domain`, `application` or `usecase`; classes that `satisfies` a contract live in `infrastructure` or `delivery` | E0502 |
| `application Name { ... }` appears only under `composition/` | E0605 |
| Two modules may not import each other (directly or through others) | E0504 |
| `env_or`, `env_get`, `env_list`, `args`, `config_load`, `needs Env`, `needs Args` are for the composition root only | E0606 |

When an inner layer needs something an outer one provides, declare a contract in the inner layer and bind the implementation in `composition/` (the `suggested_fix` says so). `nerva new <path>` creates all folders plus `composition/main.nrv`.

## Usecases

A `usecase` is business logic with a name and a description, in `usecase/`: `usecase Name "what it does" { ... }` (a multi-line description uses `"""`). It has the rank of `application`, so it imports `domain`, `application` and `usecase` only.

| Rule | Code |
|---|---|
| a usecase outside `usecase/` (a usecase in `application/` is only warned, W0713; `application/` stays legal) | E0510 |
| the description is mandatory and not blank | E0511 |
| a public `run` is mandatory; other public functions are allowed | E0512 |
| no fields, no `extends`, no `satisfies`, no `protected`; never a `bind` target | E0513 |
| called only by another usecase, a composition function or a test; a plain class in a layer folder calling it is E0514 | E0514 |
| a composition function or the `start` function calls only `run` of a usecase | E0515 |
| usecases that call each other, directly or through others (recursion inside one usecase is fine) | E0518 |

`nerva check <path>` moves the file for E0510 and W0713 (importers and mirrored test included, all or nothing; see `nerva docs commands`); with `--read-only` it only names the target. Unlayered files are not constrained.

## Contracts

```text
contract InvoiceRepository {
  fn save(customer: integer, cents: integer) -> Result<integer, text>
}
class FileRepo satisfies InvoiceRepository { fn save(...) -> Result<integer, text> needs Filesystem { ... } }
```

- The class implements every operation with the same name and signature (E0603 for an unknown, missing or mismatched operation). `satisfies A, B` takes several contracts; a contract twice is E0608.
- A user of the contract declares `needs InvoiceRepository` and calls `InvoiceRepository.save(...)`. A contract needed but never bound is E0601; bound twice is E0602; bindings that need each other are E0604.
- An implementation's functions are all public: `private` or `protected` on a class that satisfies a contract is E0610.
- Classes have no fields: an implementation's state lives behind the capability it needs.

## Composition

`application Name { bind Contract to Class  start Class.fn }` is the one place that picks implementations. `nerva run <path>` starts `start`'s function (or `Main.main` when there is no `application`). Tests do not use the `application`: they `bind` inside the test.

## Example

```nrv domain/invoice.nrv
type CustomerId = integer

contract InvoiceRepository {
  fn save(customer: CustomerId, cents: integer) -> Result<integer, text>
}
```

```nrv application/invoice_service.nrv
import domain.invoice

class InvoiceService {
  fn create(customer: CustomerId, cents: integer) -> Result<integer, text> needs InvoiceRepository {
    InvoiceRepository.save(customer, cents)
  }
}
```

```nrv infrastructure/fixed_repository.nrv
import domain.invoice

class FixedRepository satisfies InvoiceRepository {
  fn save(customer: CustomerId, cents: integer) -> Result<integer, text> { Ok(cents) }
}
```

```nrv composition/app.nrv
import application.invoice_service
import domain.invoice
import infrastructure.fixed_repository

class App {
  fn main() -> Result<unit, text> needs InvoiceRepository, Console {
    let cents = InvoiceService.create(CustomerId(7), 1500)?
    print("saved: " + to_text(cents))
    Ok(())
  }
}

application Billing {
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
import domain.invoice
import infrastructure.fixed_repository

test for InvoiceService {
  test "Create saves through the bound repository" {
    bind InvoiceRepository to FixedRepository
    assert InvoiceService.create(CustomerId(1), 500) == Ok(500)
  }
}
```
