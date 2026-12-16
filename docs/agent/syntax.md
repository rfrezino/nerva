# Syntax reference

Everything the parser accepts, with the one canonical spelling. `nerva check <path>` rewrites any file to it (width 100, 2-space indent, no tabs).

## Files and modules

- A source file is `<name>.nrv`. Its module name is its path from the project root with `.` for `/`: `usecase/invoice.nrv` is `usecase.invoice`.
- `import a.b` makes the names of module `a.b` usable (E0101 without it). Put imports at the top of a file.
- A file holds one class (W0707) and any `type` declarations. A function outside a class is E0701.
- To pick a registry package version: `import a.b from owner.name version "<req>" as alias`, used as `alias.Name.fn`.

## Declarations

```text
type CustomerId = integer                 // alias: a distinct type, unwrap with raw(id)
type Point { x: integer, y: integer }     // record, built as Point(1, 2)
type Kind = Open | Closed                 // fieldless enum: bare variants, matched exhaustively

class Main {
  fn name(a: integer, b: text) -> text needs Console { ... }   // no keyword: public
  protected fn hook() -> integer { 1 }    // same as private until a class has a child
  private fn helper() -> integer { 1 }    // only this class and its tests
}

usecase Total "Sums" needs InvoiceRepository { ... }   // class-level needs: contracts every function of it uses (never a capability)
contract Reader { fn read(path: text) -> text needs Filesystem }   // an operation's capabilities: a ceiling for implementations

contract Repo { fn save(id: integer) -> Result<integer, text> }
class FileRepo satisfies Repo { ... }     // satisfies A, B for several contracts
composition App { bind Repo to FileRepo  start Main.main }   // composition/ only; `start Host` runs `Host.run`
```

Functions are called `Class.fn(args)`; contract operations are called `Contract.op(args)`. A function with no `->` returns `unit`. The body is a block; its last expression (no trailing statement) is the value. There is no `return`.

## Classes with fields

A class may declare fields. A class with fields is also a type: `Tally("a")` builds an instance, `t.label` reads a field, `t.total = e` changes one, and `t.add(2)` calls the instance function `Tally.add(t, 2)`.

```nrv tally.nrv
class Tally {
  readonly field label: text
  private field total: integer = 0

  fn add(self, n: integer) -> integer {
    self.total = self.total + n
    self.total
  }
}
```

```nrv tests/tally.nrvt
import tally

test for Tally {
  test "an alias sees the change" {
    let a = Tally("a")
    let b = a
    assert a.add(2) == 2
    assert b.add(3) == 5
    assert a.label == "a"
  }
}
```

- Fields are mutable unless `readonly` (assigning one is E0710). `private`/`protected` work as for functions (E0609 outside); no keyword is public. Fields come first in a class, in declaration order; the formatter never sorts them.
- The constructor takes the fields without an initialiser (`= expr`, no `self`, no other field) in order (E0708); a non-public field without an initialiser makes it private to the class and its tests (E0709).
- Instances are shared references: `let b = a` aliases, and a callee's assignment is visible to its caller. Records, lists and scalars stay values. `==` on instances is E0201; compare fields.
- `self` is the first parameter of an instance function and takes no type. Only `obj.field = e` assigns (E0711 for a local, a record field or a list element). A satisfying class has no fields (E0707; an `infra` E0513).
- An instance with a non-`readonly` field cannot be a `spawn` argument or task result (E0712); `State` is the cross-task memory.
- An instance lives only as long as the values that hold it. To keep one across served requests, store its field values in `State` (text only, so convert numbers to text) and rebuild it in each handler.

### Inheritance

`class Child extends Parent` (before `satisfies`) inherits the parent's fields (the constructor takes them first) and functions. One parent only, no `super`. A child replaces an inherited public or protected instance function only with `override` (E0705 without it, E0706 when there is nothing to override or the signature differs). `Parent.f(self, x)` runs exactly the parent's version; `obj.f(x)` runs the version of the object's runtime class. A child fits where its parent is expected. `protected` is seen by descendants and their tests. A class that satisfies a contract cannot be extended; a bad parent or a cycle is E0704.

```nrv shape.nrv
class Shape {
  field sides: integer

  fn describe(self) -> text { "shape" }

  fn sides_of(s: Shape) -> integer { s.sides }
}
```

```nrv square.nrv
import shape

class Square extends Shape {
  override fn describe(self) -> text { "square" }
}
```

