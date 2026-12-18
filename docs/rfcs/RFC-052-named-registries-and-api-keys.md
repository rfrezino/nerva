# RFC-052: Named registries and API keys

Status: Draft. Built; see Unresolved.

## Summary
Packages are published only from the CLI. Registries have names (global in `~/.nerva/config.toml`, or in the app's `nerva.toml`), `nerva login` stores an API key per registry, and a dependency may name the registry it comes from. The model is Cargo's.

## Motivation
`nerva publish` took one registry from `NERVA_REGISTRY` and one key from `NERVA_TOKEN`, for every dependency. A team with a private registry and a public one had no way to say which package comes from where, and the key sat in the shell environment. The registry's web app also had a Publish form, a second way to do what the CLI does.

## Design
- **Where registries are defined.** `[registries] name = "url"` and `default-registry = "name"` in `~/.nerva/config.toml` (`NERVA_HOME` moves it) and in the app's `nerva.toml`. The project wins on the same name. `nerva registry add|remove|default|list` edits the global file; the project's table is written by hand.
- **Which registry a command uses.** `--registry=<name|url>`, then `NERVA_REGISTRY`, then `default-registry` (project over global), then `http://127.0.0.1:8080`. There is no built-in public registry.
- **Per dependency.** `redis = { ref = "owner.redis@^2", registry = "acme" }`; a bare string uses the default. A dependency of a registry package comes from the same registry as its parent. One `owner.name` cannot come from two registries (an error). `nerva.lock` records each package's registry URL, and a lock whose URL differs from what the manifest asks for is resolved again.
- **API keys.** `nerva login [<registry>]` reads the key from stdin (never an argument), checks it with `GET /api/v1/me`, and stores it in `~/.nerva/credentials.toml` (mode 0600) under the registry's name, or its URL when it has none. `NERVA_TOKEN` overrides the stored key (CI). `nerva logout` forgets it; `registry remove` forgets it too. `publish` without a key says to run `nerva login`; `fetch` sends the key when there is one, so a download counts once per user.
- **Web.** The registry web app has no Publish page; Settings shows the key list and the steps to publish.

## Alternatives considered
- **Environment variables only.** Keeps the key in the shell and cannot name two registries.
- **A registry per project.** Simpler, but a project that mixes a private and a public package could not be written.

## Unresolved
- Config files are rewritten whole, so comments in `~/.nerva/config.toml` are lost; `nerva registry add` does not edit a project's `nerva.toml`.
- The key is stored in plain text (as Cargo does by default); an OS keychain is not used.
- Two registries that serve the same `owner.name` are not supported.

## Agent impact
`nerva docs commands` lists the commands and the manifest forms.
