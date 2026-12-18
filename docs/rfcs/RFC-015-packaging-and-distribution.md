# RFC-015: Packaging and distribution

## Status
Draft. Follows the Rust/crates.io model (RFC-000 decision 28).

## Summary
Libraries (contracts and packages) are published and consumed as **source**, with a registry-computed checksum. Nothing runnable is published: an application becomes a binary with `nerva build` (RFC-000 decision 27, RFC-014).

## Design
- **Published artifact:** the version's source files (`.nrv`, `nerva.toml`, `README.md`). Versions are immutable (already enforced). Contracts must stay source: implementers are checked against their text.
- **Checksum:** every version carries `source_sha256`, computed by the registry (never the client). Canonical form: files sorted by byte order of path, each `path 0x01 content`, joined by 0x02, UTF-8. A consumer recomputes it from the files; a lock file pins it.
- **Consumer builds:** like `cargo build`, the consumer's `nerva check`/`run`/`build` compiles dependencies together with the application. No prebuilt library binaries: Nerva has no stable ABI or IR yet.
- **Applications:** `nerva build <path> --out=<file>` produces the delivery executable. Prototype: runtime plus embedded sources; native backends later (RFC-014).
- **Native dependencies:** FFI packages need their C libraries on the target; they are declared, not shipped.

