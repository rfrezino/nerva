# RFC-049: A `domain/` layer; `usecase/` holds usecases only

## Status
Built (owner direction, 2026-12-17). Adds E0520. Reverses the RFC-038 D2 decision that folded `domain/` into `usecase/`: E0614 no longer names `domain/`.

## Summary
The layers, inner to outer, are `domain`, `usecase`, `infra`, `host`. `domain/` holds what the usecases speak in: types, enums, records, contracts (the ports an infra implements) and pure plain classes. `usecase/` holds usecases and nothing else. A usecase may use everything inward of it. `nerva check` moves a `usecase/` file that holds no usecase to `domain/` and fixes its importers.

## Motivation
In a Nerva service built by an agent, `usecase/` held three kinds of file side by side: the usecases, the types and records they pass around, and the contracts they need. A reader opening `usecase/` to see what the service does had to sort them out by eye, and a reviewer could not tell a business rule from a data shape by its folder. Hexagonal designs give the data and the ports their own innermost ring; Nerva had that ring inside the usecase ring.

Customer impact: the folder tells the truth. Opening `usecase/` lists what the service does, opening `domain/` lists what it talks about, and the dependency rule (domain imports only domain) keeps the data shapes free of the logic that uses them.

## Design
- **Layers.** `domain` < `usecase` < `infra` < `host`. An import may point to the same layer or an inner one (E0501): `domain` imports `domain`; `usecase` imports `domain` and `usecase`; `infra` and `host` import all inward layers.
- **`domain/` holds** types, enums, records, contracts and plain classes. A plain class there may hold fields (an entity) but no function with `needs` (W0711). A `usecase`, `infra` or `host` in `domain/` is E0510.
- **`usecase/` holds** `usecase` declarations only. A type, record, contract or plain class there is **E0520**.
- **Contracts** are declared in `domain/` (E0502 for a contract in `infra/` or `host/`).
- **Placement.** `check` moves a `usecase/` file with no usecase to `domain/` (E0520), rewrites every `import` of it and moves its mirrored `tests/` file, all or nothing, like E0510. A file that holds a usecase and a type is refused with "split the file".
- **Scaffold.** `nerva new` creates `domain/` first; the `--service` template keeps its contract and type in `domain/hit_store.nrv`.
- **Packages.** A package's `domain/` files load as `domain/<package>/<rest>` like the other layer folders.
- **Old folders.** `domain/` is no longer an old folder name: E0614 now names `application/`, `infrastructure/` and `delivery/` only.

## Alternatives considered
1. **Keep types and contracts in `usecase/`.** The status quo; rejected for the reason in Motivation.
2. **A warning instead of an error.** The move is mechanical and the toolchain does it, so an error costs nothing and keeps one canonical layout.
3. **Contracts in `usecase/`, only types in `domain/`.** Splits the ports from the data they carry and leaves `usecase/` mixed. Rejected.
4. **Let `domain` import `usecase` for callbacks.** Breaks the inward-only rule that makes the layer worth having. Rejected.

## Agent impact
`nerva docs layers` has a Domain section and says what goes where; `errors.md` has E0520. An agent writes a type or contract anywhere under `usecase/` and the next `nerva check` moves it. The layer diagnostics name `domain/` for contracts.
