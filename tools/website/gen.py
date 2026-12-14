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
   "A fieldless enum names the ways something can fail, and a match over it is proven exhaustive. Add a kind and every match that forgot it is pointed out.",
   """type Kind = Truncated | BadHeader

type CodecError { kind: Kind, at: integer }

class Main {
  fn describe(e: CodecError) -> text {
    match e.kind {
      Truncated => "truncated at " + to_text(e.at),
      BadHeader => "bad header",
    }
  }
}""")
st("r010", "RFC-010", "Results", "lang", 6, "One error mechanism: Result",
   "<code>Result&lt;T, E&gt;</code> handled by exhaustive matching, with <code>?</code> to pass an error up. No exceptions, no panics in library code, no hidden control flow.")
st("r035", "RFC-035", "Classes", "lang", 8, "Classes, fields and single inheritance",
   "Every function lives in a class (ADR 0003) and calls are always qualified, <code>Class.fn</code>. Classes can have fields, <code>readonly</code> ones included, and a single <code>extends</code> (ADR 0009). The formatter keeps a fixed order: public, protected, private.")
st("r028", "RFC-028", "Visibility", "lang", 10, "Public by default, private when you say so",
   "A <code>private fn</code> is reachable from its own class and from that class's tests, nowhere else. There is no <code>public</code> keyword to write.",
   """class Main {
  fn square(n: integer) -> integer { n * n }

  private fn helper() -> integer { 1 }
}""")
st("r033", "RFC-033 · 034", "Lists", "lang", 12, "map, filter, all, any and fold",
   "Higher-order functions take a function <em>name</em>, not a closure. No lambdas, no function type, nothing new to learn about what a value can be.",
   """fn squares(xs: List<integer>) -> List<integer> { map(xs, Main.square) }

fn sum(xs: List<integer>) -> integer { fold(xs, 0, Main.add) }""")
st("r001", "RFC-001", "Effects", "lang arch", 14, "Effects and capabilities",
   "A function is pure or it declares what it <code>needs</code>: <code>Console</code>, <code>Filesystem</code>, <code>Env</code>. There is no ambient authority. What a function can touch is visible in its signature, to a reader and to a tool (ADR 0002 makes capabilities and application contracts one mechanism).",
   """fn main() needs Console { print("hello") }""")
st("r012", "RFC-012", "Concurrency", "lang", 17, "Structured concurrency, no async/await",
   "<code>scope</code>, <code>spawn</code> and <code>join</code>: tasks cannot outlive the scope that started them. A scoped <code>Mutex</code> and a read/write lock (<code>with</code>) guard shared state (ADR 0006). No function colouring.",
   """fn total() -> integer {
  scope {
    let a = spawn Main.square(3)
    let b = spawn Main.square(4)
    join(a) + join(b)
  }
}""")
st("r011", "RFC-011", "Memory", "lang", 20, "Ownership, no garbage collector",
   "Ownership with inferred lifetimes and value semantics, decided before any native backend. Outline only today: the interpreter does not need it yet.", note="Outline")
st("r041", "RFC-041", "Comments", "lang", 22, "Comments live inside scopes",
   "A comment on its own line goes inside a function, test or the first lines of a block. A comment above a declaration is E0621: the name, description and types say what the declaration is.")
st("r022", "RFC-022", "Philosophy", "lang", 24, "Fewer decisions to make",
   "Nerva removes decisions: one canonical way, explicit behaviour, and a stated list of what the language refuses to include. RFC-000 holds the 38 decisions behind the whole map, each with its rationale.")
st("r039", "RFC-039 · ADR 0008", "Handlers", "lang", 27, "Servers take a function reference",
   "<code>http_serve(port, Class.fn, limit)</code> and <code>tcp_serve</code> take the handler by name. It is not a value: no closure, no passing it around, which keeps what handles a request easy to find.")
st("r024", "RFC-024", "Process I/O", "lang", 29, "argv, stdin, stdout and exit status",
   "Programs get arguments, standard streams and an exit status through capabilities (<code>Args</code> has its own). The set of built-ins was found by rewriting a subset of the coreutils in Nerva (<code>examples/coreutils</code>).")

