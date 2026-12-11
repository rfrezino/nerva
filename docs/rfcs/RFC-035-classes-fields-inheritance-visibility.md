# RFC-035: Classes with fields, single inheritance and three member visibilities

## Status
Accepted (owner, 2026-12-11), including: instances are references, no marker on functions that assign, E0712 for mutable instances across tasks, leaking cycles, and instances not outliving their holder. Phase 1 (`protected`, canonical order) and phase 2 (mutable fields, `readonly`, instance functions) are built; phase 3 (inheritance, `override`, rename families) is built too.  Requested by the project owner. It reverses recorded decisions (see Supersedes). Code in this RFC is illustrative until each phase is built.

Owner decisions of 2026-12-10, applied below: Q1 there is no `public` keyword (no keyword means public); Q3 `protected` ships in phase 1; Q7 reversed: fields are mutable by default and a `readonly` modifier makes one immutable.

## Summary
Today a class is a named group of static functions: no fields, no instances, no `self`, calls always qualified `Class.fn`, and `lower` flattens it into free functions named `Class.fn`. This RFC changes three things, in three phases that each ship alone:

1. **Visibility and order.** A third visibility, `protected`, beside the default public and `private`. The formatter always reorders the functions of a class: public, then protected, then private, alphabetical inside each group. Every tool that writes source (`format`, `check`, `build`, `rename`, later `move`) produces that order.
2. **Fields.** A class may declare fields. They are mutable unless marked `readonly`. A class with fields is also a type of the same name; its instances are shared references (aliasing is visible), built with an implicit positional constructor, and fields are changed with the statement `obj.field = e`. Functions that take `self` are called `obj.fn(args)`.
3. **Inheritance.** `class Child extends Parent`: single inheritance, mandatory `override`, no `super` keyword (the parent's version is called as `Parent.fn(self, args)`), nominal subtyping.

Run time behaviour changes only in phase 3 (dispatch on an instance's class) and phase 2 (instances). `nerva run` and a built binary must behave identically in every phase (RFC-000 decision 27).

## Owner requirements
(a) classes can have fields; (b) classes can inherit from a parent; (c) `public` (default): usable by anyone, overridable; `protected`: overridable by child classes, not visible to code that merely uses the class; `private`: usable only inside its own class, cannot be overridden; (d) the formatter always reorders the functions of a class, and the refactor tooling always produces that order; (e) no `public` keyword; fields are mutable by default with a `readonly` modifier to make one immutable (composes with visibility: `protected readonly field x`).

## Supersedes
| Earlier text | Effect |
|---|---|
| RFC-000 decision 21, "no inheritance" clause | Reversed in phase 3. "Every function lives in a class", "one class per file (advisory)" and `class X satisfies C` stay. |
| RFC-000 decision 38, "no `protected`" | Reversed in phase 1. "No `public` keyword" and "no `private` class or type" stay (see D3). |
| ADR 0003 "Consequences": "classes have no fields yet", "No inheritance, no methods with `self`, no unqualified sibling calls" and "Inheritance: rejected" | Fields and methods with `self` reversed in phase 2, inheritance in phase 3. "No unqualified sibling calls" stays: calls remain `Class.fn(...)` or `obj.fn(...)`. Needs a new ADR 0009 recording the reversal. |
| RFC-028 Alternatives, "`protected`... Nerva has no inheritance... rejected" | Reversed. RFC-028 Design (`private`, E0609, E0610) stays and is extended to `protected`. |
| RFC-028 "Satisfying classes... `private` there is E0610" | Extended: `protected` is also E0610 there. |
| RFC-030 Design, "Layout only is changed" and `nerva-fmt/src/lib.rs:2` "declarations are never reordered" | Reversed for the functions of a class (phase 1). Nothing else is reordered. `shape` in `nerva-fmt` compares class members through the same ordering function (D9). RFC-021 and RFC-023 contain no "never reorders" sentence (RFC-030's header cites them as ancestors); each gets a one-line "see RFC-035" note, the reversal itself is recorded in RFC-030 and the `lib.rs` header. |
| RFC-004 line 12, "Immutable by default; mutation is explicit in the binding and the signature" | Amended in phase 2: `let` bindings, records, lists and every parameter stay immutable. Mutation exists only as a field of a class instance, explicit in the declaration (no `readonly`) and at each site (`obj.f = e`). It is not marked in the signature (D2.5). |
| RFC-011 (memory model, outline) | Partly answered, not finished: records, lists and scalars keep value semantics; class instances are reference-counted shared handles that never cross a task boundary (D2.3, D2.6). Ownership, moves and borrows stay open. |
| ADR 0002 | Unchanged: instances never carry capabilities, `needs` stays on functions, `bind` selects classes with no fields (D8). A note in ADR 0009 states the interaction. |
| RFC-029 Acceptance, "rename then rename back is byte-identical" | Holds only from a canonical starting file, because rename re-sorts. States as such. |
| `docs/GLOSSARY.md` Class ("no inheritance and no fields") and Private (`_Avoid_: Protected`) | Rewritten in the phase that changes each (Protected in phase 1). |
| `ClassDecl` doc comment `shortcut: no fields yet` in `nerva-parser/src/ast.rs` | Removed in phase 2. |
| RFC-025 lines 12 and 39 (Config class with fields "needs class fields and inheritance") | Not reverted: the `Config` capability design stands. The rejection reason ("no object model") no longer holds from phase 2. |

RFC-022 principle 5 (deliberate simplicity) and rejected feature 14 ("features added only because other languages have them") apply to this RFC. The justification recorded here is the owner's request plus one agent-facing reason: today the only way to keep typed data with its behaviour is a record plus a class of static functions with the record passed everywhere, and the only runtime memory is the untyped key/value `State` capability. Whether inheritance earns its place for agents is not measured; Q11 asks for that measurement after phase 2 (advisory: the owner requested the feature).

## Design

### D1. A class with fields is a reference type
`field name: type` lines in the class body declare fields. A class with fields is also a type of the same name. It reuses the record machinery for names and types (`checker/record.rs`, the reference kind `field:Class.f`, one namespace so E0103 covers a class name used twice) but **not** the record value: an instance is a shared handle (D2.3), `Value::Obj`, because `Value::Rec` is deep-cloned and mutation through a clone would be invisible to the other holders.

Rejected: reusing `Value::Rec` (copy semantics make `self.x = e` a silent no-op for every alias, and deep clones make instances expensive); a `State`-backed field (untyped, global, not per instance).

### D2. Fields are mutable unless `readonly`; construction is positional
Owner decision (Q7 reversed). The modifier name was chosen from a survey: TypeScript and C# `readonly` (field modifier, default mutable), Kotlin/Scala `val`/`var` and Swift `let`/`var` (a keyword at every declaration), Java `final`, Rust `mut` (default immutable, the reverse default). With the default mutable, the marker goes on the immutable case, so `readonly`. It is contextual (not reserved), valid only before `field`.

- Declaration: `[protected|private] [readonly] field name: type [= init]`. `protected readonly field x: integer`, `readonly field id: text`, `field count: integer = 0`.
- Constructor: implicit and positional, like a record: `Counter(2)`, one argument per field **without an initialiser**, in declaration order. A child's constructor takes the parent's parameters first (D6).
- **Initialisers** (`= expr`): the expression is evaluated at every construction, in declaration order. It may call static functions and use constants; it cannot see `self`, constructor parameters or other fields (E0707). A field with an initialiser is not a constructor parameter. With `readonly` it is a per-instance constant. Reason: with mutation, internal state (counters, caches) is the common case and should not be part of the public constructor.
- No constructor body. Validation goes in a static factory by convention: `fn make(...) -> Result<Counter, text>`. A class with at least one `private` or `protected` field **without an initialiser** has a constructor callable only inside the class (and, from phase 3, its descendants): E0709. A private field with an initialiser needs no private constructor.
- Fields are never reordered by the formatter: declaration order is constructor order. Fields print first, above the functions.
- Field visibility uses the same words and the same E0609: `field x` is public (readable and, unless `readonly`, assignable anywhere), `protected field` inside the class and its descendants, `private field` inside the class only. A field is never overridable; a child may not redeclare an inherited field name (E0707).
- Fields cannot hold capabilities, locks or tasks (E0707): capabilities stay in `needs` on functions (ADR 0002), so test doubles and `bind` keep working untouched.
- There is no copy-with syntax (Q9); a copy is an explicit constructor call.

### D2.1 Assignment: the statement `obj.field = e`
- The only assignment form is a statement whose target is a field path ending in one assigned field: `self.total = self.total + n`, `acc.count = 0`, `self.child.name = "x"` (intermediate segments are ordinary reads of references). The value of an assignment is not an expression: it is a statement and has no value.
- Bare `x = e` is **not** added. `let` stays an immutable binding, there is no `var`, no `mut` local, no `+=` (a later, additive follow-up). One mutation surface (fields) keeps the rules small and the checker's job local. A bare `x = e` is a parse-level E0711 with the fix "`let` makes a new binding; to change state assign a field of an object".
- Allowed wherever the field is visible: in the class, in a `test for` of it, from outside for a public non-`readonly` field. Not an expression, so not inside a lambda (there are none) or a condition.
- Records stay immutable values: `p.x = 1` on a record is E0711 with "use a class, or build a new record".

### D2.2 Checker rules
In order: (1) the target is `<expr>.<field>` whose receiver is a class instance, else E0711; (2) the field is visible at the site, else E0609 (as for reads, with the visibility named); (3) the field is not `readonly`, else E0710 with the fix "remove `readonly` from the field, or build a new instance"; (4) the value's type fits the field type (the existing type-mismatch diagnostic); (5) `readonly` is allowed on fields only (E0001 elsewhere). Assignment to an inherited field follows the same rules by the field's declared visibility (phase 3: a protected field is assignable by descendants).

### D2.3 Identity and aliasing
Instances have **reference identity**; records, lists and scalars keep value semantics.
- `let b = a` makes `b` another name for the same instance; `b.x = 1` is seen through `a`. Passing an instance to a function and returning it share it, so a callee that assigns a field is visible to the caller. Storing an instance in a list, option, result or record stores the handle. A copy never sees "its own" later change because there are no implicit copies: a copy is `Counter(a.step)` written out.
- A record is still a value but its fields may hold instances: the record is copied, the handles inside are shared (shallow immutability).
- `==` on class instances is rejected with the existing operand-type diagnostic and the fix "compare fields, or add an `equals` function"; neither identity nor structural equality is guessed. (Both can be added later without breaking code that compiles.)
- Printing, `to text` and JSON show a snapshot of the fields, with a depth limit so that cycles (`a.next = a`) cannot hang.
- No cycle collector: reference-counted handles in a cycle are never freed. Accepted for programs that are short-lived or whose graphs are acyclic; documented in `docs/agent` and here as a known limit (revisit if a long-running service shows it).

### D2.4 Value representation and the interpreter
`Value::Obj(Arc<ObjData>)` with `ObjData { class: String, fields: Mutex<Vec<Value>> }`: slots in declaration order (the field-name to slot table lives once per class in the interpreter, not per object). A `Mutex` keeps `Value: Send + Sync`, which spawned threads require of any `Value`, even though instances never cross tasks (D2.6). Read locks, clones the slot (cheap: `List` and `Obj` are `Arc`) and unlocks; assignment locks and replaces. `PartialEq` on `Obj` is pointer equality (like `Lock`), only reachable through the checker's `==` rule above. `Value::Rec`, its `Clone` and structural equality are unchanged. The built binary carries the same interpreter, so `nerva run` and a binary behave identically.

### D2.5 A function that assigns is not marked
Options: (a) no marker; (b) `mut self` on the receiver; (c) a function-level marker. Recommended: (a). A receiver marker only covers `self`, not `acc.count = 0` on a parameter, and a function-level marker must be transitive (every caller of a mutating function would be marked), which is exactly the noise `needs` was designed to avoid for effects. The agent need is met by tooling: the reference table records each assignment as kind `assign` on `field:Class.f` (reads stay `field`), and `explain`/`inspect` list for each function the fields it assigns directly (`assigns`); `nerva graph` gives the call edges for the transitive view. The test purity category (ADR 0005) is unaffected: instances only exist inside a call tree, there is no module-level mutable value, so mutation cannot leak between tests (verified in phase 2).

### D2.6 Tasks, locks and `State`
- A value whose type is, or contains (through fields, `List`, `Option`, `Result`, records), a class that has any non-`readonly` field may not be passed to `spawn` or returned from a task: E0712 with the fix "pass the plain values, or keep shared state in a `State` capability or behind a lock". A class whose fields are all `readonly` and hold only such values is shareable. This keeps task code free of data races without new syntax; mutable objects are task-local.
- `State` stays the only process-wide, cross-task, mutable memory (untyped key/value). Fields are typed, per-instance, task-local mutable memory. Q10 is reversed accordingly: "mutable instance state" is now in scope, "mutable global state" is not (no module-level instances exist).
- `with lock { }` and `mutex()` are unchanged.
- **Decision (owner, 2026-12-11): instances do not outlive their holder.** `State` holds text only and cannot store an instance; a long-running handler keeps field values in `State` or a store and rebuilds the instance per call. Typed instance slots in `State`, or an instance-registry capability, are deferred until a real program shows the cost (found by the nerva-loop r11 round on a class-based server).

### D2.7 Contracts, `satisfies`, test doubles
A class that satisfies a contract still has no fields (E0707) because `bind Contract to Impl` names a class, not an instance (D8, ADR 0002); the standard doubles (`MemState`, `MemHttp`, `MemFs`, `MemNet`) are field-less and unchanged. Mutable fields let a program write a plain in-memory fake and pass it as an argument, but a fake that stands in for a capability still goes through `bind`. Instance-valued bindings remain a separate RFC.

### D3. Three visibilities and their rules
| | callable from | seen by users of the class | overridable by a child |
|---|---|---|---|
| public (no keyword) | anywhere the module is importable | yes | yes |
| `protected` | the class, its descendants, and `test for` of those | no (E0609 outside) | yes |
| `private` | the class and `test for` of that class | no (E0609 outside) | no |

- No `public` keyword (owner decision). `public fn` and `public field` stay E0001 ("public is the default; write nothing"). "Public can be used and overridden" is semantics, not a keyword.
- Modifier order: `protected override fn f`, `private fn f`, `override fn f`, `protected readonly field x`, `private field x`. `private` and `protected` never combine with each other (E0001 parse error). Visibility is one three-valued attribute in the AST (`Public` default, `Protected`, `Private`), replacing the `private` boolean.
- Until phase 3 there are no descendants, so `protected` behaves exactly like `private` (own class and its `test for`). The docs say so in one line ("protected is the same as private until a class has a child").
- A protected or private name used from outside is E0609, not "unknown function": the message names the visibility and the fix (same code as RFC-028, so existing agent handling keeps working).
- `private` in a parent is invisible to a child: a child may declare a function with the same name; it is a new, unrelated function, and `Parent.f` calls inside `Parent` still reach the parent's.
- `test for Child` sees: `Child`'s private and protected members, and protected members inherited from ancestors. It does not see an ancestor's private members.
- A class that satisfies a contract: `protected` is E0610 as `private` is (every function there is a contract operation, so public).
- `explain` and `inspect` already tag private functions. They gain `"visibility": "protected"` and a `protected ` text tag. The surface "seen by users" is the public set; agents editing the class need the full list, so nothing is hidden from tooling (Q2).

### D4. Single inheritance, keyword `extends`
`class Child extends Parent satisfies C { ... }` (extends before satisfies). One parent only. Rejected: multiple inheritance (diamond rules, ambiguous `override`, name clashes; a class already conforms to several contracts with `satisfies A, B`, RFC-027); `inherits`/`:` spellings (`extends` is what agents already know from Java and TypeScript, ADR 0003 consequence on training data).

- The parent must be imported like any class (E0101); `extends` is a dependency edge for layer rules (RFC-005): a domain class cannot extend an infrastructure class.
- A cycle, an unknown parent, a parent that is a contract or a record, or a second `extends` is E0704.
- A class that satisfies a contract has no fields and is final (D8).
- No `abstract` or `final` keywords. Contracts are the abstraction mechanism, so an "abstract" class is a contract plus a base class.
- Subtyping is nominal: a `Child` value is accepted where `Parent` is expected, including in `List<Parent>`, `Option<Parent>` and `Result<Parent, E>` (safe because lists, options and results are immutable containers; a field keeps its declared type, so assigning a `Child` to a `Parent`-typed field is accepted and reading it gives `Parent`). This is the first subtype relation in the checker (`ty.rs`, `want`/`join`).

### D5. Instance functions, `self`, and calling the parent
- A function whose first parameter is `self` (no annotation; its type is the class) is an instance function. Any other function is static, called `Class.fn(x)` exactly as today, so no existing class changes meaning.
- Instance functions are called `obj.fn(args)`. They can also be called `Class.fn(obj, args)`, which does not dispatch dynamically: it runs exactly `Class`'s version (or the nearest inherited one).
- No `super` keyword. The parent's version is `Parent.fn(self, args)`. This keeps the rule "calls are always qualified" (ADR 0003) and needs no new keyword or token.
- A static function may be inherited (`Child.make(...)` resolves to `Parent.make` when `Child` does not define it) but has no dynamic dispatch and may not be overridden: `override` on a function without `self` is E0706.

### D6. Override
- `override` is mandatory when a function replaces an inherited public or protected function (E0705, fix "add `override`"), and an error when nothing is replaced or the parent's one is private (E0706). Explicit beats implicit (RFC-022 principle 11) and the compiler can tell an agent that a parent rename silently stopped overriding.
- The override keeps the exact parameter types, return type and visibility (no widening or narrowing; E0706). It may declare fewer `needs` than the parent, never more (callers only provided the parent's).
- No constructor chaining is needed (D2): a child's constructor is the parent's fields followed by its own. A child does not inherit `satisfies`: classes that satisfy contracts are final (D8).

### D7. Name resolution
- `Class.fn` and `obj.fn` resolve at compile time to the nearest definition up the `extends` chain. The checker records the declaration it resolved to, so `explain --refs` and `rename` use the root declaration (`fn:Parent.fn`) for every call that can reach an override.
- A bare dotted path is resolved first as a local variable (method call), otherwise as `[alias.]Class.fn`. A local that shadows a class name is ambiguous and is rejected (E0102 extended with a fix to rename the local). Q8 covers the parse shape.

### D8. Contracts and capabilities
- `bind Contract to Impl` selects an implementation **class** with no instance, so a class that satisfies a contract has no fields (E0707) and is final (E0704). Instance-valued bindings (a bound object with configuration) are a different, larger RFC (ADR 0002 principle: one mechanism).
- Instances never carry capabilities. `needs` stays on each function, `bind` in tests stays as is, and `needs` of an overriding function may only shrink (D6). Mutable fields do not change this (D2.7).
- RFC-032 `satisfies` for standard capabilities (`MemState`, `MemHttp`, ...) is unaffected: those classes have no fields.
- `State` stays the only process-wide mutable memory; fields add typed, per-instance, task-local mutable memory (D2.6).

### D9. The formatter order
Applies to every class, in every phase:
1. Fields (phase 2), declaration order, unchanged.
2. Functions: public, then protected, then private; inside each group alphabetical by name (byte order of the name; names are unique in a class, so the order is total).
3. Test members in a class (E0702, still parsed) after all functions, source order.

Comments travel with their function: the comments on lines between the end of the previous member (or the `{` of the class) and the function's own line, plus comments inside the function, plus a same-line trailing comment after its signature or closing brace. A comment before the first member is attached to that member and moves with it (there is no "detached" comment; blank lines are not tracked). Comments after the last member and before `}` stay at the end of the class. This needs the lexer's `Comment` to report whether it trails code on its line (`trailing: bool`), and the printer to attach comments by line range instead of the current first-in-first-out queue (`nerva-fmt/src/printer/comments.rs`).

There is exactly one ordering implementation, a function in `nerva-fmt` (`class_member_order`). The printer calls it, and `shape()` (AST equality used by `nerva-fmt` tests and `tests/roundtrip.rs`) applies it to the class members before comparing, so "formatting preserved the program" still holds and the two can never disagree. Blank lines are not tracked: canonical output has one blank line between members and none between a comment block and its function, so a function always travels with its comments and its spacing.

Formatter writers: `nerva format` (removed by RFC-038 D8), the autoformat in `check` and `build` (`nerva-cli/src/load.rs`), `commands/rename.rs` (reformats every edited file after the edits), `nerva new` templates (`commands/new.rs`) and, when it exists, the placement in `check` (RFC-038 D8, which replaces `nerva move`). Rule: no command writes `.nrv` text that has not been through `nerva_fmt::format`; refactor tooling reuses the formatter and never has its own ordering. A test per writer asserts that its output is canonical.

### D10. Diagnostics (codes provisional; E0704 to E0709 were unused when this was written)
| Code | Phase | Meaning | Fix hint |
|---|---|---|---|
| E0609 (existing) | 1 | `protected` or `private` function (phase 2: field read or assignment) used outside its allowed scope | make it public, or use it from `C` or its descendants |
| E0610 (existing) | 1 | `protected` in a class that satisfies a contract | remove `protected`; move helpers to a plain class |
| E0707 | 2 | field error: duplicate field or function name, redeclared inherited field, field on a satisfying class, forbidden field type, bad initialiser (uses `self` or another field) | rename, or remove |
| E0708 | 2 | wrong constructor arity or type | the field list |
| E0709 | 2 | constructor of a class with a private or protected field without an initialiser called outside the class | call the class's factory function |
| E0710 | 2 | assignment to a `readonly` field | remove `readonly`, or build a new instance |
| E0711 | 2 | assignment target is not a field of a class instance (bare local, record field, list element, call result) or `readonly` on a non-field | assign a field of a class instance; `let` makes a new binding |
| E0712 | 2 | a value that contains a mutable class instance is passed to `spawn` or returned from a task | pass plain values, or use `State` or a lock |
| E0704 | 3 | `extends`: unknown parent, cycle, parent is not a class, second parent, parent satisfies a contract | remove `extends` |
| E0705 | 3 | function replaces an inherited function without `override` | add `override` |
| E0706 | 3 | `override` with nothing to override, on a static or private parent function, or with a different signature or visibility | remove `override` or match the parent signature |
Warnings (not hard errors; decision 8): a protected function never overridden or called by a descendant (unused-visibility lint), no code assigned (W0711 is the plain-class warning of RFC-038); deferred as a follow-up like the unused-private lint.

### D11. Interpreter, binary and cost
- Static functions and `Class.fn(...)` calls: unchanged path (one hash lookup on the qualified name in `Interp.fns`).
- Instances: phase 2 adds `Value::Obj(Arc<ObjData>)` (D2.4); records are unchanged. Field read is the existing `ExprKind::Field` (resolved through the class table for an `Obj`); assignment is a new statement.
- Phase 3 dispatch: `obj.fn(args)` where `fn` has an override below the static type looks up `(runtime class, fn)` in a table built once at load from the `extends` chains (`HashMap<(String, String), &FnDecl>`; the receiver is a `Value::Obj`, which carries its class), one extra hash lookup per instance call; instance calls with no override beneath are resolved at check time and cost the same as today. The tail-call trampoline in `interp/call.rs` is unchanged because dispatch only picks which `FnDecl` runs.
- `lower` does not clone inherited functions into children (it would duplicate positions, graph nodes, coverage and reference sites). The program carries a `class -> parent` map next to the flattened `Class.fn` items.
- The built binary is the runtime plus the checked sources, so it carries the same table; every phase's acceptance test runs both modes.

### D12. Phases
Each phase is shippable alone, updates `docs/agent/*.md` in the same change (CLAUDE.md rule), bumps `AST_VERSION` if the AST changes, and leaves every existing example unchanged in behaviour.

**Phase 1: `protected` and the ordering rule (no fields, no inheritance).** (Being built first; plan `2026-12-10-class-model-phase-1-protected-and-order.md`.)
- Parser: `protected` before `fn`/`unsafe`, contextual like `private`; `FnDecl.visibility: Visibility` (`Public` default, skipped in JSON) replaces `FnDecl.private: bool`; AST_VERSION 10 to 11.
- Checker: `Sig.visibility`; `private_check` (`checker/call.rs`) and `checker/app.rs` handle both non-public values. With no inheritance, protected means exactly what private means (own class and its `test for`), and the docs say so (decided by the owner: it ships now, Q3).
- `structure.rs`: E0610 for `protected` in a satisfying class.
- Graph/explain/inspect: `visibility: "protected"`; `nerva graph` gains an optional `protected` array like `private` (RFC-028).
- Formatter: D9. Lexer comment flag. Update `nerva-fmt/src/tests.rs`, the conformance `formatting/*` cases, `examples/`, `packages/`, `services/` and `docs/agent` examples (one `nerva format` pass).
- Tools: `rename` already reformats edited files; add canonical-output tests for `rename`, `new`, `check` and `build` autoformat and `format`.
- Docs: `syntax.md` (visibility and ordering in a few lines), `errors.md`; GLOSSARY Class/Private/Protected; RFC-021, RFC-023, RFC-028, RFC-030 notes; RFC-029 note.
- Acceptance: formatting is idempotent; `shape` equality holds; rename then rename back is byte-identical from a canonical file; `nerva run` and a built binary agree on a program using all three visibilities.

**Phase 2: mutable fields, constructor, assignment, instance functions (no inheritance).**
- Parser: `field` members with `readonly` and an optional initialiser, `self` first parameter, the assignment statement (`StmtKind::Assign { target, value }`: an expression statement followed by `=`, accepted only when the expression is a field path), method-call expression (Q8); `Member::Field`; AST_VERSION 11 to 12. `FieldDecl.visibility` reuses the phase 1 `Visibility`.
- Checker: class-as-type (shared with records), constructor arity/type, field visibility, assignment rules D2.2, task-boundary rule D2.6, instance call resolution, `==` rule D2.3, E0707 to E0712; satisfying classes may not declare fields.
- Interpreter: `Value::Obj`, constructor, field read/assign, depth-limited printing; method call calls `Class.fn` with the receiver first.
- Tooling: reference kinds `field:Class.f` (reads) and `assign`; `explain` lists fields and per-function `assigns`; formatter prints fields first in declaration order.
- Docs: `syntax.md`/`types.md` section, `core.md` one line; ADR 0009; budgets below.
- Acceptance: conformance for construct/read/assign/alias/readonly/initialiser/private constructor/task boundary; a class passed through `List`, `Option`, `Result` and a record; both modes identical.

**Phase 3: inheritance and override.** Requested by the owner, so it is built after phase 2; the Q11 measurement runs after phase 2 as advice on scope, not as a blocker.
- Parser: `extends`, `override`; AST_VERSION 12 to 13.
- Checker: `extends` resolution and cycle check, member resolution through the chain, override rules, subtyping in `ty.rs`, protected visibility for descendants and their `test for`, layer edge for `extends`.
- Interpreter: class-to-parent map and the dispatch table.
- Tooling: `explain --refs` kinds `extends` and `override`; `rename` acts on the root declaration and its whole override family, and refuses to rename an override alone (E1104 with the root named); `nerva graph` gains `class:` nodes and `extends`/`overrides` edges; `nerva impact` follows `overrides` edges so changing `Child.f` selects tests that call `Parent.f`.
- Acceptance: override with and without the marker, parent call, protected hidden from users but visible to the child and its test, final satisfying class, both modes identical, rename of a root function renames overrides.

### Reference graph, rename and shared visitor
- `nerva-parser/src/visit.rs` hooks are `func`, `stmt`, `expr`, `branch`, `arm` over function bodies; phase 1 adds no hook. Phase 2 adds a `field` hook (initialiser expressions) and a new `StmtKind::Assign` (walked by `walk_stmt`), plus the method call (a new `ExprKind` variant or a `Call` form); `walk_expr`/`walk_stmt` list every variant and stop compiling until it is handled, then `graph.rs` (`Calls`), `refs.rs` (records `assign` sites), `lint.rs` and `fn_arg.rs` are updated in the same change. Phase 3 may need a `class` hook so graph and refs read `extends` once.
- `Ty` gains no variant (a class instance is `Ty::Named(class)`), only the subtype test.

### Agent docs budget (`nerva docs`, RFC-017)
Limits enforced by `nerva-cli/tests/docs.rs`: core 16,000 bytes, each topic 24,000. Current: core 10,473, syntax 8,333, types 6,158, errors 7,152. Estimates: phase 1 about 400 bytes in syntax and 400 in errors; phase 2 about 2,200 in syntax/types (fields, `readonly`, assignment, aliasing, initialisers), 300 in core, 800 in errors; phase 3 about 1,200 in syntax, 500 in errors, 200 in core. All fit. Every example must pass `nerva check` and `nerva test`, and `check` rewrites an out-of-order example into canonical order, so examples must be written in canonical order.

## Examples
```text
class Counter {
  field step: integer
  field total: integer

  fn add(self, n: integer) -> Counter { Counter(self.step, self.total + n * self.step) }
  fn value(self) -> integer { self.total }
  protected fn clamp(self, n: integer) -> integer { n }
  private fn cap() -> integer { 1000 }
}

class Doubler extends Counter {
  override fn add(self, n: integer) -> Counter { Counter.add(self, n * 2) }
}

// a caller
let c: Counter = Doubler(1, 0)
c.add(3).value()          // 6: dispatches to Doubler.add
Counter.add(c, 3).value() // 3: runs exactly Counter.add
```
Illustrative syntax only.

## Alternatives considered
- **A `public` keyword.** Two spellings for one thing and a formatter choice (RFC-028). Kept out (owner decision).
- **Immutable fields (the earlier draft).** Needed no assignment, aliasing or memory model, but forced every state change through a new constructor call and left `State` as the only mutable memory. Reversed by the owner (Q7).
- **Other spellings of the immutable marker.** `val`/`var` (Kotlin, Scala) and `let`/`var` (Swift) put a keyword on every field and clash with `let` meaning "immutable binding" here; Java's `final` collides with the rejected `final` class idea; Rust's `mut` is the opposite default. `readonly` (TypeScript, C#) marks only the exception. Chosen.
- **Value semantics for instances (copy on assignment or pass).** Mutation through a copy is invisible to the original, deep copies are costly, and "mutable" would mean nothing. Rejected for reference identity (D2.3).
- **`mut self` or a function-level mutation marker.** Covers only the receiver or must be transitive. Rejected for tooling-level reporting (D2.5).
- **Bare `x = e` and mutable locals (`var`).** A second mutation surface. Rejected (D2.1).
- **Letting mutable instances cross tasks.** Needs a memory model for races (RFC-011). Rejected: E0712 (D2.6).
- **Multiple inheritance, mixins, traits.** Contracts plus single inheritance cover the cases with no diamond. Rejected.
- **`super`, `base`.** A keyword where the qualified call already works. Rejected.
- **Implicit override.** An accidental override or a silent loss of one after a parent rename is exactly what the compiler should catch. Rejected.
- **Cloning inherited functions into the child in `lower`.** Simplest dispatch, but duplicates positions, graph nodes, coverage and reference sites. Rejected.
- **Named constructor arguments and initialisers.** Needs a feature Nerva lacks (named arguments). Deferred (Q9).
- **Reordering fields.** Changes constructor argument order. Rejected.
- **Instance-valued contract bindings.** A separate RFC.
- **Inheritance through contracts only (status quo).** What ADR 0003 chose; stays the answer for behaviour boundaries (`needs`).

## Agent impact
Visibility tags let an agent read a class's usable surface without the source. A fixed order makes diffs and merges between parallel agents deterministic: the position of a function never depends on who added it. `override` and E0705/E0706 turn silent breakage of an inheritance chain into a diagnostic with a fix. The cost is more language to learn (two new modifiers, `self`, `extends`) and a new family of resolution rules; phase 3 is therefore followed by a measurement (Q11).

## Security and performance
No new authority: instances never hold capabilities. Phase 3 adds one hash lookup to instance calls with overrides beneath; nothing changes for static calls. Visibility is a compile-time encapsulation check, not a security boundary (as RFC-028).

## Acceptance criteria
Per phase above, plus: the workspace suite, docs tests (`tests/docs.rs`), the `nerva-fmt` round-trip over all `.nrv` files, and conformance pass; no existing example changes behaviour (all current classes use only public and private functions; they are reordered, not rewritten); `nerva run` and a built binary give identical output for each new conformance case.

## Unresolved (open questions, with the recommended answer)
- **Q1. Keyword `public`?** Decided by the owner: no; no keyword means public (D3).
- **Q2. What "not shown to users of the class" means.** Recommended: a compile-time wall (E0609) plus tags in `explain`/`inspect`; tooling still lists the members.
- **Q3. `protected` in phase 1.** Decided by the owner: it ships in phase 1, behaving like `private` until phase 3 and documented that way.
- **Q4. Single or multiple inheritance, and keyword.** Recommended: single, `extends` (D4).
- **Q5. `override` marker.** Recommended: mandatory (D6).
- **Q6. `super`.** Recommended: none; `Parent.fn(self, args)` (D5).
- **Q7. Fields immutable?** Reversed by the owner: mutable by default, `readonly` to freeze one (D2). Constructors stay implicit and positional; fields may have initialisers; factories by convention.
- **Q8. Method-call parse shape.** Built (phase 2): no new node. The checker resolves `a.b(c)` by looking up `a` as a local first; the positions of the receiver and of the method name are recoverable from the callee string, so rename and `explain --refs` record both. (Original question follows.) `a.b(c)` is a `Call` with callee `"a.b"` today (a string); a receiver call needs either a new `ExprKind::MethodCall` or checker disambiguation against locals. Recommended: parse a dotted callee as today and let the checker decide (local first), to keep the parser contextless; a new node only if rename positions need it.
- **Q9. Copy-with syntax and named constructor arguments.** Recommended: defer; reconstruct through the constructor.
- **Q10. Mutable instance state.** Reversed: in scope as fields (D2). `State` stays the only process-wide, cross-task memory; mutable objects are task-local (D2.6).
- **Q11. Measurement before phase 3.** Recommended: run a `nerva-loop` round (or `docs/experiments`) on a task that needs a class hierarchy after phase 2 and report the result to the owner; it informs the shape of phase 3 but does not block it (the owner requested inheritance). RFC-022 asks for a stated reason per feature.
- **Q12. Semver impact.** The protected surface and overridability of a package class become public API. Recommended: record "adding an override point or making a class final" as breaking when the semver "breaking" definition (still open) is decided.
- **Q13. Detached comments in a class.** Recommended: none (all attach to the next function).
- **Q14. Tests in a child class.** Recommended: `test for Child` as in D3; coverage (RFC-031) counts an inherited function under the class that defines it.
- **Q15. Reference cycles.** No collector, so a cycle of instances leaks. Recommended: accept and document; revisit with RFC-011 if a long-running service needs it.
- **Q16. `==` on instances, compound assignment (`+=`), copy-with.** Recommended: all deferred and additive (D2.1, D2.3, Q9).
- **Q17. Module-level mutable values.** Verified in phase 2: a file holds only imports, types, records, contracts, classes, applications and tests, so no module-level value can hold an instance. (Original question follows.) Recommended: none; the purity category of tests (ADR 0005) relies on it. Verified by the phase 2 spike.

## Change Log (phase 2 spikes)
- Q8: callee-string method calls, no `ExprKind::MethodCall`. The call graph cannot know a receiver's type, so `obj.f(x)` is an edge to every instance function named `f` (over-approximation for `impact`).
- Q17: no module-level values exist, so tests cannot share mutable state through one.
- Threads: `Value::Obj(ObjRef(Arc<ObjData>))` with `Mutex<Vec<(name, Value)>>` is `Send + Sync`; the spawn closure compiles. The mutex is not reentrant, so `show` copies the slots before recursing (a cycle printed).
- Built: class fields lower to a `RecordDecl` with `class: Some(fields)` (a record that is a reference type); `self` is typed as the class by `lower`. E0707 to E0712 are used (E0711 for a bare local is raised by the parser). Q11 (a `nerva-loop` measurement) was not run in the automated build.
