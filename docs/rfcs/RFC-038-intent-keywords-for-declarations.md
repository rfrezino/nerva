# RFC-038: Intent keywords for declarations: `usecase`, `infra`, `host`

## Status
Accepted (owner, 2026-12-11). Phases 1 to 6 and E0519 are built (`usecase`, placement in `nerva check`, `infra`, `composition`, `domain` merged into `usecase/`, `host`), and the transitional forms are removed (2026-12-11): the old folder names are E0614 and every example, package and service lives in `usecase/`, `infra/`, `host/`; `application Name {` is a parse error; a text server handler is E0613 (RFC-039); host purity is transitive through effect propagation (D4); descriptions print by value. The rest (the later list in Phases, 7) is design only. Amends RFC-037 D1 and D5 (see Supersedes). Builds on RFC-005 (layers), RFC-006 (composition), RFC-028 and RFC-035 (member visibility, classes), RFC-029 (reference table, `rename`) and RFC-030 (formatter). Counts were measured read-only on 2026-12-11 at commit 523df89.

Owner decisions of 2026-12-11, taken as given: (1) the business keyword is `usecase`, plus `infra` and `host Name`; the name after `host` is free, like a class name (there is no kind and no registry); a host has one entry, `run`, and composition says `start Name`; (2) the `domain` layer is merged into the business layer; (3) the keyword is the source of truth for the layer, the folder must match, and the formatter never moves files; (4) `class` stays as the neutral kind for unlayered programs; (5) who may call a `usecase` is fixed (D4).

## Summary
Today every declaration of behaviour is `class`, and the layer comes only from the folder. The checker can say "this file is in `infrastructure/`" but a reader of the declaration cannot, and no rule can depend on what a declaration *is*. This RFC adds three declaration keywords that state intent, so the checker, formatter, `nerva review` and the other tools apply a different rule set per kind:

| Keyword | Meaning | Layer folder |
|---|---|---|
| `usecase Name "description" { ... }` | all business logic: pure rules and orchestration | `usecase/` (see D2) |
| `infra Name satisfies Contract { ... }` | plumbing that satisfies a contract | `infra/` |
| `host Name { ... }` | an entry point (an API, a CLI, a job; the name says which) | `host/` |
| `class Name { ... }` | neutral: unlayered programs, composition code, tests | anywhere unlayered, `composition/` |

`type` and `contract` stay as they are. The per-kind rules table (D3) is the core of the RFC. Calls are constrained by kind (D4): a `usecase` is called by a `host`, the composition start function, another `usecase` and tests; a `host` or composition function calls only a `usecase`; an `infra` is reached only through its contract.

## Supersedes
| Earlier text | Effect |
|---|---|
| RFC-037 D1 and E0503 ("domain is pure") | Amended. There is no `domain` layer after the merge (D2), so there is no function in a layer that must be pure. Purity is observable instead: a `usecase` function with no `needs` is pure, and `nerva review` shows it so. E0503 is not built. |
| RFC-037 D5 ("exactly one public function, named `run`", E0507 to E0509) | Amended. A usecase has a mandatory `run` and may have other public functions (D3); the description may be single-line or triple-quoted (kept); folder and caller rules are D2 and D4. E0507 to E0509 are not used by this RFC and stay retired if D5 is replaced. |
| RFC-037 D2, D3, D4 (E0505, E0506) | Kept as written; this RFC widens the reach of E0505 to every caller of an `infra` and says which kinds the callers are (D4). |
| RFC-005 "layers `domain`, `application`, ..." | The `domain` layer is merged into the business layer (D2). |
| RFC-006 `application Name { bind ... start ... }` | The keyword is renamed `composition` (D6). The semantics are unchanged. |
| `docs/agent/layers.md` rule "Contracts are declared in `domain` or `application`" and E0502 text | Rewritten in the phase that merges the layers. |

## Motivation
Customer impact first. The customers are the reviewer of agent-written code and the agent itself.

- **Reviewer.** RFC-037 wants `nerva review` to say "read this in full, skim that". Today it can only derive that from the folder and from `needs`, which is a guess: 79 of 136 application functions declare no `needs` at all (RFC-037 Migration), so a business case and a helper look the same. A keyword is the one thing a reader sees in the first word of a declaration.
- **Agent.** One generic `class` means one set of rules, so the compiler cannot give a sharp error. "Plumbing may not call plumbing" and "a delivery handler may call only business cases" are different rules for different things, and they need different things to attach to.
- **Intent as data.** A usecase description is a string in the AST, so `explain`, `graph`, `review` and the reference table can show intent next to the change. A comment is not visible to a tool and is not owned by the formatter or `rename`.

Measured state of the tree (examples, packages, services, non-test, 129 `.nrv` files; RFC-037 Migration for method):

| Layer folder | Files | Classes | Satisfy a contract |
|---|---|---|---|
| `domain/` | 17 | 0 (types and contracts only) | n/a |
| `application/` | 18 | 18 | 0 |
| `infrastructure/` | 20 | 20 | 18 (2 do not: `MysqlConnection`, `PgConnection`) |
| `delivery/` | 0 | 0 | n/a |
| `composition/` | 8 | 8 | 0 |
| unlayered (`coreutils` 60, `shared_log` 4, `hello` 1, `words` 1) | 66 | all `class` | n/a |

Five files declare an `application` composition root block. The tree has no `delivery` code yet, so `host` has no existing user to migrate and no evidence of what its kinds need; that is why it is a slot (D5).

## Design

