# RFC-037: Enforced separation of business logic from plumbing, and `nerva review`

## Status
Note (RFC-038): RFC-038 amends D1 (no `domain` layer after the merge, so E0503 is not built) and D5 (a usecase has a mandatory `run` and may have other public functions; folder and caller rules move to RFC-038).

Accepted (owner, 2026-12-11). D6 (`nerva review`, phases 4 and 5) is built; D3 to D5 are built in the RFC-038 vocabulary (`usecase`, `infra`, `host`; E0505, E0506, E0510 to E0518), with the end state of 2026-12-11: the old folder names `domain/`, `application/`, `infrastructure/` and `delivery/` are E0614, `application Name {` is a parse error, and a text server handler is E0613. Folder names in D1 to D5 below are those of the time; RFC-038 D2 gives the folders (`usecase/`, `infra/`, `host/`). Raw capabilities in a usecase (D2) stays Unresolved. Builds on RFC-005 (layers), RFC-006 (composition), RFC-008 (graph and impact), RFC-028 (visibility) and RFC-029 (reference table). Counts in Migration were measured read-only on 2026-12-11 at commit 523df89.

## Summary
Today the layers constrain **imports** only (E0501 outward, E0502 contract placement). They do not say what a layer may *contain* or *call*, so "business logic here, plumbing there" is a convention. This RFC makes it enforceable with four rules and one command:

1. `domain` is pure: no function declares `needs` (new E0503).
2. `application` classes are the business cases and the only place that sequences work; they reach infrastructure only through contracts (already true for imports by E0501; this RFC states it as the contract of the layer and leaves raw capabilities as an open question).
3. `delivery` and `composition` functions may not call an `infrastructure` class directly (new E0505). Composition still binds: its `import` of an infrastructure module and `bind Contract to Class` stay legal.
4. One `infrastructure` class may not use another `infrastructure` class (new E0506), so shared plumbing is a contract, not a class reached sideways.

Explicit, not a convention (owner decision, 2026-12-11): a **business case** is declared with its own keyword, `usecase`, which is allowed only under `application/`, carries a mandatory human description and exposes exactly one entry function, `run`. A reviewer sees that a declaration is business logic from its first word, the way `contract` and `test` already say what they are. Plumbing stays `class`.

`nerva review <base-commit>` classifies each changed function by layer and prints what a human must read (domain and application, in full) before what they can skim (infrastructure, delivery, composition, one line each), and flags what still needs a person: a contract signature changed, a new `needs`, a new `bind`.

## Motivation
Customer impact first. The customer of this RFC is the reviewer of agent-written code (and whoever pays for that review). An agent that adds a feature touches a mix of rules and plumbing; a reviewer reads the whole diff to find the rules. Review time grows with plumbing the reviewer does not need to judge, and a rule hidden inside plumbing (an `if` in a repository class) is the one that escapes review.

Evidence from the tree (measured, see Migration): domain code is already pure (0 `needs`, 0 functions in 7 layered projects), no delivery or composition function calls an infrastructure class (0 sites), and `application` cannot import infrastructure. The architecture is followed in practice but not stated or checked beyond imports, so the first violation will be silent. Two places already leak: `MysqlItemStore` calls the class `MysqlConnection` 14 times and `PostgresRegistryStore` calls `PgConnection` 67 times, both classes with no contract (examples/items_api, services/registry).

RFC-005 listed "which declaration kinds each layer may hold" as part of a profile but built only the import direction. This RFC builds the rest for Onion.

## Design

### D1. Domain is pure (E0503)
Any function in a `domain` module that declares `needs` is E0503, fix: "move the effect to an application function or a contract in domain". Contract operations never carry `needs` today and stay that way. Cost: one check per function of a domain file.

### D2. Application is where work is sequenced
No new syntax and no new code. The rule is documented as the layer's meaning: an `application` class function sequences calls (to domain functions, to other application functions, to contract operations); everything else is pure helpers (`needs` nothing) or business cases. A function in `delivery` or `composition` that sequences several application or contract calls is not an error in phase 1 (8 sites today, all in `composition`, mostly demo drivers); `nerva review` shows it in full (D6) because it is business logic outside `application`.