## Statements and expressions

| Form | Notes |
|---|---|
| `let x = e` | immutable; an unused `let` is W0705 |
| `for x in xs { ... }` | over a `List<T>`; the only loop. For anything else recurse |
| `if c { a } else { b }` | an expression; `else if` chains |
| `match e { P => x, ... }` | exhaustive; arms separated by commas; nested patterns and literals |
| `e?` | on a `Result`: yield the `Ok` value or return the `Err` |
| `assert e` / `assert e "why"` | tests only |
| `a && b`, `a || b`, `!a` | short-circuit, `bool` operands |
| `- n`, `+ - *`, comparisons | comparisons do not chain; text `+` joins |
| `Point(1, 2)`, `p.x`, `make().x` | record construction and field read |
| `scope { }`, `spawn Class.fn(x)`, `join(t)` | structured concurrency; `with lock { }` for `mutex()`; `with read rw { }` / `with write rw { }` for `rwlock()` |

Comments: `// ...`. A comment on its own line goes inside a function or test body, or in the first lines right after the `{` of a class (E0621); one trailing code is always fine. Do not repeat what the name, description and types already say. Text literals use `"..."` with `\n` for a newline.

## Built-in functions

Pure (no `needs`):

| Group | Functions |
|---|---|
| numbers | `abs`, `min`, `max`, `div(a, b)` and `rem(a, b)` (`Result<integer, text>`), `to_text(n)`, `to_decimal(n)`, `decimal_to_text(d)`, `bit_and`, `bit_or`, `bit_xor` (integers), `shift_left(n, c)`, `shift_right(n, c)` (`c` is 0 to 62, else an `overflow` failure; `shift_left` also fails when a bit would be lost; `shift_right` keeps the sign) |
| checksum | `crc32(t)` (`integer`: standard CRC-32 of the UTF-8 bytes, so `crc32("123456789")` is `3421780262`) |
| text (`import std.text`) | `length(t)` and `to_integer(t)` stay plain functions; the rest is the `TextOps` contract (default `StdTextOps`): `trim`, `upper`, `lower`, `replace(t, old, new)`, `substring(t, offset, count)` (characters, clamped), `find(t, part)` (`Option<integer>`, a character index), `starts_with(t, prefix)`, `ends_with(t, suffix)`, `contains(t, part)`, `remove_prefix(t, p)` (`text`: `t` unchanged when `p` is not a prefix; `strip_prefix` is the `Option` form), `repeat(t, n)`, `chars(t)`, `compare(a, b)` (`-1`, `0` or `1`), `byte_length(t)`, `split(t, sep)` (non-empty `sep`), `join(items, sep)` (an absent value shows as `NULL`), `translate(t, from_chars, to_chars)` (like `tr`), `delete_chars(t, chars)`, `squeeze_chars(t, chars)`, `zip(a, b, sep)` (like `paste`), `sort_lines(lines, numeric, fold, unique)` (like `sort`), `reject_prefix(lines, p)`, `sort(items)` (`List<text>`). `import std.char`: `CharOps.code(t)` (`integer`: code point of the first character, 0 for empty text), `from_code(n)` (the character with code point `n`, empty text when invalid). `import std.num`: `NumOps.sort(xs)` (`List<integer>`). `to_integer(t)` (`Option<integer>`: optional leading `-` or `+` then digits; spaces, decimals, empty text and overflow give `None`; the sign is not checked, so test `n >= 0` yourself) |
| lists | `count`, `get(xs, i)` (`Option`), `append(xs, x)`, `concat(xs, ys)`, `slice(xs, start, len)` (clamps: past the end or `len` 0 gives an empty list, `len` past the end gives the rest, never an error), `reverse`, `range(n)`, `contains(xs, t)` (the sorts are `TextOps.sort` and `NumOps.sort`) |
| higher-order | `fold(xs, init, Class.fn)` (a left fold: the function takes `(acc, elem)` and returns the new accumulator; the result is that type; an empty list gives `init`), `map(xs, Class.fn)`, `filter`, `all`, `any`: the function-name argument is a function name, unquoted, never a lambda (there are none) or a local. Except in `fold` the function takes one parameter (the element); `filter`, `all` and `any` need it to return `bool`. Its `needs` are charged to the caller. `map` keeps a `Result` result as a list of `Result`s |
| keyed lists (`import std.list`) | the `ListOps` contract, default `StdListOps`. `ListOps.sort_by(xs, Class.key)` (stable, ascending; `key` returns integer, text or decimal), `sort_by_desc(xs, Class.key)` (stable, descending; equal keys keep their order, so sort by the second key first, then by the first), `find_by(xs, Class.key, v)` (`Option`), `filter_by(xs, Class.key, v)`, `remove_by(xs, Class.key, v)`, `replace_by(xs, Class.key, item)` (replaces every element whose key equals `key(item)`), `index_of(xs, v)` (`Option<integer>`, by `==`), `group_by(xs, Class.key)` (`Map<K, List<T>>`, each group in list order) and `count_by(xs, Class.key)` (`Map<K, integer>`); the key is integer, text, bool, an enum or an alias. `key` is a function name taking one element, so a lookup by id needs no recursion and no closure: `ListOps.find_by(tasks, Task.id_of, 7)`. `map`, `filter`, `all`, `any` and `fold` above stay plain built-ins |
| dates (`import std.datetime`) | the `DateTime` contract, default `StdDateTime`. A date is ISO text `YYYY-MM-DD` (years 1 to 9999, no time zone), so `compare(a, b)` orders dates. `DateTime.valid(t)` (`bool`), `make(y, m, d)`, `add_days(t, n)` (`n` may be negative), `from_unix(secs)` (UTC day) (`Result<text, text>`); `diff_days(a, b)` (`b - a`), `weekday(t)` (1 Monday to 7 Sunday), `year`, `month`, `day`, `to_unix` (`Result<integer, text>`). A real calendar date only: `2023-02-29` is `Err`. Today is `DateTime.from_unix(now())`. A timestamp is `YYYY-MM-DDTHH:MM:SSZ` (UTC only: no offset, fraction or leap second): `DateTime.format_timestamp(secs)` (`Result<text, text>`), `parse_timestamp(t)` (`Result<integer, text>`), `add_seconds(t, n)` (`Result<text, text>`). `add_seconds(t, n)` (`Result<text, text>`). Offsets (seconds east of UTC): `parse_offset(t)` (`+02:00` is 7200, `Z` is 0) and `format_offset(secs)` (a whole minute within 24 hours), `parse_rfc3339(t)` (`YYYY-MM-DDTHH:MM:SS` then `Z` or an offset, no fractions: seconds since the epoch), `format_rfc3339(secs, offset)`, `local_date(secs, offset)` and `local_time(secs, offset)` (`Result<text, text>`); named zones are not supported. Calendar: `is_weekend(d)` (`Result<bool, text>`), `iso_week(d)`, `add_business_days(d, n)` (Monday to Friday, no holidays, `|n|` at most 100000), `day_of_year(d)`, `quarter(d)`, `months_between(a, b)` (complete months), `start_of_month(d)`. Months: `is_leap_year(y)` (`bool`), `days_in_month(y, m)` (`Result<integer, text>`), `end_of_month(d)`, `add_months(d, n)` (`Result<text, text>`; the day stops at the end of a shorter month, so `2024-01-31` plus 1 is `2024-02-29`), `seconds_between(a, b)` (`b - a`, `Result<integer, text>`) |
| urls (`import std.url`) | the `Url` contract, default `StdUrl`. `Url.percent_encode(t)` (everything but `A-Za-z0-9-._~`), `percent_decode(t)` (`Result<text, text>`: a bad `%` escape or non-UTF-8 bytes is `Err`; `+` stays), `query_get(q, key)` (`Result<Option<text>, text>`: first value of `key` in `a=1&b=2`, a leading `?` allowed, `+` is a space, the whole query must decode), `query_keys(q)` (`Result<List<text>, text>`). `query_encode(keys, values)` (`Result<text, text>`: `a=1&b=x%20y`, equal lengths). Parts of `scheme://[user@]host[:port][/path][?query][#fragment]`: `scheme(u)`, `host(u)`, `path(u)`, `query(u)`, `fragment(u)` (`Result<text, text>`, scheme and host lowercase, a missing part is `""`), `port(u)` (`Result<Option<integer>, text>`); a relative reference is `Err` |
| text and numbers | `import std.text`: `TextOps.before(t, sep)` and `after(t, sep)` (`Option<text>`, split at the first `sep`), `pad_left(t, width, fill)`, `pad_right(t, width, fill)`, `truncate(t, width)` (the first `width` characters), `strip_prefix(t, p)` and `strip_suffix(t, s)` (`Option<text>`), `count(t, needle)` (non-overlapping), `is_blank(t)`, `lines(t)` and `words(t)` (`List<text>`), `title_case(t)`, `replace_first(t, old, new)`, `eq_ignore_case(a, b)`, `last_index_of(t, needle)` (`Option<integer>`). `import std.num`: `NumOps.parse_int(t, low, high)` (`Result<integer, text>`: digits with an optional sign, no spaces, inside `low` to `high`), `parse_decimal(t)` (`Result<decimal, text>`: `1.50`, no exponent), `clamp(n, low, high)`, `checked_add`, `checked_sub`, `checked_mul`, `checked_div`, `checked_rem` (a zero divisor is `Err`), `div_euclid`, `rem_euclid` (never negative), `gcd` (`Result<integer, text>`), `sign(n)`, `isqrt(n)` and `lcm(a, b)` (`Result<integer, text>`), `sum(xs)` (`Result<integer, text>`), `min_of(xs)`, `max_of(xs)` (`Option<integer>`, over a `List<integer>`), `pow(base, exp)` (`Result<integer, text>`: an overflow is `Err`), `saturating_add`, `saturating_sub`. `import std.path`: `PathOps.join(a, b)` (one `/` between; an absolute `b` wins), `parent(p)`, `file_name(p)`, `normalize(p)` (lexical: drops `//` and `.`, resolves `..`), `extension(p)` (`Option<text>`, none for `.bashrc`). Contracts `TextOps`, `NumOps`, `PathOps`; defaults `StdTextOps`, `StdNumOps`, `StdPathOps` |
| encodings (`import std.encoding`) | the `Encoding` contract, default `StdEncoding`. `Encoding.hex_encode(t)`, `base64_encode(t)` (padded, standard alphabet) of the UTF-8 bytes; `hex_decode(t)`, `base64_decode(t)` (`Result<text, text>`: strict, and the bytes must be UTF-8); `base64url_encode(t)` and `base64url_decode(t)` use `-` and `_` with no padding |
| formatting (`import std.fmt`) | the `FmtOps` contract, default `StdFmtOps`. `FmtOps.fixed(d, places)` (`Result<text, text>`: `places` 0 to 18, half away from zero: `fixed(1.255, 2)` is `1.26`), `FmtOps.thousands(n, sep)` (`text`: `thousands(1234567, ",")` is `1,234,567`), `bytes(n)` (`1.5 KiB`), `ordinal(n)` (`22nd`), `percent(part, whole, places)` (`Result<text, text>`: `percent(1, 8, 1)` is `12.5%`, zero `whole` is `Err`) |
| characters (`import std.char`) | the `CharOps` contract, default `StdCharOps`. Each is true only when the text is exactly one character of the class (Unicode aware): `CharOps.is_digit(c)` (`0` to `9`), `is_alpha`, `is_alphanumeric`, `is_upper`, `is_lower`, `is_space`, `is_punctuation`; `digit_value(c)` (`Option<integer>`). Replaces `char_code(c) >= 48 && char_code(c) <= 57` |
| error chains (`import std.error`) | the `ErrorOps` contract, default `StdErrorOps`. An error stays `text`; a chain is its rendering `context: cause`, so each layer says what it was doing: `ErrorOps.wrap("load config", e)` (an empty side is dropped), `chain(e)` (`List<text>`, outermost first, split at `: `), `outer(e)`, `root(e)` (`text`), `unwrap(e)` (`Option<text>`: without the outermost layer). A cause that itself contains `: ` reads as more layers |
| regular expressions (`import std.regex`) | the `RegexOps` contract, default `StdRegexOps`. Rust `regex` syntax (RE2 style: no backreferences or look-around, so matching is linear in the text); a pattern that does not compile is an `Err` that says why. `RegexOps.valid(p)` (`bool`), `matches(p, t)` (`Result<bool, text>`, anywhere in `t`: anchor with `^` and `$`), `find(p, t)` (`Result<Option<text>, text>`), `find_all(p, t)` and `split(p, t)` (`Result<List<text>, text>`), `captures(p, t)` (`Result<Option<List<text>>, text>`: the whole match then each group, `""` for a group that did not take part), `replace(p, t, rep)` (`Result<text, text>`: every match, `$1` or `${name}` in `rep` is a group), `escape(t)` (`text`) |
| durations (`import std.duration`) | the `DurationOps` contract, default `StdDurationOps`. `DurationOps.format(secs)` gives `1d2h3m4s` (`0s` for zero, a leading `-` when negative); `parse(t)` reads it back (`Result<integer, text>`: units `d`, `h`, `m`, `s` in that order, each once, no spaces) |
| hashing (`import std.hash`) | the `HashOps` contract, default `StdHashOps`. `HashOps.sha256(t)`, `sha512(t)` and `hmac_sha256(key, msg)` give lowercase hex of the UTF-8 bytes; `crc32(t)` is a checksum (`integer`), not a secret; `secure_equals(a, b)` compares every byte, so use it for secrets and signatures, never `==` |
| csv (`import std.csv`) | the `CsvOps` contract, default `StdCsvOps`. `CsvOps.parse(t)` (`Result<List<List<text>>, text>`, RFC 4180: `"` quoting with `""`, newlines inside quotes, LF or CRLF, empty lines skipped; an unterminated quote or text after a closing quote is `Err` with the line), `CsvOps.write(rows)` (`text`, one `\n` per row, quotes only when needed) |
| maps and sets (`import std.map`, `import std.set`) | `Map<K, V>` and `Set<T>` are immutable, ordered by key (an enum by variant name), copied on every change. A key is integer, text, bool, an enum, a record whose fields are all keys (ordered by field in declaration order), or an alias of one (a `decimal`, `List` or `Option` field is E0201). A `Map` keyed by a record has no JSON form (a `Set` of records does). `MapOps.new()`, `set(m, k, v)`, `get(m, k)` (`Option<V>`), `has(m, k)`, `remove(m, k)`, `keys(m)`, `values(m)`, `count(m)`; `SetOps.new()`, `add(s, x)`, `has(s, x)`, `remove(s, x)`, `items(s)`, `count(s)`, `union(a, b)`, `difference(a, b)`. `MapOps.new()` has no key type until a `set`, so give an empty map its type through a parameter or result (`Map<text, integer>`). `==` compares contents |
| json (`import std.json`) | the `Json` contract, default `StdJson`; no `needs` to call it, a test may `bind Json to` its own. `Json.encode(v)` (`text`; `v` is a record, enum, alias, `List`, `Option`, `integer`, `decimal`, `text` or `bool`; fields in declaration order, `None` as `null`, an enum as its variant name), `Json.decode(raw, Card)` (`Result<Card, text>`) and `Json.decode_list(raw, Card)` (`Result<List<Card>, text>`): the second argument is a type name written bare. Strict: a duplicate key, an unknown field, a missing field that is not an `Option`, a wrong type or an unknown enum variant is `Err` with the path, e.g. `$.id: expected integer, found text`. A class instance, `Secret` or `Result` has no JSON form (E0201). A decimal reads a JSON number or text; a number is read through `f64`, so write a decimal with many digits as text. `Json.pretty(doc)` (`Result<text, text>`: two-space indent, key order and number text kept, `Err` when `doc` is not valid JSON). `Json.encode` and `Json.decode` also take `Map<K, V>` (a JSON object; keys text, integer, bool, enum or alias) and `Set<T>` (an array; a repeated item is `Err`). For an untyped document: `Json.get`, `kind`, `items`, `kinds`, `array`, `valid`, `set` are the `Json.get`, `Json.kind`, `Json.items`, `Json.kinds`, `Json.array`, `Json.valid`, `Json.set` below (same behaviour; prefer the contract). Never call a `std_*` name: those are the host primitives behind the std classes |
| json, untyped (`import std.json`) | `Json.get(doc, key)` (`Option<text>`: strings unescaped, numbers and booleans as their text (`5`, `true`), nested objects and arrays as JSON text, null as none; the JSON type is lost, so `5` and `"5"` look alike), `Json.kind(doc, key)` (`Option<text>`: `"string"`, `"number"`, `"boolean"`, `"null"`, `"object"` or `"array"`; none when the key is absent; use it to reject a wrong-typed field), `Json.items(doc)` (a JSON array as `List<text>`, objects as re-serialized JSON text with keys sorted, so the written key order and spacing are lost: keep raw lines if you need them; string elements come back unescaped like `Json.get`, so `Json.array(Json.items(doc))` round-trips an array of strings), `Json.kinds(doc)` (`List<text>`: the type name of each array element, one parse; empty when `doc` is not an array), `Json.array(items)` (`List<text>` to a JSON array of escaped strings, e.g. `["a","b"]`), `Json.valid(doc)` (`bool`), `Json.set(doc, key, value)` (`doc` is a JSON object, `"{}"` starts one; the value is always written as a JSON string, correctly escaped, keys sorted; it cannot write a number or boolean; build escaped fragments with it, not chained `replace`; to quote one text as a JSON string literal use `let a = Json.array([s])` then `substring(a, 1, length(a) - 2)`; to build an object with number or boolean fields, concatenate fragments such as `"{\"id\":" + to_text(n) + ",\"ok\":true,\"name\":" + quoted + "}"`, quoting only the text values). By path (`a.b[0].c`, a leading `$` allowed, `["a.b"]` quotes a key, `""` or `$` is the whole document; the document is parsed strictly): `Json.at(doc, path)` (`Result<Option<text>, text>`: the node as compact JSON text, a string keeps its quotes), the typed readers `text_at`, `integer_at`, `decimal_at`, `bool_at` (`Result<Option<T>, text>`: `None` when the path is absent or the node is `null`, an `Err` naming the path when the node has another type), `length_at` (list items, object keys or text characters) and `keys_at` (sorted); `set_at(doc, path, value)` (`value` is JSON text; creates missing objects and lists, an index may equal the length to append), `remove_at(doc, path)`, `merge(doc, patch)` (RFC 7396 merge patch) and `compact(doc)` (`Result<text, text>`) |