# ---- Architecture
st("r005", "RFC-005", "Layers", "arch", 1, "Layers and their direction",
   "Inner to outer: <code>usecase</code>, <code>infra</code>, <code>host</code>, then <code>composition</code> outside them. A file's folder is its layer, and an import that points outward is reported (E0501) with the fix.")
st("r038", "RFC-038", "Intent keywords", "arch agent", 3, "Use cases that say what they do",
   "<code>usecase</code>, <code>infra</code> and <code>host</code> state intent in the declaration. A usecase has a name and a mandatory description, and a public <code>run</code>. <code>nerva review</code> reads usecases in full and collapses plumbing to one line. <code>nerva usecases</code> lists them for a product manager: what each does, who uses it, what tests it.",
   """usecase AddTodo "A person writes down something they need to do" {
  fn run(title: Title) -> TodoId needs TodoStore {
    TodoStore.add(title)
  }
}""")
st("r037", "RFC-037", "Boundary", "arch", 5, "Business logic and plumbing stay apart",
   "A usecase calls other usecases and contracts. An infra is reached only through its contract, and a host only calls a usecase's <code>run</code>. Reaching across is reported with the way back.",
   """usecase/bad.nrv:5:24: error[E0505]: `MemoryTodos.add` calls infra `MemoryTodos` directly: an infra is reached through its contract
  fix: bind the contract and call `Contract.op(...)`; an infra is reached through `needs` and `bind`""")
