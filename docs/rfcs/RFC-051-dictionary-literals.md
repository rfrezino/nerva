# RFC-051: Dictionary literals

Status: Draft. Built; the open choice (a real `Json` value type) is under Unresolved.

## Summary
`{"name": "publish", "max": 20}` builds a `Map`, written as Python writes a dict. When the keys are text and the values differ in type it is a document for `Json.encode`.

## Motivation
A dictionary was `MapOps.set(MapOps.set(MapOps.new(), "a", 1), "b", 2)`, and JSON in a program was a string full of `\"`: the registry's fixtures read `Ok(Payload("[{\"name\": \"publish\", \"max\": 20}]"))`. Both are noise an agent copies and gets wrong, and the string form is not checked at all.

## Design
- **Syntax.** `{k: v, k: v}` in an expression; a trailing comma is allowed. A key is any expression, but the parser takes `{` as a dictionary (not a block) only when it is followed by a literal or a name and a `:`, which a block never starts with. `{}` is the empty dictionary, except as a `match` arm body, where `=> {}` stays an empty block; write `MapOps.new()` there.
- **Typing.** Keys must be one type that can key a `Map` (integer, text, bool, an enum, an alias of one): E0201 otherwise. Values of one type give `Map<K, V>`. Values of different types under text keys give `Map<text, Any>`, a JSON document: its values are checked for a JSON form by `Json.encode`, not for type. Different value types under other keys are E0201 ("the values of a dictionary have different types").
- **JSON.** `Json.encode` already encoded a `Map` as an object and accepts `Any`, so a dictionary literal is encoded as is, nested dictionaries, lists, records, options (`None` is `null`) and enums included. A `Map` is ordered by key, so the keys come out sorted, not in the order written.
- **Raw text.** `"""..."""` (no escapes) already existed; the docs now say so, for a JSON fixture that is text and not a dictionary.
- **Representation.** `ExprKind::Dict { items }` holds keys and values alternating; the interpreter builds a `Value::Map`. No new runtime value.

## Examples
```nrv
Json.encode({"name": l.name, "max": l.max, "tags": ["x"], "nested": {"k": 1}})
```

## Alternatives considered
- **A distinct `Json` value type with a `json {...}` literal.** Safer (a mixed document would not be a `Map<text, Any>` that `MapOps.get` reads without a type check) and it would let the compiler check the document. It needs a new type through the checker, the interpreter and every `Json.*` signature, and the name `Json` is already the contract. Deferred; see Unresolved.
- **`map {...}` prefix.** Unambiguous with blocks but wordier, and the lookahead rule is enough.
- **Insertion order.** Python keeps it; `Map` is ordered by key (RFC-043), and one ordered map type is simpler than two.

## Agent impact
`nerva docs types` has a section with a checked example. An agent writes `Json.encode({...})` where it wrote an escaped string.

## Security and performance
None beyond `Json.encode`. A literal is built once per evaluation.

## Acceptance criteria
- `language/crates/nerva-cli/tests/dict_literals.rs`: typed, mixed, nested, empty and arm uses, `run`, `test` and a built binary agree; E0201 for mixed values under non-text keys, a key of another type, and a decimal key.
- The `types.md` example passes `nerva check` and `nerva test` (the docs test).

## Unresolved
- A real `Json` value type, so a mixed dictionary is not `Map<text, Any>`.
- Mixed lists (`[1, "a"]`) in a document; a list literal still needs one element type.
- Indexing `d["a"]` (as for lists, there is none: use `MapOps.get`), and insertion order.
