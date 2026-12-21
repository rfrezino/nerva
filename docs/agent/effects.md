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
| E0402 | `bind` target is not a provider of that capability | bind the capability the double is for (`bind Crypto to FixedToken("aa")`, not `bind TokenOps to ...`) |
| E0404 | `bind` outside a test | move it into a `test` block |
| E0618 | an implementation of a `std` contract needs a capability its operation does not declare | declare it on the contract operation or stop using it |
| E0619 | a contract operation `needs` something that is not a capability | name capabilities only |
| E0620 | a class-level `needs` names a capability | declare `needs <Capability>` on the functions that use it |
| E0606 | `env_or`, `env_get`, `env_list`, `args`, `config_load` in a layered file other than a `host` | read the environment only in a `host` or the composition root |
| E0623 | `http_serve`, `tcp_serve` in a layered file or `composition/` other than a `host` | serve from a `host`; calling other servers (`HttpClient`) stays in `infra` |
| E0624 | a usecase takes or returns `HttpResponse` | the host builds the response |

`needs` after the class header (`usecase Total "..." needs InvoiceRepository { ... }`, also `class`, `infra`, `host`) gives every function of the class those contracts, so they are not repeated; it names contracts only, a capability stays on the function that uses it (E0620). A contract operation may declare the capabilities its implementations can use (`fn read(path: text) -> text needs Filesystem`): a ceiling, not an obligation for callers. A test is `pure` or `unpure` by what it binds, and the default implementation of a `std` contract it does not bind (`ConfigSources` needs `Env` and `Filesystem`) counts. See `nerva docs layers`.

`needs` propagates: if `A.f` calls `B.g` and `B.g` needs `Clock`, then `A.f` needs `Clock` too. Put effects at the edges and keep the middle pure; pure functions are tested with no `bind`.

## Capabilities and their test doubles

| Capability | Functions | Double in a test |
|---|---|---|
| `Console` | `print`, `out`, `err`, `read_stdin` | `MemConsole`, `FixedStdin("text")` |
| `Filesystem` | `read_file`, `read_lines(path, offset, count)` (`Result<List<text>, text>`: up to `count` lines from byte `offset`, each with its newline, so the next offset is `offset` plus their byte lengths; an empty list is the end; read a big JSON-lines file in chunks and `Json.decode` each line), `write_file`, `append_file`, `read_bytes`, `write_bytes`, `append_bytes` (octets, `nerva docs std` bytes), `list_dir`, `create_dir`, `remove_file`, `temp_path`, ... | `MemFs` (empty in-memory files) |
| `Clock` | `now`, `pause`, `monotonic_ms` (milliseconds that never go back, for elapsed time; origin unspecified; `FixedClock(n)` gives `n * 1000`) | `FixedClock(100)` (integer time) |
| `Env` | `env_or`, `env_get`, `env_list` | `FixedEnv("A=1 HOME=/h")` |
| `Args` | `args()`: `List<text>` of the arguments after `--` (no program name); `get(args(), 0)` is an `Option` | `FixedArgs("a b")`; `FixedArgs("")` is no arguments |
| `Random` | `random_int` | `FixedRandom("3 5")` |
| `Crypto` | `import std.tokens`: `TokenOps.random(n)` (declare `needs TokenOps`; default `StdTokenOps` needs `Crypto`): `n` OS-random bytes as `2n` hex characters (1 to 1024), `TokenOps.uuid()` a version 4 UUID; use it for tokens and ids, never `random_int` | `FixedToken("aa bb")`: the tokens in order, the last repeating (32 hex characters each for `uuid`) |
| `Config` | `config_text`, `config_integer`, `config_bool`, `config_secret` | `FixedConfig("HOST=db\nPORT=3307")`, `MemConfig` |
| `Native`, `Database` | foreign calls, SQL | `RealNative`, `RealDatabase` |
| `State` | `state_get(key, default)`, `state_set(key, value)`, `state_delete(key)` (absent key: no-op), `state_keys()` (`List<text>`, sorted) | `MemState` (empty store; bind it in each test) |
| `Net` | `tcp_serve` | `MemNet`: `tcp_serve` checks the handler and returns at once, no port; call the handler directly |
| `HttpClient` | `HttpClientOps.get`, `post`, `get_bytes`, `post_bytes` (`import std.webclient`; one request to a server) | `FixedHttpClient("url=body")` |
| `Http` | `http_serve` | `MemHttp`: `http_serve` checks the handler and returns at once, no port; call the handler directly to test responses |

