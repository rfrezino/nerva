# Blueprints

A blueprint is a published architecture: a project that carries the host, HTTP wiring, infra and composition, and leaves *slots* for the app's own classes. `nerva.toml` says what a project is with `[project] type = "app" | "contract" | "package" | "blueprint"`. A blueprint is checked and published like a package, but it may carry a `host`, `usecase`, `infra` and a `composition` (a package may not, E0519). The app that starts from one owns every file afterwards.

## Read this first

`BLUEPRINT.json` (in the blueprint only; `nerva new` does not copy it or `ARCHITECTURE.md` into the app) says what the blueprint uses, generated from `nerva.toml`, `nerva.lock` and the code, so it cannot disagree with them. Read it in this order:

| key | what it tells you |
|-----|-------------------|
| `read_first` | the files to open, in order (`ARCHITECTURE.md` first) |
| `slots` | what you must write: `id` (what `fills` names), `kind`, `class`, `write_to`, and `operations` with signatures |
| `owns` | `app`: what you write (`domain/`, `usecase/`, their tests, a contract slot's `infra` file); `blueprint`: what you leave alone |
| `settings` | the environment settings the host reads, with defaults |
| `parts` | exact packages and contracts with resolved versions, kinds, checksums and registry |
| `provides` | the `bind` lines of the composition: contract to implementation |
| `features` | optional parts: `name`, `default`, and what each `adds` (files, binds, dependencies, plugs) |
| `plugin_points` | where more implementations of a contract plug in: `contract`, `operations`, `default`, `add_command` |

```
nerva blueprint explain <path>                # a readable layout
nerva blueprint explain <path> --format=json  # the same document as JSON
nerva blueprint explain <path> --write        # write <path>/BLUEPRINT.json
nerva blueprint prompt <path>                 # a prompt for writing ARCHITECTURE.md
nerva blueprint slots <app>                   # in an app: each slot and what fills it
nerva blueprint detach <app>                  # stop being based on the blueprint (slots no longer checked)
nerva blueprint add <slot> <app>              # a skeleton for an unfilled slot, with `fills` already written
```

## Slots and E0622

A blueprint lists its slots in `nerva.toml`. A usecase slot names a starter class; the blueprint's host calls it by name (`run`) from its `handle`, and the app writes a `usecase` class of that name in `usecase/`. A contract slot names a contract and the `infra` class the composition binds; the app writes it in `infra/`. A class slot `{ class = "Routes", file = "host/routes.nrv" }` is a plain class the blueprint ships in an editable file (a table of routes): the app keeps it, with the functions listed, and it says `class Routes fills routes`. The app's class says which slot it covers with `fills <id>` after its header (the id is the slot class in snake_case: `SitePages` is `site_pages`), so the link is in the code: `nerva explain <Class>` prints `fills blueprint slot <id>`, a `fills` naming no slot is E0626, and two classes filling one slot is E0627. `nerva check` reports E0622 until each slot is filled by a class that says `fills`, with the class and the signatures to write.

```toml nerva.toml
[project]
type = "blueprint"

[package]
name = "site"
version = "0.1.0"
owner = "acme"

[blueprint]
slots = [{ usecase = "SitePages", file = "usecase/site_pages.nrv" }]
starter = ["usecase/site_pages.nrv", "tests/usecase/site_pages.nrvt"]
```

Shared files: `[blueprint] editable = ["composition/main.nrv", "host/server.nrv"]` lists blueprint files the app is expected to edit, usually the composition, where the app adds the `bind` lines and `needs` for its own contracts (a blueprint cannot name a contract only the app knows). They are copied once and are the app's afterwards; `BLUEPRINT.json` lists them under `editable` and in `owns.app`, and `nerva new` prints them.

A service that loads configuration and serves HTTP puts both in its `host`: private `load` and `schema` functions read `config_load`, then `http_serve(port, Server.handle, 0)`; the private `handle` turns a request into a call of a usecase's `run` and the result into a status (a usecase never returns `HttpResponse`, E0624, and has one public function, E0625). A server is started only from a `host` (E0623); `infra` still calls other servers with `needs HttpClient`. Add the usecase's contracts to the host's `needs` (E0301).

The starter files let the blueprint check and test itself; they are not copied to a new project. The class an app writes for that slot:

```nrv usecase/site_pages.nrv
usecase SitePages "Renders the pages" fills site_pages {
  fn run(page: text) -> Result<text, text> { Ok("page " + page) }
}
```

## Features

A blueprint names optional parts under `[blueprint.features]`; each is a set of files, its own `[dependencies]` keys and the `bind` lines it adds to `composition/`. The blueprint itself has every feature on, so it checks and tests all of its code. `nerva new --from` keeps what is chosen: the defaults, plus `--with=a,b`, minus `--without=c`; an unknown name is exit 2 listing the valid ones. What is chosen is recorded as `[project] features`. A feature off drops its files, its binds and its dependencies, or swaps its bind for the `otherwise` class the blueprint always ships (for a contract the host still needs).

```toml
[blueprint.features]
google_auth = { default = true, description = "Sign in with Google", files = ["infra/google_auth.nrv"] }
audit_log = { description = "Print audit events", files = ["infra/console_audit_log.nrv"], binds = ["AuditLog=ConsoleAuditLog"], otherwise = ["AuditLog=NullAuditLog"] }
```

```
nerva new my-site --from acme.site --without=google_auth --with=audit_log
```

A feature is chosen when the project is made (a composition is source); there is no command to change it later. What can change while the program runs is a setting read from the environment (`settings` in `BLUEPRINT.json`).

## Plugin points

A plugin point lets the app add implementations of a contract, such as another sign-in. The blueprint declares it under `[blueprint.plugins]` with the contract and a conformance test (text with `{class}` and `{module}`; an app reads the points from its pinned copy of `BLUEPRINT.json`, not from its own manifest), and writes the contract `AuthProvider` plus a set contract `AuthProviders` in `domain/`. A plugin is a plain `class` in the app's `infra/` with the contract's functions (an `infra` is never called directly, E0505, and a package's class cannot be called from an `infra`, E0616); a generated `infra/<contract>_dispatch.nrv` routes by `provider()`. Never edit the generated file.

```nrv domain/auth_provider.nrv
type ProviderName = text

type ProviderList = text

type Token = text

type Subject = text

contract AuthProvider {
  fn provider() -> ProviderName
  fn verify(token: Token) -> Option<Subject>
}

contract AuthProviders {
  fn names() -> ProviderList
  fn verify(provider: ProviderName, token: Token) -> Option<Subject>
}
```

```nrv infra/github_auth.nrv
import domain.auth_provider

class GithubAuth {
  fn provider() -> ProviderName { ProviderName("github") }

  fn verify(token: Token) -> Option<Subject> {
    if raw(token) == "github-demo-token" {
      return Some(Subject("octo"))
    }
    None
  }
}
```

```
nerva blueprint plugin add auth GithubAuth    # in the project folder, or give its path last
nerva blueprint plugin list
```

`add` lists the class under `[project.plugins]`, regenerates the dispatcher, writes `tests/infra/github_auth.nrvt` from the conformance test, runs `nerva check` and restores everything if it fails. A set contract operation is `names()` or takes `provider` first and returns `Option<...>`.

## Using one

```
nerva new my-site --from acme.site            # the highest version; acme.site@^0.1 picks a range
nerva check my-site                           # E0622 for every slot, with the signatures
```

`nerva new` copies the blueprint's files except its starter files, writes `[project] type = "app"` and `blueprint = "acme.site@0.1.0"` with the slots still to fill (the slots are the blueprint's, not written into the app: its `BLUEPRINT.json` is kept in `.nerva/blueprint/` and pinned in `nerva.lock` `[blueprint]`, E0628 when it is missing or changed: run `nerva fetch`; removing `blueprint =` is E0628 too, `nerva blueprint detach` is the way out), copies `[dependencies]`, and writes `nerva.lock` (it runs `nerva fetch`); `ARCHITECTURE.md` and `BLUEPRINT.json` stay with the blueprint, and it prints the slots and the files to read first. Add `--registry=<name|url>` for another registry. After that the project is ordinary source: edit `domain/` and `usecase/` only (see `owns` in the blueprint's `BLUEPRINT.json`), write each slot, then `nerva check`, `nerva test`, `nerva run`.

## Publishing one

Parts in other folders: while a blueprint is being built, its contracts and packages may sit in folders next to it, listed under `[packages]` (`greeting = "../parts/greeting"`) as for an app. `BLUEPRINT.json` lists them with `registry` `folder:<path>` and the version read from the folder's own `nerva.toml`. `nerva new <dir> --from <folder>` copies them into the app as paths relative to the app (keep the app and the parts in the same relative place). `nerva publish` refuses a blueprint with `[packages]`: publish the parts to a registry and list them in `[dependencies]` first.

`ARCHITECTURE.md` is required, with these level-2 headings (checked, the prose is not): Context, Decisions, Layers, Parts, You own / the blueprint owns, Extension points, Operations, Replacing a part. `nerva blueprint prompt <path>` prints a prompt for an agent to write it from the facts the tool knows. `nerva package` and `publish` refuse a blueprint whose `BLUEPRINT.json` is missing or stale, or whose `nerva.lock` does not satisfy `[dependencies]`; they print the command to run (`nerva fetch <path>`, then `nerva blueprint explain <path> --write`).
