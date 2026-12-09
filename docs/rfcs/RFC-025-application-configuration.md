# RFC-025: Application configuration

## Summary
An app has one **application config**: loaded and validated once at startup from any mix of sources (env vars, a file, a service), held read-only by the runtime behind the `Config` capability, and reached everywhere through narrow per-consumer **config contracts** (`DbConfig`, `HttpConfig`, ...) bound like any other contract. Raw `Env` access stays in the composition root (diagnostic E0606).

## Motivation
Examples read `env_or("DB_HOST", "127.0.0.1")` deep inside infrastructure. Defaults are scattered literals, a bad `DB_PORT=abc` silently became 3306, nothing lists what the app configures, and every consumer depends on the process environment.

User direction: configuration is not only env vars. It may come from a file, a service call or env vars, and env is just one source. The standard is one config object passed over the app, with all configuration centralized in it, extended with the app's needs.

## Design
Classes have no fields and contract calls are stateless, and `http_serve` calls its handler as `Api.handle(method, path, body)`, so a value cannot be threaded through as an argument. Faking class fields and inheritance for this would be a memory-model project (RFC-011). The "Config object" is therefore a runtime-held, immutable store behind the already reserved `Config` capability. "Extending it" means adding keys to the schema plus a contract and an implementation class: one centralized, injected, extensible config with no new object model.

1. **Load.** `config_load(entries: List<text>, schema: List<text>) -> Result<unit, text>` needs no capability (E0606 limits where it may be called). `entries` are `KEY=value` lines, later entries override earlier ones. Schema lines are `NAME:type` (required) or `NAME:type=default`, with type `text`, `integer`, `bool` or `secret`. It applies defaults, validates every declared key and, on any problem, returns one `Err` listing all problems, one per line (missing key, not an integer, not a bool). Secret values never appear in problems. On success the typed store is set once; a second successful load in a process is a runtime error ("config already loaded"). Entries the schema does not declare are ignored.
2. **Read.** `config_text`, `config_integer`, `config_bool`, `config_secret` (need `Config`). Reading before load, an undeclared key or the wrong type is a runtime error naming the key.
3. **`Secret`.** A type whose values show as `<secret>` (`show`, assertion failures, traces). It is not text: no concatenation, comparison or text function accepts it. `reveal(Secret) -> text` is the only way out, explicit and greppable. Redaction is a property of the type (RFC-026): its `Debug` prints `<secret>` and it has no `Display`, so no print site can leak it.
4. **Sources** are functions returning `List<text>`. `std/config.nrv` ships `ConfigSources.from_env()` (needs `Env`) and `ConfigSources.from_file(path)` (needs `Filesystem`; `#` comments skipped; a missing file is empty). A service source is any app function in composition/ that returns `List<text>`. Precedence is `concat` order: `concat(from_file("app.env"), from_env())` lets env win.
5. **Config contracts.** `contract DbConfig { fn host() -> text ... }` in domain or application, `class AppDbConfig satisfies DbConfig { fn host() -> text needs Config { config_text("DB_HOST") } }` in infrastructure, `bind DbConfig to AppDbConfig` in the `application`. Consumers declare `needs DbConfig`, never `Env`. One class per contract is the default; since RFC-027 one class may also satisfy several config contracts (`satisfies DbConfig, CacheConfig`), with one explicit `bind` each.
6. **E0606.** Raw environment access (`env_or`, `env_get`, `env_list`, `args`, `config_load`, or a `needs Env` or `needs Args` declaration) in a domain, application, infrastructure or delivery file. Legal in composition/, tests/, unlayered files and external files (prelude, packages).
7. **Test doubles.** `bind Config to FixedConfig("KEY=v\nKEY2=v2")` is a pre-loaded store with typed reads and no schema. `bind Env to FixedEnv("A=1 B=2")` backs `env_get`/`env_list`/`env_or` so composition-root source functions are testable. `bind Config to MemConfig` is an empty store a test can fill with `config_load`.
8. **Read-only.** There is no `env_set`, and the store has no mutation API after load.
9. **Startup.** `Main.main` calls `AppConfig.load()?` first, so all problems are reported before any request is served.

The store lives in a shared cell in the interpreter's capability state, cloned into spawned tasks and served requests; `nerva run` and a built binary share `run_main_here`, so both behave identically.

## Examples
```
class AppConfig {
  fn schema() -> List<text> { split_lines("PORT:integer=8080\nDB_PASSWORD:secret=") }
  fn load() -> Result<unit, text> needs Env, Filesystem, Config {
    config_load(concat(ConfigSources.from_file("app.env"), ConfigSources.from_env()), AppConfig.schema())
  }
}
```
See `examples/items_api`.

## Alternatives considered
- A `config Name { ... }` declaration per field: new syntax, and the schema list already gives one place for keys and defaults.
- A Config class with fields passed as an argument: needs class fields and inheritance (RFC-011) and handlers take no extra arguments.
- Auto-binding config contracts: hides what is bound; E0601 already catches a missing binding.
- One class satisfying many contracts: new syntax to avoid a few small classes.

## Agent impact
One file (the schema) lists every setting; failures are one message listing every problem; E0606 gives a precise fix hint instead of leaving env reads spread through layers.

## Security and performance
Secrets are a distinct type, masked everywhere they could print, and revealed only at the use site. The store is read-only after load, so tasks share it without races. Reads are a hash lookup.

## Acceptance criteria
Conformance cases `composition/env_outside_composition`, `composition/env_in_composition_ok`, `composition/config_contract_ok`, `effects/config_missing_needs`, `types/secret_not_text`, `testing/fixed_config`, `testing/config_load_all_problems`, `testing/secret_not_printed`, `testing/fixed_env`; `examples/items_api` and `services/registry` run with the same output under `nerva run` and a built binary.

## Unresolved
- ~~A separate `Args` capability~~ (done in RFC-027: `args()` needs `Args`).
- A service source in std (needs an HTTP client capability).
- Key naming beyond flat env-style names (`DB_HOST` vs `db.host`).
- A true Config class with fields once RFC-011 lands.