## Prototype implemented
- **Manifest:** `[project] type` (`package` or `contract` for a published project, RFC-053) and `[package]` in `nerva.toml`: `name`, `version`, `owner` (optional), `description`, `license`, `repository`, `homepage`, `keywords`, `satisfies`. Dependencies are `[dependencies]` entries `alias = "owner.name@requirement"`. A requirement is `*` or comma-separated comparators (`^`, `~`, `>=`, `<=`, `>`, `<`, `=`, or a bare version, which is exact) over `N`, `N.N` or `N.N.N`; pre-release tags (`1.2.3-rc.1`, on a full version only) follow RFC-019 and are never matched by a range. `^1.2.3` is `>=1.2.3,<2`, `^0.2.3` is `>=0.2.3,<0.3`, `^0.0.3` is exactly `0.0.3`, `~1.2.3` is `>=1.2.3,<1.3`. A project may hold several versions of a package: each is an *instance* (`owner.name@version`) with its own private dependencies, and the same `owner.name` may appear under several `[dependencies]` keys.
- **Versioned imports:** `import <module> from <owner.name> version "<req>" as <alias>` (`from`, `version`, `as` are contextual words; all three or none; the requirement is a string literal). The alias selects the one instance in scope whose version matches (E0005 when none or several do) and is used as `<alias>.<Name>` and `<alias>.<Name>.<fn>` (E0101 when `<Name>` is not declared in the module). A plain `import` of a package that has several instances in the file's scope is E0005 listing the versioned module names. `x01.T` and `x02.T` are distinct types; there are no adapters. Importing names (`import X, Z from ...`) is not supported: an import names a module.
- **Scopes:** the app sees its roots (one id per `[dependencies]` entry); a package instance sees only the dependencies it declares. Local `[packages]` directories stay single-instance.
- **Names:** segment `<owner>_<name>` for a package with one instance (unchanged); `<owner>_<name>_v<maj>_<min>_<patch>` when the project has several, and then the declared names (type, record, contract, class, fn) of every instance get the suffix `_v<maj>_<min>_<patch>`, rewritten in the instance's files and in the files that import it (token rewrite before the second parse; diagnostic columns on rewritten lines can drift). Both `nerva run` and a built binary go through the same loader; the binary carries the instance table as the input `.nerva/instances`.
- **`nerva package <dir>`:** checks, then writes `<name>-<version>.nrvpkg`, a reproducible tar.gz of the sources, `nerva.toml` and `README.md` (tests stay out). `--body` prints the registry's publish request instead.
- **`nerva publish <dir>`:** checks, refuses dependency requirements that cannot be resolved against the registry, then POSTs the version together with the `.nrvpkg` bytes (hex). The token comes from `NERVA_TOKEN`, the registry from `--registry` or `NERVA_REGISTRY` (default `http://127.0.0.1:8080`).
- **`nerva fetch <dir> [--update]`:** installs the dependencies (and theirs) into `.nerva/deps/<owner>.<name>@<version>/` and writes `nerva.lock` (`roots = [...]`, one id per manifest entry, and `dependencies = [...]` in each `[[package]]`). It downloads the real `.nrvpkg` and accepts it only when sha256(archive) equals the registry's `archive_sha256` and the checksum of the unpacked files equals `source_sha256`; only regular files under `<name>-<version>/` without `..` are unpacked. Nothing in `.nerva/deps` is replaced until every package verified. Resolution is a breadth-first graph walk: each manifest entry becomes an instance, the highest non-withdrawn version meeting that entry, reusing an instance already chosen when it satisfies the entry, no backtracking, no cross-entry conflicts. A lock with `roots` that satisfies every manifest entry is authoritative; an old-format lock is resolved again (its recorded sha256 still has to match) (also for transitive packages and for versions withdrawn since, with a warning); a lock sha256 that differs from the registry's is a hard error; otherwise it resolves again ("nerva.lock is out of date"), and `--update` forces that. A range never picks a withdrawn version; an exact requirement may name one, with a warning. Legacy unversioned folders still load until the next `fetch` replaces them; folders not in the lock are removed. Because they are external files, `nerva build` embeds them.
- **Namespacing:** a package file in a layer directory is loaded as `<layer>/<package>/<rest>` (package = the `[packages]` key, or `<owner>_<name>`), so two packages may both ship `usecase/x.nrv`. Imports are rewritten on the parsed program to the one module that provides them; two providers give E0005 naming both qualified forms. Type names stay global (the mysql and postgres packages use `MysqlRows` and `PostgresRows`).
- **HTTPS:** `rustls` with the bundled public roots; `NERVA_CA_BUNDLE=<pem>` adds the certificates of a private CA to every registry call. Checked with a local nginx and an openssl-made CA (`services/registry/scripts/tls-smoke.sh`); not checked: redirects, proxies, client certificates, other public CAs, TLS inside `http_serve` (terminate it in front).
- **Registry:** stores license/repository/homepage/keywords, a computed size and checksum, dependencies (and so dependents), the archive bytes (`bytea`, verbatim) and its sha256, dependency requirements as written (and so dependents), per-version download counts, and withdrawals. A signed-in user counts once per version (`NERVA_TOKEN` is sent by `nerva fetch`); anonymous fetches are served but not counted. Signup is open, so many accounts can still inflate a count; rate limiting signup is the fix. A withdrawn version stays readable and fetchable by exact version but is not "latest" or recent.
- **Transport:** `GET .../versions/{v}/archive` answers the stored bytes (`application/gzip`, `Content-Disposition: attachment; filename="<name>-<v>.nrvpkg"`). `http_serve` sends binary bodies when a handler returns `HttpReply.bytes(...)` (a hex body, decoded on write); request bodies up to 4 MiB. The files are stored twice (jsonb for the web, bytes for the CLI); a publisher whose archive differs from the files is caught by `nerva fetch`.

## Later (not decided)
- A backtracking resolver and build metadata.
- Namespacing of type names (E0103 on a second `Rows`) without renaming, and names lists in imports (RFC-021).
- Adapters or conversion between versions of a type.
- Signup rate limiting, so download counts cannot be inflated with many accounts.
- Registry-built prebuilt artifacts per target once there is a stable IR or a native backend; they would sit next to the source, never replace it.
- Object storage (S3/MinIO, presigned URLs) as the scale path for archives; not needed while archives fit in Postgres and a 4 MiB request.
- Provenance/signing of published versions (RFC-016).

## Alternatives considered
- Ship compiled libraries (C#/Java style): needs a stable IR that does not exist; hides what runs.
- Per-platform prebuilt wheels (Python style): only for native code, later.

## Agent impact
An agent resolves and reads dependencies as plain source and can verify them against the checksum.
