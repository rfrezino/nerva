#!/usr/bin/env python3
"""Generates public-website/index.html from page.html and the stations below.

Usage: python3 tools/website/gen.py   (never edit index.html by hand)
Every RFC in docs/rfcs and every ADR in docs/adr must appear in a station: the script fails otherwise."""
import html, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))

LINES = [  # key, name, colour, one-line
    ("lang", "Language", "#d4402a", "types, errors, classes, concurrency"),
    ("arch", "Architecture", "#1d4a9a", "use cases, layers, contracts, composition"),
    ("pkg", "Packages", "#7b4bb7", "interfaces and implementations, as source"),
    ("agent", "Agents", "#1f8f3f", "the toolchain answers, the model decides"),
    ("tool", "Toolchain", "#c98a00", "check, format, rename, run, build"),
    ("test", "Tests", "#17897f", "first-class, beside the code"),
]
ROW = {k: i for i, (k, *_r) in enumerate(LINES)}

# id, number label, short name, line(s) (first = home), column, title, text, code
S = []
def st(id, no, short, lines, col, title, text, code=None, note=None):
    S.append(dict(id=id, no=no, short=short, lines=lines.split(), col=col, title=title, text=text, code=code, note=note))

# ---- Language
st("r021", "RFC-021", "Syntax", "lang", 0, "A small, canonical syntax",
   "Modules, types, functions with declared effects, `Result` matching and `test` blocks. One canonical way per construct, so two people (or two agents) write the same program the same way.")
st("r004", "RFC-004", "Types", "lang", 2, "Static, nominal types",
   "Every public signature is fully annotated and there is no cross-module inference. A named type such as <code>type TodoId = integer</code> is a different type from a bare integer, so a todo id and a count cannot be swapped by accident.")
st("r036", "RFC-036", "Error kinds", "lang", 4, "Errors with a kind the compiler can check",
   "An enum names the ways something can fail, and a match over it is proven exhaustive. Add a kind and every match that forgot it is pointed out. A variant can carry one value (<code>Truncated(7)</code>, matched as <code>Truncated(n)</code>).",
   """type Kind = Truncated | BadHeader

type CodecError {
  kind: Kind,
  at: integer,
}

class Main {

  fn describe(e: CodecError) -> text {
    match e.kind {
      Truncated => "truncated at " + to_text(e.at),
      BadHeader => "bad header",
    }
  }

}""")
st("r010", "RFC-010", "Results", "lang", 6, "One error mechanism: Result",
   "<code>Result&lt;T, E&gt;</code> handled by exhaustive matching, with <code>?</code> to pass an error up. There are no exceptions. A bug such as integer overflow is not a <code>Result</code>: it stops the program with <code>runtime error[overflow]</code>.")
st("r035", "RFC-035", "Classes", "lang", 8, "Classes, fields and single inheritance",
   "Every function lives in a class (ADR 0003), and a call names where it goes: <code>Class.fn</code>, <code>self.fn</code> inside the class, or <code>obj.fn</code> on an instance. Classes can have fields, <code>readonly</code> ones included, and a single <code>extends</code> (ADR 0009). The formatter keeps a fixed order: public, protected, private.")
st("r028", "RFC-028", "Visibility", "lang", 10, "Public by default, private when you say so",
   "A <code>private fn</code> is reachable from its own class and from that class's tests, nowhere else. There is no <code>public</code> keyword to write.",
   """class Main {

  fn square(n: integer) -> integer { n * n }

  private fn helper() -> integer { 1 }

}""")
st("r033", "RFC-033 · 034", "Lists", "lang", 12, "map, filter, all, any and fold",
   "Higher-order functions take a function <em>name</em>, not a closure. No lambdas, no function type, nothing new to learn about what a value can be.",
   """class Numbers {

  fn add(a: integer, b: integer) -> integer { a + b }

  fn square(n: integer) -> integer { n * n }

  fn squares(xs: List<integer>) -> List<integer> { map(items: xs, f: self.square) }

  fn sum(xs: List<integer>) -> integer { fold(items: xs, init: 0, f: self.add) }

}""")
st("r001", "RFC-001", "Effects", "lang arch", 14, "Effects and capabilities",
   "A function is pure or it declares what it <code>needs</code>: <code>Console</code>, <code>Filesystem</code>, <code>Env</code>. There is no ambient authority. What a function can touch is visible in its signature, to a reader and to a tool (ADR 0002 makes capabilities and application contracts one mechanism).",
   """class Main {

  fn main() needs Console { print("hello") }

}""")
st("r012", "RFC-012", "Concurrency", "lang", 17, "Structured concurrency, no async/await",
   "<code>scope</code>, <code>spawn</code> and <code>join</code>: tasks cannot outlive the scope that started them. A scoped <code>Mutex</code> and a read/write lock (<code>with</code>) guard shared state (ADR 0006). No function colouring.",
   """class Squares {

  fn square(n: integer) -> integer { n * n }

  fn total() -> integer {
    scope {
      let a = spawn self.square(3)
      let b = spawn self.square(4)
      join(a) + join(b)
    }
  }

}""")
st("r011", "RFC-011", "Memory", "lang", 20, "Values do not change under you, instances can",
   "Lists, records and the other values are immutable: appending returns a new list. A class instance with fields is the exception: it is shared, and a change is seen through every name that holds it. The ownership model for a future native backend is not written yet (RFC-011).", note="Outline")
st("r041", "RFC-041", "Comments", "lang", 22, "Comments live inside scopes",
   "A comment on its own line goes inside a function, test or the first lines of a block. A comment above a declaration is E0621: the name, description and types say what the declaration is.")
st("r042", "RFC-042", "Hygiene", "lang", 23, "Warnings for what a review would say",
   "<code>nerva check</code> warns when an HTTP service keeps every file at the top level (W0713), when two functions have the same body (W0714), and when a function is never called or only its tests call it (W0715). List literals <code>[a, b]</code> and an atomic <code>write_file</code> close two smaller gaps.",
   """$ nerva check .
api.nrv:5:6: warning[W0715]: `Api.archive_old` is never called
  ...
main.nrv:5:26: warning[W0713]: the project serves HTTP but has no layer folders: every file is at the top level
  ...""")
st("r054", "RFC-054", "Named arguments", "lang", 36, "Do two integers in a call survive the day someone reorders the parameters?",
   "A call with two or more arguments writes each parameter's name, and <code>nerva check</code> writes them for you. Reordering or inserting a parameter then cannot silently swap two values of the same type; a wrong name is a check error that lists the parameters.",
   """$ nerva check .
use.nrv:5:25: error[E0635]: `Price.total` has no parameter `extra`
  5 |   fn run() -> integer { Price.total(tax: 13, net: 100, extra: 1) }
    |                         ^
  fix: `Price.total` takes (net, tax)""")
st("r055", "RFC-055", "Composable solutions", "pkg", 37, "One capability per solution, several per app",
   "A storage layer, an HTTP shell and a sign-in differ from one system to the next, so a solution for a whole system is rarely reusable. A solution is now one capability, and <code>nerva new --from a --from b</code> adopts several: each brings its files, its <code>bind</code> lines (merged into your <code>composition/</code>) and its guidance, and leaves slots named <code>solution.slot</code>. Two solutions providing one contract is an error until you pick one.",
   """$ nerva new my-api --from ./registry_items/solutions/api_shell --from ./registry_items/solutions/postgres_storage
created my-api from local.api_shell@0.1.0, local.postgres_storage@0.1.0
...
api_shell:
  ...
  slots to write (nerva check reports E0622 until they exist; `nerva solution fill <id> <path>` writes a skeleton):
    api_shell.app_local_user (contract AppLocalUser) in infra/app_local_user.nrv
      ensure() -> Result<unit, text>
    api_shell.routes (class Routes) in host/routes.nrv
      table() -> List<RouteEntry>
...

$ nerva check my-api
domain/local_user.nrv:1:10: error[E0622]: slot `api_shell.app_local_user` has no declaration that fills it: write `infra AppLocalUser satisfies LocalUser fills api_shell.app_local_user` in `infra/` (signatures: ensure() -> Result<unit, text>)
  ...""")
st("r056", "RFC-056", "Variables and loop control", "lang", 38, "A loop you can read as a loop",
   "<code>let</code> is fixed and <code>var</code> is not: <code>var total = 0</code> and <code>total = total + n</code> inside a <code>for</code>. <code>continue</code> skips to the next item and <code>break</code> leaves the loop. A <code>var</code> lives in one function body (there are no closures to capture it), and assigning a <code>let</code> is an error whose fix names <code>var</code>.",
   """class Rows {

  fn sum_odd_until(xs: List<integer>, stop: integer) -> integer {
    var total = 0
    for n in xs {
      if n == stop {
        break
      }
      if bit_and(a: n, b: 1) == 0 {
        continue
      }
      total = total + n
    }
    total
  }

}""")
st("r057", "RFC-057", "Test teardown", "test", 39, "Cleanup that still runs when the test fails",
   "A <code>teardown</code> block runs after every test of its <code>test for</code>, also after a failed assert, and sees the names <code>setup</code> made. Doubles need none; it is for tests that bind a real provider and leave something behind. Here <code>Folder</code> is a contract over the C <code>mkdir</code> and <code>rmdir</code>, so the folder must be gone for the next run to pass.",
   """import domain.folder
import infra.libc_folder

test for LibcFolder {
  setup {
    bind Native to RealNative
    bind Folder to LibcFolder
  }

  teardown {
    let removed = Folder.rmdir("scratch")
  }

  test "A new folder can be made" {
    assert Folder.mkdir(path: "scratch", mode: 448) == 0
  }
}""")
st("r058", "RFC-058", "Bytes", "lang", 40, "Binary data that is not text",
   "<code>bytes</code> is a type for octets: <code>BytesOps</code> converts to and from text, lists of integers, hex and base64, and <code>read_bytes</code> and <code>write_bytes</code> read and write whole files. An invalid UTF-8 file is an <code>Err</code> when read as text, not a corrupted string. Hashes, the HTTP client and HTTP replies take and give <code>bytes</code> too.",
   """import std.bytes

class Blobs {

  fn first_two_hex(s: text) -> text needs BytesOps {
    let data = BytesOps.from_text(s)
    BytesOps.hex(BytesOps.slice(data: data, first: 0, count: 2))
  }

}""")
st("r059", "RFC-059", "Generics", "lang", 41, "One helper for every element type",
   "A function or a record type can take type parameters: <code>fn first&lt;T&gt;(xs: List&lt;T&gt;)</code>, <code>type Pair&lt;A, B&gt;</code>. Nothing is written at the call: the types are inferred, <code>Pair(left: 1, right: \"one\")</code> is a <code>Pair&lt;integer, text&gt;</code>, and a mismatch is reported where it happens. Inside the function a <code>T</code> is opaque, so it can be passed and returned but not added.",
   """type Pair<A, B> {
  left: A,
  right: B,
}

class Pairs {

  fn first<T>(xs: List<T>) -> Option<T> { get(items: xs, index: 0) }

  fn swap<A, B>(p: Pair<A, B>) -> Pair<B, A> { Pair(left: p.right, right: p.left) }

}""")
st("r053", "RFC-053", "Solutions", "pkg", 35, "Solutions",
   "A solution is a published project for one capability: it carries its host, infra and composition and leaves slots for your classes. <code>nerva new --from</code> writes it as source you then own, and <code>SOLUTION.json</code> lists the parts, the slots and what to read first. Features are chosen when the project is made, and a plugin point such as <code>site.auth</code> takes more implementations of a contract.",
   """$ nerva new my-site --from ./examples/website_solution
created my-site from local.site@0.2.1
...
site:
  features: audit_log (off), google_auth (on)
  plugin point site.auth (AuthProvider): GoogleAuth; add more with `nerva solution plugin add site.auth <Class> my-site`
  ...
  slots to write (nerva check reports E0622 until they exist; `nerva solution fill <id> <path>` writes a skeleton):
    site.site_pages (usecase SitePages) in usecase/site_pages.nrv
      run(page: text, provider: ProviderName, token: Token) -> Result<text, text>
  ...

# after writing infra/github_auth.nrv
$ nerva solution plugin add site.auth GithubAuth my-site
added GithubAuth to auth: infra/auth_provider_dispatch.nrv now routes to GoogleAuth, GithubAuth; the conformance test is tests/infra/github_auth.nrvt; run `nerva test my-site`""")
st("r052", "RFC-052", "Named registries", "pkg", 34, "Keeping a private registry and a public one apart, and a key out of your shell",
   "Registries have names, in a global file or in the app's <code>nerva.toml</code>. <code>nerva login</code> stores a key per registry, and a dependency can name the registry it comes from.",
   """nerva registry add acme https://registry.acme.example
nerva registry default acme
echo "$KEY" | nerva login acme
nerva publish registry_items/packages/mysql

# nerva.toml
[dependencies]
mysql = "owner.mysql@^0.1"
redis = { ref = "owner.redis@^2", registry = "other" }""")
st("r051", "RFC-051", "Dict literals", "lang", 33, "Writing a dictionary, or a JSON document, the way you would in Python",
   "<code>{\"name\": \"publish\", \"max\": 20}</code> builds a <code>Map</code>. With text keys and mixed values it is a document that <code>Json.encode</code> writes out, nested lists, dictionaries and options included.",
   """import std.json

type Limit {
  name: text,
  max: integer,
}

class Limits {

  fn document(l: Limit) -> text needs Json {
    Json.encode({"name": l.name, "max": l.max, "tags": ["x"], "nested": {"k": 1}})
  }

  fn main() needs Console, Json { print(self.document(Limit(name: "publish", max: 20))) }

}

$ nerva run .
{"max":20,"name":"publish","nested":{"k":1},"tags":["x"]}""")
st("r050", "RFC-050", "HTTP client", "lang", 32, "Calling another service, and checking a signature",
   "<code>HttpClientOps</code> makes one HTTP or HTTPS request over the <code>HttpClient</code> capability, and <code>HashOps.rsa_verify_sha256</code> checks an RS256 signature, the one a JWT carries. A test binds <code>FixedHttpClient</code> and never touches the network.",
   """import std.webclient

class Keys {

  fn fetch(url: text) -> Result<text, text> needs HttpClientOps, HttpClient {
    HttpClientOps.get(url)
  }

}""")
st("r049", "RFC-049", "A domain layer", "tool", 31, "Opening the usecase folder to see what a service does, and finding types and ports too",
   "Types, records, contracts and pure helpers live in <code>domain/</code>, the innermost layer; <code>usecase/</code> holds only what the service does. <code>nerva check</code> moves a usecase-folder file that holds no usecase to <code>domain/</code> and fixes its importers. A file that mixes both is reported (E0520) for you to split.",
   """$ nerva check .
moved: usecase/shapes.nrv -> domain/shapes.nrv""")
st("r048", "RFC-048", "Imports written for you", "tool", 30, "Spending a turn on an import line the compiler already knows",
   "A missing or unused import has one right answer, so <code>nerva check</code> and <code>nerva build</code> write it and say what they did; <code>--read-only</code> only reports. They never add an <code>infra</code>, <code>host</code> or <code>composition</code> import to a usecase: that stays an error for you to fix.",
   """$ nerva check .
imports: usecase/shout.nrv: -std.list +domain.name +std.text
formatted: usecase/shout.nrv""")
st("r047", "RFC-047", "Record update", "lang", 29, "Changing one field of a ten-field record",
   "Records are immutable, so changing a field means making a new record. <code>Order(..o, paid: true)</code> is a copy of <code>o</code> with only the named fields replaced, and the compiler checks the names and types.",
   """type Order {
  id: integer,
  total: integer,
  note: text,
  paid: bool,
}

class Orders {

  fn pay(o: Order) -> Order { Order(..o, paid: true, note: "paid") }

}""")
st("r046", "RFC-046", "Accumulating loops", "lang", 28, "A loop that stops at the first bad row",
   "Add up rows and stop at the first bad one: <code>ListOps.try_fold</code> calls your step for each item and the first <code>Err</code> is the result. <code>ListOps.map_with</code> passes a callback the one extra value it needs, and <code>let xs: List&lt;integer&gt; = []</code> says what an empty list holds.",
   """import std.list

class Rows {

  fn step(sum: integer, n: integer) -> Result<integer, text> {
    if n < 0 {
      return Err("negative: " + to_text(n))
    }
    Ok(sum + n)
  }

  fn total(xs: List<integer>) -> Result<integer, text> needs ListOps {
    ListOps.try_fold(items: xs, init: 0, step: self.step)
  }

}""")
st("r045", "RFC-045", "Typed errors", "lang", 27, "One visible conversion from text to a typed error",
   "Typed errors already exist (an enum kind in a record). <code>ResultOps.map_err</code> turns a builtin's text error into one in a single call before <code>?</code>, and <code>?</code> itself still never converts, so the change is on the line you read.",
   """import std.result

type IoKind = NotFound | Other

type AppError {
  kind: IoKind,
  detail: text,
}

class Loader {

  fn from_io(m: text) -> AppError { AppError(kind: Other, detail: m) }

  fn load(path: text) -> Result<text, AppError> needs Filesystem, ResultOps {
    let body = ResultOps.map_err(value: read_file(path), convert: self.from_io)?
    Ok(body)
  }

}""")
st("r044", "RFC-044", "Early return", "lang", 26, "Guards instead of a pyramid of else",
   "<code>return value</code> leaves a function from anywhere in it: a guard at the top, a <code>for</code> body, a <code>match</code> arm. An <code>if</code> without <code>else</code> runs for its effect, so the error cases go first and the rest reads straight down.",
   """class Grade {

  fn of(n: integer) -> text {
    if n < 0 {
      return "negative"
    }
    if n == 0 {
      return "zero"
    }
    "positive"
  }

}""")
st("r043", "RFC-043", "Std library", "lang", 25, "A standard library of contracts",
   "JSON, dates, URLs, encodings, CSV, regular expressions, hashing and more are standard libraries, each a contract with a default implementation, so a test can bind its own. A few things are built-in functions instead, such as <code>read_lines</code> and <code>monotonic_ms</code>. Typed JSON is strict: <code>Json.decode</code> refuses duplicate keys, unknown fields and wrong types, and names the path. <code>nerva docs std</code> is a one-line-per-library index and <code>nerva docs std json</code> prints one library in full.",
   """$ nerva run .
{"id":1,"title":"a \\"q\\"","kind":"Open","due":null,"tags":["x"],"price":1}
ERR $.id: expected integer, found text
ERR duplicate key `id` at line 1 column 15""", note="Draft")
st("r022", "RFC-022", "Philosophy", "lang", 24, "Fewer decisions to make",
   "One canonical way per construct, explicit behaviour, and a written list of what the language refuses to include (RFC-022). <code>nerva check</code> writes the one layout.")
