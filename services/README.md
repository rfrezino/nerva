# services

Deployable services of the Nerva ecosystem.

| Service | What it is |
|---|---|
| `registry/` | package registry: accounts publish contracts and implementation packages; Nerva backend, Postgres, TypeScript web app |

Each service gets its own folder with its own README stating what it owns, how to run it, and which
`language/` crates or `registry_items/` it depends on. A Rust service joins the Cargo workspace by adding
`services/<name>` to `members` in the root `Cargo.toml`.
