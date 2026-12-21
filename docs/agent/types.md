# Types

## The set

| Type | Values | Notes |
|---|---|---|
| `integer` | `0`, `-3` | 64 bit; overflow is a runtime error of kind `overflow`, never a wrap |
| `decimal` | `1.50` | exact base-10; `to_decimal(n)`, `decimal_to_text(d)` |
| `text` | `"abc"` | UTF-8; `+` joins; `length` counts characters |
| `bool` | `true`, `false` | |
| `unit` | `()` | what a function without `->` returns |
| `List<T>` | `[1, 2]`, `range(3)` | immutable; `append` and `concat` return new lists |
| `Option<T>` | `Some(x)`, `None` | `get`, `find`, `to_integer` return one |
| `Result<T, E>` | `Ok(x)`, `Err(e)` | the only error mechanism; see `nerva docs errors` |
| `bytes` | `BytesOps.from_text(t)`, `read_bytes(path)` | an immutable sequence of octets for binary data; no literal, no JSON form (`nerva docs std`) |
| `Map<K, V>`, `Set<T>` | `{"a": 1}` or `MapOps.new()`, `SetOps.new()` | immutable, ordered; built with `MapOps` and `SetOps` (`nerva docs syntax`) |
| `Secret` | from `config_secret` | prints as `<secret>`; `reveal(s)` is the only way to the text |
| `Handle<T>` (what `spawn` returns), `Mutex`, `RwLock` | | concurrency (`scope`, `spawn`, `join`) |

There is no implicit conversion: `to_text(n)` for integer to text (an integer only; bool has no conversion call, see "Bool, Option and list items"), `to_integer(t)` (an `Option`) for text to integer, `to_decimal(n)`. A mismatch is E0201, an unknown type or wrong number of type arguments is E0102.

## Records and aliases

```nrv price.nrv
type CustomerId = integer

type Price {
  cents: integer,
  currency: text,
}

class Prices {

  fn add(a: Price, b: Price) -> Result<Price, text> {
    if a.currency == b.currency {
      Ok(Price(cents: a.cents + b.cents, currency: a.currency))
    } else {
      Err("currency mismatch: " + a.currency + " vs " + b.currency)
    }
  }

  fn in_currency(p: Price, currency: text) -> Price { Price(..p, currency: currency) }

  fn owner_label(id: CustomerId) -> text { "customer " + to_text(raw(id)) }

}
```

```nrv tests/price.nrvt
import price

test for Prices {
  test "Adds same currency" {
    assert Prices.add(a: Price(cents: 100, currency: "CAD"), b: Price(cents: 250, currency: "CAD")) == Ok(
      Price(cents: 350, currency: "CAD"),
    )
  }

  test "Refuses mixed currency" {
    assert Prices.add(a: Price(cents: 1, currency: "CAD"), b: Price(cents: 1, currency: "USD")) == Err(
      "currency mismatch: CAD vs USD",
    )
  }

  test "An update copies and replaces only what it names" {
    assert Prices.in_currency(p: Price(cents: 100, currency: "CAD"), currency: "USD") == Price(
      cents: 100,
      currency: "USD",
    )
  }

  test "Alias unwraps with raw" {
    assert Prices.owner_label(CustomerId(7)) == "customer 7"
  }
}
```