st("r039", "RFC-039 · ADR 0008", "Handlers", "lang", 27, "Servers take a function reference",
   "<code>http_serve(port, Class.fn, limit)</code> and <code>tcp_serve</code> take the handler by name. It is not a value: no closure, no passing it around, which keeps what handles a request easy to find.")
st("r024", "RFC-024", "Process I/O", "lang", 29, "argv, stdin, stdout and exit status",
   "Arguments, standard streams and the environment are capabilities (<code>Args</code> has its own test double, <code>FixedArgs</code>), and an <code>Err</code> returned from <code>main</code> exits 1.")
# ---- Architecture
st("r005", "RFC-005", "Layers", "arch", 1, "Layers and their direction",
   "Inner to outer: <code>domain</code>, <code>usecase</code>, <code>infra</code>, <code>host</code>, then <code>composition</code> outside them. A file's folder is its layer, and an import that points outward is reported (E0501) with the fix.")
st("r038", "RFC-038", "Intent keywords", "arch agent", 3, "Use cases that say what they do",
   "<code>usecase</code>, <code>infra</code> and <code>host</code> state intent in the declaration. A usecase has a name and a mandatory description, and <code>run</code> is its only public function (E0625): one functionality. It takes and returns domain values, never <code>HttpResponse</code> (E0624): the <code>host</code> is the one place that speaks HTTP and starts a server (E0623). <code>nerva review</code> reads usecases in full and collapses plumbing to one line. <code>nerva usecases</code> lists them for a product manager: what each does, who uses it, what tests it.",
   """usecase AddTodo "A person writes down something they need to do" {

  fn run(title: Title) -> TodoId needs TodoStore { TodoStore.add(title) }

}""")
st("r037", "RFC-037", "Boundary", "arch", 5, "Business logic and plumbing stay apart",
   "A usecase calls other usecases and contracts. An infra is reached only through its contract, and a host only calls a usecase's <code>run</code>. Reaching across is reported with the way back.",
   """$ nerva check .
usecase/bad.nrv:6:24: error[E0505]: `MemoryTodos.add` calls infra `MemoryTodos` directly: an infra is reached through its contract
  6 |   fn run() -> TodoId { MemoryTodos.add(Title("x")) }
    |                        ^
  fix: bind the contract and call `Contract.op(...)`; an infra is reached through `needs` and `bind`""")
st("r040", "RFC-040", "Contracts", "arch", 7, "Reach concrete code through a contract",
   "Code in a layer never calls a plain class of a package, of <code>std</code> or of an unlayered module. It declares <code>needs Contract</code> and calls <code>Contract.op(...)</code>. Every standard library class is a contract with a default implementation, replaced by a <code>bind</code>.",
   """contract TodoStore {
  fn add(title: Title) -> TodoId
  fn complete(id: TodoId) -> bool
}

infra MemoryTodos satisfies TodoStore {

  fn add(title: Title) -> TodoId { TodoId(length(raw(title))) }

  fn complete(id: TodoId) -> bool { true }

}""")
st("r006", "RFC-006", "Composition", "arch", 9, "No DI framework: needs and bind",
   "A function declares what it needs; one <code>composition</code> binds an implementation to each contract and names where the program starts. The compiler checks the whole assembly, so a contract nobody bound is found before the program runs.",
   """composition Todos {
  bind TodoStore to MemoryTodos
  start App.main
}""")
st("r032", "RFC-032", "Std contracts", "arch", 16, "Standard libraries are contracts too",
   "The standard libraries are contracts, like your own: you call <code>HttpReply.bytes</code> through <code>needs HttpReply</code>, the default is bound for you, and a test or a composition can <code>bind</code> another. Capabilities such as <code>Clock</code> or <code>Filesystem</code> are different: they are built in, and a test picks one of the built-in doubles.")
st("r025", "RFC-025", "Config", "arch", 18, "Configuration read once, through narrow contracts",
   "An app has one configuration, loaded and validated at startup and held read-only. Each consumer sees a small contract, and raw environment access stays in the host and composition (E0606). A <code>Secret</code> is not text: it cannot be compared, and <code>reveal</code> is the one explicit way out.",
   """contract DbConfig {
  fn host() -> text
  fn port() -> integer
  fn user() -> text
  fn password() -> Secret
  fn name() -> text
}""")
# ---- Packages
st("r002", "RFC-002", "Interfaces", "pkg arch", 21, "Interfaces and implementations are separate packages",
   "A package can be a contract on its own (<code>type = \"contract\"</code>) or ready-made implementations of one (<code>type = \"package\"</code>). Teams can agree on an interface first and implement it separately; consumers depend on the interface, not on a vendor. Packages export <code>infra</code>, <code>contract</code> and <code>type</code>, never a <code>usecase</code> or a <code>host</code> (E0519).",
   """[project]
type = "package"

[package]
name = "mysql"
version = "0.1.0"
description = "MySQL over libmysqlclient (FFI), with an in-memory fake for tests."
license = "MIT\"""")
st("r015", "RFC-015", "As source", "pkg", 23, "Published as source, checked by hash",
   "Libraries ship as source with a registry-computed checksum, so what you fetch is what you can read. Applications leave as one binary from <code>nerva build</code>. <code>nerva fetch</code> pins everything in <code>nerva.lock</code>.",
   """nerva package .     # check, then write mysql-0.1.0.nrvpkg
nerva publish .     # upload to the registry
nerva fetch .       # install into .nerva/deps, write nerva.lock""")
st("r003", "RFC-003", "FFI", "pkg", 25, "C libraries, behind a contract",
   "A foreign function is written <code>unsafe extern \"C\"</code>, only in a class that satisfies a contract (E1001), and it declares its <code>needs</code>. Callers depend on the contract, not on the foreign code. The mysql and postgres packages work this way.")
st("d31", "Decision 31", "Versions", "pkg", 27, "Two versions of a package, side by side",
   "Each version is its own instance with private dependencies, chosen in the import. Types of different versions are distinct: passing one where the other is expected is E0201.",
   """import domain.rows from acme.x version "^0.1" as v1
import domain.rows from acme.x version "^0.2" as v2

...
    let a = v1.Row(1)
    let b: v2.Row = a

$ nerva check .
composition/app.nrv:8:25: error[E0201]: expected Row_v0_2_0, found Row_v0_1_0""")
st("d29", "Decision 29", "Lock and withdraw", "pkg", 29, "Exact dependencies, withdraw without deleting",
   "Dependencies are <code>owner.name@requirement</code> in <code>[dependencies]</code>. A lock that satisfies the manifest is authoritative, and withdrawing hides a version without deleting it.",
   """[dependencies]
mysql = "owner.mysql@^0.1\"""")

# ---- Agents
st("r017", "RFC-017", "Docs inside", "agent", 1, "The manual ships in the binary",
   "<code>nerva docs</code> prints a short description of the language, compiled into the toolchain, so it always matches the compiler in use. An agent reads it once instead of the RFCs.",
   """$ nerva docs --list
core     the language in one page (default)
syntax   every declaration, statement, expression and built-in function
std      the standard library: an index; `nerva docs std <name>` (json, list, text, ...) for one library, `std all` for all
types    types, records, aliases, Option, Result, matching
effects  needs, capabilities and their test doubles
layers   layers, contracts, satisfies and composition
tests    test files, blocks, selection and failures
errors   the Result idiom, reading diagnostics, every error code
commands every command and the check, test, run loop
solutions solutions: SOLUTION.json, slots (E0622), explain and prompt
all      every page above, in one output""")
st("r026", "RFC-026", "Explain", "agent", 5, "Ask what a thing is, who uses it, what covers it",
   "Every test has a stable id, assertions can carry a message, every runtime error has a kind. <code>nerva explain</code> answers a structure question from the compiler's own tables, the same answer every time.",
   """$ nerva explain . AddTodo.run
AddTodo.run (function) usecase/add_todo.nrv:5:6  module usecase.add_todo
  signature: (title: Title) -> TodoId needs TodoStore
  callers: App.main, PlanDay.run
  ...
  tests declared (1):
    tests/usecase/add_todo.nrvt::A written down todo gets the id the store gives (tests/usecase/add_todo.nrvt:6)
  ...
  run: nerva test <path> --affected --changed=AddTodo.run""")
st("r029", "RFC-029", "Refs and rename", "agent tool", 8, "Every use of a symbol, and rename without grep",
   "The checker records each name it resolves with its exact position. <code>explain --refs</code> lists every use; <code>rename</code> edits exactly those places, re-checks in memory and writes nothing if the result would not pass.",
   """$ nerva rename . AddTodo CreateTodo --dry-run
composition/app.nrv:9:17: AddTodo -> CreateTodo (call)
tests/usecase/add_todo.nrvt:5:10: AddTodo -> CreateTodo (test_target)
tests/usecase/add_todo.nrvt:8:12: AddTodo -> CreateTodo (call)
usecase/add_todo.nrv:3:9: AddTodo -> CreateTodo (declaration)
usecase/plan_day.nrv:6:40: AddTodo -> CreateTodo (call)
dry run, nothing written
run: nerva check <path>""")
st("r060", "RFC-060", "Signature changes", "agent tool", 9, "Add a parameter or field once, not once per caller",
   "<code>add-param</code>, <code>add-field</code> and their <code>remove</code> forms edit every call and construction, re-check in memory and write all or nothing. <code>remove</code> deletes an unused function with its tests.",
   """$ nerva add-field . Order "total: integer" --value=0 --dry-run
edited: domain/shop.nrv
dry run, nothing written
run: nerva check <path>

$ nerva remove-field . Order id --dry-run
domain/shop.nrv:9:49: error[E1104]: cannot remove-field Order id: `Order.id` is still read here; nothing was written
  9 |   fn run() -> integer { self.twice(self.make(1).id) }
    |                                                 ^
  fix: remove the reads first""")
