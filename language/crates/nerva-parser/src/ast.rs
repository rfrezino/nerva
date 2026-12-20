use serde::Serialize;

pub const AST_VERSION: u32 = 24;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

#[derive(Serialize, Clone, Debug)]
pub struct Program {
    pub files: Vec<SourceFile>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SourceFile {
    pub name: String,
    pub items: Vec<Item>,
    /// Prelude or package file: checked and run with the program, but not the user's to format, graph or lint.
    #[serde(skip)]
    pub external: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Item {
    Type(TypeDecl),
    Fn(FnDecl),
    Test(TestDecl),
    Import(ImportDecl),
    Record(RecordDecl),
    Contract(ContractDecl),
    /// Only produced by `lower`; the parser never yields it. `class X satisfies C` lowers to this.
    Implementation(ImplDecl),
    Class(ClassDecl),
    /// `test for Target { test "Name" { ... } }`: the tests of one class or application. `lower` flattens it.
    TestFor(TestForDecl),
    Application(AppDecl),
}

#[derive(Serialize, Clone, Debug)]
pub struct TestForDecl {
    pub target: String,
    pub pos: Pos,
    pub target_pos: Pos,
    /// `setup { ... }`: statements run first in every test of the block (`lower` prepends them).
    pub setup: Option<Block>,
    /// `teardown { ... }`: statements run after every test of the block, also when it fails (`lower` turns it into a `Stmt::Defer`).
    pub teardown: Option<Block>,
    pub tests: Vec<TestDecl>,
    #[serde(skip)]
    pub end: Pos,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Member {
    Fn(FnDecl),
    Test(TestDecl),
    Field(FieldDecl),
}

/// `[protected|private] [readonly] field name: T [= init]` (RFC-035 D2). Mutable unless `readonly`.
#[derive(Serialize, Clone, Debug)]
pub struct FieldDecl {
    pub name: String,
    pub pos: Pos,
    pub ty: TypeRef,
    #[serde(skip_serializing_if = "Visibility::is_public")]
    pub visibility: Visibility,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub readonly: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub init: Option<Expr>,
}

/// The keyword a class-shaped declaration was written with (RFC-038): `class`, `usecase`, `infra` or `host`.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeclKind {
    #[default]
    Class,
    Usecase,
    Infra,
    Host,
}

impl DeclKind {
    pub fn is_class(&self) -> bool {
        *self == DeclKind::Class
    }
    pub fn keyword(self) -> &'static str {
        match self {
            DeclKind::Class => "class",
            DeclKind::Usecase => "usecase",
            DeclKind::Infra => "infra",
            DeclKind::Host => "host",
        }
    }
}

/// The home of every function: `class Name { ... }` or `class Name satisfies A, B { ... }`.
#[derive(Serialize, Clone, Debug)]
pub struct ClassDecl {
    #[serde(skip_serializing_if = "DeclKind::is_class")]
    pub kind: DeclKind,
    pub name: String,
    pub pos: Pos,
    /// `usecase Name "description" { ... }`: the text between the quotes, as the author wrote it (RFC-038 D1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// `extends Parent`: single inheritance (RFC-035 D4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    #[serde(skip)]
    pub extends_pos: Option<Pos>,
    /// `satisfies A, B`: the contracts the class implements (empty for a plain class).
    pub satisfies: Vec<ContractRef>,
    /// `fills slot_id`: the solution slot this declaration covers (RFC-053); the toolchain checks the id and the shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fills: Option<String>,
    #[serde(skip)]
    pub fills_pos: Option<Pos>,
    /// `needs A, B` after the header: contracts every function of the class depends on (not capabilities, E0620).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<Need>,
    /// `from "a|b"`: libraries (tried in order) for the class's foreign fns that name none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lib: Option<String>,
    pub members: Vec<Member>,
    /// Position of the closing `}`; the formatter uses it to give comments to members (RFC-035 D9).
    #[serde(skip)]
    pub end: Pos,
}

#[derive(Serialize, Clone, Debug)]
pub struct RecordDecl {
    pub name: String,
    pub pos: Pos,
    /// `type Pair<A, B> { ... }`: the type parameters (RFC-059); empty for an ordinary record.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub type_params: Vec<String>,
    pub fields: Vec<Param>,
    /// Only produced by `lower`: a class with fields, whose instances are shared references, not values (RFC-035).
    /// Holds the full field declarations (visibility, `readonly`, initialiser); `fields` repeats name and type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<Vec<FieldDecl>>,
    /// Only produced by `lower`: the parent of a class (`class` then holds the class's own fields only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    #[serde(skip)]
    pub extends_pos: Option<Pos>,
}

#[derive(Serialize, Clone, Debug)]
pub struct OpSig {
    pub name: String,
    pub pos: Pos,
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    /// The capabilities the operation may use: its worst-case effects, inherited by the caller.
    pub needs: Vec<Need>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ContractDecl {
    pub name: String,
    pub pos: Pos,
    pub ops: Vec<OpSig>,
    /// Position of the closing `}`; the formatter uses it to keep the comments of later declarations out.
    #[serde(skip)]
    pub end: Pos,
}

/// A contract named after `satisfies`.
#[derive(Serialize, Clone, Debug)]
pub struct ContractRef {
    pub name: String,
    pub pos: Pos,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImplDecl {
    pub name: String,
    pub pos: Pos,
    pub contracts: Vec<ContractRef>,
    pub fns: Vec<FnDecl>,
}

#[derive(Serialize, Clone, Debug)]
pub struct BindDecl {
    pub contract: String,
    pub contract_pos: Pos,
    pub implementation: String,
    pub impl_pos: Pos,
}

#[derive(Serialize, Clone, Debug)]
pub struct AppDecl {
    pub name: String,
    pub pos: Pos,
    pub binds: Vec<BindDecl>,
    pub start: Option<Need>,
    /// Later `start` lines: E0611 (one start per composition); the first stays the real start.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra_starts: Vec<Need>,
}

impl AppDecl {
    /// The function `start` runs: `start Http` (a host) means `Http.run`; `start A.b` is `A.b` (RFC-038 D3).
    pub fn start_fn(&self) -> Option<String> {
        self.start.as_ref().map(|s| if s.name.contains('.') { s.name.clone() } else { format!("{}.run", s.name) })
    }
}

/// The functions `nerva run` may start when no composition has a `start`: `main` functions of the
/// project's own classes (private ones too: `coreutils` starts a private `main`) (lowered program), sorted by name so every consumer sees the same order. One is the
/// entry; two or more is E0612, so the interpreter and a built binary never choose between them.
pub fn entry_candidates(p: &Program) -> Vec<(&SourceFile, &FnDecl)> {
    let mut v: Vec<_> = p
        .files
        .iter()
        .filter(|f| !f.external)
        .flat_map(|f| f.items.iter().filter_map(move |i| match i {
            Item::Fn(d) if (d.name == "main" || d.name.ends_with(".main")) => Some((f, d)),
            _ => None,
        }))
        .collect();
    v.sort_by(|a, b| a.1.name.cmp(&b.1.name).then_with(|| a.0.name.cmp(&b.0.name)));
    v
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportDecl {
    pub path: String,
    pub pos: Pos,
    pub from: Option<String>,
    pub version: Option<String>,
    pub alias: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct TypeRef {
    pub name: String,
    pub args: Vec<TypeRef>,
    pub pos: Pos,
}

#[derive(Serialize, Clone, Debug)]
pub struct TypeDecl {
    pub name: String,
    pub pos: Pos,
    pub body: TypeBody,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum TypeBody {
    /// `type Name = integer`
    Alias { inner: TypeRef },
    /// `type Name = A | B | C`
    Enum { variants: Vec<Variant> },
}

/// `payload` holds the types written in `(...)`: none for a bare variant, one for a variant that carries a value
/// (`Truncated(integer)`); more than one is E0206.
#[derive(Serialize, Clone, Debug)]
pub struct Variant {
    pub name: String,
    pub pos: Pos,
    pub payload: Vec<TypeRef>,
}

impl TypeDecl {
    pub fn alias(&self) -> Option<&TypeRef> {
        match &self.body {
            TypeBody::Alias { inner } => Some(inner),
            TypeBody::Enum { .. } => None,
        }
    }
    pub fn variants(&self) -> &[Variant] {
        match &self.body {
            TypeBody::Enum { variants } => variants,
            TypeBody::Alias { .. } => &[],
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Param {
    pub name: String,
    pub pos: Pos,
    pub ty: TypeRef,
}

#[derive(Serialize, Clone, Debug)]
pub struct Need {
    pub name: String,
    pub pos: Pos,
}

#[derive(Serialize, Clone, Debug)]
pub struct FnDecl {
    pub name: String,
    pub pos: Pos,
    /// `fn first<T>(...)`: the type parameters (RFC-059); empty for an ordinary function.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    pub needs: Vec<Need>,
    pub body: Block,
    /// `unsafe extern "C"` declaration: no body, resolved by name at run time (RFC-003).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foreign: Option<Foreign>,
    /// `private fn` (own class and its tests only, RFC-028) or `protected fn` (same until a class has a child, RFC-035).
    #[serde(skip_serializing_if = "Visibility::is_public")]
    pub visibility: Visibility,
    /// `override fn`: replaces an inherited public or protected function (RFC-035 D6).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_override: bool,
    /// Position of the class name, set by `lower` on a function it moved out of a class (RFC-029).
    #[serde(skip)]
    pub class_pos: Option<Pos>,
    /// Where the body wrote `self.f` for the class's own function: the checker skips the class-name site there.
    #[serde(skip)]
    pub self_sites: Vec<Pos>,
}

/// No keyword means public (RFC-035 D3); `protected` and `private` are contextual modifiers.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    #[default]
    Public,
    Protected,
    Private,
}

impl Visibility {
    pub fn is_public(&self) -> bool {
        *self == Visibility::Public
    }
    pub fn keyword(self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Protected => "protected",
            Visibility::Private => "private",
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Foreign {
    /// Shared library to load; `None` means the symbols already in the process (libc).
    pub lib: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct TestDecl {
    /// The quoted description; it names the test and must be unique in the file.
    pub name: String,
    /// `test fn run "..."`: the function under test, if the test names one.
    pub func: Option<String>,
    /// `each (a, b) { 1, 2; 3, 4; }`: one test per row, with the row's values bound to the names (`lower` expands it).
    pub each: Option<Each>,
    /// Set by `lower` on a test expanded from `each`: which row it is, and the names bound from it.
    pub row: Option<RowInfo>,
    /// Set by `lower` from the enclosing `test for` block: the class or application under test.
    pub target: Option<String>,
    pub file: String,
    pub pos: Pos,
    pub body: Block,
    /// Positions of the `test fn` name and of the `test for` target, for the reference table (RFC-029).
    #[serde(skip)]
    pub func_pos: Option<Pos>,
    #[serde(skip)]
    pub target_pos: Option<Pos>,
}

impl TestDecl {
    /// The stable id of a test: `<file>::<name>`; selection and results use it, since names repeat across files.
    pub fn id(&self) -> String {
        format!("{}::{}", self.file, self.name.replace('\n', "\\n"))
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct RowInfo {
    /// 1-based, as in the `[row N]` suffix of the test name.
    pub index: usize,
    pub names: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Each {
    pub names: Vec<String>,
    pub rows: Vec<Vec<Expr>>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Block {
    pub pos: Pos,
    pub end: Pos,
    pub stmts: Vec<Stmt>,
    pub tail: Option<Box<Expr>>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Stmt {
    /// `let` (immutable) or `var` (`mutable`: a later `name = e` may change it).
    Let { name: String, pos: Pos, mutable: bool, ty: Option<TypeRef>, value: Expr },
    Expr { expr: Expr },
    Assert { pos: Pos, expr: Expr, msg: Option<String> },
    For { pos: Pos, var: String, #[serde(skip)] var_pos: Pos, iter: Expr, body: Block },
    /// `continue` / `break` inside a `for` body: skip to the next item, or leave the loop (RFC-056).
    /// Made by `lower` from `teardown { }`, first in a test body: the block runs when the test ends, whether it passed or not (RFC-057).
    Defer { pos: Pos, body: Block },
    Continue { pos: Pos },
    Break { pos: Pos },
    /// `obj.field = e` (RFC-035 D2.1) or `name = e` for a `var` local (RFC-056). No value; the target is a field path or a plain name.
    Assign { pos: Pos, target: Expr, value: Expr },
    Bind { pos: Pos, cap: String, cap_pos: Pos, provider: String, #[serde(skip)] provider_pos: Pos, args: Vec<Expr> },
    /// `return e` (or `return`): the last statement of a function body or of a guard block; `lower` turns it into the block's value.
    Return { pos: Pos, value: Option<Expr> },
    /// `if cond { ... }` with no `else`: a guard when the block ends in `return`, otherwise a statement run for its effect. `lower` gives it an `else`.
    When { pos: Pos, cond: Expr, then: Block },
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    /// `a && b` and `a || b` short-circuit: the right side runs only when it can change the result.
    And,
    Or,
    /// `opt ?? default`: the default runs only when `opt` is `None` (lowest precedence, right-associative).
    Coalesce,
}

#[derive(Serialize, Clone, Debug)]
pub struct Expr {
    pub pos: Pos,
    #[serde(flatten)]
    pub kind: ExprKind,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExprKind {
    Unit,
    Int { value: i64 },
    Dec { value: String },
    Str { value: String },
    Bool { value: bool },
    Var { name: String },
    /// `f(a, b)` canonically `f(x: a, y: b)`: `names` is the parameter name of each argument (empty for a call of fewer than two arguments), in parameter order.
    Call { callee: String, args: Vec<Expr>, #[serde(skip_serializing_if = "Vec::is_empty")] names: Vec<String>, #[serde(skip)] name_pos: Vec<Pos> },
    /// `Order(..o, total: t)`: a copy of the record `o` with the named fields replaced (RFC-047).
    Update { ty: String, #[serde(skip)] ty_pos: Pos, base: Box<Expr>, fields: Vec<UpdateField> },
    /// `[a, b]`: a list literal; `[]` is the empty list.
    List { items: Vec<Expr> },
    /// `{k: v, ...}`: a dictionary literal (RFC-051); `items` is the keys and values alternating, so its length is even; `{}` is the empty one.
    Dict { items: Vec<Expr> },
    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    If { cond: Box<Expr>, then: Block, els: Block },
    Match { scrutinee: Box<Expr>, arms: Vec<Arm> },
    Try { operand: Box<Expr> },
    Neg { operand: Box<Expr> },
    Not { operand: Box<Expr> },
    /// `call(x).name`: a record field of any expression (a plain variable's fields are `var.name`).
    Field { operand: Box<Expr>, name: String, #[serde(skip)] name_pos: Pos },
    /// `recv.name(args)` where the receiver is an expression (`c.add(3).value()`); a plain `obj.f(x)` is a `Call` (RFC-035 D5).
    MethodCall { recv: Box<Expr>, name: String, #[serde(skip)] name_pos: Pos, args: Vec<Expr>, #[serde(skip_serializing_if = "Vec::is_empty")] names: Vec<String>, #[serde(skip)] arg_name_pos: Vec<Pos> },
    /// `spawn Class.fn(args)`: starts a task and yields its handle. Only legal inside a `scope`.
    Spawn { callee: String, #[serde(skip)] callee_pos: Pos, args: Vec<Expr>, #[serde(skip_serializing_if = "Vec::is_empty")] names: Vec<String> },
    /// `{ stmts; value }` as the body of a `match` arm: statements, then the arm's value.
    Block { body: Block },
    /// `scope { ... }`: tasks spawned inside finish before the scope ends (structured concurrency).
    Scope { body: Block },
    /// `with lock { ... }`: holds the mutex for the block and releases it on every way out.
    With { mode: LockMode, lock: Box<Expr>, body: Block },
}

/// One `name: value` of a record update.
#[derive(Serialize, Clone, Debug)]
pub struct UpdateField {
    pub name: String,
    #[serde(skip)]
    pub pos: Pos,
    pub value: Expr,
}

/// `with m` holds a Mutex; `with read rw` and `with write rw` hold a RwLock for reading (shared) or writing (exclusive).
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum LockMode {
    Exclusive,
    Read,
    Write,
}

#[derive(Serialize, Clone, Debug)]
pub struct Arm {
    pub pos: Pos,
    pub pat: Pat,
    pub body: Expr,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Pat {
    Wild,
    Bool { value: bool },
    /// A `text` or `integer` literal (`"cat"`, `0`, `-1`): matches an equal value and covers nothing for exhaustiveness.
    Str { value: String },
    Int { value: i64 },
    /// A lowercase name inside a constructor pattern: binds the matched value.
    Var { name: String, #[serde(skip)] pos: Pos },
    /// `Some(p)`, `Ok(p)`, `Err(p)`, `None`; the inner pattern may be nested: `Ok(Some(x))`, `Ok(true)`.
    Ctor { name: String, binding: Option<Box<Pat>>, #[serde(skip)] pos: Pos },
    /// The bindings of a variant that carries several values: `Range(low, high)` is a `Ctor` whose binding is a `Tuple`.
    Tuple { items: Vec<Pat> },
}