### D1. Surface syntax
```text
usecase CreateInvoice "Creates an invoice for a customer; an amount of zero or less is rejected" {
  fn run(customer: CustomerId, cents: integer) -> Result<integer, text> needs InvoiceRepository { ... }
}

infra FileInvoiceRepository satisfies InvoiceRepository {
  fn save(customer: CustomerId, cents: integer) -> Result<integer, text> needs Filesystem { ... }
}

host Api InvoiceApi {
  fn create(...) -> ... { CreateInvoice.run(...) }
}
```
- `usecase`, `infra` and `host` are **contextual keywords**, recognised only at the first token of a top-level item (like `private` and `readonly`, RFC-028 and RFC-035), not added to `KEYWORDS` in `nerva-parser/src/parse.rs`. Reason, measured: `host` is already an identifier in the tree (`fn host()` in `examples/items_api/domain/db_config.nrv` and `infrastructure/app_db_config.nrv`, `PgConfig.host()` in `services/registry`, a parameter `host: text` in three `registry_items/packages/mysql` files; 9 non-test files in all). Reserving it would break all of them, because `KEYWORDS` makes an identifier E0001. A top level has no expressions, so the first token of an item is unambiguous.
- `usecase` takes a string literal between the name and `{` (single-line `"..."` or triple-quoted `"""..."""`). The lexer already accepts `"""` as raw multi-line text without escapes or indentation removal (`nerva-lexer/src/lib.rs:116-137`), so the description needs no lexer change. Normalising a multi-line description (drop the first newline, remove the common indentation) is done when a tool *displays* it, in one helper, so the stored text is what the author wrote.
- `host` takes the declaration name, free like any class name (D5). `infra` takes `satisfies` like a class.
- A declaration keyword is part of the declaration's identity: changing `class X` into `usecase X` is an edit the author makes, never something a tool does silently.

### D2. The keyword is the source of truth for the layer
The mapping is fixed by the keyword. The folder must agree:

| Keyword | Required folder | Other declarations allowed in that folder |
|---|---|---|
| `usecase` | `usecase/` | `type`, `contract`, `class` (transitional, D7) |
| `infra` | `infra/` | `class` (transitional) |
| `host` | `host/` | `class` (transitional) |
| `class` | no layer folder, `composition/`, or transitional | any |