st("r037d", "RFC-037 D6", "Review", "agent tool", 12, "Read the business changes first",
   "<code>nerva review . &lt;base-commit&gt;</code> sorts what changed since a git commit: in plain words: what users can now do, what needs review and why, then each changed piece in one line. The source stays in git diff. It reads only, it never writes.",
   """$ nerva review . main
PRODUCT (what users can do)
  description changed  AddTodo
    from: A person writes down something to do
    to:   A person writes down something to do; an empty title is not saved
  test added: "a todo with no title is not saved"
NEEDS REVIEW (2 to check)
  1. AddTodo.run now calls Analytics.track, on a new contract
       Analytics runs ConsoleAnalytics, which uses Console (connected in composition/main.nrv)
       can now use Console: Main.run, ConsoleAnalytics.track, AddTodo.run
       why: the program reaches something it did not reach before
       domain/analytics.nrv
  2. The description of AddTodo was changed
       why: the description is what the use case promises to its users
       usecase/add_todo.nrv
BUSINESS (logic that changed)
  ...
PLUMBING (one line each)
  ...
confidence: complete  business: 3  plumbing: 4  needs review: 5  tests changed: 1""")
st("r009", "RFC-009", "Diagnostics", "agent tool", 11, "Problems as structured, versioned data",
   "Every diagnostic has a stable code, a position and usually a suggested fix. <code>--format=json</code> gives the same data to a script or an agent, with exit codes 0, 1 and 2. The message text is not part of the contract; the code is.",
   """$ nerva check . --format=json
{
  "schema_version": 1,
  "diagnostics": [
    {
      "code": "E0501",
      "severity": "error",
      "file": "usecase/bad.nrv",
      "line": 1,
      "col": 8,
      "message": "usecase module `usecase.bad` cannot depend on infra module `infra.memory_todos`",
      "symbol": "infra.memory_todos",
      "suggested_fix": "declare a contract in the inner layer and bind the implementation in the composition root",
      "source": "import infra.memory_todos"
    },
    ...""")
st("r008", "RFC-008", "Impact", "agent test", 13, "Which tests can this change break?",
   "The compiler keeps a graph of symbols, contracts, bindings and tests, selects the tests a change can reach, and states how complete that analysis is.",
   """$ nerva impact . --changed=AddTodo.run
{
  "confidence": "complete",
  ...
  "recommended": 1,
  ...
  "tests": [
    "tests/usecase/add_todo.nrvt::A written down todo gets the id the store gives"
  ]
}""")
# ---- Toolchain
st("r030", "RFC-030", "Auto-format", "tool", 1, "One format, written for you",
   "<code>nerva check</code> rewrites every file into the canonical format and moves a usecase or infra into the right layer folder, fixing its importers. <code>--read-only</code> is the CI mode: it writes nothing and reports E0901. The layout is fixed, not a choice: a record has one field per line, a class has a blank line after <code>{</code>, between functions and before <code>}</code>, and an <code>if</code>/<code>else</code> always takes several lines.")
st("r023", "RFC-023", "Three levels", "tool", 4, "Error, warning, recommendation",
   "Only objective, hard-to-game rules are errors. Complexity is advisory, and naming a bare integer in a usecase signature is a recommendation (W0712) that suggests the type.")
st("r013", "RFC-013", "Compilation", "tool", 16, "Look at what the compiler sees",
   "Compilation is a sequence of phases, and two of their outputs can be printed as versioned JSON: <code>--dump=ast</code> and <code>--dump=ir</code>. Separate compilation of modules is not built yet. The conformance suite (ADR 0001) is language-neutral data, so another compiler could be held to the same cases.")
st("r014", "RFC-014 · ADR 0001", "Run and build", "tool", 19, "Two ways to run, one behaviour",
   "<code>nerva run</code> interprets with no build step, so edits take effect at once. <code>nerva build</code> makes one self-contained executable to deploy. <code>nerva build --transpile</code> exists only because Nerva has no binary generation of its own yet: it generates Rust, compiles it with cargo and ships the binary (experimental, not a selling point; tail calls, <code>unsafe extern</code>, servers, JSON and tasks included), and the conformance suite checks that it prints what <code>nerva run</code> prints. The seed compiler is written in Rust.",
   """nerva run .
nerva build . --out=app
nerva build . --out=app --transpile""")
st("r019", "RFC-019", "Launcher", "tool", 22, "The project pins its toolchain",
   "<code>nerva</code> on the PATH is a launcher. A project pins its version in <code>nerva.toml</code> and the launcher runs it from a local cache; a directory named in <code>NERVA_TOOLCHAIN_REGISTRY</code> can supply missing versions. Downloading versions from a registry is not built yet.",
   """[project]
nerva = "0.9.9"

$ nerva run .
nerva: no toolchain source is configured (set NERVA_TOOLCHAIN_REGISTRY to a directory; registry-hosted toolchains are not available yet)""")
st("r027", "RFC-027", "Backlog", "tool", 25, "One class, several contracts",
   "<code>class X satisfies A, B</code>: one class implements several contracts, and the composition binds each one by name. The same RFC closed a few other gaps, such as the <code>random_int</code> built-in.")
# ---- Tests
st("r007", "RFC-007 · ADR 0004", "Tests", "test", 3, "Tests are part of the language",
   "A test is a declaration with one assertion form. Every test lives in a <code>test for Class</code> block, found by the compiler, isolated by construction and reported as JSON. Doubles come from rebinding a contract in the test, not from a mocking library.",
   """test for AddTodo {
  test "A written down todo gets the id the store gives" {
    bind TodoStore to MemoryTodos
    assert AddTodo.run(Title("buy milk")) == TodoId(8)
  }
}""")
st("a5", "ADR 0005", "Mirrored paths", "test", 6, "The test sits where the code sits",
   "<code>usecase/add_todo.nrv</code> is tested by <code>tests/usecase/add_todo.nrvt</code>; anywhere else is E0703. <code>nerva test</code> calls a test <em>pure</em> or <em>unpure</em> from what it binds, so you can run one group on its own.")
st("a10", "ADR 0010", ".nrvt files", "test", 9, "A suffix that says what the file is",
   "Test files end in <code>.nrvt</code>, and a <code>.nrv</code> under <code>tests/</code> is E0713. A table of cases is part of the syntax:",
   """test for Main {
  test fn inc "Adds one to n" each (n, want) {
    0, 1;
    5, 6;
  } {
    assert Main.inc(n) == want
  }
}""")
st("a7", "ADR 0007", "Derived scope", "test", 11, "Unit, integration or acceptance, derived",
   "A test's scope comes from what its block targets and binds, not from a label: a composition target is <em>acceptance</em>, binding a real provider is <em>integration</em>, anything else is <em>unit</em>. <code>nerva test --scope=</code> selects by it.")
st("r031", "RFC-031", "Coverage", "test", 16, "Coverage of your own code",
   "<code>nerva test --coverage=80</code> reports functions, branches and statements reached by the tests that ran, with each uncovered site, and fails when any of the three is under the threshold. A plain <code>nerva test</code> ends with the same totals and the first uncovered sites on stderr, so nobody has to remember the flag.",
   """$ nerva test . --coverage=80
coverage: functions 33.3% is under 80%
coverage: statements 0.0% is under 80%
...
  uncovered: composition/app.nrv:8 fn App.main, ..., usecase/finish_todo.nrv:5 fn FinishTodo.run, usecase/plan_day.nrv:6 fn PlanDay.run""")
# ---- code for stations that had none (all run with nerva in a scratch project, or copied from examples/)
EXTRA_CODE = {
"r021": """class Main {

  fn greet(name: text) -> text { "hello, " + name }

  fn main() needs Console { print(self.greet("world")) }

}""",
"r004": """type TodoId = integer

class Todos {

  fn find(id: TodoId) -> text { "todo" }

  fn oops() -> text { self.find(7) }

}

$ nerva check .
main.nrv:7:33: error[E0201]: expected TodoId, found integer
  7 |   fn oops() -> text { self.find(7) }
    |                                 ^""",
"r010": """class Ages {

  fn double(s: text) -> Result<integer, text> {
    let n = self.parse(s)?
    Ok(n * 2)
  }

  fn parse(s: text) -> Result<integer, text> {
    match to_integer(s) {
      Some(n) => Ok(n),
      None => Err("not a number: " + s),
    }
  }

}""",
"r035": """class Tally {

  readonly field label: text
  private field total: integer = 0

  fn add(self, n: integer) -> integer {
    self.total = self.total + n
    self.total
  }

}""",
"r011": """class Tally {

  field total: integer = 0

  fn bump(self) {
    self.total = self.total + 1
  }

}

class Lists {

  fn grow(xs: List<integer>) -> List<integer> { append(items: xs, item: 4) }

}

// tests/main.nrvt
import main

test for Lists {
  test "Growing a list leaves the original alone" {
    let xs = range(3)
    assert count(Lists.grow(xs)) == 4
    assert count(xs) == 3
  }

  test "Two names for one instance see the same change" {
    let a = Tally()
    let b = a
    Tally.bump(a)
    assert b.total == 1
  }
}""",
"r041": """// what this does
class Cm { fn one() -> integer { 1 } }

$ nerva check .
domain/cm.nrv:1:1: error[E0621]: comment outside a scope: a comment lives inside the function it describes, or right after the `{` of its class
  fix: move it inside the function body, or to the first lines after the `{` of the class (or delete it: the name, the description and the types should say it)""",
"r022": """// before
class Fm {  fn   one()->integer{1}
  fn two() -> integer {2} }

$ nerva check .
formatted: fm.nrv

// after
class Fm {

  fn one() -> integer { 1 }

  fn two() -> integer { 2 }

}""",
"r039": """host Server "Serves the hit counter on 127.0.0.1, on the port in PORT (8080 when unset)" needs HitStore {

  fn run() needs Http, Env { http_serve(port: self.port(), handler: self.handle, limit: 0) }

  private fn handle(method: text, path: text, _body: text) -> HttpResponse {
    ...
  }

  ...

}""",
"r024": """import domain.name
import usecase.say

host Cli "Greets the first argument" {

  fn run() needs Console, Args { print(self.greeting()) }

  private fn greeting() -> text needs Args {
    match get(items: args(), index: 0) {
      Some(name) => raw(Say.run(Name(name))),
      None => "usage: cli <name>",
    }
  }

}

// tests/host/cli.nrvt
import host.cli

test for Cli {
  test "Greets the first argument" {
    bind Args to FixedArgs("ada")
    assert Cli.greeting() == "hello ada"
  }

  test "Without an argument it says how to call it" {
    bind Args to FixedArgs("")
    assert Cli.greeting() == "usage: cli <name>"
  }
}""",
"r005": """$ nerva check .
usecase/bad.nrv:1:8: error[E0501]: usecase module `usecase.bad` cannot depend on infra module `infra.memory_todos`
  1 | import infra.memory_todos
    |        ^
  fix: declare a contract in the inner layer and bind the implementation in the composition root""",
"r032": """import std.bytes
import std.http

class Reply {

  fn hello() -> HttpResponse needs HttpReply, BytesOps {
    HttpReply.bytes(
      status: 200,
      content_type: "text/plain",
      disposition: "",
      data: BytesOps.from_text("hi"),
    )
  }

}

// infra/teapot.nrv
import std.http

infra Teapot satisfies HttpReply {

  fn bytes(status: integer, content_type: text, disposition: text, data: bytes) -> HttpResponse {
    HttpResponse(status: 418, body: content_type)
  }

}

// tests/main.nrvt
import main
import infra.teapot
import std.http

test for Reply {
  test "A test binds its own HttpReply" {
    bind HttpReply to Teapot
    assert Reply.hello() == HttpResponse(status: 418, body: "text/plain")
  }
}""",
"r003": """import domain.libc

infra SystemLibc satisfies Libc {

  unsafe extern "C" fn labs(n: integer) -> integer needs Native

  unsafe extern "C" fn strlen(s: text) -> integer needs Native

}""",
"r030": """$ nerva check .
formatted: usecase/greet.nrv
moved: infra/greet.nrv -> usecase/greet.nrv""",
"r023": """$ nerva check .
usecase/bare.nrv:3:10: warning[W0712]: `title: text` in usecase `Bare.run` does not say what it means
  3 |   fn run(title: text) -> unit { () }
    |          ^
  fix: declare a type for it (`type Title = text`) and use `Title`; build one with `Title(x)`, unwrap it with `raw(x)`""",
"r013": """$ nerva check . --dump=ir
{
  "bodies": "omitted",
  "ir_version": 1,
  "modules": [
    {
      "classes": [
        ...""",
"r027": """import domain.io

infra Both satisfies Reader, Writer {

  fn read() -> text { "x" }

  fn write(s: text) -> unit { () }

}

// composition/app.nrv
composition Demo {
  bind Reader to Both
  bind Writer to Both
  start App.main
}""",
"a5": """$ nerva check .
tests/stray.nrvt:5:1: error[E0703]: tests for `AddTodo` belong in `tests/usecase/add_todo.nrvt`
  5 | test for AddTodo {
    | ^
  fix: move this file to `tests/usecase/add_todo.nrvt`""",
"a7": """$ nerva test . --scope=unit
PASS tests/usecase/add_todo.nrvt::A written down todo gets the id the store gives
1 passed, 0 failed""",
}
for s_ in S:
    if not s_["code"] and s_["id"] in EXTRA_CODE:
        s_["code"] = EXTRA_CODE[s_["id"]]

