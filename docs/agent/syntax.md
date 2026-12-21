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
- The constructor takes the fields without an initialiser (`= expr`, no `self`, no other field) in order, named like any call: `Order(id: 1, customer: c)` (E0708); a non-public field without an initialiser makes it private to the class and its tests (E0709).
- Instances are shared references: `let b = a` aliases, and a callee's assignment is visible to its caller. Records, lists and scalars stay values. `==` on instances is E0201; compare fields.
- Inside a class, its own functions are called `self.f(x)`: in a function with a `self` parameter `self` is the instance (`Class.f(self, x)` still works), in one without it `self.f(x)` names the class's own function, like a Rust associated function. `check` reformats the class name there to `self`; `Class.f(x)` is for callers outside the class (tests included). `self.f` works for a server handler too (`http_serve(port, self.handle, 0)`).
- `self` is the first parameter of an instance function and takes no type. `obj.field = e` assigns a field and `x = e` a `var` local (E0711 for a `let`, a parameter, a record field or a list element). A satisfying class has no fields (E0707; an `infra` E0513).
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
| `let x = e`, `let x: T = e`, `var x = e` | `let` is fixed; `var` can be reassigned with `x = e` (the value must fit its type, E0201; E0711 for a `let` or a parameter). An unused `let` or `var` is W0705. The annotation types an empty value (`let xs: List<integer> = []`, `let m: Map<text, integer> = MapOps.new()`) and is checked against `e` (E0201). Accumulate in a `var` inside a `for`, or with `fold`; stop at the first `Err` with `ListOps.try_fold` |
| `T(..r, f: v)` | a copy of the record `r` (a `T`) with the named fields replaced; see `nerva docs types` |
| `for x in xs { ... }` | over a `List<T>`; the only loop. `continue` skips to the next item and `break` leaves the loop; both only directly inside a `for` body (E0715; not across a `scope` or `with`). Code after one is W0716. For anything else recurse |
| `if c { a } else { b }` | an expression; `else if` chains |
| `if c { ...; return v }` | `return v` (or `return` in a `unit` fn) leaves the function from anywhere in it: a guard at the top, a `for` body, a `match` arm block. The value is typed against the return type; a function that ends in a `for` still needs its own final value (E0201 says so). Code after a `return` is W0716. `if c { ... }` with no `else` runs for its effect, its block is `unit`. `return` in a test is E0714 |
| `match e { P => x, ... }` | exhaustive; arms separated by commas; nested patterns and literals. An arm body may be a block `{ stmt; stmt; value }`: statements first, the last expression is the arm's value |
| `e?` | on a `Result`: yield the `Ok` value or return the `Err` |
| `o ?? d` | on an `Option<T>` with a `T`: the value, or `d` when `o` is `None`; `d` runs only then (a call is not made when the value is there). Lowest precedence, right-associative: `a ?? b ?? 0` tries `a`, then `b`. Not on a `Result` (use `match`) |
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
| lists | `count`, `get(xs, i)` (`Option`), `append(xs, x)`, `concat(xs, ys)`, `slice(xs, start, len)` (clamps: past the end or `len` 0 gives an empty list, `len` past the end gives the rest, never an error), `reverse`, `range(n)`, `contains(xs, t)` (the sorts are `TextOps.sort` and `NumOps.sort`) |
| higher-order | `fold(xs, init, Class.fn)` (a left fold: the function takes `(acc, elem)` and returns the new accumulator; the result is that type; an empty list gives `init`), `map(xs, Class.fn)`, `filter`, `all`, `any`: the function-name argument is a function name, unquoted, never a lambda (there are none) or a local. Except in `fold` the function takes one parameter (the element); `filter`, `all` and `any` need it to return `bool`. Its `needs` are charged to the caller. `map` keeps a `Result` result as a list of `Result`s ; `Record.field` (a `type` record, not a class) is also a function name that reads that field: `sort_by(xs, Item.name)`, `map(xs, Item.price)` |
| standard library | text, keyed lists, dates, URLs, JSON, regular expressions, hashing and the other contracts (`TextOps`, `DateTime`, `Json`, `RegexOps`, ...) are in `nerva docs std`: `import std.<name>` and call `Contract.op(...)` |

Reserved words, never usable as names (E0001): `fn type test let bind assert match if else needs true false for in import contract class satisfies spawn with unsafe extern return var continue break`. `to` (after `bind X`), `start` (in a composition) and `scope` (before `{`) are keywords only there, so `from, to`, `let start` and a parameter `scope` are fine. `composition`, `usecase`, `infra` and `host` are contextual words, not reserved: they start an item only at the top level (`usecase Name "description" { ... }`, `infra Name satisfies Contract { ... }`, `host Name { fn run() ... }`, see `nerva docs layers`), and stays a legal name elsewhere. List literals are `[]` and `[a, b]`, see `nerva docs types`; there is no indexing (`xs[0]` is E0001), take an item with `get(xs, i)`. A match arm is `pattern => expression`, not a `{ }` block.

With a capability: `Console` `print` `out` `err` `read_stdin`; `Filesystem` `read_file` `read_lines` `write_file` `append_file` `list_dir` `create_dir` `remove_file` `rename` `copy_file` `path_kind` (text: `file`, `dir`, `symlink` or `none`; `MemFs` has no `symlink`) `file_size` `temp_path` `current_dir`; `Clock` `now` `pause` `monotonic_ms`; `Random` `random_int(lo, hi)`; `Args` `args`; `Env` `env_or` `env_get` `env_list`; `Config` `config_text` `config_integer` `config_bool` `config_secret`. `reveal(secret)` unwraps a `Secret`.

## Example

Recursion replaces a counting loop; `for` is for side effects over a list.

```nrv main.nrv
import std.text

class Words {

  fn is_long(w: text) -> bool { length(w) > 3 }

  fn long_words(input: text) -> List<text> { filter(items: TextOps.words(input), f: self.is_long) }

  fn longest(input: text) -> integer { self.longest_of(ws: TextOps.words(input), i: 0, top: 0) }

  fn longest_of(ws: List<text>, i: integer, top: integer) -> integer {
    match get(items: ws, index: i) {
      Some(w) => self.longest_of(ws: ws, i: i + 1, top: max(a: top, b: length(w))),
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
    assert TextOps.join(items: Words.long_words("a quick brown fox"), separator: ",") == "quick,brown"
  }

  test "Empty text has no words" {
    assert Words.longest("") == 0
  }

  test "Checksums and bits" {
    assert crc32("123456789") == 3421780262
    assert bit_xor(a: 12, b: 10) == 6
    assert shift_left(value: 1, bits: 4) == 16
    assert CharOps.code("A") == 65
    assert CharOps.from_code(66) == "B"
    assert fold(items: range(5), init: 0, f: Words.plus) == 10
  }
}
```
