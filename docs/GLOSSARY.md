# Nerva

An agent-native, natively compiled language whose compiler understands architecture, dependencies, tests and external effects.

## Language

**Task**:
A function running concurrently, started with `spawn` inside a `scope`. The scope waits for all of its tasks, so none outlives it.
_Avoid_: Thread, goroutine, async call

**Mutex**:
A lock that tasks share, held with `with lock { ... }` and released when the block ends. It guards things outside the language, such as a file.
_Avoid_: Lock and unlock calls, semaphore

**Read/write lock**:
A lock (`RwLock`) that lets many tasks read at once but only one write, held with `with read lock` or `with write lock`. Faster than a Mutex when reads far outnumber writes.
_Avoid_: Shared lock, reader-writer mutex

**Unpure**:
Said of a function (or a class) that depends on something it does not control: disk, network, clock, a database. Shown by its `needs` list; a function with no `needs` is pure.
_Avoid_: Impure, side-effecting

**Pure test**:
A test that reaches no function with `needs`. It needs no doubles, runs fast, and can run on every change. The others are unpure tests.
_Avoid_: Unit test, fast test

**Test file**:
A `.nrvt` file under `tests/`, at the path of the source file it tests (`tests/usecase/a.nrvt` for `usecase/a.nrv`), with one `test for` block holding the tests of one class or application, so tests and the code they check are never edited in the same file.
_Avoid_: Test class, spec

**Class**:
The home of every function: a named group of functions, one per file. A class that satisfies a contract provides that contract's operations. It may declare fields (see Field); it may extend one class (see Inheritance). Process-wide, cross-task memory is the `State` capability (`state_get`, `state_set`).
_Avoid_: Module (a module is a file), object, service. The formatter always orders the functions of a class: public, protected, private, alphabetical inside each group, then tests (RFC-035).

**Usecase**:
A class-shaped declaration for business logic, written `usecase Name "what it does" { ... }` in `usecase/` (RFC-038). The description and a public `run` are mandatory; it has no fields, `extends`, `satisfies` or `protected`, and is never a `bind` target. Other usecases, composition functions and tests call it; composition and `start` call only `run`.
_Avoid_: Service, interactor, command

**Pure helper**:
A plain `class` with no fields and no function with `needs`: shared pure code (a constant set, an algorithm) that usecases call. It is legal in any folder; a plain class in `usecase/`, `infra/` or `host/` with needs or fields is W0711 (RFC-038 D7).
_Avoid_: Util, manager

**Infra**:
A class-shaped declaration for plumbing that implements a contract, written `infra Name ["what it does"] satisfies Contract { ... }` in `infra/` (RFC-038). It satisfies at least one contract, has no fields, `extends` or `protected`, and may have private helpers. Callers reach it through `needs` and `bind`; calling `Name.op(...)` directly is E0505 (E0506 from another infra).
_Avoid_: Adapter, driver, repository

**Host**:
A class-shaped declaration for an entry point, written `host Name ["what it does"] { fn run() ... }` in `host/` (RFC-038). `run` is its only public function; it has no fields, `extends`, `satisfies` or `protected`. `start Name` in the composition runs `Name.run`; only `start`, composition and tests call a host (E0514), and it calls only a usecase's `run` (E0515).
_Avoid_: Controller, handler, main

**Field**:
A named, typed slot of a class (`field name: T`, optionally `= init`, `protected`/`private`, `readonly`). Mutable unless `readonly`. The constructor takes the fields without an initialiser, in order. A class with fields is also a type.
_Avoid_: property, attribute, member variable

**Inheritance**:
`class Child extends Parent`: one parent, nominal subtyping, the child inherits fields and functions. The parent's version is called as `Parent.fn(self, args)` (no `super`).
_Avoid_: subclass (say child class), mixin

**Override**:
`override fn` in a child that replaces an inherited public or protected instance function with the same signature. Mandatory (E0705); `obj.fn(x)` runs the version of the object's runtime class.

**Readonly**:
A modifier that makes a field assignable only at construction. An instance whose fields are all `readonly` can cross a task boundary.

**Instance**:
A value built by a class constructor. Instances are shared references: aliases see each other's assignments. `==` is not defined for them.
_Avoid_: object (when a record is meant)

**Protected** (visibility):
A class function marked `protected fn`. Callable from its own class, its descendants and their tests; otherwise E0609. A `private` function is never visible to a child.
_Avoid_: internal, public (as a keyword)

**Private** (visibility):
A class function marked `private fn` is callable only from its own class and from the tests of that class (`test for Class`). Every other function is public, which is the default and has no keyword. The scope is the class, not the file or module; layer rules (RFC-005) decide which modules may import each other and are separate.
_Avoid_: internal, public (as a keyword)

**Contract**:
A versioned, immutable set of typed operations and behavioral rules, with a conformance suite and no implementation code. The only way code depends on behavior it does not define.
_Avoid_: Interface, interface package, API, spec