# ---- SPIN framing for each station: (the problem, asked as a question; what it costs today)
SPIN = {
"r037d": ("Which lines of a large diff does a reviewer really need to read?", "Rules and plumbing arrive mixed in one diff, so the reviewer reads all of it, and a rule hidden in a storage class is the one that gets through."),
"r021": ("Do two people on your team write the same feature the same way?", "Every construct has three spellings, so reviews argue about style and an agent picks whichever it saw last."),
"r004": ("Has a customer id ever been passed where a quantity was expected?", "Bare integers and strings swap silently, and the bug shows up in production data instead of at the call."),
"r036": ("When you add a new way for something to fail, do you know every place that has to handle it?", "A new error case slips past the code that never heard of it, and you find out from a stack trace."),
"r010": ("Can you tell how a function fails by reading its signature?", "Exceptions travel through code that never mentions them, so a caller learns the failure modes at run time."),
"r035": ("Where does a function live, and where does its state change?", "Free functions and implicit receivers make every call a search, for people and for agents editing the call site."),
"r028": ("Can you change a helper without wondering who else calls it?", "Anything reachable gets used, so a small refactor turns into a hunt across the codebase."),
"r033": ("How much of your code is loops that only map, filter or sum?", "Hand-written loops hide the intent and each one is a new chance for an off-by-one."),
"r001": ("Which of your functions touch the disk, the network or the clock?", "Side effects hide inside helpers, so a test that looked pure is flaky and a refactor changes behaviour."),
"r012": ("Has one async call spread through half of your signatures?", "Async colours every caller, and a background task nobody joined is a bug you find late."),
"r011": ("Has a list ever changed under you after you passed it to a function?", "Shared mutable data means every call site has to be read to know what a value is now."),
"r054": ("Do two integers in a call survive the day someone reorders the parameters?", "Both still type-check, so the program compiles and quietly does the wrong thing; nothing in the call says which value is which."),
"r055": ("Does your storage layer have to be rewritten because the solution you started from was built for a different system?", "A solution for a whole system fits one shape of system, so the parts that are the same everywhere (a Postgres layer, an HTTP shell, a sign-in) are copied by hand again."),
"r053": ("Does every new service start by copying the composition of the last one, and drift from it the same week?", "The choice of parts and the order they are bound in is the architecture, and a copied file has no owner, no version and no way to say what changed."),
"r052": ("Do you keep a registry token in an environment variable, and have no way to say which package comes from which registry?", "One address and one token for everything means a private package and a public one cannot live in the same project, and the token ends up in shell history and CI logs."),
"r051": ("Do you build a dictionary one call at a time, or write JSON as a string full of backslashes?", "A chain of set calls hides the shape, and an escaped string is not checked: a missing quote is found when something parses it."),
"r050": ("Does your program need to call another service, or check a signed token, and find the language has no way to?", "Without a client and a signature check, sign-in with an outside provider needs a proxy in front of the program, or a library that bypasses the language's own effect tracking."),
"r049": ("Do you open the use case folder to learn what a service does, and wade through data shapes and ports first?", "A folder that mixes the rules, the data and the ports makes a reader sort them by eye, and a reviewer cannot tell a rule from a shape by where it lives."),
"r048": ("How many review turns has your team spent on an unused or missing import?", "The tool knows the exact line to add or remove and still hands it back, so every change pays a round trip for something with one right answer."),
"r047": ("Have you rebuilt a ten-field record by hand just to change one field?", "Each rebuild repeats nine fields that did not change, so adding a field means editing every site, and a reader cannot see which field a function really changes."),
"r046": ("Do you hand-write a recursive function every time a loop must stop at the first bad row?", "The error type and the stop condition are buried in recursion that a reviewer, or a model, has to read line by line."),
"r056": ("Do you write a recursive helper just to count the matches in a loop?", "A counter, a first hit and an early exit become a function with an index and an accumulator, so the reader follows a signature instead of reading a loop."),
"r057": ("Does a failed assert leave the test database dirty for the next run?", "Cleanup written as the last line of a test is skipped when an assert above it fails, so one failure poisons the next run."),
"r058": ("Do you Base64 a file just to hold it in a string?", "Text must be valid UTF-8, so binary data is pushed through encodings and back, and a length or a checksum is computed on the wrong thing."),
"r059": ("Do you copy a helper for each element type, or give up types with Any?", "A first, a swap or a Page of anything is written once per type, or typed Any so the checker stops looking at it."),
"r045": ("Do you skip typed errors because wrapping every builtin failure takes four lines?", "Programs stay on text errors and branch on message wording, so rewording a message changes behaviour."),
"r044": ("Is the happy path of your function buried four else-blocks deep?", "Every error check pushes the rest one level in, so the logic that matters sits at the bottom of a pyramid and a review has to climb it."),
"r043": ("Do you rewrite the same JSON codec, date parser and URL decoder in every program?", "Each copy is more code to review and can be wrong, and none of them can be replaced in a test."),
"r042": ("Does your reviewer still find the dead function and the copied body that the compiler could have flagged?", "Dead code, copy-pasted bodies and a flat service layout reach review, where a person spends attention on what a tool can name."),
"r041": ("How many comments in your codebase still describe what the code does?", "A comment above a declaration goes stale the first time the code below it changes, and an agent believes it anyway."),
"r022": ("How many decisions does a new joiner make before their first feature lands?", "Every open choice is a review comment, a style debate, or an agent guessing which convention wins."),
"r039": ("Can you find what handles a request by searching for one name?", "Routes hidden in decorators and closures make a handler invisible to search, to callers and to coverage."),
"r024": ("How do you test a command-line tool without starting a process?", "Arguments and streams read straight from the OS mean tests that spawn processes, or no tests at all."),
"r005": ("Where does business logic end and plumbing begin in your service?", "Without a direction, the database leaks into the rules, and every change touches both."),
"r038": ("Can you tell what a class is for from its name and its folder?", "When anything can live anywhere, the structure lives in people's heads, and review is the only thing that catches drift."),
"r037": ("How often does a business rule call the database client directly?", "Each shortcut ties a rule to one implementation, and replacing it means rewriting the rule."),
"r040": ("How many interfaces have you written only so a test could swap something?", "Concrete classes called directly can only be replaced with patches, so tests reach into internals."),
"r006": ("How often has your dependency injection setup failed only when the app started?", "Container configuration is code nobody reads until it breaks, and the error appears far from its cause."),
"r032": ("Have you ever written your own wrapper around a library call just so a test could replace it?", "Each wrapper is a layer you maintain for the test alone, and the next caller may skip it and call the library directly."),
"r025": ("Where in your code is the environment read, and how many times?", "Config read anywhere, at any time, makes a missing value a crash deep inside a request."),
"r002": ("When you pick a library, are you choosing an interface or a vendor?", "Depending on one implementation means a rewrite when you need a different one."),
"r015": ("Can you read exactly the code your dependency manager installed?", "Prebuilt artifacts can differ from their source, and you trust a binary you cannot inspect."),
"r003": ("How do you call a C library without spreading unsafe code through your app?", "Foreign calls scattered across the codebase make every caller a place memory can go wrong."),
"d31": ("Stuck on version 1 of a library because one dependency has not moved to version 2?", "The whole app waits for its slowest dependency, and the upgrade turns into one large, risky change."),
"d29": ("What happens to every build when a bad package version is pulled?", "Deleting a release breaks builds that depended on it; keeping it means new projects keep picking it."),
"r017": ("Does your agent read documentation for the version of the language you are using?", "Docs on the web drift from the compiler you run, and an agent writes code for a version you do not have."),
"r026": ("How many files does someone open to learn who calls one function?", "Each structure question costs reading time, and for an agent, tokens spent on files it did not need."),
"r060": ("Have you added one parameter and then fixed callers one error at a time?", "Every round is another check, another file read and another edit, and stopping halfway leaves a project that does not build."),
"r029": ("Have you ever renamed something with find-and-replace and hoped?", "Grep finds text, not symbols: it misses uses and catches comments, and the fix is another round of edits."),
"r009": ("Does your tool tell you what to do next, or just that something is wrong?", "Free-text errors are read by people and parsed by scripts, and both break when the wording changes."),
"r008": ("Do you run every test after every change?", "Without an answer you run the whole suite, or you guess, and an agent does the same on every edit."),
"r030": ("How many meetings has your team spent on line length and linter rules?", "Every project has its own configuration, every new one reopens the debate, and agents copy whatever style they find."),
"r023": ("Does your linter fail the build for things that are a matter of taste?", "When everything is an error, people learn to silence the tool, and the important rules go with it."),
"r013": ("Could a second compiler be checked against the first one?", "A compiler that only exists as one implementation has no way to prove a rewrite behaves the same."),
"r014": ("Do you wait for a build every time you change a line?", "Slow edit loops push people and agents to batch changes, and a big batch is harder to get right."),
"r019": ("How many projects on your machine need a different version of the same toolchain?", "Switching versions by hand breaks builds in ways that look like code bugs."),
"r027": ("Do you split one class in two only because it has to satisfy two interfaces?", "Either the logic is duplicated, or one class forwards to the other and both need wiring."),
"r007": ("How much of your test suite is setup, mocks and patching?", "Every project wires tests its own way, so a newcomer learns a framework before writing one test."),
"a5": ("Where is the test for this file?", "Tests placed by habit get lost, and an agent writes a new test next to one that already exists."),
"a10": ("Can you tell a test file from code by its name?", "Test helpers mixed with production code end up shipped, or imported by code that should not see them."),
"a7": ("Is the test labelled unit really a unit test?", "Labels nobody updates make the fast suite slow, and the slow suite skipped."),
"r031": ("Which parts of your own code did the tests never reach?", "Coverage that counts libraries, or is never checked, hides exactly the code that was never run."),
}
missing = [x["id"] for x in S if x["id"] not in SPIN]
if missing:
    raise SystemExit("stations without SPIN framing: " + ", ".join(missing))
for s_ in S:
    s_["ask"], s_["cost"] = SPIN[s_["id"]]

