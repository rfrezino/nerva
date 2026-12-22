# Commands

`nerva <command> <path> [flags]`. `<path>` is a project directory (the folder with the `.nrv` files and optionally `nerva.toml`) or one file. Add `--format=json` to any command for `{"schema_version": 1, "diagnostics": [...], "result": ...}`; exit code 0 means success, 1 means errors or failures, 2 means bad usage.

## The agent loop

```text
nerva check . --format=json     # fix every diagnostic (also formats files and places them)
nerva test .                    # run all tests; --test='<id>' for one
nerva run .                     # run the composition's start function, or the one `main`
```

Placement: `check` on a project folder moves a file that holds a layered keyword (`usecase`, `infra`, `host`) into its folder (`infra/greet.nrv` holding a usecase becomes `usecase/greet.nrv`; a root or unknown folder is prefixed: `misc/x.nrv` becomes `usecase/misc/x.nrv`), rewrites every `import` of it and moves its mirrored `tests/` file, then reports `moved: <from> -> <to>`. A `usecase/` file that holds no usecase (only types, records, contracts or plain classes, E0520) moves to `domain/` the same way. It writes only if the whole moved project checks clean, so a refused move changes nothing: the remaining E0510 says `not moved: <reason>` (target exists, the file is in `composition/` or `tests/`, the project has other errors, the move breaks another check, a single file). `--format=json` has `result.placement`: `dry_run`, `moves` (`from`, `to`, `symbols`), `edits` (`file`, `line`, `col`, `before`, `after`) and `refused` (`file`, `reason`). A second `check` writes nothing.

`nerva check . --watch` stays running and re-checks on every change (`--format=json` prints one JSON line per run). It is the fastest way to iterate; `--watch` never writes (it implies `--read-only`); `--watch` on any other command exits 2.

## Ask before reading

A structure question has a definite answer from the toolchain: ask it instead of reading files or grepping, and keep tokens for the work only a model can do.

| You want to know | Run |
|---|---|
| what a function does, who calls it, which tests cover it | `nerva explain . AddTodo.run` |
| every use of a symbol | `nerva explain . AddTodo.run --refs` |
| what the system does, as business cases (name, description, inputs, who uses it, tests) | `nerva usecases .`; `--format=markdown` for a document to share |
| a declaration's parameters, `needs` and result | `nerva inspect . AddTodo.run` |
| the whole call and test graph | `nerva graph .` |
| which tests a change can break | `nerva impact . --changed=AddTodo.run`, then `nerva test . --affected --changed=AddTodo.run` |
| rename a symbol everywhere | `nerva rename . AddTodo CreateTodo` (`--dry-run` first) |
| add or remove a parameter or record field; delete a function or type | `nerva add-field . Todo "due: text" --value=""`; see Changing signatures |
| what a branch changed, for a reviewer | `nerva review . <base-commit>` |

```text
$ nerva explain . AddTodo.run
AddTodo.run (function) usecase/add_todo.nrv:5:6  module usecase.add_todo
  signature: (title: Title) -> TodoId needs TodoStore
  callers: App.main, PlanDay.run
  callees:
  tests declared (1):
    tests/usecase/add_todo.nrvt::A written down todo gets an id (tests/usecase/add_todo.nrvt:6)
  tests reaching (1):
    ...
  tests covering (1):
    ...
  run: nerva test <path> --affected --changed=AddTodo.run

$ nerva impact . --changed=AddTodo.run
{
  "confidence": "complete",
  "full": 1,
  "recommended": 1,
  "scope": { ... },
  "tests": [
    "tests/usecase/add_todo.nrvt::A written down todo gets an id"
  ]
}

$ nerva usecases .
AddTodo  (usecase/add_todo.nrv)
  A person writes down something they need to do
  takes   title: Title
  gives   TodoId
  needs   TodoStore
  used by App (class), PlanDay (usecase)
  tests   (1)
    A written down todo gets an id
```

## Packages

A package is source in a folder with a `nerva.toml`. `[project] type` says what it is: `app` (no `[package]`), `solution` (a published architecture; it may carry a host, usecases, infra and a composition), or what it publishes: `contract` is an interface alone (a `contract` and its `type`s) that anyone may implement; `package` is ready-made `infra` that satisfies contracts, with the contracts and types it needs. A package or contract never declares a `usecase` or a `host` (E0519). `kind` under `[package]` is gone; a `[package]` without `[project] type` is refused. A solution also needs an `ARCHITECTURE.md` with eight `##` sections (Context, Decisions, Layers, Parts, You own / the solution owns, Extension points, Operations, Replacing a part); `package` ships it and `publish` refuses without it. A solution is published as its own kind, beside contracts and packages (`/accounts/<owner>/solutions/<name>` on the registry); `nerva fetch` and `[dependencies]` never resolve one, only `new --from` does.