- A record is built positionally, compared with `==` field by field, and has no methods; put behaviour in a class.
- `Price(..p, cents: 0)` is a copy of the record `p` with the named fields replaced (the type name, `..`, the record, then `field: value` for each change). Use it instead of rebuilding a record field by field; the rest comes from `p`. A field that does not exist is E0101, a wrong type E0201, a field named twice E0202, and `p` must be a `Price` (E0201).
- An alias is a distinct type: `CustomerId(7)` builds one, `raw(id)` unwraps it, and passing a bare `7` where `CustomerId` is expected is E0201.
- An enum is `type Kind = A | B | C` (two or more uppercase variants; a single name after `=` is an alias). A variant is bare (`Open`) or carries values, `type Fail = Truncated(integer) | Range(integer, integer) | Empty`: build it like a call (`Truncated(7)`, `Range(1, 5)`; bare `Truncated`, a wrong value type or count is E0201) and match it with bindings (`Truncated(n) => ...`, `Range(low, high) => ...`; one binding per value, and a literal or nested pattern inside must cover the value or E0203). A variant that carries a value has no JSON form. `==` and `!=` work, and the variant names share the program-wide namespace of types and fns (E0103).
- A class with fields is a type named like the class, but unlike a record it is a shared reference (see `nerva docs syntax`, "Classes with fields"): `List<Counter>`, `Option<Counter>` and `Result<Counter, text>` hold references, and the instance is never copied.
- Records and aliases are declared at the top of a file next to its class and used by name from any module that imports it. Type, class and test names are unique program-wide (E0103), and a name of a built-in (`Handle`, `List`, `Map`, `Set`, `Option`, `Result`, `Mutex`, `RwLock`, `Secret`, `integer`, `decimal`, `text`, `bool`, `unit`, `Some`, `None`, `Ok`, `Err`) is refused with the same code, including the standard modules `std.money`, `std.http`, `std.config` (which define `Money`, `Currency`, the contracts `MoneyOps`, `HttpReply`, `ConfigSources` and their default infra `StdMoneyOps`, `StdHttpReply`, `StdConfigSources`): pick another name.
- `==` works on every type including records, lists and `Result`. Tests compare whole values: `assert f() == Err("why")`.

## Generics

A function and a record type may take type parameters: `fn first<T>(xs: List<T>) -> Option<T> { get(xs, 0) }` and `type Pair<A, B> { left: A, right: B }`. A call needs no type arguments: `Main.first(["a"])` is `Option<text>`, `Pair(left: 1, right: "a")` is `Pair<integer, text>`, and `p.left` and `Pair(..p, left: 2)` keep them. Write the arguments where a type is named: `fn swap<A, B>(p: Pair<A, B>) -> Pair<B, A>`. Rules:

- Inside the function a type parameter is opaque: only passing it, storing it and returning it type-check (`x + x` on a `T` is E0201). There are no bounds.
- Arguments that disagree (`Main.both(1, "x")` for `both<T>(a: T, b: T)`) are E0201 at the second one; a record named with the wrong number of arguments, or an unknown name, is E0102.
- Not generic: contract operations, enums, classes and aliases (a type parameter there is E0001).
- A generic function named as a callback (`map(xs, Main.ident)`) reads its type parameters as unknown.

## List literals

`[]`, `[a]` and `[a, b, c]` (a trailing comma is allowed) build a `List`. The element type is that of the first item and every other item must match it (E0201); `[]` fits any `List<T>` (a parameter, a return type, a `let` with a type). There is no indexing: `xs[0]` is E0001, use `get(xs, i)`.

```nrv list_literals.nrv
type Line {
  sku: text,
  qty: integer,
}

class Lines {

  fn add(lines: List<Line>, line: Line) -> List<Line> { append(items: lines, item: line) }

  fn none() -> List<Line> { [] }

  fn two() -> List<Line> { [Line(sku: "a", qty: 1), Line(sku: "b", qty: 2)] }

}
```

```nrv tests/list_literals.nrvt
import list_literals

test for Lines {
  test "Literals build lists" {
    assert count(Lines.none()) == 0
    assert count(Lines.add(lines: Lines.none(), line: Line(sku: "c", qty: 3))) == 1
    assert get(items: Lines.two(), index: 1) == Some(Line(sku: "b", qty: 2))
    assert [1, 2] == append(items: [1], item: 2)
  }
}
```

## Dictionary literals

`{"a": 1, "b": 2}` builds a `Map` (`{}` is the empty one; in a `match` arm write `MapOps.new()`, because `=> {}` is an empty block). Keys are one type (integer, text, bool, an enum or an alias of one) and values are one type, typed by the first entry (E0201 otherwise). When the keys are text and the values differ in type (`{"name": "p", "max": 20, "tags": ["a"], "ok": true}`) it is a document for `Json.encode`: the values are checked for a JSON form but not for type, so build JSON this way and read data back with a record and `Json.decode`, not with `MapOps.get`. A `Map` is ordered by key, so `Json.encode` writes the keys sorted, not in the order written. Raw text `"""..."""` takes no escapes, which suits a JSON fixture: `"""{"a": 1}"""`.

