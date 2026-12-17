# Example: billing application (illustrative)

A walk-through of the intended design. Syntax is illustrative and exceeds what the prototype parses.

```
// domain layer
type CustomerId = integer
type InvoiceId = integer
type Invoice { id: InvoiceId, customer: CustomerId, total: Money }   // Money: the application's own type

contract InvoiceRepository@1 {
  fn save(invoice: Invoice) -> Result<unit, RepositoryError>
  fn find(id: InvoiceId) -> Result<Option<Invoice>, RepositoryError>
}

// application layer
class InvoiceService {
  fn create_invoice(c: CustomerId, total: Money) -> Result<InvoiceId, InvoiceError> needs InvoiceRepository {
    let invoice = new_invoice(c, total)
    InvoiceRepository.save(invoice)?
    Ok(invoice.id)
  }
}

// infrastructure layer
class PostgresInvoiceRepository satisfies InvoiceRepository@1 { ... }

// composition root
composition Billing {
  bind InvoiceRepository to PostgresInvoiceRepository
  start HttpServer.run
}

// test
test "Create invoice persists" {
  bind InvoiceRepository to InMemoryInvoiceRepository
  assert create_invoice(CustomerId(1), Money(100, USD)) is Ok
}
```

Which RFC covers what: types (RFC-004), errors (RFC-010), `needs` and contracts (RFC-001, RFC-002), layers (RFC-005), composition (RFC-006), the test (RFC-007), change impact (RFC-008).

A change to `Invoice` reports the affected modules and a recommended test set with its confidence (RFC-008), and checks layers (RFC-005), types (RFC-004), formatting and structural limits (RFC-023) in one pass.
