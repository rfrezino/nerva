use serde::Serialize;

pub const AST_VERSION: u32 = 10;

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
    pub tests: Vec<TestDecl>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Member {
    Fn(FnDecl),
    Test(TestDecl),
}

/// The home of every function: `class Name { ... }` or `class Name satisfies A, B { ... }`.
/// shortcut: no fields yet (a class is stateless); add them with the memory model (RFC-011).
#[derive(Serialize, Clone, Debug)]
pub struct ClassDecl {
    pub name: String,
    pub pos: Pos,
    /// `satisfies A, B`: the contracts the class implements (empty for a plain class).
    pub satisfies: Vec<ContractRef>,
    /// `from "a|b"`: libraries (tried in order) for the class's foreign fns that name none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lib: Option<String>,
    pub members: Vec<Member>,
}

#[derive(Serialize, Clone, Debug)]
pub struct RecordDecl {
    pub name: String,
    pub pos: Pos,
    pub fields: Vec<Param>,
}

#[derive(Serialize, Clone, Debug)]
pub struct OpSig {
    pub name: String,
    pub pos: Pos,
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ContractDecl {
    pub name: String,
    pub pos: Pos,
    pub ops: Vec<OpSig>,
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
    pub inner: TypeRef,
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
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    pub needs: Vec<Need>,
    pub body: Block,
    /// `unsafe extern "C"` declaration: no body, resolved by name at run time (RFC-003).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foreign: Option<Foreign>,
    /// `private fn`: callable only from its own class and that class's tests (RFC-028).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// Position of the class name, set by `lower` on a function it moved out of a class (RFC-029).
    #[serde(skip)]
    pub class_pos: Option<Pos>,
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
    Let { name: String, pos: Pos, value: Expr },
    Expr { expr: Expr },
    Assert { pos: Pos, expr: Expr, msg: Option<String> },
    For { pos: Pos, var: String, #[serde(skip)] var_pos: Pos, iter: Expr, body: Block },
    Bind { pos: Pos, cap: String, cap_pos: Pos, provider: String, #[serde(skip)] provider_pos: Pos, args: Vec<Expr> },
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
    Call { callee: String, args: Vec<Expr> },
    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    If { cond: Box<Expr>, then: Block, els: Block },
    Match { scrutinee: Box<Expr>, arms: Vec<Arm> },
    Try { operand: Box<Expr> },
    Neg { operand: Box<Expr> },
    Not { operand: Box<Expr> },
    /// `call(x).name`: a record field of any expression (a plain variable's fields are `var.name`).
    Field { operand: Box<Expr>, name: String, #[serde(skip)] name_pos: Pos },
    /// `spawn Class.fn(args)`: starts a task and yields its handle. Only legal inside a `scope`.
    Spawn { callee: String, #[serde(skip)] callee_pos: Pos, args: Vec<Expr> },
    /// `scope { ... }`: tasks spawned inside finish before the scope ends (structured concurrency).
    Scope { body: Block },
    /// `with lock { ... }`: holds the mutex for the block and releases it on every way out.
    With { mode: LockMode, lock: Box<Expr>, body: Block },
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
    Ctor { name: String, binding: Option<Box<Pat>> },
}
