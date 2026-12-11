# Gaps hit while converting billing to `usecase`, `infra` and `host`

Friction from the RFC-038 dogfooding of 2026-12-11 (installed `nerva`, no language change). Each row is a place where the new rules forced a contortion or had no good answer, with the smallest honest fix.

| # | Gap | Evidence (where hit) | Blocks | Workaround used | Smallest fix |
|---|---|---|---|---|---|
| 1 | Pass-through usecases need a description that restates the code | `CreateInvoice` and `CountStoredInvoices` each forward one `InvoiceRepository` call; the only rule is in the repository (the demo stores the amount as is), so the description names the delegation | the conversion | descriptions that name the delegation | allow an empty description for a delegating usecase, or move a real rule in (a zero or negative amount is not refused anywhere in this example) |
| 2 | A host declares the contract its usecases need | `host BillingCli` writes `needs InvoiceRepository, Console` and imports `usecase.invoice` for `CustomerId`, although it never names the repository; `App.main` had the same list | the conversion | repeat the list | infer a host's contract `needs` from the usecases it calls |
| 3 | Splitting a class is a file per usecase | `InvoiceService` (two functions) became `CreateInvoice` and `CountStoredInvoices` in two files (W0707); the old `composition/app.nrv` held a class and the `composition` block, and the host had to go to `host/billing_cli.nrv`, so the file was split by hand too | the conversion | two files, two imports in the host and the test | none needed |
| 4 | What worked: no env, no loop, so `start <Host>` fits | `start BillingCli` replaces `start App.main`; `nerva run` and the built binary print the same two lines; the single test calls the usecases from `test for Billing` |  |  | this is the shape the other two examples could not reach (see items_api 1 and rosedb 25) |