**Standard contract**:
A `std` class that is a contract (`HttpReply`, `ConfigSources`) with a default `infra` the toolchain binds unless the composition or a test binds another (RFC-040). Nothing calls the default directly (E0505).

**Capability**:
A contract from the standard environment that reaches outside the program (clock, filesystem, network, console). Not a separate mechanism from contracts.
_Avoid_: Permission, effect handler, service

**Need**:
A contract a function declares it uses, written `needs X`. Capabilities and application contracts (such as an invoice repository) are needed the same way. Written after a class header, `needs A, B` gives every function of the class those contracts (RFC-040); a capability is declared per function (E0620). On a contract operation it is a ceiling for implementations, not an obligation for callers.
_Avoid_: Requirement, dependency (for functions), injection

**Effectful function**:
A function that declares at least one need; a pure function has none and cannot call one that does.
_Avoid_: Impure function, side-effecting function

**Binding**:
The choice of an implementation for a contract, made in an application or in a test.
_Avoid_: Registration, wiring, mock

**Implementation**:
A package that declares which contract versions it satisfies and passes their conformance suites.
_Avoid_: Provider, driver, adapter

**Conformance suite**:
The executable behavioral tests that ship with a contract version and decide whether an implementation satisfies it.
_Avoid_: Test kit, TCK

**Architecture profile**:
A declarative, publishable set of layer and dependency rules; one per application, fully enforced. Onion is the default.
_Avoid_: Layering config, lint rules

**Contract registry / Implementation registry**:
The two registries: one holds contracts only, the other holds implementations verified against them.
_Avoid_: Package index, single registry

**Domain layer** (`domain/`):
The innermost layer (RFC-049): the types, enums, records, contracts (the ports an infra implements) and pure plain classes the usecases speak in. It imports `domain` only. A type, record, contract or plain class in `usecase/` is E0520.
_Avoid_: Model layer, core

**Business layer** (`usecase/`):
The layer of usecases, and only usecases (RFC-049). It imports `domain` and `usecase`. The old `application/` folder is error E0614 (RFC-038 D2).
_Avoid_: Application layer, service layer

**Domain type**:
A nominal type for a business concept (CustomerId, Price), distinct from the primitive it wraps.
_Avoid_: Value object, newtype, alias

**Composition root**:
The one place, outside the architecture layers, where implementations are bound to contracts for an application, written `composition Name { bind ... start ... }` (`application Name {` is a parse error).
_Avoid_: Container, registry, wiring module

**Test dependency graph**:
The compiler's graph of symbols, contracts, implementations, bindings and tests, used to select the tests a change can affect.
_Avoid_: Coverage map

**Confidence**:
How complete an impact analysis is: complete, conservative or incomplete. Incomplete widens the test scope.
_Avoid_: Accuracy

**Complexity budget**:
The threshold a structural metric may reach before the compiler reports it; advisory unless promoted by experiment.
_Avoid_: Complexity limit, lint rule

**Recommendation**:
A diagnostic level below warning: valid code the compiler suggests improving.
_Avoid_: Hint, suggestion

**Solution**:
One capability (a database layer, an HTTP shell, a sign-in) published for apps to adopt, several per app. It brings files, a merged slice of the composition (`import`, `bind`, `start`) and guidance, and leaves slots for the app's own classes.
_Avoid_: Blueprint (a plan; a solution ships working code), bundle (the `nerva build` executable), template, starter project, whole-system architecture

**Adopt**:
To copy a solution's files into an app once (`nerva new --from`, `nerva solution add`) and record it in `[solutions]` and `nerva.lock`. After that the files are the app's.
_Avoid_: Install, scaffold

**Slot id**:
`<solution>.<snake_case class>`, what `fills` names (`fills site.site_pages`). A bare id is E0626.

**Pick**:
The app's choice when two solutions provide one contract: `[bind] Contract = "<name>"` in `nerva.toml`. Without it E0638.

## Compiler

**Compiler conformance suite**:
Language-neutral data files (source, expected diagnostics, expected test results) that every Nerva compiler must pass. Not the same as a contract's conformance suite.
_Avoid_: Compiler tests, spec tests

**Seed compiler**:
The pinned Rust compiler kept in the repo after bootstrap, used to build new Nerva compilers.
_Avoid_: Stage-0 compiler, legacy compiler

**Bootstrap**:
The milestone where a compiler written in Nerva passes the compiler conformance suite, run by the seed compiler's interpreter.
_Avoid_: Self-hosting (until it compiles itself natively)

**Toolchain**:
One installed `nerva` binary of an exact version, kept under `~/.nerva/toolchains/<version>/` (RFC-019).

**Launcher**:
The `nerva` binary in its role of finding the toolchain a project pins, installing it when missing and running it instead of itself.

**Pin**:
`[project] nerva = "N.N.N"` in `nerva.toml`: the exact toolchain version a project runs with.

**Instance**:
One installed version of a package, `owner.name@version`, in `.nerva/deps/<owner>.<name>@<version>/`; a project may hold several of the same package (RFC-015).

