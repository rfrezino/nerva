# RFC-058: `bytes`, `BytesOps` and binary file IO

## Status
Built (owner direction, 2026-12-20). Closes the "no bytes type" gap (`examples/rosedb/GAPS.md` row 6). No new diagnostic code.

## Summary
`bytes` is a built-in type: an immutable sequence of octets. `BytesOps` (`import std.bytes`, a pure std contract with the default `StdBytes`) converts between `bytes`, text, lists of integers, hex and base64. `Filesystem` gains `read_bytes`, `write_bytes` and `append_bytes`. HTTP and TCP bodies stay text.

## Motivation
Everything binary had to pass through `text`, which must be valid UTF-8, so a checksum input, an image, a compressed file or a length-prefixed binary log could not be represented. RFC-043 listed bytes as out of scope until a program needed them; `rosedb` was the first.

Customer impact: a service that stores uploads, signs payloads or speaks a binary format can be written in Nerva with its data kept as data, instead of being forced to Base64 text or an external helper.

## Design
- **Type.** `bytes` is a type name (reserved, like `Set`). Equality (`==`, `assert`) compares octets. There is no literal: values come from `BytesOps`, `read_bytes` or a base64/hex string. `bytes` has no JSON form (`Json.encode` of one is E0201) and shows in a failed assert as `Bytes(<hex>)`.
- **`BytesOps`** (pure, `PURE_STD`): `from_text`, `to_text` (`Result`, strict UTF-8), `length`, `get` (`Option<integer>`), `slice(data, first, count)` (clamps: a negative `first` is 0, past the end gives the rest, a count of 0 or less gives nothing), `concat`, `from_list` (`Result`, each item 0 to 255), `to_list`, `hex`, `from_hex`, `base64`, `from_base64`. Errors are values, nothing panics.
- **Filesystem.** `read_bytes(path) -> Result<bytes, text>`, `write_bytes(path, data)` (atomic on the real disk, like `write_file`) and `append_bytes(path, data)`. `MemFs` now stores octets, so a text file and a binary file are the same thing there as on disk; `read_file` of a file that is not UTF-8 is `Err("stream did not contain valid UTF-8")`.
- **Value.** `Value::Bytes(Arc<Vec<u8>>)`: copying a value is cheap.
- **Run and build.** The interpreter and a built binary behave the same.

## Examples
```
let a = BytesOps.from_text("héllo")
BytesOps.length(a)                     // 6: é is two octets
BytesOps.hex(BytesOps.slice(a, 1, 2))  // "c3a9"
write_bytes(path, a)                   // Ok(())
```

## Alternatives considered
- **A list of integers as the byte string.** No type safety, 16 bytes per octet in the interpreter, and no way to tell a byte list from other integer lists.
- **Making `text` carry arbitrary octets.** Breaks every text operation (length, upper, JSON).
- **A literal syntax (`b"..."`).** One more lexer rule for something `BytesOps.from_text` and `from_hex` already do. Not added.
- **Bytes in `tcp_serve`.** Not added: its handler is `fn(line: text) -> text`, a line protocol, so there is no body to carry octets. A binary protocol needs a different handler shape; add it with the first service that speaks one.

## Agent impact
`nerva docs std` lists `bytes` next to encodings, and `nerva docs types` has a row for it, so an agent that needs binary data finds the type and the file operations without guessing.

## Security and performance
No new capability: file access is still `Filesystem`. Decoders are strict and return `Err` for malformed input. `bytes` values are shared, not copied, when passed around.

## Acceptance criteria
- `tests/bytes.rs`: `nerva run`, `nerva test` and a built binary print the same output; `MemFs` keeps non-UTF-8 octets; misuse is E0201.
- Unit tests in `interp/bytes.rs` for `slice` and `from_list`.

## Built after the first cut
- `HashOps.sha256_bytes`, `sha512_bytes`, `crc32_bytes`, `hmac_sha256_bytes` take `bytes` (same results as the text forms over the UTF-8 octets).
- `HttpClientOps.get_bytes` and `post_bytes` return and send octets; `get` stays UTF-8 only and is `Err` for other octets. `FixedHttpClient` answers a `bytes` call with the octets of its text.
- `HttpReply.bytes(status, content_type, disposition, data: bytes)` replaces the `hex: text` parameter; the registry host converts its stored hex with `BytesOps.from_hex`.
- `tests/bytes_io.rs`: known vectors, a real server for the client, a real client for the reply, run and build agree.

## Unresolved
- `bytes` in `tcp_serve` (see Alternatives).
- A user implementation of `BytesOps` cannot be written: `from_text` must return `bytes`, an infra cannot call another infra (E0506) or a primitive (E0101), and there is no literal, so it has no way to make a value. The default is the only implementation; tests use it directly. A `bytes` literal would fix it.