Reserved words, never usable as names (E0001): `fn type test let bind assert match if else needs to true false for in import contract class satisfies start spawn scope with unsafe extern`. `composition`, `usecase`, `infra` and `host` are contextual words, not reserved: they start an item only at the top level (`usecase Name "description" { ... }`, `infra Name satisfies Contract { ... }`, `host Name { fn run() ... }`, see `nerva docs layers`), and stays a legal name elsewhere. List literals are `[]` and `[a, b]`, see `nerva docs types`; there is no indexing (`xs[0]` is E0001), take an item with `get(xs, i)`. A match arm is `pattern => expression`, not a `{ }` block.

With a capability: `Console` `print` `out` `err` `read_stdin`; `Filesystem` `read_file` `write_file` `append_file` `list_dir` `create_dir` `remove_file` `rename` `copy_file` `path_kind` (text: `file`, `dir`, `symlink` or `none`; `MemFs` has no `symlink`) `file_size` `temp_path` `current_dir`; `Clock` `now` `pause`; `Random` `random_int(lo, hi)`; `Args` `args`; `Env` `env_or` `env_get` `env_list`; `Config` `config_text` `config_integer` `config_bool` `config_secret`. `reveal(secret)` unwraps a `Secret`.

## Example

Recursion replaces a counting loop; `for` is for side effects over a list.

