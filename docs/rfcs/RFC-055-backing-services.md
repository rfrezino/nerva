# RFC-055: Backing services: cache, search and circuit breaker

Status: Draft. The contracts and in-memory implementations are built as packages; the Redis and Elasticsearch implementations are not, for the reasons under "What is missing".

## Summary
A service that uses Postgres, a cache, a search index and a circuit breaker gets each of them as a **package that holds a contract and an implementation**, and a blueprint binds them in its `composition/`. No second blueprint and no new language feature is needed for this. Three packages exist in `registry_items/packages/`: `cache` (`Cache`, `MemoryCache`), `search` (`Search`, `MemorySearch`) and `circuit_breaker` (`CircuitBreaker`, `StateCircuitBreaker`).

## Motivation
A real service has several backing services at once, and each can fail or be replaced. They should be swappable by one `bind` line (a Redis cache in production, the in-memory one in a test), and a failing one should not take the service down with it.

## Design
- **One contract per service, in the package's `domain/`.** `Cache.get|set|delete` with a time to live, `Search.put|remove|query`, `CircuitBreaker.allow|succeeded|failed`. Every parameter is a domain type (`CacheKey`, `TtlSeconds`, `DocId`, `HitLimit`, `CircuitName`).
- **The implementation is an `infra` in the same package.** The in-memory ones use the `State` capability (and `Clock` for expiry), so a test binds `MemState` and `FixedClock(n)` and needs nothing running. A Redis or Elasticsearch implementation is another `infra` that satisfies the same contract; the composition binds the one it wants.
- **A package carries no usecase or host** (E0519), so the flow stays in the app: a usecase asks `Cache` or `Search`, never a product.
- **The circuit breaker is a contract too, not a wrapper.** An `infra` that talks to a remote service says `needs CircuitBreaker` and wraps its own calls:

```nrv
infra GuardedStore satisfies Store needs CircuitBreaker {
  fn read(id: StoreId) -> Result<Row, text> {
    if CircuitBreaker.allow(CircuitName("db")) {
      CircuitBreaker.succeeded(CircuitName("db"))
      Ok(Row("row " + raw(id)))
    } else {
      Err("circuit open")
    }
  }
}
```

  `StateCircuitBreaker` opens a circuit after 5 failures in a row, refuses calls for 30 seconds, then lets one call try again; a success closes it. The numbers are constants of that infra; a policy parameter is the first thing to add if they need to change per service. Its state is per process.

## What is missing
- **A Redis implementation.** The language has no TCP client capability (`tcp_serve` is a server), and `libhiredis` is not part of the toolchain. A Redis `infra` needs one of: a `TcpClient` capability in the language, or an FFI binding like the one `postgres` uses (`unsafe extern`), which needs the library installed.
- **An Elasticsearch implementation.** `HttpClientOps` has `get` and `post` only, with no headers and no `PUT` or `DELETE`. Elasticsearch needs `PUT /index/_doc/id`, `DELETE` and, in most deployments, an `Authorization` header. The client needs those first.
- **A shared breaker across processes.** The in-memory state is per process; a Redis-backed breaker would need the same TCP client.
- **A decorator form.** A language-level `bind Store to PostgresStore wrapped_by CircuitBreaker` would keep the guard out of every infra. Not needed to make this work; worth deciding once there are two or three guarded infras.

## Verification
`nerva check` and `nerva test` pass on all three packages at 100% function, branch and statement coverage; `nerva package --body` packages them. The guard above was run in a copy of the `circuit_breaker` package with a `Store` contract: after five `failed` calls its `read` answers `Err("circuit open")`. (The sketch calls `succeeded` without making a remote call; a real infra reports the outcome of its call.) Nothing here was run against Redis, Elasticsearch or a real remote service.

## Unresolved
- Whether `Cache` should carry a bulk operation, and `Search` a ranking; the contracts are the smallest that two products can both satisfy.
- Where the breaker's thresholds are configured.