# ---- why each station helps people and agents: (humans, agents)
WHY = {
"r037d": ("Review starts with what the system does differently, and the changes that need a decision are listed apart.", "The same command lets an agent see what a person will be asked to read, before asking."),
"r021": ("One canonical way means reviews skip style and read intent, and a newcomer's code looks like a maintainer's.", "Each construct has a single spelling, so an agent has one pattern to produce and nothing to choose between."),
"r004": ("A todo id and a plain number stop being interchangeable, and the mistake is reported where it is made.", "The error names both types and the position, so the fix is at the call, not in a debugging session."),
"r036": ("Adding a failure kind points at every place that has to handle it.", "An exhaustive match turns \"did I handle every case?\" into a compiler answer, not a guess."),
"r010": ("Every way a call can fail is in its signature; nothing is thrown from somewhere you did not look.", "The failures a caller must handle are read from the return type, not discovered at run time."),
"r035": ("State is declared in one place, and <code>readonly</code> and <code>private</code> say who may change it.", "A call says which class it goes to, so there is no search for the receiver."),
"r028": ("Helpers stay out of other code's reach, so changing one is a local decision.", "A private function cannot be called from elsewhere, so editing it cannot break code the agent did not read."),
"r033": ("No closures to trace: the function a <code>map</code> calls is a name you can jump to.", "<code>explain --refs</code> finds every function passed by name, so none is changed by accident."),
"r001": ("A signature says what a function can touch, so you know before opening it.", "An agent sees the needed capabilities in the signature and cannot reach the outside world by accident."),
"r012": ("Tasks cannot outlive their scope, so there are no stray background tasks to hunt for.", "A task that was spawned is joined inside its <code>scope</code>, so none is left running unseen."),
"r011": ("A list you pass to a function is the same list when it returns.", "Only a class instance can change behind a call, and its type says it has fields."),
"r054": ("The name is the part of a call that survives a refactor.", "The toolchain writes the names, keeps them in parameter order and rejects a name that is not a parameter; rename edits them with the parameter."),
"r055": ("Take the capability you need, not the whole system.", "Each solution is small enough to read, owns its own files, and merges only its <code>bind</code> lines into your composition; your guidance file lists what each one does."),
"r053": ("A solution is the architecture as source you can read and change.", "The wiring is in your own <code>composition/</code>, so replacing one part is editing one <code>bind</code> line; a slot you have not written is a check error that names it."),
"r052": ("Registries have names, keys are stored per registry, and a dependency says where it comes from.", "<code>nerva login</code> reads the key from stdin, <code>publish</code> sends the right one, and <code>nerva.lock</code> remembers each package's registry."),
"r051": ("A dictionary looks like the JSON it becomes.", "<code>{\"a\": 1}</code> is a map you can read at a glance and a document you can encode, with keys and values checked."),
"r050": ("A request out of the program is a capability in the signature, with a double for tests.", "<code>needs HttpClient</code> shows which functions reach a server, and a test binds canned answers instead of the network."),
"r049": ("Usecases in one folder, what they talk about in another.", "Opening <code>usecase/</code> lists what the service does; a file in the wrong place is moved or reported."),
"r048": ("The toolchain writes what it can prove; you write the program.", "A missing import costs no extra round: <code>check</code> writes it."),
"r047": ("Name the fields you change; the rest is copied.", "A function states exactly what it changes, and adding a field to the record touches no update."),
"r046": ("The step says what it can fail with; the fold stops at the first Err.", "A validation loop is one call over a typed step, so an agent writes it the same way every time."),
"r056": ("A var in a for loop, and continue or break to skip or stop.", "The loop an agent or a reviewer reads is the loop that runs, and a var can never be seen by another function."),
"r057": ("A teardown block runs after each test, passed or failed.", "Cleanup lives in one place and cannot be skipped by a failing assert."),
"r058": ("bytes is its own type, with its own operations and file IO.", "Binary data stays data: it is never mistaken for text, and a bad decode is an Err."),
"r059": ("Type parameters, inferred at every call and checked inside the function.", "One definition serves every element type, and a mix-up is reported at the argument, not at run time."),
"r045": ("Convert the error where it happens, in one call you can read.", "The kind is chosen on the line that can fail, so the caller matches on a name and the toolchain tells it when a case is missing."),
"r044": ("Check and leave at the top; the rest of the function reads straight down.", "The error paths come first and the code that does the work stays flat, which is also easier for a model to extend without breaking the nesting."),
"r043": ("Standard modules are contracts with a base implementation, so a test swaps them like any other dependency.", "An agent imports a module and calls it instead of writing a codec, and the toolchain explains the contract."),
"r042": ("The checker says it while you write: delete the unused function, share the copied body, put files in layers.", "The same warning reaches whoever writes the next change, before review."),
"r041": ("The name, the description and the types carry the meaning; comments are for the why, inside the code.", "No stale comment above a declaration to contradict it, and the compiler says where a comment belongs."),
"r022": ("Fewer open choices means fewer style debates.", "The rules, including what the language refuses, are written down instead of inferred from the codebase."),
"r039": ("Search for one name to find what handles a request.", "The handler is a plain <code>Class.fn</code>, so <code>explain</code> shows its callers and tests."),
"r024": ("A command-line program reads its arguments through a capability.", "<code>Args</code> has a test double (<code>FixedArgs</code>), so a CLI is tested without starting a process."),
"r005": ("A newcomer learns the layers from one rule and an error that says what to do.", "The fix is in the diagnostic, so an agent routes the dependency itself instead of asking."),
"r038": ("A usecase's description reads like a table of contents of what the system does.", "The description shows in <code>explain</code>, <code>graph</code> and <code>review</code>, so an agent learns what a usecase is for without reading its body. A product manager runs <code>nerva usecases .</code> and reads the business cases, with no code."),
"r037": ("Business rules sit in usecases and plumbing sits behind contracts, so you know where to look.", "An agent that reaches across a boundary is told exactly how to route through a contract."),
"r040": ("Swapping a database or a reply format is one <code>bind</code>; callers stay as they are.", "Code depends on a contract, so an agent can change an implementation without touching its callers."),
"r006": ("One place says what runs in production and what runs in a test.", "A missing bind is reported before the program runs, so the agent is told what to wire."),
"r032": ("HTTP replies and configuration files are replaced the same way as your own contracts.", "One pattern (<code>needs</code>, <code>bind</code>) covers your code and the standard library."),
"r025": ("Settings are read once and handed in through small contracts, and a secret cannot be mixed into text by accident.", "Business logic cannot read the environment (E0606), so an agent cannot leak configuration into it."),
"r002": ("Agree on the interface first, implement later, and swap vendors without touching callers.", "A contract package is a small, readable surface to implement against, and the checker verifies the match."),
"r015": ("What you fetch is what you can read.", "Source plus a checksum means an agent can read a dependency's code, not only its docs."),
"r003": ("Unsafe code lives in one marked place, behind a contract.", "The unsafe surface is small and labelled, so an agent knows what to review."),
"d31": ("Upgrade one part of an application at a time.", "The version is explicit in the import, so there is no guessing which version a call uses."),
"d29": ("A lock file makes builds repeatable, and a withdrawn version leaves new installs without breaking old ones.", "Exact, locked dependencies mean the agent works against what the build will use."),
"r017": ("The docs ship with the compiler you run, so they match it.", "An agent reads a small, versioned manual first instead of guessing the language from memory."),
"r026": ("Ask who uses a thing and what covers it, and get an answer.", "One command returns callers and tests, instead of a search through files."),
"r060": ("One command changes every caller, or none.", "The compiler already knows the sites, so it edits them and refuses what it cannot do safely."),
"r029": ("A rename changes every use or none.", "No grep and manual edits: the command refuses rather than leave a half rename."),
"r009": ("The same codes appear in CI and in the terminal.", "Stable codes and fixes in JSON let an agent branch on a code instead of parsing prose."),
"r008": ("Run the tests a change can affect first.", "An agent runs the tests that matter, and is told how complete that selection is."),
"r030": ("No formatting debates and no moving files by hand.", "The agent writes in any layout; <code>check</code> puts it in the canonical form and the right folder."),
"r023": ("Hard errors only where a rule cannot be gamed; the rest is advice.", "A recommendation carries a suggested fix an agent can apply."),
"r019": ("Two projects that need different versions work side by side on one machine, with nothing to switch by hand.", "The version is pinned in <code>nerva.toml</code>, so an agent runs the toolchain the project expects."),
"r013": ("Two compiler outputs can be printed and compared.", "<code>--dump=ir</code> shows the program as JSON a tool can read."),
"r014": ("Develop with an instant reload and ship one file.", "No build step in the edit loop, and the interpreted and built program behave the same."),
"r027": ("One class can implement several contracts, and each is still bound explicitly.", "Every contract still has an explicit <code>bind</code>, so there is no hidden wiring to discover."),
"r007": ("Tests look like the rest of the code and sit where you would look.", "A test double is a <code>bind</code>, the same mechanism as the app, so there is no mocking library to learn."),
"a5": ("Finding the test for a file never takes a search.", "The test path follows from the code path, so an agent knows where to write or find it."),
"a10": ("A file's role is in its name.", "A table of cases is data, so an agent adds a row rather than a whole test."),
"a7": ("Unit, integration and acceptance follow from the test itself, so no label goes stale.", "<code>--scope</code> and <code>--category</code> let an agent run only what it needs."),
"r031": ("Coverage shows which functions, branches and statements no test reached.", "Uncovered sites are listed by position, so the agent knows exactly what to test next."),
}
missing = [s_["id"] for s_ in S if s_["id"] not in WHY]
if missing:
    sys.exit("no why for: " + ", ".join(missing))
for s_ in S:
    s_["why"] = WHY[s_["id"]]

colour = {k: c for k, _n, c, _d in LINES}
name = {k: n for k, n, _c, _d in LINES}
esc = html.escape

def stop(s):
    home = s["lines"][0]
    also = ""
    if len(s["lines"]) > 1:
        also = '<p class="also">Interchange with ' + " and ".join(f'<a href="#line-{l}">{name[l]}</a>' for l in s["lines"][1:]) + "</p>"
    code = f'<pre><code>{esc(s["code"])}</code></pre>' if s["code"] else ""
    note = f' <span class="note">{esc(s["note"])}</span>' if s["note"] else ""
    return (f'<details class="stop" id="{s["id"]}" data-line="{home}" style="--c:{colour[home]}">'
            f'<summary><span class="no">{esc(s["no"])}</span><h4>{esc(s["ask"])}{note}</h4><i class="chev" aria-hidden="true"></i></summary>'
            f'<div class="body"><p class="cost"><b>The cost.</b> {esc(s["cost"])}</p>'
            f'<p><b>With Nerva: {esc(s["title"].rstrip("?"))}.</b> {s["text"]}</p>{also}{code}'
            f'<div class="why2"><p><b>For people</b>{s["why"][0]}</p><p><b>For agents</b>{s["why"][1]}</p></div></div></details>')

ORDER = ["arch", "test", "lang", "agent", "tool", "pkg"]
INTRO = {
    "arch": ("Architecture: use cases first", "Business logic gets a name and a description and lives in <code>usecase/</code>. Plumbing sits behind contracts, and one composition decides what runs."),
    "test": ("Tests: a first-class citizen", "Tests are declarations in the language, placed where the code is, selected by what a change can reach, and checked for coverage. They are not an add-on."),
    "lang": ("Language: small, typed, explicit", "What the code is, what it can fail with and what it can touch are all visible in the source."),
    "agent": ("Agents: ask the toolchain", "Anything with a definite answer comes from the compiler's own tables, not from reading files. The model spends tokens on the work only a model can do."),
    "tool": ("Toolchain: one way to do each thing", "Formatting, placement, running and delivery are the toolchain's job, so reviews are about decisions."),
    "pkg": ("Packages: interfaces are publishable", "Most ecosystems publish code. Nerva also publishes the interface, so implementations compete behind it."),
}
START = ["r004", "r036", "r054", "r029", "r060", "r008", "r057", "r037d"]
def timetable():
    by = {s["id"]: s for s in S}
    o = ['<section class="tt" id="start-here" style="--c:#1d4a9a"><header><span class="bar"></span><div><h3>Start here</h3><p>Eight stations that show the idea quickly.</p></div></header><ul class="stops">'
         + "".join(f'<li><a href="#{i}">{esc(by[i]["ask"])}</a></li>' for i in START) + "</ul></section>"]
    for k in ORDER:
        t, d = INTRO[k]
        o.append(f'<section class="tt" id="line-{k}" style="--c:{colour[k]}"><header><span class="bar"></span><div><h3>{t}</h3><p>{d}</p></div></header>')
        stops = sorted([s for s in S if s["lines"][0] == k], key=lambda s: s["col"])
        o.append('<div class="stops">' + "\n".join(stop(s) for s in stops) + "</div></section>")
    return "\n".join(o)

def check_coverage():
    seen_no = " ".join(s["no"] + " " + s["text"] for s in S)
    nums = set(re.findall(r"\b0\d\d\b", " ".join(s["no"] for s in S)))
    missing = []
    for f in sorted(os.listdir(os.path.join(ROOT, "docs", "rfcs"))):
        m = re.match(r"RFC-(\d{3})-", f)
        if m and m.group(1) != "000" and m.group(1) not in nums:
            missing.append(f)
    for f in sorted(os.listdir(os.path.join(ROOT, "docs", "adr"))):
        m = re.match(r"(\d{4})-", f)
        if m and ("ADR " + m.group(1)) not in seen_no:
            missing.append(f)
    if missing:
        sys.exit("no station for: " + ", ".join(missing) + "\nadd one in tools/website/gen.py")

check_coverage()

# ---- the standard library page: contracts parsed from the embedded std sources, so it cannot drift from the language
STD_DIR = os.path.join(ROOT, "language", "crates", "nerva-cli", "std")
STD_GROUPS = [
    ("Text and data formats", ["text", "fmt", "char", "regex", "json", "jsonlines", "csv", "encoding", "bytes", "url", "path"]),
    ("Numbers and time", ["num", "datetime", "duration"]),
    ("Collections and values", ["list", "map", "set", "option", "result", "error"]),
    ("Security, identity and diagnostics", ["hash", "tokens", "log"]),
    ("Talking to the outside", ["http", "route", "webclient", "process", "config"]),
]
STD_ABOUT = {  # module -> what it is for, in a sentence a reader without the docs can use
    "text": "Trim, split, pad, search, replace and case. Every operation is by characters, not bytes.",
    "fmt": "Fixed decimals, thousands separators, percentages, ordinals and human byte sizes.",
    "char": "Is this one character a digit, a letter, a space? Unicode aware.",
    "regex": "RE2-style patterns, so matching is linear in the text and cannot be made to explode. A bad pattern is an error that says why.",
    "json": "Encode any record, enum or list; decode into a type, or read one path out of a document with no type at all.",
    "jsonlines": "Newline-delimited JSON, one document per line, parsed strictly.",
    "csv": "RFC 4180: quoted fields, newlines inside quotes, LF or CRLF.",
    "encoding": "Hex, base64 and URL-safe base64, both ways. Decoding is strict.",
    "bytes": "Octets that are not text: build from text, a list, hex or base64, slice, join and read or write whole files.",
    "url": "Parse a URL into scheme, host, port, path, query and fragment; percent-encode and read query strings.",
    "path": "Join, parent, file name, extension and normalise, without touching the file system.",
    "num": "Checked, saturating and Euclidean arithmetic, parsing with bounds, gcd, min and max, sums.",
    "datetime": "Calendar dates as ISO text, weekdays, business days, ISO weeks, RFC 3339, offsets and named time zones.",
    "duration": "Durations in nanoseconds: format <code>1d2h3m4s</code> and parse it back.",
    "list": "Sort, group, find, replace and fold by a field or a function name; stop at the first error with <code>try_fold</code>.",
    "map": "Immutable ordered maps: a change returns a new map.",
    "set": "Immutable ordered sets with union and difference.",
    "option": "Unwrap with a default, ask whether there is a value.",
    "result": "Unwrap with a default, ask which side, convert an error type with <code>map_err</code>.",
    "error": "Wrap an error with what you were doing, and read the chain back: outer layer, root cause.",
    "hash": "SHA-256, SHA-512, HMAC, CRC-32, RS256 signature checks and a constant-time comparison for secrets.",
    "tokens": "Random tokens and version 4 UUIDs from the operating system.",
    "log": "Levelled log lines you can read back in a test.",
    "http": "The reply type an HTTP handler returns.",
    "process": "Run another program, with a time limit.",
    "route": "A route table as data: method, path and handler, with the handler's signature binding path, token and body.",
    "webclient": "Make an HTTP or HTTPS request and get the answer as text; a test gives it canned answers.",
    "config": "Read settings from the environment or a file, later sources winning.",
}
STD_EXAMPLE = {
    "main.nrv": """import std.csv
import std.list
import std.num

class Main {
  fn add(sum: integer, row: List<text>) -> Result<integer, text> {
    let n = NumOps.parse_int(ListOps.get_or(row, 1, ""), 0, 1000000)?
    Ok(sum + n)
  }

  fn main() needs Console {
    print(match self.total("a,2\nb,5\n") {
      Ok(n) => "total " + to_text(n),
      Err(e) => e,
    })
  }

  fn total(raw: text) -> Result<integer, text> {
    let rows = CsvOps.parse(raw)?
    ListOps.try_fold(rows, 0, self.add)
  }
}""",
    "tests/main.nrvt": """import main
import std.result

test for Main {
  test "A csv of amounts adds up" {
    assert Main.total("a,2\nb,5\n") == Ok(7)
  }

  test "A bad amount is an error, not a crash" {
    assert ResultOps.is_err(Main.total("a,x\n"))
  }
}""",
}

def std_contracts():
    out = {}
    for f in sorted(os.listdir(STD_DIR)):
        if not f.endswith(".nrv"):
            continue
        cur = None
        for line in open(os.path.join(STD_DIR, f)).read().splitlines():
            if line.startswith("contract "):
                cur = (line.split()[1], [])
            elif cur and line.strip().startswith("fn "):
                cur[1].append(line.strip()[3:].split("(")[0])
            elif line.startswith("}") and cur:
                out.setdefault(f[:-4], []).append(cur)
                cur = None
    return out

def capabilities():
    rows = []
    sec = open(os.path.join(ROOT, "docs", "agent", "effects.md")).read().split("## Capabilities and their test doubles")[1].split("\n## ")[0]
    for l in sec.splitlines():
        c = [x.strip() for x in l.strip().strip("|").split(" | ")]
        if l.startswith("| `") and len(c) == 3:
            rows.append((c[0].replace("`", ""), c[2]))
    return rows

