# rosedb

A Bitcask-style key-value store in Nerva, layered by intent (`usecase`, `infra`, `host`). It is inspired by [rosedb](https://github.com/rosedblabs/rosedb) (see `NOTICE`) and exists to drive Nerva improvements: every missing feature hit is recorded in `GAPS.md` with the milestones it blocks and the smallest fix.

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

Keywords are the layer (RFC-038): `domain` holds types, contracts and pure classes, `usecase` holds one functionality per file (its only public function is `run`), `infra` and `host` hold the rest.

| File | Role |
|---|---|
| `domain/entry.nrv`, `log_record.nrv`, `pending.nrv`, `decoded.nrv`, `tail.nrv`, `codec_error.nrv` | the data types (`CodecError` and `CorruptKind` say what is wrong with a frame) |
| `domain/keydir.nrv`, `wal.nrv`, `log_path.nrv` | the `Keydir`, `Wal` and `LogPath` contracts (`Keydir.set_batch_id`, `Wal.replace` serve recovery and compaction) |
| `domain/record_kind.nrv`, `keydir_text.nrv`, `key_rules.nrv`, `frames.nrv`, `codec_message.nrv`, `pending_ops.nrv` | pure plain classes: record kind codes, keydir text helpers, key and TTL validation, the checksummed frame body, error messages, the operations on a pending batch |
| `usecase/apply_record.nrv` | `ApplyRecord`: the only code that changes the keydir |
| `usecase/read_key.nrv`, `live_entry.nrv`, `list_keys.nrv`, `key_ttl.nrv` | `ReadKey` (get), `LiveEntry` (an entry unless expired), `ListKeys`, `KeyTtl` |
| `usecase/batch.nrv` | `Batch.run`: commit a pending batch in order after validating every key |
| `usecase/durable_write.nrv`, `durable_delete.nrv`, `durable_put_ttl.nrv`, `durable_append.nrv`, `durable_commit.nrv` | log first, then `ApplyRecord`: `DurableWrite` (put), `DurableDelete`, `DurablePutTtl`, `DurableAppend` (the shared step), `DurableCommit` (one append for a whole batch) |
| `usecase/encode_record.nrv`, `decode_record.nrv`, `decode_text.nrv`, `checksum.nrv` | the log format: `EncodeRecord`, `DecodeRecord` (typed `CodecError`), `DecodeText` (the error as text), CRC-32 |
| `usecase/verify_log.nrv`, `find_log_tail.nrv` | `VerifyLog`: a whole-log verifier; `FindLogTail`: find the safe end of the log |
| `usecase/recovery.nrv`, `report_recovery.nrv` | `Recovery`: rebuild the keydir, reseed batch ids, repair a torn tail; `ReportRecovery`: recover and print |
| `usecase/compaction.nrv`, `build_hint.nrv`, `verify_hint.nrv` | `Compaction`: rewrite live records and the `<log>.hint` file; `BuildHint` and `VerifyHint` |
| `usecase/command.nrv` | `Command`: one protocol line in, one reply line out |
| `usecase/run_demo.nrv` | `RunDemo`: the fixed demo script |
| `infra/state_keydir.nrv` | `Keydir` over the `State` capability (`state_delete`, `state_keys`) |
| `infra/file_wal.nrv` | `Wal` over `Filesystem` |
| `host/demo.nrv`, `host/tcp_server.nrv` | `Demo.run()` reads `ROSEDB_LOG` and `ROSEDB_KEEP` and calls `RunDemo`; `TcpServer.run()` reads `ROSEDB_PORT`, loads `ROSEDB_LOG` into the config, recovers and calls `tcp_serve(port, ServeLine.run, 0)` |
| `usecase/serve_line.nrv`, `infra/app_log_path.nrv` | `ServeLine.run` is the `tcp_serve` handler; the log path comes from the `LogPath` contract (`AppLogPath` reads `ROSEDB_LOG` from `Config`) |
| `composition/app.nrv` | `App.main` picks the host from `ROSEDB_PORT` (one composition, one `start`, GAPS.md 24), and the `composition` block |
| `tests/` | one file per usecase, infra, host and class, same paths (`tests/domain/` for the domain classes) |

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
`kind` is 0 normal, 1 deleted, 2 batch finished. `klen` and `vlen` count characters, not bytes. `crc` is CRC-32 (IEEE, the `crc32` builtin) over `"<kind> <batch> <expire> <klen> <vlen>\n<key><value>"`. A batch is written with one append: its records, then a kind 2 record whose key is the batch id. Decoding is strict: a bad checksum, truncation or a bad header is a `CodecError { kind, at }` with `kind` one of `Truncated`, `BadHeader`, `BadTerminator`, `ChecksumMismatch`; `DecodeRecord.message` renders it as `corrupt record at <offset>: <reason>`, the text every caller above `FindLogTail` sees.

## Recovery and compaction

- **Torn tail.** On start `Recovery.run` rebuilds the keydir. An error is a torn tail (everything before it is kept) only if its `CorruptKind` is `Truncated`, or `BadHeader` with no newline in the rest of the text (a header cut short); `FindLogTail.is_torn` is an exhaustive `match` on the kind, never on message text. Any other kind (`ChecksumMismatch`, `BadTerminator`, `BadHeader` followed by a newline) is damage: recovery fails with the `corrupt record` text and changes nothing on disk. Known limit: a corrupted length field mid-log that points past the end reads as `Truncated`, so it is taken for a torn tail; that is why the original is kept.
- **Repair.** A torn log is first copied to `<log>.torn`, then replaced (temp file plus `rename`) by its valid prefix, so a later append never lands after garbage.
- **Batch atomicity.** Only records up to the last batch-0 record or batch-finished marker are applied; the ops of a batch with no marker are dropped as part of the torn tail.
- **Reseed.** `Keydir.set_batch_id` raises the counter to the highest batch id seen in the log (including an unfinished batch), so an id is never reused.
- **Compaction.** `Compaction.run` recovers first, then rewrites only live, unexpired keys (kind 0, batch 0, original `expire`) through `Wal.replace` (temp file in the same directory, then `rename`), then writes `<log>.hint`. The keydir and the counter are untouched.
- **Hint file.** Same frame format; each record is kind 0, batch 0, the key, and the value `"<offset> <size>"` of that key's record in the compacted log (characters). It is advisory: recovery does not read it (the keydir holds values, GAPS.md 4); `VerifyHint.run` checks it against the log. The log is replaced before the hint, so a crash between leaves a stale hint that `VerifyHint.run` reports.

## Rules

- Keys are non-empty and hold no newline; values may be any text, including empty.
- A TTL is in seconds and an entry is expired when `expire > 0 && expire <= now`.
- The keydir holds values in memory, not file offsets as Bitcask does, because there is no ranged read (GAPS.md 4).