```toml
[project]
type = "package"

[package]
name = "mysql"
version = "0.1.0"
description = "MySQL over libmysqlclient (FFI), with an in-memory fake for tests."
license = "MIT"
```

```text
nerva package .     # check, then write mysql-0.1.0.nrvpkg
nerva publish .     # upload to the registry (the API key from `nerva login`)
```

Publishing is done only from the CLI. Registries have names, like Cargo's: global in `~/.nerva/config.toml`, or in the app's `nerva.toml` (the project wins on the same name). Which one a command uses: `--registry=<name|url>`, then `NERVA_REGISTRY`, then `default-registry`, then `http://127.0.0.1:8080`. `NERVA_TOKEN` overrides a stored key (CI).

```text
nerva registry add acme https://registry.acme.example
nerva registry default acme
echo "$KEY" | nerva login acme    # the key never goes in an argument; it is checked, then stored (mode 0600)
```

```toml
# nerva.toml of an app
default-registry = "acme"
[registries]
acme = "https://registry.acme.example"
```

A project uses one from the registry or from a folder, then `nerva fetch .` installs it into `.nerva/deps` and writes `nerva.lock`; bind its `infra` to the contract in the composition as for any other:

```toml
[dependencies]
mysql = "owner.mysql@^0.1"
redis = { ref = "owner.redis@^2", registry = "acme" }   # a named registry; a bare string uses the default

# or, from a folder, instead of the line above
[packages]
mysql = "../../registry_items/packages/mysql"
```

## Reference

