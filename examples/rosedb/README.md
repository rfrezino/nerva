# rosedb

A Bitcask-style key-value store in Nerva, layered like `examples/items_api`. It is inspired by [rosedb](https://github.com/rosedblabs/rosedb) (see `NOTICE`) and exists to drive Nerva improvements: every missing feature hit is recorded in `GAPS.md` with the milestones it blocks and the smallest fix.

## Run

```
nerva run examples/rosedb                      # the demo: a fixed script, deterministic output
ROSEDB_LOG=/tmp/rosedb.log nerva run examples/rosedb
nerva build examples/rosedb --out=rosedb && ./rosedb
nerva test examples/rosedb --coverage=90
```
The demo deletes and rewrites the log named by `ROSEDB_LOG` (default: a temp file) on every start, unless `ROSEDB_KEEP=1`, which recovers the existing log instead. The release binary (`target/release/nerva`) runs the checksum about ten times faster than the debug one.

## Milestones

| | Milestone | Status |
|---|---|---|
| M1 | In-memory store: put, get, delete, TTL, batches | done |
| M2 | Append-only log: record encode and decode, checksum, durable writes (log first, then the keydir) | done |
| M3 | Recovery: rebuild the keydir from the log on start and reseed `next_batch_id` | done |
| M4 | Compaction: rewrite live records to a temp file and `rename` it over the log, hint files | done |
| M5 | TCP server with `GET`, `SET`, `DEL` | done |

## Layout

| File | Role |
|---|---|
| `usecase/entry.nrv`, `log_record.nrv`, `pending.nrv`, `decoded.nrv` | the data types |
| `usecase/keydir.nrv`, `wal.nrv` | the `Keydir` and `Wal` contracts (`Keydir.set_batch_id`, `Wal.replace` serve recovery and compaction) |
| `usecase/tail.nrv` | `Tail`: what a log scan found at the end of the log |
| `application/store.nrv` | `Store`: validation, TTL, reads; `apply` is the only code that changes the keydir |
| `application/batch.nrv` | `Batch`: pending writes, read-your-writes, commit |
| `application/durable_store.nrv` | `DurableStore`: encode and append to the log, then `Store.apply` |
| `application/record_codec.nrv`, `checksum.nrv`, `log_scan.nrv` | the log format, CRC-32, a whole-log verifier |
| `application/log_tail.nrv`, `recovery.nrv` | `LogTail`: find the safe end of the log; `Recovery`: rebuild the keydir, reseed batch ids, repair a torn tail |
| `application/compaction.nrv`, `hint.nrv` | `Compaction`: rewrite live records and the `<log>.hint` file; `Hint`: build and verify the hint |
| `application/record_kind.nrv`, `keydir_text.nrv` | record kind codes, text helpers for the keydir |
| `infrastructure/state_keydir.nrv` | `Keydir` over the `State` capability (`state_delete`, `state_keys`) |
| `infrastructure/file_wal.nrv` | `Wal` over `Filesystem` |
| `application/command.nrv` | `Command`: one protocol line in, one reply line out |
| `composition/server.nrv` | `Server`: log path from `Env`, the `tcp_serve` handler |
| `composition/app.nrv` | the demo, the server switch and the `composition` block |
| `tests/` | one file per class, same paths |

## Server

`ROSEDB_LOG=/tmp/r.log ROSEDB_PORT=7777 nerva run examples/rosedb` recovers the log (no reset) and serves forever, one connection at a time. Without `ROSEDB_PORT` the demo runs.

| Command | Reply |
|---|---|
| `GET <key>` | `OK <value>` or `NOT_FOUND` |
| `SET <key> <value>` (value is the rest of the line, may be empty) | `OK` |
| `DEL <key>` | `OK` (also when absent) |
| anything else, a missing key, any failure | `ERR <reason>` |

## Log format

One frame per record, text, no escaping because of the length prefixes:

```
<crc> <kind> <batch> <expire> <klen> <vlen>\n<key><value>\n
```
`kind` is 0 normal, 1 deleted, 2 batch finished. `klen` and `vlen` count characters, not bytes. `crc` is CRC-32 (IEEE, the `crc32` builtin) over `"<kind> <batch> <expire> <klen> <vlen>\n<key><value>"`. A batch is written with one append: its records, then a kind 2 record whose key is the batch id. Decoding is strict: a bad checksum, truncation or a bad header is a `CodecError { kind, at }` with `kind` one of `Truncated`, `BadHeader`, `BadTerminator`, `ChecksumMismatch`; `RecordCodec.message` renders it as `corrupt record at <offset>: <reason>`, the text every caller above `LogTail` sees.

## Recovery and compaction

- **Torn tail.** On start `Recovery.run` rebuilds the keydir. An error is a torn tail (everything before it is kept) only if its `CorruptKind` is `Truncated`, or `BadHeader` with no newline in the rest of the text (a header cut short); `LogTail.is_torn` is an exhaustive `match` on the kind, never on message text. Any other kind (`ChecksumMismatch`, `BadTerminator`, `BadHeader` followed by a newline) is damage: recovery fails with the `corrupt record` text and changes nothing on disk. Known limit: a corrupted length field mid-log that points past the end reads as `Truncated`, so it is taken for a torn tail; that is why the original is kept.
- **Repair.** A torn log is first copied to `<log>.torn`, then replaced (temp file plus `rename`) by its valid prefix, so a later append never lands after garbage.
- **Batch atomicity.** Only records up to the last batch-0 record or batch-finished marker are applied; the ops of a batch with no marker are dropped as part of the torn tail.
- **Reseed.** `Keydir.set_batch_id` raises the counter to the highest batch id seen in the log (including an unfinished batch), so an id is never reused.
- **Compaction.** `Compaction.run` recovers first, then rewrites only live, unexpired keys (kind 0, batch 0, original `expire`) through `Wal.replace` (temp file in the same directory, then `rename`), then writes `<log>.hint`. The keydir and the counter are untouched.
- **Hint file.** Same frame format; each record is kind 0, batch 0, the key, and the value `"<offset> <size>"` of that key's record in the compacted log (characters). It is advisory: recovery does not read it (the keydir holds values, GAPS.md 4); `Hint.verify` checks it against the log. The log is replaced before the hint, so a crash between leaves a stale hint that `Hint.verify` reports.

## Rules

- Keys are non-empty and hold no newline; values may be any text, including empty.
- A TTL is in seconds and an entry is expired when `expire > 0 && expire <= now`.
- The keydir holds values in memory, not file offsets as Bitcask does, because there is no ranged read (GAPS.md 4).