CAP_ABOUT = {"Console": "print and read", "Filesystem": "files", "Clock": "time and sleeping", "Env": "environment variables", "Args": "command-line arguments", "Random": "random numbers", "Crypto": "secure random bytes", "Config": "typed settings and secrets", "Native, Database": "foreign calls and SQL", "State": "a small persistent key-value store", "Net": "TCP servers", "Http": "HTTP servers"}

def std_page():
    libs = std_contracts()
    listed = [m for _g, ms in STD_GROUPS for m in ms]
    missing = sorted(set(libs) - set(listed)) + sorted(set(libs) - set(STD_ABOUT))
    if missing:
        sys.exit("standard library without a group or a sentence in gen.py: " + ", ".join(missing))
    gone = [m for m in listed if m not in libs]
    if gone:
        sys.exit("gen.py lists a library that no longer exists: " + ", ".join(gone))
    n_ops = sum(len(ops) for cs in libs.values() for _n, ops in cs)
    o = [f'<section class="std" id="stdlib"><h2>The standard library</h2>'
         f'<p class="k">{len(libs)} libraries, {n_ops} operations. Each one is a <b>contract</b> with a default implementation, so a test can swap it and nothing needs a mock framework. Pure ones need no declaration at all; the ones that touch the world say so with <code>needs</code>.</p>']
    o.append('<div class="stdnav" aria-label="Groups">' + "".join(f'<a href="#g{i}">{esc(g)}</a>' for i, (g, _m) in enumerate(STD_GROUPS)) + '<a href="#caps">Capabilities</a></div>')
    for i, (g, ms) in enumerate(STD_GROUPS):
        o.append(f'<h3 class="grp" id="g{i}">{esc(g)}</h3><div class="cards">')
        for m in ms:
            for name, ops in libs[m]:
                chips = "".join(f"<code>{esc(x)}</code>" for x in ops)
                o.append(f'<article class="card"><h4><code>import std.{m}</code></h4><p class="what">{STD_ABOUT[m]}</p>'
                         f'<p class="ct">contract <code>{esc(name)}</code>, default <code>Std{esc(name)}</code></p>'
                         f'<details><summary>{len(ops)} operations</summary><div class="chips">{chips}</div></details></article>')
        o.append("</div>")
    o.append('<h3 class="grp" id="caps">Capabilities: what a program may touch</h3>'
             '<p class="k">Anything that reaches outside the program is a capability. A function declares it with <code>needs</code>, the compiler checks the whole call chain, and a test binds a double.</p>'
             '<table class="caps"><thead><tr><th>Capability</th><th>For</th><th>Double in a test</th></tr></thead><tbody>')
    for c, d in capabilities():
        o.append(f'<tr><td><code>{esc(c)}</code></td><td>{esc(CAP_ABOUT.get(c, ""))}</td><td>{esc(re.sub("`", "", d).split(";")[0].split(":")[0])}</td></tr>')
    o.append("</tbody></table>")
    o.append('<h3 class="grp" id="example">Using it</h3><p class="k">A program that reads amounts from CSV and stops at the first bad one. Both files were checked and tested with <code>nerva</code>; <code>nerva run</code> prints <code>total 7</code>.</p>'
             '<div class="two">' + "".join(f'<div><p class="fn">{esc(f)}</p><pre><code>{esc(c)}</code></pre></div>' for f, c in STD_EXAMPLE.items()) + "</div>"
             '<p class="after">The full reference, with every signature, is one command away: <code>nerva docs std</code> for the index, <code>nerva docs std json</code> for one library.</p></section>')
    return "".join(o)

BP_SVG = r"""<svg viewBox="0 0 980 520" role="img" aria-labelledby="bpd-t bpd-d"><title id="bpd-t">How solutions, packages and contracts relate</title><desc id="bpd-d">A registry publishes contracts, packages and solutions. A package satisfies a contract. A solution depends on packages and binds contracts to them in its composition. nerva new --from copies a solution into an app that writes only the domain and the use cases, filling the solution's slots.</desc>
<defs><marker id="ah" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" fill="#14263f"/></marker></defs>
<rect x="10" y="10" width="960" height="52" rx="6" fill="#edf0f2" stroke="#cbd3da"/>
<text class="t" x="28" y="32">Registry</text><text class="s" x="28" y="51">publishes three things, all versioned and checksummed: contracts, packages and solutions</text>

<rect class="box" x="30" y="110" width="250" height="110" rx="8" stroke="#1d4a9a"/>
<text class="t" x="48" y="138" style="fill:#1d4a9a">Contract</text><text class="s" x="48" y="160">An interface: operations and types,</text><text class="s" x="48" y="178">no implementation.</text><text class="m" x="48" y="204">contract AuthProvider</text>

<rect class="box" x="30" y="330" width="250" height="130" rx="8" stroke="#7b4bb7"/>
<text class="t" x="48" y="358" style="fill:#7b4bb7">Package</text><text class="s" x="48" y="380">One part: an infra class that</text><text class="s" x="48" y="398">implements a contract.</text><text class="m" x="48" y="424">GoogleAuth satisfies</text><text class="m" x="48" y="442">AuthProvider</text>
<path class="arr" d="M155 330V222"/><text class="l" x="165" y="282">satisfies</text>

<rect class="box" x="360" y="100" width="300" height="370" rx="8" stroke="#d4402a" stroke-width="3"/>
<text class="t" x="380" y="130" style="fill:#d4402a">Solution</text><text class="s" x="380" y="150">One capability, published as one project</text>
<rect x="378" y="166" width="264" height="44" rx="5" fill="#f8fafb" stroke="#cbd3da"/><text class="m" x="390" y="185">host/</text><text class="s" x="390" y="201">starts the program, reads settings</text>
<rect x="378" y="218" width="264" height="44" rx="5" fill="#f8fafb" stroke="#cbd3da"/><text class="m" x="390" y="237">infra/</text><text class="s" x="390" y="253">adapters; plugin points for more</text>
<rect x="378" y="270" width="264" height="44" rx="5" fill="#f8fafb" stroke="#cbd3da"/><text class="m" x="390" y="289">composition/</text><text class="s" x="390" y="305">bind Contract to Implementation</text>
<rect x="378" y="322" width="264" height="52" rx="5" fill="#fff6d6" stroke="#c98a00" stroke-width="2"/><text class="m" x="390" y="341">slots</text><text class="s" x="390" y="357">what the app must write (else E0622)</text>
<text class="s" x="380" y="400">+ features you switch on or off</text>
<text class="s" x="380" y="420">+ ARCHITECTURE.md (why) and</text><text class="s" x="380" y="438">   SOLUTION.json (what, for agents)</text>
<path class="arr d" d="M280 165H360"/><text class="l" x="286" y="158">bound in</text><text class="l" x="286" y="182">composition</text>
<path class="arr" d="M280 395H360"/><text class="l" x="288" y="388">depends on</text><text class="l" x="288" y="414">(pinned)</text>

<rect class="box" x="740" y="100" width="230" height="370" rx="8" stroke="#1f8f3f" stroke-width="3"/>
<text class="t" x="758" y="130" style="fill:#1f8f3f">Your app</text><text class="s" x="758" y="150">plain source, yours to change</text>
<rect x="756" y="166" width="198" height="70" rx="5" fill="#e5f4e9" stroke="#1f8f3f" stroke-width="2"/><text class="m" x="768" y="188">domain/</text><text class="m" x="768" y="206">usecase/</text><text class="s" x="768" y="226">the only code you write</text>
<rect x="756" y="248" width="198" height="104" rx="5" fill="#f8fafb" stroke="#cbd3da"/><text class="m" x="768" y="270">host/ infra/</text><text class="m" x="768" y="288">composition/</text><text class="s" x="768" y="310">copied from the solution,</text><text class="s" x="768" y="328">then owned by you</text>
<text class="s" x="758" y="384">nerva.lock pins the parts</text>
<text class="s" x="758" y="404">SOLUTION.json says what</text><text class="s" x="758" y="422">to read first</text>
<path class="arr" d="M660 280H740"/><text class="l" x="664" y="270">nerva new</text><text class="l" x="668" y="296">--from</text>
<path class="arr d" d="M740 200H660" style="stroke:#c98a00"/><text class="l" x="664" y="190">fills</text><text class="l" x="664" y="216">slots</text>
</svg>"""

COMPOSE_SVG = r"""<svg viewBox="0 0 980 330" role="img" aria-labelledby="cmp-t cmp-d"><title id="cmp-t">One app adopting several solutions</title><desc id="cmp-d">An app lists api_shell and postgres_storage under solutions. Each solution owns its own files, adds its own slots with the solution name as prefix, and contributes its binds to the app's single composition. A third solution can be added later.</desc>
<rect x="10" y="10" width="960" height="310" rx="8" fill="#f6f8fa" stroke="#cbd3da"/>
<text class="t" x="28" y="36">Your app</text><text class="s" x="28" y="55">[solutions] api_shell, postgres_storage: one project, one composition, one binary</text>
<rect x="28" y="72" width="290" height="150" rx="6" fill="#fff" stroke="#14263f"/>
<text class="t" x="44" y="96">api_shell</text><text class="s" x="44" y="118">owns host/, the route table</text><text class="s" x="44" y="138">binds HttpConfig, LocalUser</text><text class="s" x="44" y="168">slots: api_shell.routes</text><text class="s" x="44" y="188">api_shell.app_local_user</text><text class="s" x="44" y="208">starts the Server</text>
<rect x="345" y="72" width="290" height="150" rx="6" fill="#fff" stroke="#14263f"/>
<text class="t" x="361" y="96">postgres_storage</text><text class="s" x="361" y="118">owns the Postgres client files</text><text class="s" x="361" y="138">binds PostgresClient, PgConnection</text><text class="s" x="361" y="168">packages: postgres, pg_calls</text><text class="s" x="361" y="188">settings: PG_HOST, PG_PORT...</text><text class="s" x="361" y="208">you write the store over it</text>
<rect x="662" y="72" width="290" height="150" rx="6" fill="none" stroke="#9aa6b2" stroke-dasharray="6 5"/>
<text class="t" x="678" y="96">the next one</text><text class="s" x="678" y="118">search, cache, documents,</text><text class="s" x="678" y="138">an MCP or HTTP client, a front end:</text><text class="s" x="678" y="158">one capability each</text>
<line x1="173" y1="222" x2="173" y2="248" stroke="#14263f" marker-end="url(#ah)"/><line x1="490" y1="222" x2="490" y2="248" stroke="#14263f" marker-end="url(#ah)"/>
<rect x="28" y="250" width="924" height="56" rx="6" fill="#edf0f2" stroke="#cbd3da"/>
<text class="t" x="44" y="274">composition/main.nrv</text><text class="s" x="44" y="292">the imports and binds of every solution, merged into the one composition an app may have</text>
</svg>"""

SCENARIO_SVG = r"""<svg viewBox="0 0 980 400" role="img" aria-labelledby="scn-t scn-d"><title id="scn-t">A high-availability backend from one solution</title><desc id="scn-d">Your app writes use cases that call four contracts. The solution wires the contracts to adapters: PostgreSQL with an outbox, RabbitMQ through a relay, Redis for the cache and Elasticsearch for search, with a circuit breaker around the outbound ones.</desc>
<defs><marker id="ah2" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" fill="#14263f"/></marker></defs>
<rect x="10" y="10" width="250" height="380" rx="8" fill="#f1f8f3" stroke="#1f8f3f" stroke-width="2"/>
<text class="t" x="28" y="38" style="fill:#1f8f3f">Your app</text><text class="s" x="28" y="58">the only code you write</text>
<rect x="28" y="80" width="214" height="70" rx="6" fill="#fff" stroke="#1f8f3f"/><text class="m" x="42" y="106">PlaceOrder</text><text class="s" x="42" y="130">save, then let others know</text>
<rect x="28" y="166" width="214" height="70" rx="6" fill="#fff" stroke="#1f8f3f"/><text class="m" x="42" y="192">GetOrder</text><text class="s" x="42" y="216">read often, stay up</text>
<rect x="28" y="252" width="214" height="70" rx="6" fill="#fff" stroke="#1f8f3f"/><text class="m" x="42" y="278">SearchOrders</text><text class="s" x="42" y="302">find what was added</text>
<text class="l" x="28" y="352">calls contracts, never a client</text><text class="l" x="28" y="370">library or a broker</text>
<rect x="320" y="10" width="330" height="380" rx="8" fill="#fbf3f1" stroke="#d4402a" stroke-width="2"/>
<text class="t" x="338" y="38" style="fill:#d4402a">The solution</text><text class="s" x="338" y="58">contracts, wiring and the rules between them</text>
<rect x="338" y="80" width="294" height="58" rx="6" fill="#fff" stroke="#9aa6b2"/><text class="m" x="352" y="104">Database + Outbox</text><text class="s" x="352" y="125">one write saves the data and its event</text>
<rect x="338" y="150" width="294" height="58" rx="6" fill="#fff" stroke="#9aa6b2"/><text class="m" x="352" y="174">Cache</text><text class="s" x="352" y="195">read-through, cleared on every write</text>
<rect x="338" y="220" width="294" height="58" rx="6" fill="#fff" stroke="#9aa6b2"/><text class="m" x="352" y="244">SearchIndex</text><text class="s" x="352" y="265">fed from the outbox, a little behind</text>
<rect x="338" y="290" width="294" height="58" rx="6" fill="#fff" stroke="#9aa6b2"/><text class="m" x="352" y="314">CircuitBreaker</text><text class="s" x="352" y="335">stops calling a failing part, uses a fallback</text>
<text class="l" x="338" y="372">plus a relay that drains the outbox</text>
<rect x="710" y="10" width="260" height="380" rx="8" fill="#f6f8fa" stroke="#9aa6b2" stroke-dasharray="6 5"/>
<text class="t" x="728" y="38">Adapters you can swap</text><text class="s" x="728" y="58">each one satisfies a contract</text>
<rect x="728" y="80" width="224" height="58" rx="6" fill="#fff" stroke="#7b4bb7"/><text class="s" x="742" y="104" style="font-weight:700">PostgreSQL</text><text class="s" x="742" y="125">data and outbox, one transaction</text>
<rect x="728" y="150" width="224" height="58" rx="6" fill="#fff" stroke="#7b4bb7"/><text class="s" x="742" y="174" style="font-weight:700">Redis</text><text class="s" x="742" y="195">hot reads</text>
<rect x="728" y="220" width="224" height="58" rx="6" fill="#fff" stroke="#7b4bb7"/><text class="s" x="742" y="244" style="font-weight:700">Elasticsearch</text><text class="s" x="742" y="265">search over what you saved</text>
<rect x="728" y="290" width="224" height="58" rx="6" fill="#fff" stroke="#7b4bb7"/><text class="s" x="742" y="314" style="font-weight:700">RabbitMQ</text><text class="s" x="742" y="335">the relay publishes the outbox</text>
<line x1="260" y1="200" x2="318" y2="200" stroke="#14263f" stroke-width="1.6" marker-end="url(#ah2)"/>
<line x1="650" y1="200" x2="708" y2="200" stroke="#14263f" stroke-width="1.6" stroke-dasharray="5 4" marker-end="url(#ah2)"/>
</svg>"""

