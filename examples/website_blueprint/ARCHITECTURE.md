# local.site: a layered HTTP website

## Context

A small website served by one Nerva process on `127.0.0.1`: pages answer `GET` requests, and the title and port come from the environment. It is for a team that wants every site to start with the same layers, the same wiring and the same settings, and to write only its own pages and rules. It is not for a site that needs a database or sessions; sign-in is a plugin point (see Extension points), and a database would be another part bound to a contract of your own.

## Decisions

- **The host speaks HTTP, the usecase does not.** The host turns a request into a page name and maps the result to a status; `SitePages.run` takes and returns domain values. Refused: a usecase that returns `HttpResponse` (E0624).
- **The title is a contract, not a global.** The host stores `SITE_TITLE` in `State` at start and `StateSiteInfo` serves it through `SiteInfo`, so a usecase reads it without touching the environment (E0606 keeps `env_*` in the host). Refused: reading `SITE_TITLE` in the usecase.
- **The greeting is a published part.** `Greeter` is the contract from `local.greeting`, bound to `PoliteGreeter` from `local.polite_greeting`. Refused: a greeting helper inside the blueprint, because a part can be replaced by editing one `bind` line.
- **Sign-in is a plugin point, Google by default.** `AuthProviders.verify(provider, token)` routes to the class whose `provider()` matches. Google is the feature `google_auth`, on by default, with a fixed verifier so the blueprint runs offline (the token `google-demo-token` signs in as `demo-user`). Refused: binding one `AuthProvider` class, because a site usually needs several ways in and the language binds one class per contract.
- **Plugins are plain classes called by a generated dispatcher.** An `infra` is never called directly (E0505, E0506) and a package's class cannot be called from an infra (E0616), so a plugin is a plain `class` in your own `infra/` and `infra/auth_provider_dispatch.nrv` is generated (never edit it). Refused: a hand-written dispatcher, which would drift from the classes it lists.
- **Optional parts are features chosen at scaffold time.** `audit_log` (off by default) adds the `AuditLog` contract and `ConsoleAuditLog`. A composition is source, so a feature adds or removes files and `bind` lines when the project is made. Refused: switching at run time, which is what a setting (`PORT`, `SITE_TITLE`) is for.
- **The slot is a usecase.** The host calls `SitePages.run`, the only public function of the usecase. Refused: a contract slot in `infra/`, because the app would have to write plumbing.

## Layers

`domain/` holds `SiteInfo`, `AuthProvider`/`AuthProviders` (and `AuditLog` when on) and the app's own types; `usecase/` holds `SitePages` (app-written); `infra/` holds `StateSiteInfo`, the plugin classes (`GoogleAuth`), the generated dispatcher and `ConsoleAuditLog` (when on); `host/` holds `Server`; `composition/main.nrv` binds and starts. Imports point inward only: usecase imports domain, infra imports domain, host imports usecase and domain.

## Parts

- `local.greeting@0.1.0` (contract): `Greeter.greet(who) -> Greeting`.
- `local.polite_greeting@0.1.0` (package): `PoliteGreeter`, satisfies `Greeter`.
- Binds in `composition/main.nrv`: `SiteInfo` to `StateSiteInfo`, `Greeter` to `PoliteGreeter`, `AuthProviders` to `AuthProviderDispatch`, and with `audit_log` on `AuditLog` to `ConsoleAuditLog`.
- Features: `google_auth` (on), `audit_log` (off); choose with `nerva new my-site --from local.site --without=google_auth --with=audit_log`.

Exact versions and checksums are in `BLUEPRINT.json` (`parts`).

## You own / the blueprint owns

You own `usecase/site_pages.nrv` (the slot) and the routes in `host/server.nrv`, any other file you add under `domain/` and `usecase/`, and their tests under `tests/domain/` and `tests/usecase/`. The blueprint owns the rest of `host/`, `infra/`, `composition/`, their tests, `domain/site_info.nrv`, `domain/auth_provider.nrv` and `domain/audit_log.nrv` (contracts, part of its surface), `infra/auth_provider_dispatch.nrv` (generated), `ARCHITECTURE.md` and `BLUEPRINT.json`: do not edit them; replace a part instead.

## Extension points

The slot is `SitePages` in `usecase/site_pages.nrv`: a `usecase` with `run(page: text, provider: ProviderName, token: Token) -> Result<text, text>`; the host maps `Ok` to 200 and an `Err` to 401 (`not signed in`) or 404. It may `need` `SiteInfo`, `Greeter` and `AuthProviders` (and `AuditLog` when that feature is on).

```nrv
usecase SitePages "Renders the pages of the site" needs SiteInfo {
  fn run(page: text, provider: ProviderName, token: Token) -> Result<text, text> {
    if page == "home" { Ok("welcome to " + raw(SiteInfo.title())) } else { Err("not found") }
  }
}
```

The plugin point is `auth` (contract `AuthProvider`: `provider() -> ProviderName`, `verify(token: Token) -> Option<Subject>`). To add GitHub, write `infra/github_auth.nrv` and run `nerva blueprint plugin add auth GithubAuth`, which lists it in `[project.plugins]`, regenerates the dispatcher, writes its conformance test (`tests/infra/github_auth.nrvt`) and runs `nerva check`:

```nrv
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

## Operations

- `PORT`: the port to listen on, default `8080` (read in `Server.port`; a value that is not a number falls back to `8080`).
- `SITE_TITLE`: the site title, default `My site` (read in `Server.run`).

`POST /login/<provider>` with the token as the body answers `200` and `signed in as <subject>`, or `401`. Requests are served one at a time on `127.0.0.1`. An unknown path is `404`; a new page needs a route in `host/server.nrv` and a branch in `SitePages.run`. The process logs nothing of its own.

## Replacing a part

To drop Google, scaffold with `--without=google_auth` (there is no command to switch a feature off afterwards). To swap the greeter, change one line in `composition/main.nrv`: `bind Greeter to PoliteGreeter` becomes `bind Greeter to <your class>` for a class that `satisfies Greeter` (import it from your package). `Greeter.greet` must still return the greeting for a person; `SitePages` and the host do not change.