### D3. Delivery and composition do not call infrastructure (E0505)
A call `Class.fn(...)` inside a `delivery` or `composition` function where `Class` is declared in `infrastructure` is E0505, fix: "declare a contract in the application layer and call it". Importing an infrastructure module from `composition` and `bind Contract to Class` remain legal (12 binding imports exist). The rule keys on the call expression, not the import; keying on imports would break every composition root. The reference table (RFC-029) already records `call` and `bind` kinds of use, so the two are told apart without new parsing.

### D4. No infrastructure-to-infrastructure use (E0506)
A call from an `infrastructure` class to another `infrastructure` class, or an `import` of another `infrastructure` module, is E0506. Fix: put the shared behaviour behind a contract declared in `application` (or `domain`) and `needs` it. Tests are not affected. A class may still call itself.

### D5. The `usecase` declaration
```text
usecase CreateInvoice "Creates an invoice for a customer; an amount of zero or less is rejected" {
  fn run(customer: CustomerId, cents: integer) -> Result<integer, text> needs InvoiceRepository {
    if cents <= 0 { Err("amount must be positive") } else { InvoiceRepository.save(customer, cents) }
  }
}
```
A business case can be long, so the description is normally a triple-quoted string (D5.1; owner decision, 2026-12-11); a single-line `"..."` stays valid for a short one:
```text
usecase CancelInvoice """
  Cancels an unpaid invoice.
  A paid invoice is refused; the customer is told why.
""" { ... }
```
Rules:
- A `usecase` appears only in a file under `application/` (new E0507). Name is `UpperCamel`, one per name, in the same namespace as classes; it is called like a class function: `CreateInvoice.run(customer, cents)`.
- The description is mandatory, a non-empty string literal (new E0508). It is data, not a comment: `nerva review`, `nerva explain`, `nerva graph`, the references table and `nerva docs`-style listings show it, so a reviewer reads the intent next to the change.
- Exactly one public function, named `run` (E0508 otherwise). Private helper functions are allowed (RFC-028), so one use case can be split without exposing more than one entry. No fields, no `extends`, no `satisfies`, never `bind`-ed and not a contract (E0509): a use case is a procedure, not a replaceable part.
- Its `needs` may name contracts and standard capabilities; whether raw capabilities (`Clock`, `Filesystem`) are allowed is the open question D2 already carries.
- Tests use it as any class: `test for CreateInvoice { ... }`; the description is not a test name.
- A plain `class` in `application/` stays legal (shared helpers, services used by several use cases). The check "delivery and composition call a use case, not a helper class" is Unresolved, not part of phase 2.

Why a keyword and not the earlier convention (a public application function that needs a contract): the convention was derivable but invisible; 79 of 136 application functions in the tree declare no `needs` at all, so a reader could not tell a business case from a helper without running a query. The keyword costs syntax, a formatter rule, AST and IR changes (AST_VERSION bump), but it is the one thing in the language that says "this is business logic, read it in full", and `nerva review` stops guessing.

### D5.1 Triple-quoted strings
`"""` starts a string that runs over several lines until the next `"""`. Leading blank line and the common indentation are removed, so the text reads as written. It is a general string literal (usable anywhere a text is), and it lands before `usecase` because the lexer rejects a newline inside `"` today (E0002). Rules: the text starts after the opening `"""` (a newline right after it is dropped), ends at the next `"""`, and an unterminated one is E0002 at the opening line. A `"""` cannot appear inside; there is no escape beyond the existing ones. The formatter prints by value: a description without a newline is `"..."`, with one it is the `"""` block re-indented to the declaration.

