# rosedb

A Bitcask-style key-value store in Nerva, layered like `examples/items_api`. It is inspired by [rosedb](https://github.com/rosedblabs/rosedb) (see `NOTICE`) and exists to drive Nerva improvements: every missing feature hit is recorded in `GAPS.md` with the milestones it blocks and the smallest fix.

## Run

```
nerva run examples/rosedb                      # the demo: a fixed script, deterministic output
ROSEDB_LOG=/tmp/rosedb.log nerva run examples/rosedb
nerva build examples/rosedb --out=rosedb && ./rosedb
nerva test examples/rosedb --coverage=90
```
The demo deletes and rewrites the log named by `ROSEDB_LOG` (default: a temp file) on every start. The release binary (`target/release/nerva`) runs the checksum about ten times faster than the debug one.

## Milestones

| | Milestone | Status |
|---|---|---|
| M1 | In-memory store: put, get, delete, TTL, batches | done |
| M2 | Append-only log: record encode and decode, checksum, durable writes (log first, then the keydir) | done |
| M3 | Recovery: rebuild the keydir from the log on start and reseed `next_batch_id` | planned |
| M4 | Compaction: rewrite live records to a temp file and `rename` it over the log, hint files | planned |
| M5 | TCP server with `GET`, `SET`, `DEL` | planned, blocked by GAPS.md 11 |

## Layout

| File | Role |
|---|---|
| `domain/entry.nrv`, `log_record.nrv`, `pending.nrv`, `decoded.nrv` | the data types |
| `domain/keydir.nrv`, `wal.nrv` | the `Keydir` and `Wal` contracts |
| `application/store.nrv` | `Store`: validation, TTL, reads; `apply` is the only code that changes the keydir |
| `application/batch.nrv` | `Batch`: pending writes, read-your-writes, commit |
| `application/durable_store.nrv` | `DurableStore`: encode and append to the log, then `Store.apply` |
| `application/record_codec.nrv`, `checksum.nrv`, `log_scan.nrv` | the log format, CRC-32, a whole-log verifier |
| `application/record_kind.nrv`, `keydir_text.nrv` | record kind codes, text helpers for the keydir |
| `infrastructure/state_keydir.nrv` | `Keydir` over the `State` capability (`state_delete`, `state_keys`) |
| `infrastructure/file_wal.nrv` | `Wal` over `Filesystem` |
| `composition/app.nrv` | the demo and the `application` block |
| `tests/` | one file per class, same paths |

## Log format

One frame per record, text, no escaping because of the length prefixes:

```
<crc> <kind> <batch> <expire> <klen> <vlen>\n<key><value>\n
```
`kind` is 0 normal, 1 deleted, 2 batch finished. `klen` and `vlen` count characters, not bytes. `crc` is CRC-32 (IEEE, the `crc32` builtin) over `"<kind> <batch> <expire> <klen> <vlen>\n<key><value>"`. A batch is written with one append: its records, then a kind 2 record whose key is the batch id. Decoding is strict: a bad checksum, truncation or a bad header is `corrupt record at <offset>: <reason>` (torn-tail tolerance is an M3 decision). Batch ids are unique per process only; M3 must reseed them from the log.

## Rules

- Keys are non-empty and hold no newline; values may be any text, including empty.
- A TTL is in seconds and an entry is expired when `expire > 0 && expire <= now`.
- The keydir holds values in memory, not file offsets as Bitcask does, because there is no ranged read (GAPS.md 4).