def solution_page():
    cmds = """$ nerva new my-site --from local.site --without=google_auth --with=audit_log
$ nerva check my-site        # E0622 until the slot is written
$ nerva test my-site
$ nerva run my-site
$ nerva build my-site --out=my-site.bin"""
    slot = """usecase SitePages "Renders the pages" fills site.site_pages {
  fn run(page: text) -> Result<text, text> { Ok("page " + page) }
}"""
    toml = """[project]
type = "solution"

[solution]
slots = [{ usecase = "SitePages", file = "usecase/site_pages.nrv" }]

[solution.features]
google_auth = { default = true, description = "Sign in with Google", files = ["infra/google_auth.nrv"] }
audit_log = { description = "Print audit events", files = ["infra/console_audit_log.nrv"], binds = ["AuditLog=ConsoleAuditLog"], otherwise = ["AuditLog=NullAuditLog"] }"""
    reg_toml = """[dependencies]
postgres = "owner.postgres@^0.1"
redis = { ref = "owner.redis@^2", registry = "acme" }"""
    reg_cmds = """$ nerva registry add acme https://registry.acme.example
$ nerva registry default acme
$ nerva fetch .                       # installs [dependencies]
$ nerva new my-api --from owner.api_shell
$ nerva solution add owner.postgres_storage my-api
$ nerva package . && nerva publish .  # share your own"""
    o = ['<section class="bp" id="registry"><h2>The registry: where contracts, packages and solutions come from</h2>'
         '<p class="k">Other languages have one kind of thing to share, a package, and one place to get it (PyPI, crates.io). Nerva shares three, each bigger than the last, and they all live in the registry: you add a registry once, depend on what you need, and the toolchain downloads it, checks its checksum and pins it in <code>nerva.lock</code>. A folder on your disk works the same way without publishing anything.</p>'
         '@@NAV@@']
    o.append('<h3>Three kinds, each bigger than the last</h3><table class="caps cmp"><thead><tr><th></th><th>What it is</th><th>An example</th><th>You use it by</th></tr></thead><tbody>'
             '<tr><td><b>Contract</b></td><td>An interface alone: operations and types, no code behind them. Your code depends on "something that does this", not on a product.</td><td><code>PostgresClient</code>, which the <code>postgres</code> package implements</td><td>depending on it in <code>[dependencies]</code>, or writing your own, and naming the class that answers it in <code>composition/</code></td></tr>'
             '<tr><td><b>Package</b></td><td>One reusable implementation: infra classes that satisfy contracts, with the contracts and types they need.</td><td><code>postgres</code> (a libpq client), <code>pg_calls</code>, <code>google_sign_in</code></td><td><code>[dependencies]</code>, then <code>nerva fetch</code> and a <code>bind</code> line</td></tr>'
             '<tr><td><b>Solution</b></td><td>Several parts connected for one scenario: the packages, the wiring, the rules between them and the slots left for you.</td><td><code>api_shell</code>, <code>postgres_storage</code>, <code>google_identity</code></td><td><code>nerva new --from</code> or <code>nerva solution add</code>; its files are copied into your app</td></tr></tbody></table>')
    o.append('<h3>Getting them, and sharing yours</h3><div class="cols2"><div>'
             '<p class="k">Registries have names, like Cargo\'s, kept in <code>~/.nerva/config.toml</code> or in the app\'s <code>nerva.toml</code>. A command picks one with <code>--registry</code>, then <code>NERVA_REGISTRY</code>, then the default. Publishing is done from the CLI, with an API key from <code>nerva login</code>. A dependency can also be a folder, which is how you try something before it is published.</p></div>'
             f'<div><pre><code>{esc(reg_cmds)}</code></pre><p class="fn">nerva.toml of an app, packages from the registry</p><pre><code>{esc(reg_toml)}</code></pre></div></div>')
    o.append('<h3>Why rebuild the same plumbing for every service?</h3>'
             '<p class="k"><b>The cost.</b> Every new service starts with the same work: an HTTP shell, a database layer, sign-in, the wiring between them. Each team redoes it a little differently, and the time goes there instead of into what makes the company different.</p>'
             '<p class="k"><b>With Nerva.</b> A solution is that work done once, as one capability (Postgres storage, an HTTP shell, a sign-in), by someone who already solved it: published, versioned and checked like a package. A package is one part; a solution is the choice of parts and how they are wired. An app adopts the capabilities it needs (<code>--from</code> repeats) and writes only what is its own: <code>domain/</code>, <code>usecase/</code> and the slots they leave open. The best practice is already there and tested, so you spend your time on the use cases.</p>')
    compose_toml = """[project]
type = "app"

[solutions]
api_shell = "local.api_shell@0.1.0"
postgres_storage = "local.postgres_storage@0.1.0\""""
    compose_cmds = """$ nerva new my-api \\
    --from local.api_shell --from local.postgres_storage
created my-api from local.api_shell@0.1.0,
  local.postgres_storage@0.1.0
api_shell:
  slots to write (E0622 until they exist):
    api_shell.app_local_user (AppLocalUser)
    api_shell.routes (class Routes)
postgres_storage:
  the files it copied are yours now

$ nerva solution add ./google_identity my-api"""
    compose_main = """composition App {
  bind HttpConfig to AppHttpConfig
  bind LocalUser to AppLocalUser
  bind PostgresClient to LibPq
  bind PgConnection to LibPgConnection
  bind PostgresRows to ClientPostgresRows
  bind PgConfig to AppPgConfig
  start Server
}"""
    compose_err = """domain/local_user.nrv:1:10: error[E0622]: slot `api_shell.app_local_user` has no declaration that fills it: write `infra AppLocalUser satisfies LocalUser fills api_shell.app_local_user` in `infra/`"""
    o.append('<h3>What if the hard part of a high-availability backend came as one solution?</h3>'
             '<p class="k"><b>The cost.</b> Say you are building a backend that has to stay up. Saving an order must also reach RabbitMQ, and reach it even if the process dies right after the save. What was added has to be searchable in Elasticsearch. The components you call from outside need a circuit breaker so one slow dependency does not take the service down. People read the same data all day, so Redis sits in front of the database. Each piece is a package you can find. Making them work together is the part that takes weeks: which write goes in which transaction, who drains the outbox, when the cache is cleared, what the breaker returns while it is open.</p>'
             '<p class="k"><b>With Nerva.</b> A solution is for this kind of scenario, the one a single package does not cover. A package is one part behind one contract. A solution is several parts already connected and organised: the contracts, the adapters that satisfy them, the wiring in <code>composition/</code>, the rules between them, and the slots left for you. You adopt it and write the use cases against the contracts: save the order, read it, search for it. The broker, the search engine and the cache stay behind contracts, so you choose RabbitMQ or something else in one <code>bind</code> line, and a test binds a fake.</p>'
             '<table class="caps cmp"><thead><tr><th></th><th>A package</th><th>A solution</th></tr></thead><tbody>'
             '<tr><td><b>What it is</b></td><td>One reusable part behind one contract</td><td>Several parts already connected, for one scenario</td></tr>'
             '<tr><td><b>An example</b></td><td><code>postgres</code> (a Postgres client), <code>google_sign_in</code> (checks a Google ID token)</td><td>The scenario below: outbox and relay, search, cache and breaker. Today: <code>api_shell</code>, <code>postgres_storage</code>, <code>google_identity</code></td></tr>'
             '<tr><td><b>The wiring</b></td><td>Yours: you bind it and decide where it sits</td><td>Arrives with its <code>composition/</code>, merged into the app\'s</td></tr>'
             '<tr><td><b>The rules between the parts</b></td><td>Yours to work out, and to repeat in every service: what shares a transaction, when a cache is cleared, what a breaker returns</td><td>Written in its <code>GUIDANCE.md</code>; <code>nerva check</code> verifies what it can (contracts provided and required, owned paths, open slots)</td></tr>'
             '<tr><td><b>What you write</b></td><td>The glue, then the use cases</td><td>The use cases, and the slots it leaves open</td></tr>'
             '<tr><td><b>Where it lives</b></td><td><code>[dependencies]</code>: code you call</td><td><code>[solutions]</code>: files copied into your app, yours afterwards</td></tr></tbody></table>'
             '<figure>' + SCENARIO_SVG + '<figcaption>The shape of a solution for this scenario. The app calls contracts; the solution carries the contracts, the wiring and the relay; the adapters behind them are replaceable. This is a design sketch: the solution is not published, and the RabbitMQ, Elasticsearch and Redis adapters are not written.</figcaption></figure>'
             '<table class="caps"><thead><tr><th>Rule the solution carries</th><th>Why a real system needs it</th></tr></thead><tbody>'
             '<tr><td>The data and its event are one write</td><td>A transactional outbox: if the save succeeds, the message exists; if the process dies after it, the relay still sends it. Without it, either a message is lost or one is sent for data that was never saved.</td></tr>'
             '<tr><td>The relay delivers at least once</td><td>It can send an event twice after a crash. The event carries an id, and consumers ignore ids they have seen. That part is yours, and the solution says so.</td></tr>'
             '<tr><td>A write clears the cache</td><td>Reads go through the cache and fall back to the database; a write removes the entry, so a reader does not see the old order for the length of a timeout.</td></tr>'
             '<tr><td>Search is fed from the outbox</td><td>It is eventually consistent: an order is searchable a moment after it is saved, never before. A use case that needs the order right now reads the store, not the index.</td></tr>'
             '<tr><td>Outbound calls sit behind a breaker</td><td>After enough failures it opens and calls the fallback instead of waiting on a dead dependency; after a pause it lets one call through to see if it recovered.</td></tr></tbody></table>'
             '<p class="k"><b>What stays yours.</b> The use cases and what an order is. The event schema and its consumers. The cache lifetimes, the search mappings and the breaker thresholds, which are settings the solution lists with defaults. Moving off one adapter is a <code>bind</code> change; moving the data and the consumers is still work.</p>')
    o.append('<h3>Several solutions in one app</h3><p class="k">No two systems are alike, so there is no solution for a whole system. A solution covers one capability (Postgres storage, an HTTP shell, a sign-in; search, a cache, documents or a client for an API are the same shape), and an app adopts the ones it needs: <code>--from</code> repeats on <code>nerva new</code>, and <code>nerva solution add</code> adds one to an app that exists. Each solution owns its own files, its slot ids carry its name (<code>api_shell.routes</code>), and its binds join the app\'s single composition. The app owns all of it afterwards.</p>'
             '<figure>' + COMPOSE_SVG + '<figcaption>Two solutions adopted by one app, a third on the way. Each keeps to the folders it owns; the composition is where they meet, and nerva check reports a missing requirement or two solutions answering one contract.</figcaption></figure>'
             f'<div class="cols2"><div><p class="fn">1. Start the app from two solutions (output shortened), and add a third later</p><pre><code>{esc(compose_cmds)}</code></pre></div>'
             f'<div><p class="fn">2. nerva.toml of the app (nerva.lock pins each solution with its checksum)</p><pre><code>{esc(compose_toml)}</code></pre>'
             f'<p class="fn">3. composition/main.nrv after adopting both</p><pre><code>{esc(compose_main)}</code></pre></div></div>'
             f'<p class="fn">4. What nerva check says until the app writes the slot</p><pre><code>{esc(compose_err)}</code></pre>'
             '<table class="caps"><thead><tr><th>Composition check</th><th>When it fires</th></tr></thead><tbody>'
             '<tr><td><b>E0629</b></td><td>a solution <code>requires</code> a contract no adopted solution provides</td></tr>'
             '<tr><td><b>E0638</b></td><td>two solutions provide one contract and the app has not picked one (<code>[bind]</code> or <code>--bind=Contract</code>)</td></tr>'
             '<tr><td><b>E0639</b></td><td>two solutions own the same path</td></tr>'
             '<tr><td><b>E0640</b></td><td>a solution <code>includes</code> another that the app has not adopted</td></tr></tbody></table>'
             '<p class="k">A solution that <code>includes</code> others is how a larger shape is named: <code>simple_api_backend_pg</code> is only the HTTP shell, Postgres storage and Google sign-in together. Adopting it records the three as entries of their own, so the app can later detach one (<code>nerva solution detach</code>).</p>')
    o.append('<h3>More terms</h3><figure>' + BP_SVG + '<figcaption>The registry publishes contracts, packages and solutions. A solution depends on packages and binds their classes to contracts; <code>nerva new --from</code> copies it into an app, which fills the slots.</figcaption></figure><table class="caps" style="margin-top:20px"><thead><tr><th>Piece</th><th>What it is</th><th>Where it lives</th></tr></thead><tbody>'
             '<tr><td><b>Composition</b></td><td>The only place that says which class answers which contract: <code>bind AuthProviders to AuthProviderDispatch</code>.</td><td><code>composition/</code></td></tr>'
             '<tr><td><b>Slot</b></td><td>What the solution leaves for you: a use case its host calls by name, or an infra class for a contract.</td><td><code>[solution] slots</code></td></tr>'
             '<tr><td><b>App</b></td><td>The project you get from <code>nerva new --from</code>. Plain source, yours.</td><td>your repository</td></tr></tbody></table>')
    o.append('<h3>From a solution to a running service</h3><div class="cols2"><div><ol class="flow">'
             '<li><b>Start.</b> <code>nerva new</code> downloads the solution, verifies its checksums, copies its files, writes <code>nerva.lock</code> and prints the slots and the files to read first.</li>'
             '<li><b>Write the slot.</b> <code>nerva check</code> reports E0622 for every slot not written, with the class name and the signatures to write.</li>'
             '<li><b>Own it.</b> From then on it is ordinary source. Replace a part by editing one <code>bind</code> line; nothing is hidden in an include.</li>'
             '<li><b>Ship it.</b> The interpreter for development, a single binary for delivery; both give the same answers.</li></ol></div>'
             f'<div><pre><code>{esc(cmds)}</code></pre><p class="fn">usecase/site_pages.nrv, the one file the app writes</p><pre><code>{esc(slot)}</code></pre></div></div>')
    o.append('<h3>What the solution owns, and what you own</h3><div class="cols2"><div><table class="caps"><thead><tr><th>You write</th></tr></thead><tbody><tr><td><code>domain/</code>: your types and contracts</td></tr><tr><td><code>usecase/</code>: what the system does</td></tr><tr><td>their tests</td></tr><tr><td>an <code>infra/</code> class, when a slot is a contract</td></tr></tbody></table></div>'
             '<div><table class="caps"><thead><tr><th>The solution carries</th></tr></thead><tbody><tr><td><code>host/</code>: starts the program, reads settings</td></tr><tr><td><code>infra/</code> and <code>composition/</code>: the adapters and the wiring</td></tr><tr><td>the packages it depends on, at exact versions</td></tr><tr><td><code>ARCHITECTURE.md</code>: the decisions, and what you can replace</td></tr></tbody></table></div></div>')
    o.append('<h3>Features and plugin points</h3><p class="k">A <b>feature</b> is an optional part, chosen when the project is made (a composition is source, so there is no switch at run time): <code>--with=audit_log --without=google_auth</code>. A feature that is off drops its files, its binds and the dependencies only it needs, or swaps its bind for a fallback class the solution always ships. A <b>plugin point</b> takes more implementations of a contract: <code>nerva solution plugin add auth GithubAuth</code> lists the class, regenerates the dispatcher, writes its conformance test, runs the check and undoes everything if it fails.</p>'
             f'<pre><code>{esc(toml)}</code></pre>')
    o.append('<h3>Built for agents</h3><p class="k">A solution ships <code>SOLUTION.json</code>, generated from <code>nerva.toml</code>, <code>nerva.lock</code> and the code, so it cannot disagree with them: the files to read first, the slots with their signatures, what you own, the settings with defaults, the exact parts, the binds, the features and the plugin points. <code>nerva solution explain</code> prints it, <code>nerva publish</code> refuses a solution whose file is stale or whose <code>ARCHITECTURE.md</code> lacks the required headings, and <code>nerva docs solutions</code> is the manual for this version.</p>')
    o.append('<h3>Where it stands</h3><p class="k">Built and tested: the project types, slots, features, plugin points, <code>SOLUTION.json</code>, publishing to a registry and scaffolding back. There are four capability solutions (an HTTP shell, Postgres storage, Google sign-in and the three together) and a layered website example; an app adopts several. An app cannot yet take a newer version of a solution. The registry pages for solutions have tests but have not yet been looked at in a browser.</p></section>')
    rd = lambda *a: open(os.path.join(ROOT, *a)).read().strip("\n")
    wb = ("examples", "website_solution")
    c_contract, c_console, c_null = rd(*wb, "domain", "audit_log.nrv"), rd(*wb, "infra", "console_audit_log.nrv"), rd(*wb, "infra", "null_audit_log.nrv")
    c_test = rd(*wb, "tests", "infra", "null_audit_log.nrvt")
    pk_toml = rd("registry_items", "packages", "postgres", "nerva.toml")
    pk_layout = """postgres/
  nerva.toml
  domain/postgres_client.nrv   contract PostgresClient
  infra/libpq.nrv              LibPq, the real client
  infra/fixed_postgres_client.nrv
                               FixedPostgresClient, for tests
  tests/                       its own tests"""
    bind_lines = """composition App {
  bind PostgresClient to LibPq
  start Server
}"""
    contracts = (
        '<h3>A contract is the interface, with no code behind it</h3>'
        '<p class="k"><b>The cost.</b> Code that calls a database client, a clock or a payment API directly is married to it. A test needs the real thing, and changing the product means editing every caller.</p>'
        '<p class="k"><b>With Nerva.</b> A contract lists operations and types and nothing else. Your use cases call the contract, the composition says which class answers it, and a test binds a fake. A contract can be published on its own, so many packages implement the same interface and your code never names one of them.</p>'
        '<div class="cols2"><div><p class="fn">domain/audit_log.nrv: the contract</p><pre><code>' + esc(c_contract) + '</code></pre>'
        '<p class="fn">infra/console_audit_log.nrv: one class that satisfies it</p><pre><code>' + esc(c_console) + '</code></pre></div>'
        '<div><p class="fn">infra/null_audit_log.nrv: another one</p><pre><code>' + esc(c_null) + '</code></pre>'
        '<p class="fn">composition/main.nrv: the one line that chooses</p><pre><code>bind AuditLog to ConsoleAuditLog</code></pre>'
        '<p class="fn">tests/infra/null_audit_log.nrvt: a test binds the other one</p><pre><code>' + esc(c_test) + '</code></pre></div></div>'
        '<table class="caps"><thead><tr><th>About contracts</th></tr></thead><tbody>'
        '<tr><td>It holds <code>contract</code> and <code>type</code> declarations only. No <code>usecase</code>, no <code>host</code>, no logic.</td></tr>'
        '<tr><td>You write your own in <code>domain/</code>, or depend on a published contract package in <code>[dependencies]</code> (<code>[project] type = "contract"</code>).</td></tr>'
        '<tr><td>Anything that reaches the outside world is a contract: a database, a clock, a message broker, another service.</td></tr>'
        '<tr><td>One contract can have many implementations in the registry; choosing one is a <code>bind</code> line, not a code change.</td></tr></tbody></table>'
    )
    packages = (
        '<h3>A package is one reusable implementation</h3>'
        '<p class="k"><b>The cost.</b> Every service that talks to Postgres writes the same client, the same fake for tests, the same connection handling.</p>'
        '<p class="k"><b>With Nerva.</b> A package is that code written once: infra classes that satisfy one or more contracts, the contracts and types they need, and a fake for tests. You add it to <code>[dependencies]</code>, run <code>nerva fetch</code> (it is downloaded, checked against its checksum and pinned in <code>nerva.lock</code>) and bind its class to the contract in your composition. A package never declares a <code>usecase</code> or a <code>host</code> (E0519), so it cannot start a program or decide what your system does.</p>'
        '<div class="cols2"><div><p class="fn">What is inside the <code>postgres</code> package</p><pre><code>' + esc(pk_layout) + '</code></pre>'
        '<p class="fn">its nerva.toml</p><pre><code>' + esc(pk_toml) + '</code></pre></div>'
        '<div><p class="fn">nerva.toml of an app that uses it</p><pre><code>' + esc(reg_toml) + '</code></pre>'
        '<p class="fn">composition/main.nrv: use the real client; a test binds FixedPostgresClient</p><pre><code>' + esc(bind_lines) + '</code></pre>'
        '<p class="fn">Share your own</p><pre><code>$ nerva package .\n$ nerva publish .</code></pre></div></div>'
        '<table class="caps"><thead><tr><th>Packages in this repository</th><th>What it is</th></tr></thead><tbody>'
        '<tr><td><code>postgres</code></td><td>PostgreSQL over libpq (FFI), with a fake for tests</td></tr>'
        '<tr><td><code>pg_calls</code></td><td>calls of SQL functions with escaped literals, over the postgres client</td></tr>'
        '<tr><td><code>google_sign_in</code></td><td>verifies a Google ID token</td></tr>'
        '<tr><td><code>mysql</code></td><td>MySQL over libmysqlclient (FFI), with a fake for tests</td></tr></tbody></table>'
        '<p class="k">A package is one part. When you need several parts connected, with the rules between them, that is a solution.</p>'
    )
    def pair(s):
        return re.sub(r'(<p class="k"><b>The cost\.</b>.*?</p>)(<p class="k"><b>With Nerva\.</b>.*?</p>)', r'<div class="pair">\1\2</div>', s, flags=re.S)
    def split(s):
        m = re.search(r'<div class="cols2">(.*)</div></div>(<table.*)$', s, re.S)
        inner = m.group(1)[len("<div>"):].replace("</div><div>", "")
        return '<div class="split"><div class="l">' + pair(s[:m.start()]) + m.group(2) + '</div><div class="r">' + inner + '</div></div>'
    contracts, packages = split(contracts), split(packages)
    top = o[0].replace("@@NAV@@", "")
    getting = o[2]
    last = o[-1].rsplit("</section>", 1)[0]
    bp_html = "".join(o[3:-1]) + last
    bp_html = "<h3>" + bp_html.split("<h3>", 1)[1] if bp_html.startswith("<h3>") is False else bp_html
    slug = lambda s: re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")
    heads = re.findall(r"<h3>(.*?)</h3>", bp_html)
    for h in heads:
        bp_html = bp_html.replace(f"<h3>{h}</h3>", f'<h3 id="{slug(h)}">{h}</h3>', 1)
    bp_html = pair(bp_html)
    secs = [x for x in re.split(r"(?=<h3 id=)", bp_html) if x.strip()]
    bp_html = '<div class="secs">' + "".join('<div class="sec' + (" wide" if ("<figure" in x or "cols2" in x or "caps cmp" in x) else "") + '">' + x + "</div>" for x in secs) + "</div>"
    jump = '<nav class="jump" aria-label="On this page">' + "".join(f'<a href="#{slug(h)}">{h}</a>' for h in heads) + "</nav>"
    tabs = [("contracts", "Contracts", "the interface", contracts), ("packages", "Packages", "one part", packages), ("solutions", "Solutions", "several parts, connected", jump + bp_html)]
    bar = '<div class="tabs2" role="tablist" aria-label="Kinds in the registry">' + "".join(
        f'<button role="tab" id="tab-{k}" aria-controls="panel-{k}" aria-selected="{"true" if n == 0 else "false"}" data-tab="{k}"><b>{name}</b><span>{sub}</span></button>' for n, (k, name, sub, _) in enumerate(tabs)) + "</div>"
    panels = "".join(f'<div role="tabpanel" id="panel-{k}" aria-labelledby="tab-{k}" class="panel">{body}</div>' for k, _, _, body in tabs)
    script = """<script>(function(){var tabs=document.querySelectorAll('.tabs2 [role=tab]'),panels=document.querySelectorAll('.bp .panel');
function show(k,keep){tabs.forEach(function(b){b.setAttribute('aria-selected',b.dataset.tab===k)});panels.forEach(function(p){p.hidden=p.id!=='panel-'+k});if(!keep)history.replaceState(null,'','#'+k)}
tabs.forEach(function(b){b.addEventListener('click',function(){show(b.dataset.tab)})});
var h=location.hash.slice(1),t=document.getElementById(h);
if(t&&!t.classList.contains('panel')&&t.closest('.panel')){show(t.closest('.panel').id.slice(6),true);t.scrollIntoView()}else if(['contracts','packages','solutions'].indexOf(h)>-1)show(h,true);else show('contracts',true)})()</script>"""
    return top + getting + bar + panels + "</section>" + script