### D6. `nerva review <path> <base-commit>`
`nerva review <path> <base-commit> [--format=json]`. `<path>` is a project folder inside a git repository (the repository root or a subfolder). The head is the working tree; the base is rebuilt from `git show <base>:<file>`. Each declaration is a unit keyed by name (`Class.fn`, `Class`, a top-level function, `type`, `record`, a contract, a composition); its extent is from its line (and the `//` lines right above) to the line before the next sibling. A unit is changed when its text differs, `moved` when the text is equal in another file (identity by name, which `nerva check` placement preserves), `added` or `removed` otherwise. RFC-008 keeps "the changed set is an input" so analysis stays independent of version control; `review` is the one command that reads git history, and `impact --changed` keeps its input form.

Output, four sections, in this order:
Text view (changed 2026-12-22; the list below still defines what goes in each set): **PRODUCT** first (one line per usecase that is `new`, `removed`, `description changed` or `behaviour changed`, plus tests added and removed), then **NEEDS REVIEW** grouped by cause with a reason per item, then **BUSINESS** and **PLUMBING** one line per unit. The text view shows no source; JSON keeps `before` and `after`.

1. **BUSINESS (read in full).** Changed `usecase` units, and types, records, contracts and plain classes in `usecase/` or in a root or unknown folder (that widens, never narrows). Each entry: layer, kind, the description of a usecase, the change (`added`, `removed`, `body changed`, `moved`, `moved and changed`), the before and after source, and the tests `impact` selects. A usecase function with no `needs` is marked `pure` (RFC-038 D10).
2. **PLUMBING (one line each).** `infra`, `host`, a composition, and plain classes in `infra/`, `host/`, `composition/`. The line is one of `body changed, contract signature unchanged`, `added`, `removed`, `moved: <from> -> <to>`, or `changed, see NEEDS REVIEW` when a signature, `needs` or contract membership changed.
3. **NEEDS REVIEW** (always printed, `none` when empty): a contract operation signature changed; a contract gained or lost an operation; an existing function gained a `needs`, or a new public usecase function needs something its usecase did not (a new usecase or a new private function is a normal addition); a plumbing function gained a read of `env_or`, `env_get`, `env_list`, `args` or `config_load` (what the program reads at start, RFC-038 D5); a `bind` added, changed or removed in a composition; a usecase description added, changed or removed; a `start` target changed; a usecase `run` signature changed; a plumbing unit whose public signature or contract membership changed; a layer-rule diagnostic in the head (`E0501`, `E0502`, `E0505`, `E0506`, `E0510` to `E0519`, `E0614`, `W0711`; `E0504`, an import cycle, is not a layer rule). A line names the symbol and why.
4. **A closing line**: `confidence: <c>  business: N  plumbing: N  needs review: N  tests changed: N`. Test files are not listed. `confidence` is the `impact` confidence over every changed unit (`complete`, `incomplete`); `conservative` is reserved (RFC-008 never produces it today). A change `impact` cannot place (a type, a record) widens to every test, never narrows.

Exit code 0 when the head and the base check; 2 on usage (no path, no base, a single file, not a git repository, an unknown revision); 1 when the head or the base does not check. A head that does not check prints its diagnostics and no report. `review` never writes (no formatter, no placement) and runs no base code. `--format=json` carries `{business, plumbing, needs_review, summary}` with stable keys; text is the default.

If the base does not check, the command says so, business changes still print (a source comparison needs no checked base), every plumbing change reads `base does not check, treated as needs review` and is listed under NEEDS REVIEW, and the exit code is 1. A base file that does not parse contributes no units, so its declarations show as `added`.

Known limits: the base text is compared as written, not formatted, so a body change that is only formatting can show; a function renamed inside a file shows as removed plus added; there is no line diff inside a unit (the before block then the after block).

### Diagnostics
| Code | Situation | Fix |
|---|---|---|
| E0503 | a `domain` function declares `needs` | move the effect to application or a contract |
| E0505 | `delivery` or `composition` function calls an `infrastructure` class | declare a contract in application and call that |
| E0506 | an `infrastructure` class calls or imports another `infrastructure` class or module | share behaviour through a contract |
| E0507 | a `usecase` outside `application/` | move it under `application/`, or write a `class` |
| E0508 | a `usecase` without a description, without exactly one public `run`, or with an empty description | add the description string, name the entry `run`, make helpers `private` |
| E0509 | a `usecase` with fields, `extends`, `satisfies`, a `bind`, or used as a contract | keep it a procedure; shared state lives behind a contract |