- **Mismatch is an error** (E0510): a `usecase` outside `usecase/`, an `infra` outside `infra/`, a `host` outside `host/`. Without `--read-only`, `nerva check` fixes it by moving the file (D8); with `--read-only` the diagnostic names the symbol and the target, for example "`usecase CreateInvoice` belongs in `usecase/`, this file is `infra/invoice.nrv`: run `nerva check` to move it to `usecase/invoice.nrv`". One file is one folder, so a file with kinds that belong to two folders is E0510 on the minority declaration, with the fix "split the file".
- **`nerva check` moves the file (owner decision, 2026-12-11; reverses the earlier "never moves").** Format, lint and placement are one pass whose job is to leave the code ready to ship, so `nerva format` and `nerva move` are not separate commands (D8). A move changes the module path (`domain.invoice` to `application.invoice`), so the same pass rewrites every importer and every mirrored test path (ADR 0005) in the same atomic write, and refuses when it cannot.
- **Merging `domain` into the business layer.** After the merge there is one business layer holding `usecase`, `type` and `contract`. This RFC keeps the folder name `application/` for it, because the folder is already what 18 files and every importer spell. The `domain/` folder (17 files, all types and contracts) stays legal until the merge phase (Phases, 5); after it, a `domain/` file is E0510 with the fix of moving the file (D8), and E0501 and E0502 drop the `domain` rank. Whether the folder should instead be renamed to match the keyword (`usecase/`, `infra/`, `host/`) is Unresolved: it would make keyword and folder one word, at the price of a rename of every module path in the tree.
- **Folder names (owner decision, 2026-12-11): the folders take the keyword's name**: `usecase/`, `infra/`, `host/`; `application/`, `infrastructure/`, `delivery/` and `domain/` are the old names. A file in an old folder is error E0614, whose fix names the new folder; `nerva check` does not move it (a one-time `git mv` plus import edits migrated this repository). The business layer's folder is `usecase/` for types and contracts too. (Superseded 2026-12-11: a transitional stage accepted the old names with W0713 and moved files.)
- **Contracts and types** carry no behaviour, so they have no keyword rule: they live in `usecase/` (E0502's "domain or application" becomes "usecase"), and an `infra`'s contract is declared there.

### D3. Rules per kind
"May call" lists what a function of that kind may call; "called by" lists who may call it. Calls to builtins that need no capability, constructors of `type`s and records, and the kind's own functions are always allowed and not repeated. Rows marked (new) are new checks; the rest restate existing checks so the table is the one place to read.

| | `usecase` | `infra` | `host` | `class` (neutral) |
|---|---|---|---|---|
| Folder | `usecase/` (new, E0510) | `infra/` (new, E0510) | `host/` (new, E0510) | unlayered, `composition/`; transitional elsewhere |
| Description | mandatory string, non-empty (E0511) | optional string (owner decision) | optional string (owner decision) | none |
| Fields | none (E0513): a procedure, state lives behind a contract (ADR 0002, RFC-035 D8) | none (E0513): `bind` selects classes with no fields (RFC-035 D8) | none (E0513) | yes (RFC-035) |
| `extends` | no (E0513) | no (E0513) | no (E0513) | yes (RFC-035) |
| `satisfies` | no (E0513): not a replaceable part | required, at least one contract (E0516, new) | no (E0513) | yes (existing; in a layered folder see D7) |
| `needs` | contracts and standard capabilities; raw capabilities open (RFC-037 D2, RFC-032) | capabilities and contracts (never another `infra`, E0506) | contracts and capabilities, plus `Env` and `Args`: a host is where process input arrives (D5) | any |
| Public functions | `run` is mandatory (E0512), others allowed (D3.1) | exactly the contract operations (existing E0603); **private helper functions are allowed** (owner decision; E0610 is relaxed for `infra`, not for a `class` that satisfies) | `run` is mandatory (E0517), plus private helpers (D5) | any |
| `private` / `protected` | `private` yes; `protected` no (no `extends`, E0513) | `private` yes (helpers); `protected` no | `private` yes; `protected` no | yes |
| May call | other `usecase` (public functions), contract operations it `needs`, own private functions | capabilities it `needs`, contract operations it `needs`, own functions | a `usecase`'s `run` only (E0515); not an `infra` (E0505) | whatever its layer allows; no kind rule on an unlayered file |
| Called by | `host`, composition functions, other `usecase`, tests (E0514 for anything else) | nobody directly (E0505 for any non-test caller); reached by `needs` and `bind` | composition `start`, tests | any, subject to the callee's row |
| `bind` target | never (E0513 via E0603-style check) | yes | no | yes (existing) |
| Tests (`test for X`) | yes | yes | yes | yes |

Tests are exempt from the caller rules in every column, as RFC-037 leaves them.

A plain `class` in `usecase/`, `infra/` or `host/` is legal only as a pure helper: no fields and no function with `needs`. Anything else warns W0711 (D9). A pure helper may live in any folder; by convention put it beside its callers, usually `usecase/`. D4 applies this rule to calls.

### D3.1 `run` and the other public functions of a usecase
Decision: `run` is the **single entry**; it is mandatory, public, and the only function a `host` or composition function may call. Other public functions are allowed and are callable by other usecases and by tests only.

Why not "every public function is an entry": a reader looking for "what does this business case do" wants one name to find, and `nerva review`, `explain` and the graph want one stable edge from a host to a usecase. Why not "only `run` is public" (RFC-037 D5): the owner wants several functions, and one use case calling another needs something callable that is not the entry of a caller. So the usecase API has two audiences: the outside (`run`) and sibling usecases (the other publics). `private` stays for functions no other declaration may call. This is a decision with a real open question (Unresolved): whether a usecase that is *only* shared logic, with no entry for any host, should be allowed to omit `run`; the default here is no, because such logic is better as a function another usecase calls from its own `run`, and E0512 keeps every business case listable by its entry.

### D4. Who may call what
Rules keyed on the caller's kind and the callee's kind. A "caller" is the function containing the call expression (`Class.fn(...)`, `obj.fn(...)`, a function named as an argument of `map`, `filter`, `all`, `any`, `fold`; the reference table already records these as `call`, `fn_ref` and `needs`).

| Callee | Allowed callers | Error otherwise |
|---|---|---|
| `usecase` public function | `host`, a function in `composition/`, the function named by `start`, another `usecase`, tests | E0514, fix "call it from a host or from another usecase" |
| `usecase` function other than `run` | another `usecase`, tests; **not** `host` or composition | E0515 |
| `infra` function | tests only; everyone else reaches it through `needs Contract` and `bind` | E0505 (RFC-037, widened) |
| `host` function | `start`, tests | E0514 |
| `class` function in a layered folder (transitional) | per the file's layer | existing E0501 and E0505 |

A `host` or composition function may call only: a `usecase`'s `run`, its own private helpers, builtins that need no capability (parsing and formatting input), and constructors of types. It may not declare a `needs` of an `infra` (it cannot name one) and may not call a plain `class` function that declares `needs` (E0515). This is transitive without a separate walk (decided 2026-12-11): effects propagate, so a plain function that reaches a function with `needs`, directly, through other plain functions or through a function reference, must declare those `needs` itself (E0301), and the host's call to it is then E0515. A chain such as `Http.run -> Fmt.line -> Clocked.stamp` (`needs Clock`) is therefore E0301 at `Fmt.line` or E0515 at the host (cases `host_transitive_needs_e0301`, `host_transitive_declared_e0515`). A usecase's `run` is the stop point: the usecase owns its needs. Composition's `bind Contract to Impl` is not a call and stays legal (RFC-037 D3). `start` may name a `host` entry function, a composition function, or a `usecase`'s `run` (Unresolved, how a host is started).

Unlayered files are unconstrained, as today: a `class` in a file with no layer is never the subject of E0514 and E0515. The rule keys on the **caller's** file layer and kind.

### D5. `host Name` and how it starts
`host` is the keyword and the name after it is free text, chosen like a class or function name (`host Http`, `host Cli`, `host NightlyJob`). There is no kind, no registry of kinds, and nothing for the toolchain to look up: the name is a symbol like any other, so `rename` edits it.

**How a host starts (owner decision, 2026-12-11):** composition **starts the host by name**: `start Http` calls the host's `run`, the same single entry a `usecase` has (D3.1). A host decides for itself how it runs (serve until stopped, run once, loop), by what it does in `run`. Several ways of running one app are several hosts over the same use cases, and `start` picks one. A read of env, args or config added to a host is listed by `nerva review` under NEEDS A HUMAN.

```text
host Http "Public invoice API" {
  fn run() -> unit needs Net { ... CreateInvoice.run(...) ... }
}

composition Billing {
  bind InvoiceRepository to FileInvoiceRepository
  start Http
}
```
- A `host` has a mandatory public `run` (E0517) and any number of private helpers; it has no other public function. The description is optional.
- `start` accepts a host name (it calls `run`) or, during the transition, `Class.fn` for a plain class. Naming a non-host with the bare form, or `Host.other`, is E0515.
- A host calls only a `usecase`'s `run` (E0515), never an `infra` (E0505) and never another host. It may `need` contracts and capabilities.
- **Decision (2026-12-11, assistant, owner not consulted): a host may need `Env` and `Args`.** A host is the one place process input arrives. A contract implementation cannot live in composition (E0502), an infra cannot read `Env` (E0606), and `start Host` passes no arguments, so without this a host has no way to be configured. Usecases still get values as ordinary parameters, so the layering of business code is unchanged. E0606 now means "outside a host and the composition root". A host still cannot call a plain class that needs `Env` (E0515).
- A composition has exactly one `start`; a second is E0611 (the first is kept).
- Because the name is free, the checker cannot tell an "Api" host from a "Cli" host and does not try; the capabilities a host `needs` already say what it does.

### D6. Name collision with the composition root
`application Name { bind ... start ... }` collides in three ways with the new vocabulary: the word `application` is also the business layer's folder (`application/`), a reader meets `application` the keyword and `application/` the folder in one file, and "application layer" and "application root" mean different things.

Proposal: rename the keyword to **`composition`**, matching the folder `composition/` where it already must live (E0605) and the glossary term "Composition root":

```text
composition Billing {
  bind InvoiceRepository to FixedRepository
  start App.main
}
```
- `application Name {` is a parse error (E0001) whose message names `composition`. (Superseded 2026-12-11: a transitional stage parsed both spellings with a warning.)
- Affected: five files that declare a root; the reference key `app:Name`, the graph node `app:Name`, `explain` kind `application`, E0605 and E0607 wording, `AppDecl` (renaming the Rust type is optional), `docs/agent/layers.md`, `GLOSSARY.md`, RFC-006 and RFC-025 text. `test for Billing` keeps working (the target is looked up by name).
- This rename is independent of the other keywords and can ship alone (Phases, 4).

### D7. `class` stays neutral
`class` is not removed here (owner decision 4). It remains the declaration of unlayered programs (66 of 129 measured files), of `composition/` code and of `tests`.
- In a layered folder a plain `class` stays legal. Warning W0711 (built) fires for a plain `class` with fields or a function with `needs` in `usecase/`, `infra/` or `host/`; a class with neither is a pure helper and stays silent. Promoting it to an error needs the migration of examples, packages and services, which this RFC deliberately does not plan.
- `class X satisfies C` in a layered folder keeps meaning a class implementation until it is rewritten as `infra`.

### D8. Placement in `nerva check`
There is no `nerva move` and no separate `nerva format`: `nerva check <path>` is the one "make it ready to ship" command. It parses, type-checks, lints, formats (RFC-030) and now places each file in the folder its keyword names (D2).
```text
nerva check .                 # fixes layout and placement, then checks
nerva check . --read-only     # writes nothing; E0901 and E0510 stay errors (CI)
nerva check . --dry-run       # prints the moves and edits it would make
```
- **Imports are fixed with the move.** A move changes a module path, so it is a refactoring over the reference table (RFC-029): one edit per `import` site and per mirrored test file (`tests/<old path>` to `tests/<new path>`, ADR 0005), applied together with the move.
- **Correctness is checked before anything is written.** The moves and edits are applied in memory, then the whole project is re-parsed, lowered and run through every check (types, effects, layers, contracts, the keyword rules). If any error appears, or any file changed on disk since it was read, nothing is written and the original errors are reported. Otherwise all files are written atomically and restored on failure (`rename`'s protocol).
- **Refusals (nothing moves, E0510 remains):** a file whose declarations need two destinations (the fix is "split the file"); a target path that already exists; a package or prelude file; a move whose result fails a check.
- **Folder is derived from the keyword, never the reverse.** `check` moves files, never rewrites a keyword to match a folder. A file that holds no layered keyword is not moved.
- `--watch` implies `--read-only` and never moves a file.
- Needs one addition to the reference table: a use kind `import` recorded at the position of each `import` path (RFC-029 lists none today).
- `nerva format` is removed as a command; `check` already ran the same formatter. `rename` keeps its own protocol and reformats the files it edits.

### D9. Diagnostics
Continues E05xx. RFC-037 holds E0503 to E0509; this RFC uses E0510 and above, and widens E0505 and E0506 without redefining them.

| Code | Situation | Fix |
|---|---|---|
| E0510 | the keyword does not match the folder (`usecase` outside `usecase/`, `infra` outside `infra/`, `host` outside `host/`) | `nerva check` moves the file (D8); `--read-only` names the target folder |
| E0511 | a `usecase` without a description, or an empty one | add the description string after the name |
| E0512 | a `usecase` without a public function `run` | add `fn run(...)`, or make the logic a function of another usecase |
| E0513 | a `usecase`, `infra` or `host` declares a field, `extends`, a forbidden `satisfies`, `protected`, or is a `bind` target where not allowed | state lives behind a contract; compose instead of extending |
| E0514 | a function calls a `usecase` or `host` from a kind not allowed by D4 | call it from a host, a composition function or another usecase |
| E0515 | a `host` or composition function calls anything but a usecase `run`, a pure builtin or a type constructor; or a host calls a usecase function other than `run` | go through a usecase's `run` |
| E0516 | an `infra` that satisfies no contract | declare a contract in `usecase/` and add `satisfies` |
| E0517 | a `host` without a public `run`, or with another public function | add `run`; make the others private |
| E0518 | two `usecase`s call each other, directly or through others (a cycle between different use cases; recursion inside one function or one use case stays legal) | extract the shared part into a third `usecase`, or pass the result in |
| E0519 | a package exports a `usecase` or a `host` (only `infra`, `contract` and `type` are exportable) | export a `contract` and an `infra` that satisfies it |
| W0711 | a plain `class` with fields or a function with `needs` inside `usecase/`, `infra/` or `host/` | use `usecase`, `infra` or `host`, or remove the needs and fields so it is a pure helper |
| E0614 | a file in `application/`, `infrastructure/`, `delivery/` or `domain/` (the old folder names) | move the file to `usecase/`, `infra/` or `host/` and fix its imports; `nerva check` does not move it |

E0505 and E0506 keep RFC-037's wording and numbering. All new codes carry `symbol` and `suggested_fix`, as E0501 does.

### D10. Tool surface
- **AST.** `ClassDecl` (`nerva-parser/src/ast.rs`) gains `kind: DeclKind` (`class`, `usecase`, `infra`, `host`), `description: Option<String>`, each skipped when default. `Item::Class` stays the one item, so `lower`, the visitor, the graph, rename and the interpreter keep their class paths: a usecase is a class with a kind. `AST_VERSION` goes 13 to 14 (RFC-028 set the precedent: 10 added `private`). The interpreter ignores the kind: run time is unchanged.
- **IR.** `ir.rs` adds `"decl_kind"` and `"description"` per class (additive, so `IR_VERSION` stays 1, as `visibility` did).
- **Formatter** (`nerva-fmt/src/printer/items.rs`, class arm at line 83). Prints the keyword, the description by value (no newline: `"..."`; a newline: the `"""` block, lines one level under the declaration and the closing `"""` at its indentation, whatever the source form; decided 2026-12-11), and `composition`. The member order of RFC-035 applies to every kind and `shape` compares the kind and description through the same function, so the "layout only" check cannot hide a keyword change. `run` is not given a special position (Unresolved). The formatter never moves a file.
- **Checker.** One lookup of the declaring file's layer (`layer_of`, already used by E0501) per declaration for E0510; shape checks (E0511 to E0513, E0516) are one scan of the declaration header and its function headers; E0514, E0515 and E0505 are one lookup per resolved call in a table of class name to kind the checker already builds for classes. No new pass over bodies.
- **Reference table** (`refs.rs`). Keys stay `class:Name` so `rename` keeps working unchanged and one name space covers all kinds (E0103). The declaration record gains `decl_kind`; `explain --refs` prints it. A new use kind `import` is added only for the placement pass (D8).
- **`nerva explain`.** `explain <symbol>` adds `decl_kind` and `description` to the JSON and a line to text. `nerva explain` on a layer folder still lists classes and now lists usecases first.
- **`nerva graph`.** Nodes stay strings (`class:Name`, `fn:Class.fn`). The graph JSON gains optional `kinds` (map of class node to kind, omitted when every class is plain) and `descriptions` (map, omitted when empty), the same additive pattern as `private` and `protected`.
- **`nerva review` (RFC-037 D6).** Classification stops guessing: a `usecase` is shown in full with its description, an `infra` is collapsed to one line, a `host` is collapsed to one line, a `class` is shown by the layer rule. A changed description is printed as its own line, since it is the reviewer's statement of intent. "A usecase function with no `needs`" is shown as pure.
- **`nerva docs`.** The embedded pages (`docs/agent/*.md`) are the only docs surface of the toolchain: `layers.md` gets the D3 table in short form and the new codes; `syntax.md` the three declarations; `errors.md` the codes. It does not list a project's use cases; that is `explain` and `graph`. Byte budgets and valid examples hold (`nerva-cli/tests/docs.rs`).
- **Both modes.** Every rule is compile time. `nerva run` and a built binary run the same checked program; verify with both (RFC-000 decision 27). The placement pass and `review` are tools, not part of a binary.

## Examples
```text
// usecase/create_invoice.nrv
import application.invoice

usecase CreateInvoice """
  Creates an invoice for a customer.
  An amount of zero or less is rejected.
""" {
  fn run(customer: CustomerId, cents: integer) -> Result<integer, text> needs InvoiceRepository {
    if cents <= 0 { Err("amount must be positive") } else { InvoiceRepository.save(customer, cents) }
  }
}

usecase CancelInvoice "Cancels an unpaid invoice" {
  fn run(id: integer) -> Result<unit, text> needs InvoiceRepository { ... }
  fn is_cancellable(id: integer) -> bool needs InvoiceRepository { ... }   // other usecases and tests only
}

usecase Refund "Refunds a paid invoice" {
  fn run(id: integer) -> Result<unit, text> needs InvoiceRepository {
    if CancelInvoice.is_cancellable(id) { CancelInvoice.run(id) } else { ... }  // usecase to usecase: allowed
  }
}
```
```text
// infra/file_invoice_repository.nrv
infra FileInvoiceRepository satisfies InvoiceRepository {
  fn save(customer: CustomerId, cents: integer) -> Result<integer, text> needs Filesystem { ... }
}
// host/invoice_api.nrv
host Api InvoiceApi {
  fn create(...) -> ... { CreateInvoice.run(...) }                  // ok
  fn raw(...) -> ... { FileInvoiceRepository.save(...) }            // E0505
  fn peek(id: integer) -> bool { CancelInvoice.is_cancellable(id) } // E0515: not `run`
}
// infra/misplaced.nrv
usecase Foo "x" { fn run() -> unit { } }   // E0510: usecase belongs in usecase/; fix: nerva check moves it
```

## Alternatives considered
- **Doing nothing.** The tree already obeys the cheap rules and RFC-037 can ship with a convention (a business case is a public application function that needs a contract). Cost: zero. Rejected as the end state for the reason RFC-037 already gives: the kind is invisible, and no tool can attach a different rule or a description to a declaration it cannot name. It is the fallback if the keywords prove too heavy, and RFC-037 `review` can still ship on layers alone.
- **Staged rollout of the keywords** (one keyword per release). Adopted as the Phases, with `usecase` first because it carries the description and the review benefit; `infra` and `host` follow. The cost of staging is that for several releases the tree has a mixed vocabulary: `usecase` beside plain classes in `infrastructure/`.
- **Keep `class` and add annotations** (`@usecase class X`). The language has no annotation syntax and RFC-022 favours few forms; an annotation can be omitted or mistyped, while a keyword is parsed in a fixed place and shows in the formatter, AST and graph for free. Rejected.
- **A modifier on class** (`usecase class X`). Two words where one is enough, and `class` still reads as the real kind. Rejected.
- **The folder alone decides** (no keyword). It is the present state; it cannot carry a description and a file could be moved by an editor into another layer with the declaration keeping its old meaning. Rejected; the keyword wins and the folder must agree.
- **Reserved keywords instead of contextual.** Simpler to parse; breaks `fn host()` and `host: text` in 9 files of the tree and any user program that names a parameter `host`. Rejected.
- **A formatter that moves files to the keyword's folder.** One command fewer, but a silent change of module paths and importers. Rejected by the owner (decision 3).
- **Warnings first, errors later** for E0510 and the caller rules. A warning is read by agents and ignored (RFC-009). The new rules only fire on the new keywords, so the first violation is by construction in new code; errors are the default.
- **Folder names equal to keywords** (`usecase/`, `infra/`, `host/`). See Unresolved; it removes the keyword/folder table but renames every module path.

## Agent impact
More choice per declaration: an agent writing a new declaration picks one of `usecase`, `infra`, `host` or `class` where it used to write `class`. The cost is one decision and, for a `usecase`, one description string (tokens). The gain is sharper errors: a violation names the kind, the code and the exact fix, and `nerva check` applies it, instead of an import error whose cause is a wrong folder. The decision is mostly mechanical (`satisfies` means `infra`, a `Kind` means `host`, business logic means `usecase`), and the folder the file is in tells the agent which keyword it needs; `nerva new` and `nerva docs layers` repeat the table. Whether the extra choice costs more retries than the sharper errors save is **not measured**: after phase 1, run the benchmark (`benchmark/`) and `nerva-loop` on a layered task and compare check cycles and tokens with a class-only baseline, and keep the answer in this RFC's Acceptance criteria. Description writing is the likeliest cost, and it is only mandatory for `usecase`.

`docs/agent/layers.md` gets the D3 table, `syntax.md` the declarations, `errors.md` the codes, in the same change as each phase (CLAUDE.md, RFC-017). The core page stays small.

## Security and performance
No run-time effect and not a security boundary: a `host` can still reach an `infra` through a string handler (`http_serve` names, RFC-029) that the checker does not see, as RFC-037 notes. The placement pass writes only inside the project directory after a clean re-check and never touches package files, like `rename`. Checker cost is described in D10: a table lookup per call and a scan of declaration headers; no new pass over bodies. AST grows by three skipped-when-default fields.

## Counts that the design touches
Examples, packages and services were migrated with phases 4 and 5 for the `composition` rename and the `domain` merge only (the `application/` and `infrastructure/` plain classes stay). The counts below are the design-time measurement. For reference only, at 523df89: 17 `domain/` files (types and contracts, merged by phase 5), 18 `application/` classes (candidates for `usecase`), 20 `infrastructure/` classes (18 satisfy a contract and are candidates for `infra`; 2 satisfy none and would be E0516), 8 `composition/` classes (stay `class`), 0 `delivery/` files, 66 unlayered files (stay `class`), 5 files with a composition root block (D6 rename), 9 files using `host` as an identifier (why the keyword is contextual).

## Phases
1. **`usecase`, alone.** Contextual keyword, AST kind and description, `AST_VERSION` 14, parser, formatter, checker E0510 (for `usecase` only), E0511 to E0513, E0514 and E0515 for calls into a `usecase`, explain/graph/refs/IR show kind and description, `docs/agent`, `.okf`, conformance `architecture/usecase_*`, both modes. `domain/`, `class`, `application` keyword and every example are untouched, so the tree still checks; `class` in `application/` stays legal.
2. **Placement in `nerva check`** (D8) (built): the `import` use kind, moving files with their importers and mirrored tests, the all-or-nothing re-check, removal of `nerva format`, docs, conformance. Needed before the folder rename.
3. **`infra`** (built): keyword, E0510 for it, E0516, E0513, E0505 and E0506. Deviations as built: E0505 and E0506 replace the existing E0101 at a direct call, so a test still gets E0101 (no mechanism lets a test call an implementation); E0506 is the call form only (no import check); an infra's private helper lowers to a plain function, so an infra with a helper has both a `class:` and an `impl:` reference key; the graph keys an infra by `impl:Name`; the description is optional.
4. **Composition keyword rename** (D6) (built): the parser accepts only `composition` (`application` is E0001 and no longer reserved); `AppDecl` is not renamed; the IR `"kind": "application"` and the reference key `app:Name` are unchanged; `explain` reports the kind `composition`. `AST_VERSION` 17.
5. **Merge `domain` into the business layer** (built): one business rank for `domain`, `application` and `usecase`; E0502 text; `nerva new`. Deviations as built: the old folder names are E0614 (end state, 2026-12-11; a transitional W0713 and the move of types-only files were removed); package-module imports in consumers were rewritten by a scoped `sed`, because placement records `module:` sites only for own modules; conformance cases about the domain rank were repurposed (now `usecase_imports_infra` and `usecase_imports_usecase_ok`).
6. **`host Name`** (built): the keyword, the mandatory `run` (E0517), host caller rules (E0514, E0515), E0513, and `start <Host>` (calls `Host.run`; `AppDecl::start_fn`). Deviations as built: a bare `start` of a non-host is E0515; a host calling a plain class function that declares `needs` is E0515 (transitive through effect propagation, D4); a host calling a host is E0514; the formatter puts `run` first in a host as in a usecase; E0502 is skipped for a host (E0513 names its `satisfies`);  the `nerva new` folder list is not built (W0711 is built, see D7).
   - **E0519 (built, after phase 6)**: the package model has no export list (a package is a directory of files, all visible), so the smallest reading is used: a `usecase` or `host` declared in any file a package ships is E0519, in the package itself (`nerva check` of a project whose `nerva.toml` has `[package]`, `tests/` excluded) and in a consumer (any external package file). `nerva check` of `registry_items/packages/mysql` and `registry_items/packages/postgres` is unchanged. Deviations: no per-symbol export surface (a `class` or a plain file is not checked); a project is a package if `[package]` exists, as `nerva package` assumes.
7. Later, not planned here: `review` uses the kinds (RFC-037 phases 4 and 5 can start after phase 1), and any move of `class` to an error.

RFC-037 phases map as: its phase 1 (E0505, E0506) is phase 3 here; its phase 3 (`usecase`) is replaced by phase 1 here; its triple-quote phase is already satisfied by the raw lexer form.

## Acceptance criteria
- Each kind accepts a valid declaration in its folder and gives its code for each row of D3, in conformance `architecture/usecase_*`, `architecture/infra_*`, `architecture/host_*`.
- `nerva check` moves a misplaced file and fixes every importer and mirrored test path; the project checks clean afterwards and a second run writes nothing; `--read-only` and `--watch` move nothing; `--dry-run` equals the edits applied; a refused or failing move writes nothing.
- A `usecase` description appears in `explain`, `graph` (`descriptions`) and `review`; a changed description is reported.
- `host` stays a legal identifier outside a top-level item start (`fn host()` and `host: text` still check).
- Round trip: `nerva check` rewrites `application Name {` to `composition Name {` and a second run writes nothing.
- The same results under `nerva run` and a built binary for a program using each kind (compile-time only).
- `rename` of a usecase, class or function behaves as for a class (keys unchanged); the formatter is idempotent over each kind.
- `docs.rs` budgets and example validity hold; every existing example still passes `nerva check --read-only` after phase 1.
- Measured after phase 1: a layered agent task with `usecase` against a class-only baseline, check cycles and tokens (see Agent impact).

## Unresolved
- **Decided by the owner (2026-12-11):** folders are renamed to `usecase/`, `infra/`, `host/` (D2); `run` is mandatory in every use case and is the only way a host or composition function enters one (D3.1); a `host` and an `infra` may carry an optional description (D3); `run` is written first in a `usecase` by the formatter (a small exception to the RFC-035 alphabetical order within the public group); composition calls the host (D5); `infra` may have private helpers (D3); a cycle between use cases is an error (E0518); packages export `infra`, `contract` and `type` only, because a use case is implementation and not an interface (E0519).
- **Raw capabilities in a usecase** (RFC-037 D2, RFC-032).

## Dogfooding findings

Source: `examples/billing/GAPS.md` (rows 1 to 4), `examples/items_api/GAPS.md` (1 to 6) and `examples/rosedb/GAPS.md` (26 to 33), from the conversion of 2026-12-11. Rows already closed (rosedb 25 and 34, billing 4, which is a success note) are left out. **F1 to F4 are decided by the owner (2026-12-11, see each Result line); F5 and F6 are applied; F7 stays a proposal.** "Affected" says whether every layered project meets the problem or only a few, counted over the 11 projects of this repository.

### F1. Mandatory `run` for a class with several actions
- **Problem.** A class with several actions has no single entry, so each action became its own usecase and file with a `run` (rosedb 27, 33; items_api 6; billing 3), and the split was done by script.
- **Option A.** Keep `run` mandatory (D3.1) and add tooling for the split (`nerva check --split`, or `rename` that moves one function into a new usecase file with its test). **Option B.** Let a usecase mark any public function as an entry a host may call (`entry fn put(...)`), `run` staying the default for `start`.
- **Recommendation: A.** The rule exists so that a business case has one name and one edge for `review`, `explain` and the graph; B reopens that. The cost seen is a one-off migration cost, and new code starts one-usecase-per-action. Build tooling only if more migrations are planned.
- **Affected.** Only projects that migrate an existing multi-action class (3 of 11 here); new code is not affected.
- **Result (2026-12-11, decided by the owner).** A: `run` stays mandatory on `usecase` and `host`, so a business case has one name and one edge. A split into a "tool" marker and an "entry" marker is revisited only if the mandatory `run` hurts.

### F2. A home for shared helpers, pure functions and constants
- **Problem.** A function used by sibling usecases, a constant set or a pure algorithm has no kind: it is made public on an arbitrary owner, left as a plain `class` that `nerva check` never moves, or turned into a usecase only so others may call it (rosedb 28, 29; items_api 4 for an infra helper).
- **Option A.** No new kind: state that a plain `class` with no `needs` and no fields is the legal home of shared pure code in any layer folder, callable by usecases, and exempt from the planned W0711; an `infra` helper that satisfies nothing becomes a contract the infra `needs`. **Option B.** A new keyword (`lib` or `pure`) or an `internal` visibility between private and public.
- **Recommendation: A.** It adds no keyword, and E0514 and E0515 already let a usecase call a plain class. What is missing is only the statement and the W0711 exemption, which the RFC leaves for later (Phases, 7). Revisit B only if A leaves classes that W0711 would still flag.
- **Affected.** Every project with shared logic (rosedb, items_api; billing has none).
- **Result (2026-12-11, decided by the owner).** A: no keyword. A plain `class` with no fields and no function with `needs` is the legal home of shared pure code, and W0711 (built) warns on any other plain `class` in `usecase/`, `infra/` or `host/`. After the folder migration of 2026-12-11 the satisfying classes became `infra` and registry `Api` became a usecase; the four plain helpers with `needs` that remained became a contract of the same name in `usecase/` plus an `infra` implementation: `MysqlConnection` / `LibMysqlConnection` (items_api), `PgConnection` / `LibPgConnection` (registry), `MysqlRows` / `ClientMysqlRows` (package mysql), `PostgresRows` / `ClientPostgresRows` (package postgres). Call text is unchanged; consumers of the two packages now `bind MysqlRows to ClientMysqlRows` / `bind PostgresRows to ClientPostgresRows`. W0711 is now zero on the examples, the packages and services/registry.

### F3. The same `needs` list repeated up to the root
- **Problem.** A host, a composition function and the usecase it calls all list the same contracts, although the caller never names them (billing 2; items_api 5; rosedb 30).
- **Option A.** Infer the contract part of `needs` for a host and a composition function from the usecases they call (capabilities stay explicit). **Option B.** Keep the list explicit and have `nerva check` report the missing entries with an exact fix, or add them.
- **Recommendation: A, for hosts and composition functions only, contracts only.** These are wiring and name nothing by themselves, and capabilities (RFC-001) stay written where they are used. Never infer in a usecase: there `needs` is the statement of what the case depends on. If the owner wants effects always visible, take B.
- **Affected.** Every layered project that has a host (all three converted ones).
- **Result (2026-12-11, decided by the owner).** The contract `needs` of hosts and composition functions stays explicit, with no inference (the RFC's option B by letter, without its reporting tooling, which is not built): an explicit list shows what a PR touches.

### F4. A usecase description for a technical or pass-through function
- **Problem.** A mandatory description restates the code for a one-line delegation or a technical function such as a CRC (billing 1; items_api 3; rosedb 31).
- **Option A.** Make the description optional when the usecase has no contract in `needs` (pure). **Option B.** Keep it mandatory and remove the cause: technical functions go to a plain helper class (F2), and a pass-through usecase is a sign that a business rule is missing from it.
- **Recommendation: B.** After F2 the technical functions are not usecases. The pass-through cases (billing, items_api) all have a contract in `needs`, so A would not reach them. Take the rule to the usecase (billing 1 names it), or say in the description who enforces it, as items_api did.
- **Affected.** Few: the technical cases are rosedb; the pass-through cases are billing and items_api.
- **Result (2026-12-11, decided by the owner).** The description stays mandatory and non-empty. The owner called this "option A"; by substance it is this RFC's option B (keep it mandatory, remove the cause). Pass-through cases have a contract, so an optional description would not reach them; technical functions move to pure helper classes (F2).

### F5. A public function that exists only for a test, and thin hosts
- **Problem.** rosedb 32 says helpers of `RunDemo` are public because a private function is untestable, and that `host Demo` only forwards to `RunDemo.run`.
- **Option A.** Do nothing on visibility; first check the premise. **Option B.** Let `start` or a composition function call a usecase's `run` directly when the host would only forward.
- **Result (2026-12-11, applied).** The premise held: rosedb's `RunDemo` test already targeted `RunDemo`, so its helpers and ten more test-only functions (`Batch`, `ReadKey`, `WriteKey`) became private with 88 tests unchanged; `host Demo` stays as the forwarder, because `start` must name a host (D5). rosedb GAPS 32 is closed.
- **Recommendation: A, then drop the forwarder by hand.** On a scratch project (2026-12-11, installed `nerva`) a `test for Show` test called `Show.label`, a `private fn` of the same usecase, and passed; the doc comment on `FnDecl.visibility` says the same (RFC-028). So the helpers can be made private if the test targets their own usecase; the owner should confirm whether rosedb's tests target another class. B breaks the "start calls a host" rule (D5); not recommended for a one-line host.
- **Affected.** Few (rosedb only).

### F6. Handlers named by text escape the host
- **Problem.** `http_serve` and `tcp_serve` take the handler as text (`"Server.handle"`), so routing lives in a usecase or in `composition/`, the checker draws no edge from the host, and the import is W0706 (items_api 2; rosedb 26).
- **Option A.** Accept a function value, `tcp_serve(port, Server.handle, 0)`, so the compiler sees the edge and the handler can stay a host function. **Option B.** Let a host have a second public function that is registered as a handler (an exception to E0517).
- **Recommendation: A.** B loosens D3 ("`run` is the only public function") for one use, and the handler would still be named by text. A needs a function-value type or a constrained form checked at the call, so it is an RFC of its own.
- **Result (applied by RFC-039).** Option A, narrow form: `Class.fn` without parentheses as the handler argument of `tcp_serve` and `http_serve` only; a text literal handler is error E0613 (the earlier warning was removed, 2026-12-11). See `RFC-039-server-handler-function-references.md`.
- **Affected.** Few by count (2 of 11) but it is every server written in Nerva.

### F7. Load configuration before the host starts, with one `start`
- **Problem.** items_api 1: `Api.run` reads a config that must be loaded first, and `start` names one entry, so a `class Main` in `composition/` stayed.
- **Option A.** No syntax: since a host may need `Env` and `Args` (decided 2026-12-11, commit 6c927b9) and `config_load` is allowed in a host (E0606), the host loads the config at the top of its own `run`. **Option B.** An `init` step in the composition, or several ordered starts.
- **Result (2026-12-11, applied, corrected).** Option A works on items_api (`composition` is `start Api`, 12 tests pass, the config error shows before any migration in `nerva run` and in a built binary), with two corrections to the premise: a host cannot call `ConfigSources.from_file` or `from_env` (plain class functions that `need` a capability, E0515), so `Api` repeats the five lines of `from_file` and calls `env_list()` directly; and the schema lives in the host as a private function, so the config tests moved to `test for Api`. items_api GAPS 1 is closed. Not run: the real MySQL and HTTP path (no database).
- **Recommendation: A.** B adds composition syntax for what a host can now do.
- **Affected.** Projects that configure before serving (items_api, rosedb).

### F8. A usecase that speaks HTTP, and a usecase with many public functions
- **Problem.** The services/registry `Api` usecase was 300 lines of path routing and status mapping with no business rule, because `http_serve` accepted only a usecase's `run` as the handler: the usecase became the API provider, which is a host's job. A usecase also grew public helpers (`Total.add`) that other code called, so one usecase held several functionalities.
- **Decision (2026-12-18, owner).** HTTP belongs to the host, and a usecase is one functionality. Error E0624: a usecase function takes or returns `HttpResponse`, or declares `needs HttpReply`. Error E0625: a usecase has a public function other than `run`. Error E0623: `http_serve` and `tcp_serve` are called only from a `host` (layered files and `composition/`; `infra` still calls other servers with `HttpClient`). An HTTP handler is now one of the host's own private functions, `http_serve(port, Server.handle, 0)`, which routes the request to a usecase's `run` and gives the result a status; a `tcp_serve` handler may still be a usecase's `run`.
- **Affected.** Every project that served from a usecase: services/registry, the blueprint `simple_api_backend_pg`, `examples/items_api`, `examples/website_blueprint`, the service template and ten conformance cases.