`write_file` replaces the file whole: a crash leaves the old content or the new, never half (it writes a temp file beside it, then renames). `append_file` is not atomic: after a crash the last line of an append-only log may be cut, so a reader of such a log skips a final line that does not parse.

Each test starts with nothing bound: bindings and state never leak between tests.

```nrv registry.nrv
class Registry {

  fn forget(k: text) needs State { state_delete(k) }

  fn names() -> List<text> needs State { state_keys() }

}
```

```nrv tests/registry.nrvt
import registry
import std.text

test for Registry {
  test "forget drops a key and names are sorted" {
    bind State to MemState
    state_set(key: "b", value: "1")
    state_set(key: "a", value: "2")
    Registry.forget("b")
    assert Registry.names() == TextOps.words("a")
  }
}
```

## Serving HTTP

`http_serve(port, Class.fn, 0)` (capability `Http`) serves on `127.0.0.1` until stopped, one request at a time; `0` means no request limit. The handler is a function reference (no parentheses, no quotes), a function of the `host` that serves; a usecase never speaks HTTP (E0624): the compiler checks that it exists, is visible, and takes 3, 4 or 5 `text` parameters returning `HttpResponse`, in this order: `method`, `path`, `body`, then optionally `auth` (the `Authorization` header, `""` when absent) and `query` (the raw query string without `?`, still percent-encoded, `""` when absent). `path` never contains the query. Declare 5 parameters to read filters such as `?done=true`. It returns `HttpResponse(status, body)`, which needs `import std.http`; the body is sent as `application/json`, except 204 and 304, which carry no `Content-Type`. Read the port with `env_or("PORT", "8080")` and `to_integer`. Parse JSON bodies with `Json.get`, and build replies with `+`.

A service is laid out in layers from its first file (W0713 otherwise; `nerva new <dir>` creates the folders): each functionality is a `usecase` with one public `run` (E0625) that takes and returns domain values, what it stores goes behind a contract in `domain/` with an `infra` in `infra/` (`State` keeps text across requests), the `host` serves, routes a request to a usecase's `run` in a private handler and gives the result a status, and `composition/` binds and starts it. The port comes from `PORT`, read only in the host. `HttpResponse` needs `import std.http`.

```nrv domain/hit_store.nrv
type Hits = integer

contract HitStore {
  fn load() -> Hits
  fn save(hits: Hits)
}
```

```nrv usecase/record_hit.nrv
import domain.hit_store

usecase RecordHit "Counts one more hit" needs HitStore {

  fn run() -> Hits {
    let hits = Hits(raw(HitStore.load()) + 1)
    HitStore.save(hits)
    hits
  }

}
```

```nrv usecase/count_hits.nrv
import domain.hit_store

usecase CountHits "Reports the hits so far" needs HitStore {

  fn run() -> Hits { HitStore.load() }

}
```

```nrv infra/state_hit_store.nrv
import domain.hit_store

infra StateHitStore "Keeps the count in State, as text" satisfies HitStore {

  fn load() -> Hits needs State {
    match to_integer(state_get(key: "hits", default: "0")) {
      Some(n) => Hits(n),
      None => Hits(0),
    }
  }

  fn save(hits: Hits) needs State { state_set(key: "hits", value: to_text(raw(hits))) }

}
```

```nrv host/server.nrv
import std.http
import usecase.record_hit
import usecase.count_hits
import domain.hit_store

host Server "Serves the hit counter on 127.0.0.1, on the port in PORT (8080 when unset)" needs HitStore {

  fn run() needs Http, Env { http_serve(port: self.port(), handler: self.handle, limit: 0) }

  private fn handle(method: text, path: text, _body: text) -> HttpResponse {
    if method == "POST" && path == "/hit" {
      HttpResponse(status: 201, body: to_text(raw(RecordHit.run())))
    } else if method == "GET" && path == "/hits" {
      HttpResponse(status: 200, body: to_text(raw(CountHits.run())))
    } else {
      HttpResponse(status: 404, body: "{\"error\": \"not found\"}")
    }
  }

  private fn port() -> integer needs Env {
    match to_integer(env_or(name: "PORT", default: "8080")) {
      Some(n) => n,
      None => 8080,
    }
  }

}
```