E0504 stays "import cycle"; E0510 and above stay free. All three carry `symbol` and `suggested_fix`, as E0501 does.

### Checker cost
E0503 is one scan of function headers per domain file. E0505 and E0506 are one lookup per resolved `Class.fn` call from a table the checker already builds (class to module to layer); `layer_of` is a string prefix test already used by E0501. No new pass over bodies and no new global structure. `review` costs one extra check of the base revision and one graph build; it runs on demand, never inside `check`, `run` or `build`.

### Both modes
All four rules are compile-time. `nerva run` and a built binary run the same checked program; nothing changes at run time. `review` is a separate command and is not part of the binary.

## Examples
```
nerva review . 523df89
```
```text
BUSINESS (read in full)
  function InvoiceService.create  body changed  [usecase]  usecase/invoice_service.nrv
    before:
        InvoiceRepository.save(customer, cents)
    after:
        let total = InvoiceRules.with_tax(cents)
        InvoiceRepository.save(customer, total)
    tests: tests/usecase/invoice.nrv::creates an invoice
PLUMBING (one line each)
  function FileInvoiceRepository.save  infra/file_repository.nrv: body changed, contract signature unchanged
NEEDS REVIEW
  InvoiceService.create  usecase/invoice_service.nrv: gained needs Clock
  Billing  composition/app.nrv: bind added: Clock to FixedClock
confidence: complete  business: 1  plumbing: 1  needs review: 2  tests changed: 0
```
```text
class Repo { fn rows() -> integer needs Filesystem { ... } }     // domain/repo.nrv    E0503
class App  { fn main() -> unit { FileInvoiceRepository.stored() } } // composition/app.nrv E0505
```

