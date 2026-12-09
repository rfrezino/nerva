# Commands

`nerva <command> <path> [flags]`. `<path>` is a project directory (the folder with the `.nrv` files and optionally `nerva.toml`) or one file. Add `--format=json` to any command for `{"schema_version": 1, "diagnostics": [...], "result": ...}`; exit code 0 means success, 1 means errors or failures, 2 means bad usage.

## The agent loop

```text
nerva check . --format=json     # fix every diagnostic (also reports E0901 for formatting)
nerva format .                  # canonical formatting; run after every edit
nerva test .                    # run all tests; --test='<id>' for one
nerva run .                     # run Main.main, or the application's start function
```

`nerva check . --watch` stays running and re-checks on every change (`--format=json` prints one JSON line per run). It is the fastest way to iterate; `--watch` on any other command exits 2.

## Reference

| Command | Purpose |
|---|---|
| `check <path>` | parse, type, effect, layer, contract and format checks; `--dump=ast` or `--dump=ir` prints the syntax tree or lowered program |
| `test <path>` | run tests; `--test=<id,...>`, `--affected --changed=<symbol,...>`, `--category=pure\|unpure`, `--scope=unit\|integration\|acceptance` (see `nerva docs tests`) |
| `run <path>` | interpret the program; arguments after `--` reach `args()` (needs `needs Args`) |
| `format <path>` | rewrite files canonically; prints how many changed |
| `explain <path> Class.fn` | signature, callers, callees, layer and the tests declared, reaching and covering it, plus the `run:` command; a class name lists its functions |
| `inspect <path> <symbol>` | the declaration as JSON (parameters, `needs`, return type) |
| `graph <path>` | the call and test graph as JSON |
| `impact <path> --changed=<symbol,...>` | which tests a change reaches, as JSON |
| `build <path> --out=<file>` | one self-contained executable; behaves exactly like `nerva run`; it has no CLI of its own |
| `new <path>` | create a project with the layer folders and `composition/main.nrv` |
| `fetch <path>` | install dependencies listed in `nerva.toml` into `.nerva/deps` and write `nerva.lock` |
| `package <path>`, `publish <path>` | build and upload a package to the registry |
| `toolchain list`, `toolchain fetch [<version>]` | installed toolchains; download one |
| `docs [<topic>\|--list]` | this documentation |
| `--version` | the toolchain version |

## Versions

A project may pin its toolchain in `nerva.toml` (`[project] nerva = "0.1.0"`); the `nerva` on the PATH is a launcher that runs the pinned version, downloading it when missing. `nerva +<version> <command>` runs one command with a specific version, including this one: `nerva +0.1.0 docs` prints that version's documentation. Interpreter and built binary must behave identically: check a language change with `nerva run` and with a binary from `nerva build`.

## Exit and output summary

- `check`: no output on success in text mode; diagnostics on stdout otherwise. Warnings do not fail.
- `test`: `PASS|FAIL <id>` lines, then `N passed, M failed`; exit 1 if any failed.
- `run`: the program's output; a runtime error prints `runtime error[<kind>]: <message>` on stderr and exits 1.
