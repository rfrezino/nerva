# Guidance: site

Uses the `greeting` contract and the `polite_greeting` package (`local.greeting@0.1.0`, `local.polite_greeting@0.1.0`) and Nerva's built-in HTTP server (`http_serve`, in `host/server.nrv`).

How an agent uses it:

- Write the `SitePages` usecase in `usecase/site_pages.nrv` (slot `site.site_pages`); the host calls its `run`. Keep `fills site.site_pages` in its header.
- Everything the blueprint copied (`host/server.nrv`, the infra classes) is yours afterwards: change it freely, and keep the `bind` lines in `composition/main.nrv` in step with the classes you add.
- Features: `google_auth` (on) and `audit_log` (off). Choose them with `--with` / `--without` when adopting.
- Plugin point `auth`: add a sign-in provider with `nerva blueprint plugin add site.auth <Class>`.
