# Layers, contracts and composition

## Layers

A file's layer is its top-level folder. Inner to outer: `domain`, `application`, `infrastructure`, `delivery`, then `composition` (outside the layers) and `tests`. A file at the project root, or in any other folder, has no layer and is not constrained.

| Rule | Code |
|---|---|
| An import may point to the same layer or an inner one, never outward (`domain` imports only `domain`, `application` imports `domain` and `application`, and so on) | E0501 |
| Contracts are declared in `domain` or `application`; classes that `satisfies` a contract live in `infrastructure` or `delivery` | E0502 |
| `application Name { ... }` appears only under `composition/` | E0605 |
| Two modules may not import each other (directly or through others) | E0504 |
| `env_or`, `env_get`, `env_list`, `args`, `config_load`, `needs Env`, `needs Args` are for the composition root only | E0606 |

When an inner layer needs something an outer one provides, declare a contract in the inner layer and bind the implementation in `composition/` (the `suggested_fix` says so). `nerva new <path>` creates all folders plus `composition/main.nrv`.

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