| Command | Purpose |
|---|---|
| `--help`, `-h`, `help` | the readable command list for a person (stdout, exit 0, colour only on a terminal); a call with no command prints the one-line usage on stderr and exits 2 |
| `fmt <path>` | layout and argument names only (no type, effect or layer checks, no imports, no file moves); prints `formatted: <files>` or `nothing to do` |
| `definition <path> <symbol>` | JSON `result` with the absolute `file`, `line`, `col` and `external` of the symbol's declaration, in your code, in a package or in the standard library (whose source is written to `~/.nerva/std/`); for an editor's go to definition |
| `check <path>` | parse, type, effect, layer, contract and format checks; rewrites layout into canonical form; adds a missing `import` (E0101) and removes an unused one (W0706) in own files, never an `infra`, `host` or `composition` import into a `usecase`, and prints `imports: <file>: +module -module`; renames a function with a capital letter to snake_case at every use (W0720, prints `renamed: Class.old -> Class.new`); `--read-only` writes nothing, moves nothing and fails with E0901 for unformatted files (CI); `--dry-run` writes nothing and prints the planned moves; `--dump=ast` or `--dump=ir` prints the syntax tree or lowered program |
| `test <path>` | run tests; `--test=<id,...>`, `--affected --changed=<symbol,...>`, `--category=pure\|unpure`, `--scope=unit\|integration\|acceptance`, `--coverage[=<N>]` (see `nerva docs tests`) |
| `run <path>` | interpret the program; arguments after `--` reach `args()` (needs `needs Args`) |
| `usecases <path>` | every `usecase` with its description, what it takes and gives, the contracts it needs, the usecases it calls, who calls it and the tests declared for it; `--format=markdown` or `--format=json`; read-only; for a reader who is not reading code |
| `routes <path>` | the routes of the project, read from its `RouteOps` rows (`std.route`): method, path, status, handler, description, and where each handler parameter comes from (path, token or body); `--format=json`, or `--format=openapi` for an OpenAPI 3.0 document (paths, parameters, bearer token, request body, success status; no response schemas yet); read-only |
| `explain <path> Class.fn` | signature, callers, callees, layer and the tests declared, reaching and covering it, plus the `run:` command; a class name lists its functions (a usecase, infra or host adds `decl_kind` and `description`); records, contracts, newtypes, fields and locals (`Class.fn#x`) are explained too |
| `explain <path> <symbol> --refs` | the same, then every use of the symbol as `file:line:col: kind  who` (the declaration included); with `--format=json` a `references` list |
| `rename <path> <symbol> <new> [--dry-run]` | rename a symbol at every use the compiler recorded, or refuse and write nothing; see Renaming |
| `inspect <path> <symbol>` | the declaration as JSON (parameters, `needs`, return type) |
| `graph <path>` | the call and test graph as JSON (`kinds` and `descriptions` map `class:Name` for usecases and hosts and `impl:Name` for infras) |
| `impact <path> --changed=<symbol,...>` | which tests a change reaches, as JSON |
| `review <path> <base-commit>` | what changed since a git commit, as product (one line per usecase), business (in full), plumbing (one line each) and needs review; see Review a diff |
| `build <path> --out=<file> [--transpile]` | one self-contained executable: the runtime plus the checked sources (an interpreter inside); `--transpile` is the native path (generate Rust, compile it): it first finds `cargo` (`NERVA_CARGO`, PATH, or `~/.nerva/rust/`), and with none asks before downloading Rust into `~/.nerva/rust/` (no terminal: exits 2, downloads nothing); then it generates Rust for a subset (functions, `let`/`var`, `if`, `for`, `match`, `Option`/`Result` and `?`, fieldless enums, integers, text, records, lists, `map`/`filter`/`fold`, contracts with `bind` and `start`, newtypes, generics, classes with fields, `scope`/`spawn`/`with`, `env_*`, `state_*`, `config_*`, files, stdin/stdout, random, processes, logging, the HTTP client, JSON (typed and not), the typed router, `http_serve`/`tcp_serve`, `unsafe extern`, tail calls without stack growth, `assert`; no test-only statements) and builds it with cargo; anything else exits 2 naming the construct (experimental); formats own files first like `check` (`--read-only` skips it); behaves exactly like `nerva run`; it has no CLI of its own |
| `new <path> [--service]` | create a project with the layer folders and `composition/main.nrv`; `--service` instead writes a working layered HTTP service (a hit counter) with tests and an executable `run.sh`; for a small project do not use it: make a directory with `main.nrv` at the root |
| `new <path> --from <owner.name>[@req]\|<web-url>\|<folder>` (repeatable) `[--registry=<name\|url>] [--with=<f,...>] [--without=<f,...>] [--bind=<Contract>]` | start from one or more solutions (each a capability: `--from a --from b`; a folder works without publishing, a registry web URL sets the registry); flags belong to the `--from` before them. Copies each one's files (not starters, `README.md` or a feature that is off), merges its `composition/` (`import`, `bind`, `start` only) and its `GUIDANCE.md` into `ARCHITECTURE.md`, records `[solutions]` and `[features]`, runs `fetch`, prints the slots to write; `nerva check` fails with E0622 until they are (`nerva docs solutions`) |
| `fetch <path>` | install dependencies listed in `nerva.toml` into `.nerva/deps` and write `nerva.lock` |
| `solution plugin add <name.point> <Class> [<path>]`, `solution plugin list [<path>]` | in an app with solutions: switch a class of `infra/` on for a plugin point of one solution (regenerates the dispatcher, writes its test, runs `check`, undoes everything if it fails) or list the active ones (`nerva docs solutions`) |
| `solution slots [<path>]`, `solution fill <name.slot> [<path>]` | list each slot and the class that fills it (exit 1 while one is open); write a skeleton for an unfilled usecase or contract slot, with `fills` in its header and placeholder bodies, then format and check it |
| `solution add <ref> [<path>]` | adopt one more solution into an existing app (same rules and flags as `new --from`; refuses if a file exists or a contract is already provided) |
| `solution detach <name> [<path>]` | the app stops being based on one solution: removes its `[solutions]` entry, its `[[solution]]` lock block, `.nerva/solutions/<name>/` and its block in `ARCHITECTURE.md`; its slots are no longer checked |
| `solution explain <path> [--format=json] [--write]`, `solution prompt <path>` | print or write `SOLUTION.json` (what a solution uses: parts, slots, settings, read-first files, ownership) or print the prompt for its `ARCHITECTURE.md` (`nerva docs solutions`) |
| `package <path>`, `publish <path> [--registry=<name\|url>]` | build a package; upload it to a registry (the API key comes from `login`) |
| `registry add <name> <url>`, `remove <name>`, `default <name>`, `list` | named registries kept in `~/.nerva/config.toml` |
| `login [<registry>]`, `logout [<registry>]` | store (key read from stdin) or forget an API key in `~/.nerva/credentials.toml` |
| `toolchain list`, `toolchain fetch [<version>]` | installed toolchains; download one |
| `docs [<topic>\|--list]` | this documentation; `docs std` is an index of the standard library, `docs std <name>` (for example `json`) one library in full, `docs std all` every library |
| `--version` | the toolchain version |

## Review a diff