st("r040", "RFC-040", "Contracts", "arch", 7, "Reach concrete code through a contract",
   "Code in a layer never calls a plain class of a package, of <code>std</code> or of an unlayered module. It declares <code>needs Contract</code> and calls <code>Contract.op(...)</code>. Every standard class is a contract with a default infra, replaced by a <code>bind</code>.",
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
st("r032", "RFC-032", "Std contracts", "arch", 16, "Standard capabilities are contracts too",
   "Money, HTTP replies and configuration sources follow the same rule as your own contracts: a contract plus a default infra, bound for you. Calling the infra directly is E0505.")
st("r025", "RFC-025", "Config", "arch", 18, "Configuration read once, through narrow contracts",
   "An app has one configuration, loaded and validated at startup and held read-only. Each consumer sees a small contract, and raw environment access stays in the host and composition (E0606). <code>Secret</code> prints as <code>&lt;secret&gt;</code>.",
   """contract DbConfig {
  fn host() -> text
  fn port() -> integer
  fn user() -> text
  fn password() -> Secret
  fn name() -> text
}""")

# ---- Packages
st("r002", "RFC-002", "Interfaces", "pkg arch", 21, "Interfaces and implementations are separate packages",
   "A package can be a contract on its own (<code>kind = \"contract\"</code>) or ready-made implementations of one (<code>kind = \"package\"</code>). Teams can agree on an interface first and implement it separately; consumers depend on the interface, not on a vendor. Packages export <code>infra</code>, <code>contract</code> and <code>type</code>, never a <code>usecase</code> or a <code>host</code> (E0519).",
   """[package]
name = "mysql"
version = "0.1.0"
kind = "package"
description = "MySQL over libmysqlclient (FFI), with an in-memory fake for tests."
license = "MIT\"""")
st("r015", "RFC-015", "As source", "pkg", 23, "Published as source, checked by hash",
   "Libraries ship as source with a registry-computed checksum, so what you fetch is what you can read. Applications leave as one binary from <code>nerva build</code>. <code>nerva fetch</code> pins everything in <code>nerva.lock</code>.",
   """nerva package .     # check, then write mysql-0.1.0.nrvpkg
nerva publish .     # upload to the registry
nerva fetch .       # install into .nerva/deps, write nerva.lock""")
st("r003", "RFC-003", "FFI", "pkg", 25, "C libraries, behind a contract",
   "A foreign function is written <code>unsafe extern \"C\"</code>, only inside an implementation package, behind a contract, and it declares its <code>needs</code>. The unsafety stays out of application code. The mysql and postgres packages work this way.")
st("d31", "Decision 31", "Versions", "pkg", 27, "Two versions of a package, side by side",
   "Each version is its own instance with private dependencies, chosen in the import. Types of different versions are distinct, with no adapters.",
   """import usecase.x from owner.name version "^1.0" as v1""")
st("d29", "Decision 29", "Lock and yank", "pkg", 29, "Exact dependencies, yank without deleting",
   "Dependencies are <code>owner.name@requirement</code> in <code>[dependencies]</code>. A lock that satisfies the manifest is authoritative, and yanking hides a version without deleting it.",
   """[dependencies]
mysql = "owner.mysql@^0.1\"""")

# ---- Agents
st("r017", "RFC-017", "Docs inside", "agent", 1, "The manual ships in the binary",
   "<code>nerva docs</code> prints a short description of the language, compiled into the toolchain, so it always matches the compiler in use. An agent reads it once instead of the RFCs.",
   """$ nerva docs --list
core     the language in one page (default)
syntax   every declaration, statement, expression and built-in function
layers   layers, contracts, satisfies and composition
tests    test files, blocks, selection and failures
commands every command and the check, test, run loop""")
st("r026", "RFC-026", "Explain", "agent", 5, "Ask what a thing is, who uses it, what covers it",
   "Every test has a stable id, assertions can carry a message, every runtime error has a kind. <code>nerva explain</code> answers a structure question from the compiler's own tables, the same answer every time, with no tokens spent on reading files.",
   """$ nerva explain . AddTodo.run
AddTodo.run (function) usecase/add_todo.nrv:4:6  module usecase.add_todo
  signature: (title: Title) -> TodoId needs TodoStore
  callers: App.main, PlanDay.run
  tests declared (1):
    tests/usecase/add_todo.nrvt::A written down todo gets an id
  run: nerva test <path> --affected --changed=AddTodo.run""")
st("r029", "RFC-029", "Refs and rename", "agent tool", 8, "Every use of a symbol, and rename without grep",
   "The checker records each name it resolves with its exact position. <code>explain --refs</code> lists every use; <code>rename</code> edits exactly those places, re-checks in memory and writes nothing if the result would not pass.",
   """$ nerva rename . AddTodo CreateTodo --dry-run
composition/app.nrv:7:14: AddTodo -> CreateTodo (call)
tests/usecase/add_todo.nrvt:5:10: AddTodo -> CreateTodo (test_target)
tests/usecase/add_todo.nrvt:8:12: AddTodo -> CreateTodo (call)
usecase/add_todo.nrv:3:9: AddTodo -> CreateTodo (declaration)
usecase/plan_day.nrv:5:52: AddTodo -> CreateTodo (call)
dry run, nothing written""")
st("r009", "RFC-009", "Diagnostics", "agent tool", 11, "Problems as structured, versioned data",
   "Every diagnostic has a stable code, a position and usually a suggested fix. <code>--format=json</code> gives the same data to a script or an agent, with exit codes 0, 1 and 2. The message text is not part of the contract; the code is.",
   """{ "code": "E0501", "severity": "error", "file": "usecase/bad.nrv", "line": 1,
  "message": "usecase module `usecase.bad` cannot depend on infra module `infra.memory_todos`",
  "suggested_fix": "declare a contract in the inner layer and bind the implementation in the composition root" }""")
st("r008", "RFC-008", "Impact", "agent test", 13, "Which tests can this change break?",
   "The compiler keeps a graph of symbols, contracts, bindings and tests, selects the tests a change can reach, and states how complete that analysis is.",
   """$ nerva impact . --changed=AddTodo.run
{ "confidence": "complete", "recommended": 1,
  "tests": ["tests/usecase/add_todo.nrvt::A written down todo gets an id"] }""")

# ---- Toolchain
st("r030", "RFC-030", "Auto-format", "tool", 1, "One format, written for you",
   "<code>nerva check</code> rewrites every file into the canonical format and moves a usecase or infra into the right layer folder, fixing its importers. <code>--read-only</code> is the CI mode: it writes nothing and reports E0901.")
st("r023", "RFC-023", "Three levels", "tool", 4, "Error, warning, recommendation",
   "Only objective, hard-to-game rules are errors. Complexity is advisory, and naming a bare integer in a usecase signature is a recommendation (W0712) that suggests the type.")
st("r013", "RFC-013", "Compilation", "tool", 16, "Phases that exchange versioned forms",
   "Compilation is a pipeline of phases that pass serialized, versioned forms, with modules compiled against their dependencies' signatures. The conformance suite (ADR 0001) is language-neutral data, so a future Nerva-written compiler can be held to the same cases.")
st("r014", "RFC-014 · ADR 0001", "Run and build", "tool", 19, "Two ways to run, one behaviour",
   "<code>nerva run</code> interprets with no build step, so edits take effect at once. <code>nerva build</code> makes one self-contained executable to deploy. Native backends come later without changing the command or the artifact. The seed compiler is written in Rust.",
   """nerva run .
nerva build . --out=app""")
st("r019", "RFC-019", "Launcher", "tool", 22, "The project pins its toolchain",
   "<code>nerva</code> on the PATH is a small launcher. A project pins its version in <code>nerva.toml</code>; the launcher runs it from a cache and downloads it when missing. Two projects needing different versions work side by side.",
   """[project]
nerva = "0.1.0\"""")
st("r027", "RFC-027", "Backlog", "tool", 25, "One class, several contracts",
   "<code>class X satisfies A, B</code>, a <code>random_int</code> built-in and an honest coverage table for the 108 reference coreutils, with the blocker named for each one that is missing.")

# ---- Tests
st("r007", "RFC-007 · ADR 0004", "Tests", "test", 3, "Tests are part of the language",
   "A test is a declaration with one assertion form. Every test lives in a <code>test for Class</code> block, found by the compiler, isolated by construction and reported as JSON. Doubles come from rebinding a contract in the test, not from a mocking library.",
   """test for AddTodo {
  test "A written down todo gets an id" {
    bind TodoStore to MemoryTodos
    assert AddTodo.run(Title("buy milk")) == TodoId(8)
  }
}""")
st("a5", "ADR 0005", "Mirrored paths", "test", 6, "The test sits where the code sits",
   "<code>usecase/add_todo.nrv</code> is tested by <code>tests/usecase/add_todo.nrvt</code>; anywhere else is E0703. <code>nerva test</code> calls a test <em>pure</em> or <em>unpure</em> from what it binds, so the fast ones can run first.")
st("a10", "ADR 0010", ".nrvt files", "test", 9, "A suffix that says what the file is",
   "Test files end in <code>.nrvt</code>, and a <code>.nrv</code> under <code>tests/</code> is E0713. Tables of cases are part of the syntax:",
   """test fn inc "Adds one to base plus n" each (n, want) {
  0, 11;
  5, 16;
} {
  assert Main.inc(base + n) == want
}""")
st("a7", "ADR 0007", "Derived scope", "test", 11, "Unit, integration or acceptance, derived",
   "A test reports its scope from what it reaches, instead of a label someone has to remember to keep true. <code>nerva test --scope=unit|integration|acceptance</code> selects by it.")
st("r031", "RFC-031", "Coverage", "test", 16, "Coverage of your own code",
   "<code>nerva test --coverage=80</code> reports functions, branches and statements reached by the tests that ran, with each uncovered site, and fails when any of the three is under the threshold.",
   """$ nerva test . --coverage=80
coverage: functions 66.7% is under 80%
  uncovered: composition/app.nrv:6 fn App.main, composition/app.nrv:7:9 statement, infra/memory_todos.nrv:6 fn complete, usecase/finish_todo.nrv:4 fn FinishTodo.run, usecase/plan_day.nrv:5 fn PlanDay.run""")


# ---- code for stations that had none (all run with nerva in a scratch project, or copied from examples/)
EXTRA_CODE = {
"r021": """class Main {
  fn greet(name: text) -> text { "hello, " + name }

  fn main() needs Console { print(Main.greet("world")) }
}""",
"r004": """type TodoId = integer

class Lookup { fn run(id: TodoId) -> text { "todo" } }

class Caller { fn go() -> text { Lookup.run(7) } }

usecase/bad_type.nrv:8:32: error[E0201]: expected TodoId, found integer
  8 |   fn go() -> text { Lookup.run(7) }""",
"r010": """fn double_age(s: text) -> Result<integer, text> {
  let n = Main.parse_age(s)?
  Ok(n * 2)
}

fn parse_age(s: text) -> Result<integer, text> {
  match to_integer(s) {
    Some(n) => Ok(n),
    None => Err("not a number: " + s),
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
"r011": """class Lists {
  fn grow(xs: List<integer>) -> List<integer> { append(xs, 4) }
}

test for Lists {
  test "Growing a list leaves the original alone" {
    let xs = range(3)
    assert count(Lists.grow(xs)) == 4
    assert count(xs) == 3
  }
}""",
"r041": """// what this does
class Cm { fn one() -> integer { 1 } }

usecase/cm.nrv:1:1: error[E0621]: comment outside a scope: a comment lives inside the function it describes, or right after the `{` of its class
  fix: move it inside the function body, or to the first lines after the `{` of the class (or delete it: the name, the description and the types should say it)""",
"r022": """$ nerva check .
formatted: fm.nrv

before   class Fm {  fn   one()->integer{1}
          fn two() -> integer {2} }

after    class Fm {
           fn one() -> integer { 1 }

           fn two() -> integer { 2 }
         }""",
"r039": """host Api "Loads the configuration, then serves the items API over HTTP on the configured port, one request at a time" {
  fn run() -> Result<unit, text> needs ItemStore, HttpConfig, Http, ConfigSources, Config {
    Api.load()?
    MigrateItems.run()?
    http_serve(HttpConfig.port(), RouteItemRequest.run, 0)
    Ok(())
  }
}""",
"r024": """host Cli "Greets the first argument" {
  fn run() needs Console, Args {
    match get(args(), 0) {
      Some(name) => print(raw(Say.run(name))),
      None => print("usage: cli <name>"),
    }
  }
}""",
"r005": """usecase/bad.nrv:1:8: error[E0501]: usecase module `usecase.bad` cannot depend on infra module `infra.memory_todos`
  fix: declare a contract in the inner layer and bind the implementation in the composition root""",
"r032": """import std.money

usecase Pay "Adds two amounts through the money contract" {
  fn run(a: Money, b: Money) -> Result<Money, text> needs MoneyOps {
    MoneyOps.add(a, b)
  }
}""",
"r003": """infra SystemLibc satisfies Libc {
  unsafe extern "C" fn labs(n: integer) -> integer needs Native

  unsafe extern "C" fn strlen(s: text) -> integer needs Native
}""",
"r030": """$ nerva check .
moved: infra/greet2.nrv -> usecase/greet2.nrv""",
"r023": """usecase/bare.nrv:2:10: warning[W0712]: `title: text` in usecase `Bare.run` does not say what it means
  fix: declare a type for it (`type Title = text`) and use `Title`; build one with `Title(x)`, unwrap it with `raw(x)`""",
"r013": """$ nerva check . --dump=ir
{
  "bodies": "omitted",
  "ir_version": 1,
  "modules": [
    {
      "classes": [
        {
          "decl_kind": "host",""",
"r027": """infra Both satisfies Reader, Writer {
  fn read() -> text { "x" }

  fn write(s: text) -> unit { () }
}

composition App {
  bind Reader to Both
  bind Writer to Both
  start Cli
}""",
"a5": """tests/stray.nrvt:3:1: error[E0703]: tests for `Tally` belong in `tests/usecase/tally.nrvt`""",
"a7": """$ nerva test . --scope=unit
PASS tests/usecase/say.nrvt::Greets by name
1 passed, 0 failed""",
}
for s_ in S:
    if not s_["code"] and s_["id"] in EXTRA_CODE:
        s_["code"] = EXTRA_CODE[s_["id"]]

# ---- why each station helps people and agents: (humans, agents)
WHY = {
"r021": ("One canonical way means reviews skip style and read intent, and a newcomer's code looks like a maintainer's.", "Each construct has a single spelling, so an agent has one pattern to produce and nothing to choose between."),
"r004": ("A todo id and a plain number stop being interchangeable, and the mistake is reported where it is made.", "The error names both types and the position, so an agent fixes the call instead of debugging behaviour."),
"r036": ("Adding a failure kind points at every place that has to handle it.", "An exhaustive match turns \"did I handle every case?\" into a compiler answer, not a guess."),
"r010": ("Every way a call can fail is in its signature; nothing is thrown from somewhere you did not look.", "An agent reads the failures from the type and has no hidden exceptions to discover at run time."),
"r035": ("State is declared in one place, and <code>readonly</code> and <code>private</code> say who may change it.", "A fixed member order and qualified calls keep diffs small and predictable."),
"r028": ("Helpers stay out of other code's reach, so changing one is a local decision.", "A private function cannot be called from elsewhere, so editing it cannot break code the agent did not read."),
"r033": ("No closures to trace: the function a <code>map</code> calls is a name you can jump to.", "Named functions show up in <code>explain --refs</code>, so every use is found by the toolchain."),
"r001": ("A signature says what a function can touch, so you know before opening it.", "An agent sees the needed capabilities in the signature and cannot reach the outside world by accident."),
"r012": ("Tasks cannot outlive their scope, so there are no stray background tasks to hunt for.", "One concurrency shape instead of a choice between threads, async and callbacks."),
"r011": ("A list passed to a function is not changed behind your back.", "No aliasing for an agent to reason about when it edits a call site."),
"r041": ("The name, the description and the types carry the meaning; comments are for the why, inside the code.", "No stale comment above a declaration to contradict it, and the compiler says where a comment belongs."),
"r022": ("Fewer decisions means fewer style debates and a smaller gap between juniors and seniors.", "The rules are written down, including what the language refuses, so an agent does not infer them from the codebase."),
"r039": ("Search for one name to find what handles a request.", "The handler is a plain <code>Class.fn</code>, so <code>explain</code> shows its callers and tests."),
"r024": ("A command-line program reads its arguments through a capability and calls a usecase.", "<code>Args</code> has a test double (<code>FixedArgs</code>), so a CLI is tested without starting a process."),
"r005": ("A newcomer learns the layers from one rule and an error that says what to do.", "The fix is in the diagnostic, so an agent routes the dependency itself instead of asking."),
"r038": ("A usecase's description reads like a table of contents of what the system does.", "The description shows in <code>explain</code>, <code>graph</code> and <code>review</code>, so an agent learns what a usecase is for without reading its body. A product manager runs <code>nerva usecases .</code> and reads the business cases, with no code."),
"r037": ("Business rules sit in usecases and plumbing sits behind contracts, so you know where to look.", "An agent that reaches across a boundary is told exactly how to route through a contract."),
"r040": ("Swapping a database or a clock is one <code>bind</code>; nothing else changes.", "Code depends on a contract, so an agent can change an implementation without touching its callers."),
"r006": ("One place says what runs in production and what runs in a test.", "A missing bind is reported before the program runs, so the agent is told what to wire."),
"r032": ("Money, HTTP and configuration follow the same rule as your own contracts.", "One pattern everywhere (<code>needs</code>, <code>bind</code>); nothing special to learn for the standard library."),
"r025": ("Settings are read once and handed in through small contracts, and a secret prints as <code>&lt;secret&gt;</code>.", "Business logic cannot read the environment (E0606), so an agent cannot leak configuration into it."),
"r002": ("Agree on the interface first, implement later, and swap vendors without touching callers.", "A contract package is a small, readable surface to implement against, and the checker verifies the match."),
"r015": ("What you fetch is what you can read.", "Source plus a checksum means an agent can read a dependency's code, not only its docs."),
"r003": ("Unsafe code lives in one marked place, behind a contract.", "The unsafe surface is small and labelled, so an agent knows what needs a human's attention."),
"d31": ("Upgrade one part of an application at a time.", "The version is explicit in the import, so there is no guessing which version a call uses."),
"d29": ("A lock file makes builds repeatable, and a yanked version leaves new installs without breaking old ones.", "Exact, locked dependencies mean the agent works against what the build will use."),
"r017": ("The docs ship with the compiler you run, so they match it.", "An agent reads a small, versioned manual first instead of guessing the language from memory."),
"r026": ("Ask who uses a thing and what covers it, and get an answer.", "Structure questions are answered by the toolchain, so tokens go to the change, not to reading the repository."),
"r029": ("A rename changes every use or none.", "No grep and manual edits: the command refuses rather than leave a half rename."),
"r009": ("The same codes appear in CI and in the terminal.", "Stable codes and fixes in JSON let an agent branch on a code instead of parsing prose."),
"r008": ("Run the tests a change can affect first.", "An agent runs the tests that matter, and is told how complete that selection is."),
"r030": ("No formatting debates and no moving files by hand.", "The agent writes in any layout; <code>check</code> puts it in the canonical form and the right folder."),
"r023": ("Hard errors only where a rule cannot be gamed; the rest is advice.", "A recommendation carries a suggested fix an agent can apply."),
"r019": ("Two projects that need different versions work side by side on one machine, with nothing to switch by hand.", "The version is pinned in <code>nerva.toml</code>, so an agent runs the toolchain the project expects."),
"r013": ("Compilation is a sequence of named phases whose output you can print.", "<code>--dump=ir</code> shows the program as JSON a tool or an agent can read."),
"r014": ("Develop with an instant reload and ship one file.", "No build step in the edit loop, and the interpreted and built program behave the same."),
"r027": ("One class can implement several contracts, and each is still bound explicitly.", "Explicit binds leave no hidden auto-wiring for an agent to discover."),
"r007": ("Tests look like the rest of the code and sit where you would look.", "A test double is a <code>bind</code>, the same mechanism as the app, so there is no mocking library to learn."),
"a5": ("Finding the test for a file never takes a search.", "The test path follows from the code path, so an agent knows where to write or find it."),
"a10": ("A file's role is in its name.", "A table of cases is data, so an agent adds a row rather than a whole test."),
"a7": ("Fast tests and slow ones are separated without anyone maintaining a label.", "<code>--scope</code> and <code>--category</code> let an agent run only what it needs."),
"r031": ("Coverage shows which functions, branches and statements no test reached.", "Uncovered sites are listed by position, so the agent knows exactly what to test next."),
}
missing = [s_["id"] for s_ in S if s_["id"] not in WHY]
if missing:
    sys.exit("no why for: " + ", ".join(missing))
for s_ in S:
    s_["why"] = WHY[s_["id"]]

# ------------------------------------------------------------------ geometry
X0, DX, Y0, DY = 190, 40, 130, 150
W = X0 + 29 * DX + 230
H = Y0 + 5 * DY + 60
def px(c): return X0 + c * DX
def py(line): return Y0 + ROW[line] * DY

colour = {k: c for k, _n, c, _d in LINES}
name = {k: n for k, n, _c, _d in LINES}
esc = html.escape

def svg():
    o = [f'<svg class="map" viewBox="0 0 {W} {H}" role="img" aria-labelledby="map-title map-desc" xmlns="http://www.w3.org/2000/svg">',
         '<title id="map-title">Nerva line map</title>',
         '<desc id="map-desc">Six lines (Language, Architecture, Packages, Agents, Toolchain, Tests). Each station is an RFC or decision; stations shared by two lines are interchanges. Every station links to its entry in the timetable below.</desc>']
    # lines
    for k, n, c, _d in LINES:
        cols = sorted(s["col"] for s in S if k in s["lines"])
        y = py(k)
        o.append(f'<g class="line" data-line="{k}">')
        o.append(f'<path d="M {px(cols[0]) - 38} {y} H {px(cols[-1]) + 30}" stroke="{c}" stroke-width="12" stroke-linecap="round" fill="none"/>')
        o.append(f'<a href="#line-{k}" class="tag"><rect x="14" y="{y - 21}" width="132" height="42" rx="21" fill="{c}"/><text x="80" y="{y + 6}" text-anchor="middle">{esc(n)}</text></a>')
        o.append('</g>')
    # interchange connectors
    for s in S:
        if len(s["lines"]) > 1:
            ys = [py(l) for l in s["lines"]]
            o.append(f'<line class="link" x1="{px(s["col"])}" x2="{px(s["col"])}" y1="{min(ys)}" y2="{max(ys)}"/>')
    # stations + labels
    count = {}
    for s in S:
        home = s["lines"][0]
        i = count.get(home, 0); count[home] = i + 1
        above = (i % 2 == 0)
        x = px(s["col"])
        inter = len(s["lines"]) > 1
        cls = "st inter" if inter else "st"
        o.append(f'<a href="#{s["id"]}" class="{cls}" data-lines="{" ".join(s["lines"])}" aria-label="{esc(s["no"])} {esc(s["short"])}">')
        for l in s["lines"]:
            y = py(l)
            if inter:
                o.append(f'<circle cx="{x}" cy="{y}" r="11" fill="#fff" stroke="#14263f" stroke-width="4"/>')
            else:
                o.append(f'<circle cx="{x}" cy="{y}" r="8.5" fill="#fff" stroke="{colour[l]}" stroke-width="5"/>')
        ly = py(home)
        tag = s["no"].split(" · ")[0].replace("Decision ", "D")
        o.append(f'<text class="lb" transform="translate({x + 6} {ly - 20}) rotate(-38)"><tspan class="no">{esc(tag)}</tspan> {esc(s["short"])}</text>')
        o.append('</a>')
    o.append('</svg>')
    return "\n".join(o)

def stop(s):
    home = s["lines"][0]
    also = ""
    if len(s["lines"]) > 1:
        also = '<p class="also">Interchange with ' + " and ".join(f'<a href="#line-{l}">{name[l]}</a>' for l in s["lines"][1:]) + "</p>"
    code = f'<pre><code>{esc(s["code"])}</code></pre>' if s["code"] else ""
    note = f' <span class="note">{esc(s["note"])}</span>' if s["note"] else ""
    return (f'<article class="stop" id="{s["id"]}" data-line="{home}" style="--c:{colour[home]}">'
            f'<h4><span class="no">{esc(s["no"])}</span><span class="t">{esc(s["title"])}{note}</span></h4>'
            f'<p>{s["text"]}</p>{also}{code}'
            f'<div class="why2"><p><b>For people</b>{s["why"][0]}</p><p><b>For agents</b>{s["why"][1]}</p></div></article>')

ORDER = ["arch", "test", "lang", "agent", "tool", "pkg"]
INTRO = {
    "arch": ("Architecture: use cases first", "Business logic gets a name and a description and lives in <code>usecase/</code>. Plumbing sits behind contracts, and one composition decides what runs."),
    "test": ("Tests: a first-class citizen", "Tests are declarations in the language, placed where the code is, selected by what a change can reach, and checked for coverage. They are not an add-on."),
    "lang": ("Language: small, typed, explicit", "What the code is, what it can fail with and what it can touch are all visible in the source."),
    "agent": ("Agents: ask the toolchain", "Anything with a definite answer comes from the compiler's own tables, not from reading files. The model spends tokens on the work only a model can do."),
    "tool": ("Toolchain: one way to do each thing", "Formatting, placement, running and delivery are the toolchain's job, so reviews are about decisions."),
    "pkg": ("Packages: interfaces are publishable", "Most ecosystems publish code. Nerva also publishes the interface, so implementations compete behind it."),
}
def timetable():
    o = []
    for k in ORDER:
        t, d = INTRO[k]
        o.append(f'<section class="tt" id="line-{k}" style="--c:{colour[k]}"><header><span class="bar"></span><div><h3>{t}</h3><p>{d}</p></div></header>')
        stops = sorted([s for s in S if s["lines"][0] == k], key=lambda s: s["col"])
        o.append('<div class="stops">' + "\n".join(stop(s) for s in stops) + "</div></section>")
    return "\n".join(o)

legend = "".join(f'<a href="#line-{k}" data-line="{k}" style="--c:{c}"><i></i>{n}<small>{d}</small></a>' for k, n, c, d in LINES)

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
PAGE = open(os.path.join(HERE, "page.html")).read()
out = PAGE.replace("{{MAP}}", svg()).replace("{{TIMETABLE}}", timetable()).replace("{{LEGEND}}", legend).replace("{{COUNT}}", str(len(S)))
open(os.path.join(ROOT, "public-website", "index.html"), "w").write(out)
print("stations", len(S))