```nrv dict_literals.nrv
import std.json

type Limit {
  name: text,
  max: integer,
}

class Limits {

  fn counts() -> Map<text, integer> { {"a": 1, "b": 2} }

  fn document(l: Limit) -> text {
    Json.encode({"name": l.name, "max": l.max, "tags": ["x"], "nested": {"k": 1}})
  }

}
```

```nrv tests/dict_literals.nrvt
import dict_literals
import std.json

test for Limits {
  test "A dictionary encodes as a JSON object" {
    assert Json.encode(Limits.counts()) == "{\"a\":1,\"b\":2}"
    assert Limits.document(Limit(name: "p", max: 3)) == "{\"max\":3,\"name\":\"p\",\"nested\":{\"k\":1},\"tags\":[\"x\"]}"
    assert Limits.counts() == {"b": 2, "a": 1}
  }
}
```

## Matching

Every `Option` and `Result` is consumed with `match` (or `?` for `Result`). Nesting is checked for exhaustiveness (E0203 names the missing case):

```text
match find(line, "=") {
  Some(i) => Ok(substring(line, 0, i)),
  None => Err("no = in " + line),
}
```

An enum is matched by its variants; E0203 lists the ones missing (`missing: BadHeader, BadTerminator`) and `_` covers the rest. A variant of another enum is E0201.

Text and integer literals are patterns (`"cat" => ...`, `0 => ...`) but cover nothing for exhaustiveness: end such a `match` with `_ => ...`.

## Bool, Option and list items

- There is no bool-to-text builtin: `to_text` takes an integer only and `print` takes text only. Write the `if`.
- An `Option` is never a plain value: consume it with `match`. Passing an `Option<text>` where `text` is expected is E0201 (its fix names `match`).
- `get(xs, i)` is the way to an item (`Option<T>`); there is no `xs[0]` (E0001). `Json.items(doc)` is a `List<text>`, so `get(Json.items(doc), 0)` is the first array element; `slice(xs, 1, count(xs) - 1)` is the rest.
- `to_integer(t)` is an `Option` too: parse with a fallback as below.

```nrv picks.nrv
class Picks {

  fn first_or(xs: List<text>, other: text) -> text {
    match get(items: xs, index: 0) {
      Some(v) => v,
      None => other,
    }
  }

  fn number_or_zero(t: text) -> integer {
    match to_integer(t) {
      Some(n) => n,
      None => 0,
    }
  }

  fn rest(xs: List<text>) -> List<text> { slice(items: xs, start: 1, len: count(xs) - 1) }

  fn yes_no(b: bool) -> text {
    if b {
      "true"
    } else {
      "false"
    }
  }

}
```

```nrv tests/picks.nrvt
import picks
import std.json
import std.text

test for Picks {
  test "Bool becomes text with an if" {
    assert Picks.yes_no(true) == "true"
    assert Picks.yes_no(false) == "false"
  }

  test "First item or a default" {
    assert Picks.first_or(xs: TextOps.words("a b"), other: "-") == "a"
    assert Picks.first_or(xs: TextOps.words(""), other: "-") == "-"
    assert Picks.first_or(xs: Json.items("[{\"a\":1},2]"), other: "-") == "{\"a\":1}"
    assert Json.array(Json.items("[\"a\",\"b\"]")) == "[\"a\",\"b\"]"
    assert get(items: Json.kinds("[5,\"5\"]"), index: 0) == Some("number")
  }

  test "Parse with a fallback" {
    assert Picks.number_or_zero("12") == 12
    assert Picks.number_or_zero("x") == 0
  }

  test "Rest of a list" {
    assert count(Picks.rest(TextOps.words("a b c"))) == 2
  }
}
```

## Functions as arguments

There is no function type. `map`, `filter`, `all` and `any` take a function by name (`map(xs, Words.upper)`), checked against the list's element type: a wrong parameter type or a non-`bool` result for `filter`/`all`/`any` is E0201, a function that does not take exactly one parameter is E0202. Pass a function that does the work you need; for extra context use a record field or recursion.
