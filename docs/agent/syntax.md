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
| text | `length`, `trim`, `upper`, `lower`, `replace(t, from, to)`, `substring(t, start, len)`, `find(t, needle)` (`Option<integer>`), `starts_with(t, prefix)`, `ends_with(t, suffix)`, `contains_text(t, needle)` (true when `t` contains `needle`), `strip_prefix(t, p)` (`text`: `t` unchanged when `p` is not a prefix, not an Option), `repeat(t, n)`, `chars`, `compare(a, b)` (`-1`, `0` or `1`), `char_code(t)` (`integer`: code point of the first character, 0 for empty text), `char_from(n)` (the character with code point `n`, empty text when invalid), `to_integer(t)` (`Option<integer>`: optional leading `-` or `+` then digits; spaces, decimals, empty text and overflow give `None`; the sign is not checked, so test `n >= 0` yourself) |
| splitting | `split_words`, `split_lines`, `split_text(t, sep)`, `join_text(xs, sep)` |
| lists | `count`, `get(xs, i)` (`Option`), `append(xs, x)`, `concat(xs, ys)`, `slice(xs, start, len)` (clamps: past the end or `len` 0 gives an empty list, `len` past the end gives the rest, never an error), `reverse`, `range(n)`, `contains(xs, t)`, `sort_text`, `sort_integer` |
| higher-order | `fold(xs, init, Class.fn)` (a left fold: the function takes `(acc, elem)` and returns the new accumulator; the result is that type; an empty list gives `init`), `map(xs, Class.fn)`, `filter`, `all`, `any`: the function-name argument is a function name, unquoted, never a lambda (there are none) or a local. Except in `fold` the function takes one parameter (the element); `filter`, `all` and `any` need it to return `bool`. Its `needs` are charged to the caller. `map` keeps a `Result` result as a list of `Result`s |
| json | `json_get(doc, key)` (`Option<text>`: strings unescaped, numbers and booleans as their text (`5`, `true`), nested objects and arrays as JSON text, null as none; the JSON type is lost, so `5` and `"5"` look alike), `json_kind(doc, key)` (`Option<text>`: `"string"`, `"number"`, `"boolean"`, `"null"`, `"object"` or `"array"`; none when the key is absent; use it to reject a wrong-typed field), `json_items(doc)` (a JSON array as `List<text>`, objects as re-serialized JSON text with keys sorted, so the written key order and spacing are lost: keep raw lines if you need them; string elements come back unescaped like `json_get`, so `json_array(json_items(doc))` round-trips an array of strings), `json_kinds(doc)` (`List<text>`: the type name of each array element, one parse; empty when `doc` is not an array), `json_array(items)` (`List<text>` to a JSON array of escaped strings, e.g. `["a","b"]`), `json_valid(doc)` (`bool`), `json_set(doc, key, value)` (`doc` is a JSON object, `"{}"` starts one; the value is always written as a JSON string, correctly escaped, keys sorted; it cannot write a number or boolean; build escaped fragments with it, not chained `replace`; to quote one text as a JSON string literal use `let a = json_array(append(split_words(""), s))` then `substring(a, 1, length(a) - 2)`; to build an object with number or boolean fields, concatenate fragments such as `"{\"id\":" + to_text(n) + ",\"ok\":true,\"name\":" + quoted + "}"`, quoting only the text values) |

Reserved words, never usable as names (E0001): `fn type test let bind assert match if else needs to true false for in import contract class satisfies start spawn scope with unsafe extern`. `composition`, `usecase`, `infra` and `host` are contextual words, not reserved: they start an item only at the top level (`usecase Name "description" { ... }`, `infra Name satisfies Contract { ... }`, `host Name { fn run() ... }`, see `nerva docs layers`), and stays a legal name elsewhere. There are no list literals and no indexing (`[` is E0003): start a list from `split_words("")` (`List<text>`) or `range(0)` (`List<integer>`), see Empty list in `nerva docs types`, and `append`, take an item with `get(xs, i)`. A match arm is `pattern => expression`, not a `{ }` block.

With a capability: `Console` `print` `out` `err` `read_stdin`; `Filesystem` `read_file` `write_file` `append_file` `list_dir` `create_dir` `remove_file` `rename` `copy_file` `path_kind` (text: `file`, `dir`, `symlink` or `none`; `MemFs` has no `symlink`) `file_size` `temp_path` `current_dir`; `Clock` `now` `pause`; `Random` `random_int(lo, hi)`; `Args` `args`; `Env` `env_or` `env_get` `env_list`; `Config` `config_text` `config_integer` `config_bool` `config_secret`. `reveal(secret)` unwraps a `Secret`.

## Example

Recursion replaces a counting loop; `for` is for side effects over a list.

```nrv main.nrv
class Words {
  fn is_long(w: text) -> bool { length(w) > 3 }

  fn long_words(input: text) -> List<text> { filter(split_words(input), Words.is_long) }

  fn longest(input: text) -> integer { Words.longest_of(split_words(input), 0, 0) }

  fn longest_of(ws: List<text>, i: integer, top: integer) -> integer {
    match get(ws, i) {
      Some(w) => Words.longest_of(ws, i + 1, max(top, length(w))),
      None => top,
    }
  }

  fn plus(acc: integer, n: integer) -> integer { acc + n }

  fn shout(ws: List<text>) needs Console {
    for w in ws {
      print(upper(w))
    }
  }
}
```

```nrv tests/main.nrvt
import main

test for Words {
  test "Longest word length" {
    assert Words.longest("a quick brown fox") == 5
  }

  test "Long words are picked by function name" {
    assert join_text(Words.long_words("a quick brown fox"), ",") == "quick,brown"
  }

  test "Empty text has no words" {
    assert Words.longest("") == 0
  }

  test "Checksums and bits" {
    assert crc32("123456789") == 3421780262
    assert bit_xor(12, 10) == 6
    assert shift_left(1, 4) == 16
    assert char_code("A") == 65
    assert char_from(66) == "B"
    assert fold(range(5), 0, Words.plus) == 10
  }
}
```
