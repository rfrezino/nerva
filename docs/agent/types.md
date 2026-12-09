# Types

## The set

| Type | Values | Notes |
|---|---|---|
| `integer` | `0`, `-3` | 64 bit; overflow is a runtime error of kind `overflow`, never a wrap |
| `decimal` | `1.50` | exact base-10; `to_decimal(n)`, `decimal_to_text(d)` |
| `text` | `"abc"` | UTF-8; `+` joins; `length` counts characters |
| `bool` | `true`, `false` | |
| `unit` | `()` | what a function without `->` returns |
| `List<T>` | `range(3)` | immutable; `append` and `concat` return new lists |
| `Option<T>` | `Some(x)`, `None` | `get`, `find`, `to_integer` return one |
| `Result<T, E>` | `Ok(x)`, `Err(e)` | the only error mechanism; see `nerva docs errors` |
| `Secret` | from `config_secret` | prints as `<secret>`; `reveal(s)` is the only way to the text |
| `Task<T>`, `Mutex`, `RwLock` | | concurrency (`scope`, `spawn`, `join`) |

There is no implicit conversion: `to_text(n)` for integer to text, `to_integer(t)` (an `Option`) for text to integer, `to_decimal(n)`. A mismatch is E0201, an unknown type or wrong number of type arguments is E0102.

## Records and aliases

```nrv price.nrv
type CustomerId = integer

type Price { cents: integer, currency: text }

class Prices {
  fn add(a: Price, b: Price) -> Result<Price, text> {
    if a.currency == b.currency {
      Ok(Price(a.cents + b.cents, a.currency))
    } else {
      Err("currency mismatch: " + a.currency + " vs " + b.currency)
    }
  }

  fn owner_label(id: CustomerId) -> text { "customer " + to_text(raw(id)) }
}
```

```nrv tests/price.nrv
import price

test for Prices {
  test "Adds same currency" {
    assert Prices.add(Price(100, "CAD"), Price(250, "CAD")) == Ok(Price(350, "CAD"))
  }

  test "Refuses mixed currency" {
    assert Prices.add(Price(1, "CAD"), Price(1, "USD")) == Err("currency mismatch: CAD vs USD")
  }

  test "Alias unwraps with raw" {
    assert Prices.owner_label(CustomerId(7)) == "customer 7"
  }
}
```

- A record is built positionally, compared with `==` field by field, and has no methods; put behaviour in a class.
- An alias is a distinct type: `CustomerId(7)` builds one, `raw(id)` unwraps it, and passing a bare `7` where `CustomerId` is expected is E0201.
- Records and aliases are declared at the top of a file next to its class and used by name from any module that imports it. Type, class and test names are unique program-wide (E0103), including the standard modules `std.money`, `std.http`, `std.config` (which define `Money`, `Currency` and more): pick another name.
- `==` works on every type including records, lists and `Result`. Tests compare whole values: `assert f() == Err("why")`.

## Matching

Every `Option` and `Result` is consumed with `match` (or `?` for `Result`). Nesting is checked for exhaustiveness (E0203 names the missing case):

```text
match find(line, "=") {
  Some(i) => Ok(substring(line, 0, i)),
  None => Err("no = in " + line),
}
```

Text and integer literals are patterns (`"cat" => ...`, `0 => ...`) but cover nothing for exhaustiveness: end such a `match` with `_ => ...`.