```nrv main.nrv
import std.text

class Words {
  fn is_long(w: text) -> bool { length(w) > 3 }

  fn long_words(input: text) -> List<text> { filter(TextOps.words(input), Words.is_long) }

  fn longest(input: text) -> integer { Words.longest_of(TextOps.words(input), 0, 0) }

  fn longest_of(ws: List<text>, i: integer, top: integer) -> integer {
    match get(ws, i) {
      Some(w) => Words.longest_of(ws, i + 1, max(top, length(w))),
      None => top,
    }
  }

  fn plus(acc: integer, n: integer) -> integer { acc + n }

  fn shout(ws: List<text>) needs Console {
    for w in ws {
      print(TextOps.upper(w))
    }
  }
}
```

```nrv tests/main.nrvt
import main
import std.char
import std.text

test for Words {
  test "Longest word length" {
    assert Words.longest("a quick brown fox") == 5
  }

  test "Long words are picked by function name" {
    assert TextOps.join(Words.long_words("a quick brown fox"), ",") == "quick,brown"
  }

  test "Empty text has no words" {
    assert Words.longest("") == 0
  }

  test "Checksums and bits" {
    assert crc32("123456789") == 3421780262
    assert bit_xor(12, 10) == 6
    assert shift_left(1, 4) == 16
    assert CharOps.code("A") == 65
    assert CharOps.from_code(66) == "B"
    assert fold(range(5), 0, Words.plus) == 10
  }
}
```