**Dependency scope**:
The instances a file may import: the app's roots, or for a package instance the dependencies it declares in `nerva.lock`.

**Versioned import**:
`import <module> from <owner.name> version "<req>" as <alias>`: selects one instance in scope; used as `<alias>.<Name>`.

**Program arguments (argv)**:
The texts after `--` in `nerva run <dir> -- a b`, or after the program name of a built binary; read with `args()`, which needs `Args` (RFC-024, RFC-027).
_Avoid_: Command-line flags (an option is just an argument the program parses)

**Exit status**:
The integer `main` returns, bare or inside `Ok`, becomes the process exit code; `Err` and runtime errors exit 1. There is no `exit` function (RFC-024).
_Avoid_: Return code, errno

**Multicall program**:
One executable that holds several tools and picks one by its first argument, like `coreutils <utility>`.
_Avoid_: Busybox-style, symlink dispatch

**Application config**:
The one read-only set of typed values the app runs on, loaded and validated once at startup by `config_load` from any mix of sources, then read with `config_text`, `config_integer`, `config_bool` and `config_secret` behind the `Config` capability (RFC-025).
_Avoid_: Settings object, environment, global config

**Config source**:
A function that returns `KEY=value` lines for `config_load`, such as `ConfigSources.from_env()`, `ConfigSources.from_file(path)` or an app function that asks a service; a later source wins over an earlier one (RFC-025).
_Avoid_: Config provider, loader

**Config contract**:
A narrow contract such as `DbConfig` that gives one consumer the values it needs, implemented over `config_*` in infrastructure and bound in the `composition`, so consumers never touch `Env` (RFC-025).
_Avoid_: Config class, settings interface

**Secret**:
The type of a config value that must not leak: it shows as `<secret>`, is not text, and only `reveal` turns it into text (RFC-025).
_Avoid_: Password type, sensitive string

**Test id**:
`<file>::<name>` of a test (rows end in `[row N]`); `nerva test --test=<id>`, `--affected` and the results use it (RFC-026).
_Avoid_: Test name (names repeat across files), test key

**Error kind**:
The class of a runtime error or failed test: `assertion`, `overflow`, `no_match`, `stack_overflow`, `config`, `capability`, `io`, `task` or `internal`; printed as `runtime error[<kind>]` and `failure.kind` (RFC-026).
_Avoid_: Error code (codes are diagnostics, E0xxx), exception type

**Origin trail**:
Where an `Err` was created and the `?` it passed through, printed when a test fails on that `Err` or `main` returns it; out of band, so `Err` values do not change (RFC-026).
_Avoid_: Stack trace (that is `raised in`, for runtime errors), backtrace

**Assertion message**:
The plain string after an assertion, `assert x == 1 "why"`, shown when it fails (RFC-026).
_Avoid_: Failure text, assert description

**Explain**:
`nerva explain <path> <Class.fn|Class>`: location, signature, needs, callers, callees, covering tests and the command to run after a change (RFC-026).
_Avoid_: Inspect (that shows declarations only), describe

**Watch mode**:
`nerva check --watch`: re-runs the check when a source changes and prints one report per run, one JSON line each with `--format=json` (RFC-026).
_Avoid_: Daemon, language server

**Dispatch group**:
A class (`Simple`, `Readers`, `Filters`, `Files`, `Text`, `Tools`) with one `match` arm per utility name, listed in `Registry.group`; it exists because the cyclomatic cap forbids one big `match` (RFC-027).
_Avoid_: Module, plugin

**Multi-contract class**:
`class X satisfies A, B`: one class implementing several contracts, checked against each; binds stay explicit (`bind A to X`, `bind B to X`) and a repeat in the list is E0608 (RFC-027).
_Avoid_: Mixin, auto-binding

**Capability bind**:
`bind Console to X` in a `composition`: forbidden (E0607), because capabilities come from the host and doubles exist only in tests (RFC-006, RFC-027).
_Avoid_: Provider override

**Reference table**:
What the checker records while it resolves names: every use of a symbol with the exact position of the name token. `nerva explain <path> <symbol> --refs` prints it and `nerva rename` edits from it; nothing searches or lexes text to find references (RFC-029).
_Avoid_: Find usages by grep

**Rename**:
`nerva rename <path> <symbol> <new>`: edits every recorded use, re-checks the project in memory, writes only if it passes; otherwise a refusal (E1101 to E1104) and nothing written (RFC-029).
_Avoid_: Search and replace

**Test coverage**:
The share of functions, branches (`match` arms, `if` sides) and statements of your own files that the tests that ran executed. `nerva test <path> --coverage[=N]` reports it and fails under N percent; it exists only in `nerva test`, never in `nerva run` or a built binary (RFC-031).
_Avoid_: Covering tests (that is the declared and reaching tests of one symbol)

**Covering tests**:
In `nerva explain`, the tests that are both declared for a symbol (named by `test fn`, or class-level) and reaching it (the static call graph); `declared` and `reaching` are different questions and neither contains the other (RFC-026).
_Avoid_: Coverage (that is a measurement of executed lines)
