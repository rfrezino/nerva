# website_solution

A solution for a layered HTTP website: the solution owns the host, the infra and the wiring; the app writes only `domain/` and `usecase/`. `ARCHITECTURE.md` explains it and `SOLUTION.json` says, for an agent, what it uses (exact versions) and what to read first.

Publish it to a registry (a local-mode registry: `make -C services/registry start`), scaffold a project, and fill the slot:

```
nerva registry add local http://127.0.0.1:8080 && nerva registry default local
echo "$KEY" | nerva login
nerva fetch examples/website_solution
nerva solution explain examples/website_solution --write
nerva publish examples/website_solution
nerva new my-site --from local.site       # then: nerva check my-site fails with E0622 until usecase/site_pages.nrv exists
```

Features (`nerva solution explain` lists them) are chosen when the project is made, and plugin points take more implementations later:

```
nerva new my-site --from local.site --without=google_auth --with=audit_log
nerva solution plugin add auth GithubAuth my-site     # a plain class in my-site/infra/github_auth.nrv
nerva solution plugin list my-site
```

After editing the solution, bump `version` in `nerva.toml`, run `nerva solution explain examples/website_solution --write` again (it also rewrites the generated `infra/auth_provider_dispatch.nrv`), and publish (versions are immutable). `nerva solution prompt examples/website_solution` prints a prompt for writing `ARCHITECTURE.md`.
