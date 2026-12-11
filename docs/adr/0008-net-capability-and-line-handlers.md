---
status: accepted
---

# A `Net` capability serves TCP through a line handler

`tcp_serve(port, "Class.fn", limit)` needs the `Net` capability. The handler is `fn(line: text) -> text`: each received line (trailing `\n` or `\r\n` stripped) is passed to it and the returned text plus `\n` is written back. Connections are served one at a time; `limit` is the number of connections, `0` means forever. Tests bind `MemNet`, which only checks the handler's arity, like `MemHttp`.

## Considered Options

- Raw sockets (accept, read, write as builtins): needs a bytes type and a concurrency story; neither exists.
- A line handler: matches `http_serve`, needs only `text`, and is enough for line protocols such as RESP-lite.
- Keeping the name `Network`: it was reserved but unused; `Net` is shorter and matches `MemNet`. Nothing depended on `Network`.

## Consequences

- Sequential and text-only: no binary frames, no TLS, no concurrent clients (upgrade with RFC-012).
- The bind address is `127.0.0.1`, or `NET_BIND` (a container sets `0.0.0.0`).
- Interpreter and built binary share one evaluator, so both behave the same.
- Still no TCP client.