# ---- pages: the template is split once, each page is a tab in the top bar
PAGE = open(os.path.join(HERE, "page.html")).read()
TOP, rest = PAGE.split('<div class="wrap">\n\n  <header class="hero">', 1)
OVERVIEW, rest = ("<div class=\"wrap\">\n\n  <header class=\"hero\">" + rest).split('  <section class="timetable"', 1)
TT, rest = ('  <section class="timetable"' + rest).split("</div>\n\n<section class=\"try\"", 1)
TRY_ONWARD = '<section class="try"' + rest  # try section, footer, scripts
TABS = [("index.html", "Overview"), ("registry.html", "Registry"), ("standard-library.html", "Standard library"), ("stations.html", "Every station")]
OLD_NAV = re.search(r'<nav aria-label="Page">.*?</nav>', TOP, re.S).group(0)

def page(active, skip, body, title=None):
    tabs = "".join(f'<a href="{h}"' + (' aria-current="page"' if h == active else "") + f">{t}</a>" for h, t in TABS)
    nav = f'<nav aria-label="Pages">{tabs}<a href="index.html#try">Try it</a><a href="https://github.com/rfrezino/nerva">GitHub</a></nav>'
    top = TOP.replace(OLD_NAV, nav).replace('<a class="skip" href="#why">', f'<a class="skip" href="#{skip}">').replace('<a class="mark" href="#">', '<a class="mark" href="index.html">')
    if title:
        top = re.sub(r"<title>.*?</title>", f"<title>{title}</title>", top, count=1)
    return top + body

ttnav = "".join(f'<a href="#line-{k}" style="--c:{colour[k]}"><i></i>{name[k]}</a>' for k in ORDER)
stations_body = TT.replace("{{TTNAV}}", ttnav).replace("{{TIMETABLE}}", timetable()).replace("{{COUNT}}", str(len(S)))
overview = re.sub(r'href="#((?:r|d|a)\d+|line-\w+)"', r'href="stations.html#\1"', OVERVIEW).replace("{{COUNT}}", str(len(S)))
overview = overview.replace('href="stations.html#r032">See standard contracts', 'href="standard-library.html">See the standard library')
outs = {
    "index.html": page("index.html", "why", overview + '</div>\n\n' + TRY_ONWARD),
    "stations.html": page("stations.html", "timetable", '<div class="wrap">\n' + stations_body + "\n</div>\n\n" + TRY_ONWARD, "Nerva: every station"),
    "registry.html": page("registry.html", "registry", '<div class="wrap">\n' + solution_page() + "\n</div>\n\n" + TRY_ONWARD, "Nerva: the registry"),
    "standard-library.html": page("standard-library.html", "stdlib", '<div class="wrap">\n' + std_page() + "\n</div>\n\n" + TRY_ONWARD, "Nerva: the standard library"),
}
for f, h in outs.items():
    open(os.path.join(ROOT, "public-website", f), "w").write(h)
print("stations", len(S), "pages", len(outs))