## Alternatives considered
- **Do nothing.** Zero cost and zero risk, and the tree already complies on the cheap rules (D1, D3). Rejected as the end state because compliance today is by habit: the first agent that reaches for a connection class from a delivery handler is accepted silently, and `review` has no layer facts to collapse by. Doing nothing is the baseline the Migration counts are measured against; if the owner prefers it, D6 can still ship alone because it needs only the layer of a file.
- **Warnings first.** Ship D1, D3 and D4 as W07xx (RFC-023) for a release, flip to errors later. Pro: no flag day. Con: only errors fail a build, so agents see the warning and keep going (RFC-009), and the counts below are 0 for D1 and D3 and 2 projects for D4, which a flag day costs little. Kept as the fallback for D4 only (see Unresolved).
- **Convention only (the earlier draft):** a business case is a public application function that needs a contract. No syntax, derivable from the graph. Rejected by the owner for being invisible: a reader cannot see it, and 79 of 136 application functions have no `needs`. Kept as the fallback if the keyword proves too heavy.
- **A `usecase` with several public functions.** Closer to a service class, but then a use case is just a class again and the entry point is no longer one name to find. One `run` keeps the shape uniform.
- **Description as a comment.** Not data: a tool cannot show it, and the formatter and `rename` do not own it.
- **Per-function layer annotations** instead of folders. Contradicts RFC-005 (a layer is a top-level folder) and RFC-000 decision 5.
- **A configurable profile** (RFC-005's declarative profile) for the rules. Right long term, but the profile format is still Unresolved in RFC-005; these rules are Onion-only until it exists.
- **Linter outside the compiler.** Not enforced on every path and not visible to `nerva check`, which agents already run.
- **Review by `git diff` plus path globs.** No function granularity, no contract-signature detection, no impact; wrong after a move or rename.

## Agent impact
Each violation is a normal diagnostic (code, location, `symbol`, `suggested_fix`), so an agent branches on it like on E0501. `docs/agent/layers.md` gains three table rows and a short "what each layer may contain" paragraph in the same change (CLAUDE.md, RFC-017); `docs/agent/commands.md` gains the `review` row. An agent can run `nerva review` on its own change before asking for review and see what a human will be asked to read. Customer impact: fewer lines for the reviewer, the same ones the agent had to get right.

## Security and performance
No run-time effect. Not a security boundary: a class can still be reached through a string handler (`http_serve` names, RFC-029) which the checker does not see, so E0505 does not cover handler strings. `review` reads the repository through `git` read-only commands and never executes the base revision's code (it only parses and checks it). Performance as in Checker cost.

## Migration
Measured read-only on 2026-12-11 (scratch script, kept out of the repository) over every non-test `.nrv` file in `examples/`, `packages/` and `services/`: 129 files, of which 63 are in layered projects and 66 are unlayered (`examples/coreutils` 60, `shared_log` 4, `hello` 1, `words` 1). Unlayered files have no layer and are never constrained, so no rule can fire there. Counts are sites that would violate each rule; "tests" folders are excluded because rules do not apply to them. Text regexes over class bodies were used, not the checker, so counts are lower-bound for calls through values and exact for `Class.fn` calls.

| Rule | Violating sites | Where |
|---|---|---|
| D1 / E0503 domain function with `needs` | 0 | no domain module in the 7 layered projects has a function or a `needs` |
| D3 / E0505 delivery or composition calls an infrastructure class | 0 | no `delivery` folder exists in the tree; 22 composition functions, none call an infrastructure class |
| D3 import form (not an error, shown for the rule's shape) | 12 imports | composition imports an infrastructure module to `bind` it: billing 1, items_api 4, native 1, rosedb 2, services/registry 4 |
| D4 / E0506 infrastructure imports infrastructure | 2 imports | `examples/items_api` `mysql_item_store` to `mysql_connection`; `services/registry` `postgres_registry_store` to `pg_connection` |
| D4 / E0506 call form | 81 call sites in 2 classes | `MysqlItemStore` calls `MysqlConnection` 14 times; `PostgresRegistryStore` calls `PgConnection` 67 times; `MysqlConnection` and `PgConnection` do not satisfy a contract |
| D2 raw capability in application (open question) | 19 functions | `examples/rosedb` 18 (`Clock` in `Store`, `Compaction`, `Batch`, `DurableStore`, `Command`), `registry_items/packages/mysql` 1 (`MysqlRows.next`, `Native`); each also needs a contract, so each is still a business case |
| D2 sequencing outside application | 8 composition functions | billing 1 (`App.main`), items_api 1, native 1, rosedb 5 (`App.script` makes 13 distinct calls); informational only, not an error in phase 1 |
| D5 business-case shape | 57 of 136 application functions declare a contract; the other 79 declare no `needs` at all | pure helpers (rosedb 57, services/registry 19, items_api 2, registry_items/packages/postgres 1) |

Reading: phase 1 (D1, D3, D4 as errors) breaks 2 projects and 2 files (`items_api`, `services/registry`), and only through D4. The fix in each is the same: declare a contract (for example `MysqlConnection` as an application contract with a `Fixed` double) and bind it, the pattern the rest of the tree already uses; or merge the connection class into the store class. Because 81 call sites are in 2 classes, the edit is two files plus a new contract per project; `nerva rename` (RFC-029) moves the call sites if a class is renamed. No example, package or service changes for D1 and D3. Docs examples (`docs/agent/*.md`) and tests are checked by `docs.rs` and conformance and must pass unchanged; conformance cases for the new codes are added, none removed.

`nerva review` needs no migration.

## Phases
1. **Rules.** E0503, E0505, E0506 as errors; layers doc, diagnostics list (RFC-009 ranges unchanged), conformance `architecture/*`; migrate the two projects above in the same change so `cargo test --workspace` and every example's `nerva check --read-only` stay green.
2. **Triple-quoted strings** (D5.1): lexer, formatter and docs; general-purpose, shipped first so `usecase` descriptions can span lines from day one.
3. **`usecase`** (D5): parser, AST_VERSION bump, formatter, checker (E0507 to E0509), graph and reference table nodes with the description, rename, `docs/agent`, `.okf`, conformance `architecture/usecase_*`, and one example (the billing example's `InvoiceService`) migrated as the reference. Descriptions are single- or triple-quoted.
4. **`nerva review`** text output over the graph, `impact` and the reference table; docs and `.okf` updated in the same change. Built.
5. **`nerva review --format=json`**, base-revision signature comparison, and the business-case view in `explain` (`explain` already shows `decl_kind` and `description`). Built.
6. Later, not planned here: forbid `delivery` and `composition` from calling a plain application class (only use cases), and rename-aware migration of existing application classes to `usecase` where they are business cases.

## Acceptance criteria
- A domain function with `needs` gives E0503; the same function in `application` passes.
- A composition or delivery function calling an infrastructure class gives E0505; the same project binds that class with `bind` and passes; the call through a contract passes.
- An infrastructure class using another gives E0506; behind a contract it passes.
- All four rules give the same result under `nerva run` and a built binary (compile-time only).
- Every example, package and service passes `nerva check --read-only` after the migration, and `nerva test` is unchanged.
- `nerva review` on a fixture history prints business changes in full before the plumbing lines, collapses an infra body-only change to the fixed sentence, and flags each of: contract signature changed, new `needs`, new `bind`, a changed usecase description. A base that does not check is reported, not crashed on (`nerva-cli/tests/review.rs`).
- `docs/agent` byte budgets and example validity hold (`nerva-cli/tests/docs.rs`).

## Unresolved
- **Decided by the owner (2026-12-11):** the entry is always `run`, and one use case may call another.
- **Who may call a use case** (see D5, open): proposed entry points and other use cases only.
- **Existing application classes.** No existing class is converted by this RFC (136 application functions today, 57 of which need a contract); which become use cases is a per-project call, helped by `nerva review`.
- **Where `run` takes `needs Console` style raw capabilities** stays tied to RFC-032 (D2).
- **Errors or warnings.** Errors match the rest of E05xx and the measured counts are small (0, 0, 2 projects). The Alternatives fallback is warnings for D4 only. Owner decides; the default here is errors.
- **Order of rules versus `review`.** `review` needs only layers and the graph, so it can ship first and is useful with zero rule changes; the rules are cheap but break 2 projects. Proposed default: rules first (phase 1) so `review` can trust its layer facts, but the owner may reverse it.
- **Raw capabilities in application.** `Clock` (RFC-032 makes standard capabilities contracts with Nerva implementations) is used directly by 18 rosedb functions. Whether "only through contracts" includes `Clock`, `Filesystem` and `Native` waits for RFC-032; this RFC does not forbid them.
- **Sequencing in composition.** Whether a composition function that makes more than one application call should be warned about (8 today).
- **Tests.** RFC-005 left which layer tests belong to open; tests are exempt here, so a test may call an infrastructure class directly.
- **What counts as a "changed function"** when a function is renamed in the same diff: not handled; it shows as removed plus added. A moved file is handled (`moved`, by name).
- **Deviations of the built `review` from the first design** (decided without the owner, 2026-12-11): (1) changed units come from comparing declaration text by name, with extents from AST positions, not from `git diff` hunks mapped through the reference table (which holds name tokens, not extents); (2) the base program is rebuilt in memory from `git ls-tree` and `git show` with the head's packages and instance table (`.nerva/deps` is untracked), and base text is not formatted; (5) the NEEDS REVIEW triggers are the list in D6, which adds the usecase description, the `start` target and the usecase `run` signature (RFC-038 D10) and fixes the layer-rule codes; (6) a new usecase, or a new private usecase function, does not flag its `needs`, and a plumbing function that gains a read of env, args or config is flagged (decided without the owner, 2026-12-11); the head's layer warnings are listed even for files the diff did not touch.
