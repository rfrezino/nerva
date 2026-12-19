# Guidance: api_shell

Uses only Nerva's built-in HTTP server (`http_serve`, in `host/server.nrv`) and the standard library; it has no packages.

How an agent uses it:

- Add routes in `host/routes.nrv` (slot `api_shell.routes`, a class you keep): one `RouteOps` row per route naming a usecase's `run`.
- Write the `AppLocalUser` infra class (slot `api_shell.app_local_user`): `ensure()` makes the user a tokenless request acts as in local mode.
- Everything the blueprint copied is yours afterwards. The host's `schema()` lists the shell's own configuration keys (`PORT`, `LOCAL_MODE`); add the keys of the other blueprints you adopt (`PG_*`, `GOOGLE_*`) there and to their config contracts.
- The shell needs `HttpConfig`, `LocalUser` and `ConfigSources`; it requires nothing from other blueprints.
