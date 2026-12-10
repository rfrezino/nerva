# Syntax reference

Everything the parser accepts, with the one canonical spelling. `nerva check <path>` (or `nerva format <path>`) rewrites any file to it (width 100, 2-space indent, no tabs).

## Files and modules

- A source file is `<name>.nrv`. Its module name is its path from the project root with `.` for `/`: `domain/invoice.nrv` is `domain.invoice`.
- `import a.b` makes the names of module `a.b` usable (E0101 without it). Put imports at the top of a file.
- A file holds one class (W0707) and any `type` declarations. A function outside a class is E0701.
- To pick a registry package version: `import a.b from owner.name version "<req>" as alias`, used as `alias.Name.fn`.

## Declarations

```text
type CustomerId = integer                 // alias: a distinct type, unwrap with raw(id)
type Point { x: integer, y: integer }     // record, built as Point(1, 2)

class Main {
  fn name(a: integer, b: text) -> text needs Console { ... }
  private fn helper() -> integer { 1 }    // only this class and its tests
}

contract Repo { fn save(id: integer) -> Result<integer, text> }
class FileRepo satisfies Repo { ... }     // satisfies A, B for several contracts
application App { bind Repo to FileRepo  start Main.main }   // composition/ only
```

Classes have no fields. Functions are called `Class.fn(args)`; contract operations are called `Contract.op(args)`. A function with no `->` returns `unit`. The body is a block; its last expression (no trailing statement) is the value. There is no `return`.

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

Comments: `// ...`. Text literals use `"..."` with `\n` for a newline.

## Built-in functions

Pure (no `needs`):

| Group | Functions |
|---|---|
| numbers | `abs`, `min`, `max`, `div(a, b)` and `rem(a, b)` (`Result<integer, text>`), `to_text(n)`, `to_decimal(n)`, `decimal_to_text(d)` |
| text | `length`, `trim`, `upper`, `lower`, `replace(t, from, to)`, `substring(t, start, len)`, `find(t, needle)` (`Option<integer>`), `starts_with(t, prefix)`, `ends_with(t, suffix)`, `contains_text(t, needle)` (true when `t` contains `needle`), `strip_prefix(t, p)` (`text`: `t` unchanged when `p` is not a prefix, not an Option), `repeat(t, n)`, `chars`, `compare(a, b)` (`-1`, `0` or `1`), `to_integer(t)` (`Option<integer>`: optional leading `-` or `+` then digits; spaces, decimals, empty text and overflow give `None`; the sign is not checked, so test `n >= 0` yourself) |
| splitting | `split_words`, `split_lines`, `split_text(t, sep)`, `join_text(xs, sep)` |
| lists | `count`, `get(xs, i)` (`Option`), `append(xs, x)`, `concat(xs, ys)`, `slice(xs, start, len)` (clamps: past the end or `len` 0 gives an empty list, `len` past the end gives the rest, never an error), `reverse`, `range(n)`, `contains(xs, t)`, `sort_text`, `sort_integer` |
| higher-order | `map(xs, Class.fn)`, `filter`, `all`, `any`: the second argument is a function name, never a lambda (there are none) or a local. The function takes one parameter (the element); `filter`, `all` and `any` need it to return `bool`. Its `needs` are charged to the caller. `map` keeps a `Result` result as a list of `Result`s |
| json | `json_get(doc, key)` (`Option<text>`: strings unescaped, numbers and booleans as their text (`5`, `true`), nested objects and arrays as JSON text, null as none; the JSON type is lost, so `5` and `"5"` look alike), `json_kind(doc, key)` (`Option<text>`: `"string"`, `"number"`, `"boolean"`, `"null"`, `"object"` or `"array"`; none when the key is absent; use it to reject a wrong-typed field), `json_items(doc)` (a JSON array as `List<text>`, objects as re-serialized JSON text with keys sorted, so the written key order and spacing are lost: keep raw lines if you need them), `json_kinds(doc)` (`List<text>`: the type name of each array element, one parse; empty when `doc` is not an array), `json_array(items)` (`List<text>` to a JSON array of escaped strings, e.g. `["a","b"]`), `json_valid(doc)` (`bool`), `json_set(doc, key, value)` (`doc` is a JSON object, `"{}"` starts one; the value is always written as a JSON string, correctly escaped, keys sorted; it cannot write a number or boolean; build escaped fragments with it, not chained `replace`) |

Reserved words, never usable as names (E0001): `fn type test let bind assert match if else needs to true false for in import contract class satisfies application start spawn scope with unsafe extern`. There are no list literals and no indexing (`[` is E0003): start a list from `split_words("")` and `append`, take an item with `get(xs, i)`. A match arm is `pattern => expression`, not a `{ }` block.

With a capability: `Console` `print` `out` `err` `read_stdin`; `Filesystem` `read_file` `write_file` `append_file` `list_dir` `create_dir` `remove_file` `rename` `copy_file` `path_kind` `file_size` `temp_path` `current_dir`; `Clock` `now` `pause`; `Random` `random_int(lo, hi)`; `Args` `args`; `Env` `env_or` `env_get` `env_list`; `Config` `config_text` `config_integer` `config_bool` `config_secret`. `reveal(secret)` unwraps a `Secret`.

## Example

Recursion replaces a counting loop; `for` is for side effects over a list.

```nrv main.nrv
class Words {
  fn longest(input: text) -> integer { Words.longest_of(split_words(input), 0, 0) }

  fn longest_of(ws: List<text>, i: integer, top: integer) -> integer {
    match get(ws, i) {
      Some(w) => Words.longest_of(ws, i + 1, max(top, length(w))),
      None => top,
    }
  }

  fn is_long(w: text) -> bool { length(w) > 3 }

  fn long_words(input: text) -> List<text> { filter(split_words(input), Words.is_long) }

  fn shout(ws: List<text>) needs Console {
    for w in ws {
      print(upper(w))
    }
  }
}
```

```nrv tests/main.nrv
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
}
```
