# Effects and capabilities

A function that reaches outside the program (console, files, clock, environment, network, randomness) must say so with `needs` after its return type. The checker proves it: a function without `needs` is pure.

```text
fn read_config() -> Result<text, text> needs Filesystem, Console
```

## Rules

| Code | Situation | Fix |
|---|---|---|
| E0301 | a call needs a capability the calling fn does not declare | add `needs X` to the caller (the diagnostic's `suggested_fix` says which) |
| E0302 | ambient authority: `fs.`, `time.`, `io.`, `net.`, `os.`, `env.`, `rand.` access | use the built-in function and declare its capability |
| E0303 | `needs` names an unknown capability | use a capability from the list below, or a contract of your own |
| E0401 | a test calls something that needs a capability it has not bound | `bind X to <double>` before the call |
| E0402 | `bind` target is not a provider of that capability | use a double from the list below |
| E0404 | `bind` outside a test | move it into a `test` block |
| E0606 | `env_or`, `env_get`, `env_list`, `args`, `config_load` in a layered file | read the environment only at the composition root |

`needs` propagates: if `A.f` calls `B.g` and `B.g` needs `Clock`, then `A.f` needs `Clock` too. Put effects at the edges and keep the middle pure; pure functions are tested with no `bind`.

## Capabilities and their test doubles

| Capability | Functions | Double in a test |
|---|---|---|
| `Console` | `print`, `out`, `err`, `read_stdin` | `MemConsole`, `FixedStdin("text")` |
| `Filesystem` | `read_file`, `write_file`, `append_file`, `list_dir`, `create_dir`, `remove_file`, `temp_path`, ... | `MemFs` (empty in-memory files) |
| `Clock` | `now`, `pause` | `FixedClock(100)` (integer time) |
| `Env` | `env_or`, `env_get`, `env_list` | `FixedEnv("A=1 HOME=/h")` |
| `Args` | `args` | `FixedArgs("a b")` |
| `Random` | `random_int` | `FixedRandom("3 5")` |
| `Config` | `config_text`, `config_integer`, `config_bool`, `config_secret` | `FixedConfig("HOST=db\nPORT=3307")`, `MemConfig` |
| `Native`, `Database` | foreign calls, SQL | `RealNative`, `RealDatabase` |
| `Http` | `http_serve` | none: serving is not exercised in unit tests |

Each test starts with nothing bound: bindings and state never leak between tests.

## Example

```nrv main.nrv
class Stamp {
  fn label(base: integer) -> integer needs Clock { base + now() }

  fn save(path: text, body: text) -> Result<unit, text> needs Filesystem { write_file(path, body) }

  fn announce(who: text) needs Console { print("hi " + who) }
}
```

```nrv tests/main.nrv
import main

test for Stamp {
  test "Label adds the clock" {
    bind Clock to FixedClock(100)
    assert Stamp.label(1) == 101
  }

  test "Save then read back" {
    bind Filesystem to MemFs
    let saved = Stamp.save("/mem/a.txt", "body")
    assert saved == Ok(())
    assert read_file("/mem/a.txt") == Ok("body")
  }

  test "Announce runs under a console double" {
    bind Console to MemConsole
    Stamp.announce("ada")
    assert 1 == 1
  }
}
```

## Capabilities are not bound in programs

`bind Console to X` inside an `application` is E0607: capabilities come from the host, doubles exist only in tests. To swap an effect in production, wrap it in a contract of your own (`nerva docs layers`) whose implementation `needs` the capability.