```nrv composition/main.nrv
import host.server
import infra.state_hit_store
import domain.hit_store

composition Counter {
  bind HitStore to StateHitStore
  start Server
}
```

```nrv tests/usecase/record_hit.nrvt
import infra.state_hit_store
import usecase.record_hit
import domain.hit_store

test for RecordHit {
  test "counts each hit" {
    bind State to MemState
    bind HitStore to StateHitStore
    assert raw(RecordHit.run()) == 1
    assert raw(RecordHit.run()) == 2
  }
}
```

```nrv tests/host/server.nrvt
import host.server
import infra.state_hit_store
import domain.hit_store

test for Server {
  test "run serves the handler on the port from PORT" {
    bind Http to MemHttp
    bind Env to FixedEnv("PORT=9000")
    bind State to MemState
    bind HitStore to StateHitStore
    Server.run()
    assert Server.port() == 9000
  }

  test "a request goes to a usecase and the result gets a status" {
    bind State to MemState
    bind HitStore to StateHitStore
    assert Server.handle(method: "POST", path: "/hit", _body: "").status == 201
    assert Server.handle(method: "GET", path: "/hits", _body: "").body == "1"
    assert Server.handle(method: "GET", path: "/nope", _body: "").status == 404
  }

  test "the port defaults to 8080 when PORT is unset or not a number" {
    bind HitStore to StateHitStore
    bind Env to FixedEnv("HOME=/h")
    assert Server.port() == 8080
    bind Env to FixedEnv("PORT=abc")
    assert Server.port() == 8080
  }
}
```

```nrv tests/infra/state_hit_store.nrvt
import infra.state_hit_store
import domain.hit_store

test for StateHitStore {
  test "a stored count that is not a number reads as zero" {
    bind State to MemState
    bind HitStore to StateHitStore
    state_set(key: "hits", value: "x")
    assert raw(HitStore.load()) == 0
  }
}
```

## Serving TCP lines

`tcp_serve(port, Class.fn, limit)` (capability `Net`) serves on `127.0.0.1` (or `NET_BIND`), one connection at a time. Each line a client sends (without `\n` or `\r\n`) goes to the handler, which is `fn(line: text) -> text`; the returned text plus `\n` is written back. `limit` is the number of connections served, `0` means forever. A handler failure closes that connection. A reference draws the call edge and its `needs` are charged to the caller; in a host the handler must be a usecase's `run` (E0515). A text literal handler is E0613.

```nrv line.nrv
class Echo {

  fn reply(line: text) -> text { "got " + line }

}
```

```nrv line_main.nrv
import line

class LineMain {

  fn serve(port: integer) needs Net { tcp_serve(port: port, handler: Echo.reply, limit: 0) }

}
```

```nrv tests/line_main.nrvt
import line
import line_main

test for LineMain {
  test "line server wires the handler" {
    bind Net to MemNet
    LineMain.serve(7000)
    assert Echo.reply("hi") == "got hi"
  }
}
```

## Example

```nrv main.nrv
class Stamp {

  fn announce(who: text) needs Console { print("hi " + who) }

  fn label(base: integer) -> integer needs Clock { base + now() }

  fn save(path: text, body: text) -> Result<unit, text> needs Filesystem {
    write_file(path: path, text: body)
  }

}
```

```nrv tests/main.nrvt
import main

test for Stamp {
  test "Label adds the clock" {
    bind Clock to FixedClock(100)
    assert Stamp.label(1) == 101
  }

  test "Save then read back" {
    bind Filesystem to MemFs
    let saved = Stamp.save(path: "/mem/a.txt", body: "body")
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

`bind Console to X` inside a `composition` is E0607: capabilities come from the host, doubles exist only in tests. To swap an effect in production, wrap it in a contract of your own (`nerva docs layers`) whose implementation `needs` the capability.
