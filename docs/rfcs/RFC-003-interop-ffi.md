# RFC-003: Interop and FFI

## Summary
Nerva interoperates with existing ecosystems through a C-interface FFI. FFI is allowed only inside implementation packages, behind a contract, and is marked unsafe.

## Motivation
A new language has no ecosystem. Wrapping existing native libraries behind contracts gives immediate reach without letting unsafe code spread into application code.

## Design
- FFI declarations are legal only in implementation packages; application and contract packages cannot use them.
- Every FFI-backed package satisfies a contract and passes its conformance suite (RFC-002).
- FFI blocks are marked `unsafe`; the compiler lists them in `nerva inspect` and package metadata.
- **Capabilities (RFC-001):** foreign code is opaque to effect tracking, so an FFI package must declare and be granted the capabilities it may exercise; consumers see these in the package's permissions.
- **Ownership at the boundary (decision 1 in RFC-000):** values passed to foreign code are either borrowed for the call duration or explicitly transferred; foreign-allocated memory is wrapped in an owning type with a declared release function. Foreign code must not retain borrowed pointers.
- Only the C ABI is supported; other languages bind through it.

## Prototype (implemented)
```
class SystemLibc satisfies Libc {
  unsafe extern "C" fn strlen(s: text) -> integer needs Native
}
```
- A declaration has no body. The function name is the C symbol, so the contract's operations carry the C names. An optional string after `"C"` names a shared library (`unsafe extern "C" "libmysqlclient.dylib" fn ...`); without it, symbols already in the process (libc) are used.
- A class may satisfy several contracts: `class X satisfies A, B from "lib" { ... }` (RFC-006, RFC-027); `from` comes after the list.
- A class may name libraries once: `class X satisfies C from "a|b|c" { ... }`; the candidates are tried in order and the first that loads is used, so one package runs on macOS and Linux. A foreign fn can still name its own.
- Checked: E1001 (class does not satisfy a contract), E1002 (no `needs`), E1003 (type cannot cross the boundary). Allowed types: `integer` (a C `long`/`size_t`, also how pointers and handles travel; pass `0` for NULL), `bool`, `text` (copied in as a NUL-terminated string, copied out of a returned `char*`), and `unit` as a return.
- `nerva inspect` and the IR report `"unsafe": true` per function. Tests that call the real library bind `Native` to `RealNative`, which puts them in the `unpure` category.
- The interpreter resolves symbols with `dlopen`/`dlsym` and calls them with up to 8 one-register arguments. Unix only.
- Not built: structs, floats, 32-bit ints, returned text, owned foreign memory with a release function, callbacks, a symbol name different from the function name, sandboxing. A real driver such as `libmysqlclient` needs most of these; the first one to add is owned foreign pointers.
- Examples: `examples/native` (libc) and `registry_items/packages/mysql` (libmysqlclient: connect, query, result rows, error, close; run once by hand against a MySQL 9.4 server, the committed tests need none). Reading a `char**` row uses the built-in `row_fields(row, n)`, which returns `List<Option<text>>` (`None` is SQL NULL), needs `Native` and trusts the address, so a wrong pointer crashes the process.

## Alternatives considered
- FFI anywhere: simplest, destroys the capability and impact-analysis guarantees.
- Per-language bridges (JVM, Node): large surface, deferred.
- No FFI: leaves the language without an ecosystem.

## Agent impact
Agents are steered to existing contracts and implementations; writing `unsafe` code is confined to a small, reviewable package kind.

## Unresolved
- Migration RFC (issue 5): moving an existing codebase to Nerva incrementally.
- Callbacks from foreign code into Nerva and their interaction with tasks.
- Sandboxing foreign code beyond declared capabilities.