`nerva review <path> <base-commit> [--format=json]` compares the working tree of a project inside a git repository with a commit and prints four sections in plain words, with no source (use `git diff`; `--format=json` carries `before` and `after`): PRODUCT (one line per usecase that is `new`, `removed`, `behaviour changed` or `description changed` with `from:` and `to:`; tests added and removed), NEEDS REVIEW (numbered items, each with a `why:`; a new contract is one item with the implementation bound to it, what that uses and who calls it; also a contract signature or operation changed, a read of env, args or config added to plumbing, a new `needs` on an existing function or on a new public function of an existing usecase, a `bind` or `start` changed, a usecase description or `run` signature changed, a layer-rule diagnostic), BUSINESS (changed usecases, and types, records, contracts and plain classes of `usecase/` or an unknown folder, one line each, `no test runs it` where true, then the tests `impact` selects), PLUMBING (`infra`, `host`, composition and their folders, one line each: `body changed, contract signature unchanged`, `added`, `removed`, `moved`) and a counts line with the `impact` confidence. A file moved by `check` is `moved`, not removed plus added. Exit 0 when head and base check, 1 when either does not (a base that does not check still prints; every plumbing change then needs review), 2 for usage (no base, unknown revision, not a git repository, a single file). It never writes. The base text is compared as written, not formatted.

## Renaming

`nerva rename <path> <symbol> <new>` edits exactly the places `nerva explain <path> <symbol> --refs` lists, re-checks the whole project in memory and writes only if it still passes `nerva check`; then run `nerva check <path>` (the `run:` line). `--dry-run` writes nothing and prints the same sites. `nerva rename --symbol=<symbol> --to=<new> <path>` is the same with the path last. Exit 0 renamed, 1 refused (nothing written), 2 bad usage. Never grep or edit by hand first.

`<symbol>` is `Name` (class, contract, record, newtype, implementation, composition), `Class.fn`, `Contract.op`, `Record.field`, or a parameter or local as `Class.fn#name`. `<new>` is the bare new name. Edited files are reformatted, so they stay canonical.

Refusals are diagnostics with a `fix:` and `also:` lines for the other locations:

| Code | Meaning | What to do |
|---|---|---|
| E1101 | not found, or the name matches several declarations (a local bound twice) | qualify it as `Class.fn`, or follow the close match |
| E1102 | the new name is not valid, or is already declared there | choose another name, or rename the other one first |
| E1103 | a package, prelude or foreign (`unsafe extern`) symbol | rename only your own symbols |
| E1104 | the project already fails check, a server handler that is not `Class.fn` cannot be edited, or the result would fail check | fix the errors, write the handler as `Class.fn`, or rename by hand |
| E1105 | the function overrides another | rename the root function it names |

Not renamed: modules and files, test names, comments (counted in `not_edited`), import aliases and locals inside tests. `http_serve`/`tcp_serve` handlers (`Class.fn`) are edited, since the compiler records them.

## Changing signatures

Each edits every site, re-checks in memory and writes all or nothing (`--dry-run`, `--format=json`); refusals are E1101 to E1105 with a `fix:`. Do not edit callers by hand.

| Command | What it does |
|---|---|
| `add-param <path> <Class.fn\|Contract.op> "name: Type" --value=<expr>` | adds the parameter; every caller passes `<expr>` (implementations and overrides follow) |
| `remove-param <path> <fn> <name>` | refuses while a body reads it or a dropped argument makes a call |
| `add-field <path> <Record> "name: Type" --value=<expr>` | every construction passes `<expr>`; `T(..r, ...)` copies it from `r` |
| `remove-field <path> <Record> <name>` | refuses while the field is read |
| `remove <path> <symbol>` | deletes an unused function with its `test fn` blocks, or an unused type |

`--value` is needed only when there are callers. A function passed by name (`map`, a server handler) cannot change its signature. A record decoded from text starts requiring an added field.

## Versions

A project may pin its toolchain in `nerva.toml` (`[project] nerva = "0.1.0"`); the `nerva` on the PATH is a launcher that runs the pinned version, downloading it when missing. `nerva +<version> <command>` runs one command with a specific version, including this one: `nerva +0.1.0 docs` prints that version's documentation. Interpreter and built binary must behave identically: check a language change with `nerva run` and with a binary from `nerva build`.

## Exit and output summary

- `check`: no output on success in text mode; diagnostics on stdout otherwise. Warnings do not fail.
- `test`: `PASS|FAIL <id>` lines, then `N passed, M failed`; exit 1 if any failed.
- `run`: the program's output; a runtime error prints `runtime error[<kind>]: <message>` on stderr and exits 1.
