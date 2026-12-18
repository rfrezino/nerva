# Registry demo: a contract and an implementation

`greeting` is a contract package (`kind = "contract"`, the `Greeter` interface). `polite_greeting` is an implementation package (`kind = "package"`) that depends on it and claims to satisfy it. Both are published under the account `local` of a registry running in local mode (`make -C services/registry start`).

```
nerva registry add local http://127.0.0.1:8080 && nerva registry default local
echo "$KEY" | nerva login                  # an API key from the registry's Settings
nerva publish examples/registry_demo/greeting
nerva publish examples/registry_demo/polite_greeting
```

An app lists what it uses directly, fetches, and binds the implementation to the contract (a package's own dependencies are private to it, so the app names the contract too):

```toml
[dependencies]
greeting = "local.greeting@0.1.0"
polite = "local.polite_greeting@0.1.0"
```

`nerva fetch`, `check`, `run` and `build` then work as for any dependency. Versions are immutable: to change a published package, bump `version` in its `nerva.toml`.
