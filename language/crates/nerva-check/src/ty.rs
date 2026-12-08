use std::fmt;

pub const CAPS: &[&str] = &[
    "Console", "Filesystem", "Clock", "Random", "Network", "Http", "Env", "Process", "Logging", "Config", "Database", "Crypto", "Native",
];

#[derive(Clone, PartialEq, Debug)]
pub enum Ty {
    Int,
    Dec,
    Text,
    Bool,
    Unit,
    Opt(Box<Ty>),
    List(Box<Ty>),
    Res(Box<Ty>, Box<Ty>),
    Named(String),
    Task(Box<Ty>), // handle of a spawned task (RFC-012)
    Mutex,         // a lock shared between tasks
    RwLock,        // a read/write lock shared between tasks
    Any, // unknown yet (`None`, `Ok(x)`'s error side) or already reported
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Ty::Int => write!(f, "integer"),
            Ty::Dec => write!(f, "decimal"),
            Ty::Text => write!(f, "text"),
            Ty::Bool => write!(f, "bool"),
            Ty::Unit => write!(f, "unit"),
            Ty::Opt(t) => write!(f, "Option<{t}>"),
            Ty::List(t) => write!(f, "List<{t}>"),
            Ty::Res(t, e) => write!(f, "Result<{t}, {e}>"),
            Ty::Named(n) => write!(f, "{n}"),
            Ty::Task(t) => write!(f, "Task<{t}>"),
            Ty::Mutex => write!(f, "Mutex"),
            Ty::RwLock => write!(f, "RwLock"),
            Ty::Any => write!(f, "_"),
        }
    }
}

pub(crate) fn compat(a: &Ty, b: &Ty) -> bool {
    match (a, b) {
        (Ty::Any, _) | (_, Ty::Any) => true,
        (Ty::Opt(x), Ty::Opt(y)) | (Ty::List(x), Ty::List(y)) | (Ty::Task(x), Ty::Task(y)) => compat(x, y),
        (Ty::Res(a1, b1), Ty::Res(a2, b2)) => compat(a1, a2) && compat(b1, b2),
        _ => a == b,
    }
}

pub(crate) fn join(a: Ty, b: Ty) -> Ty {
    match (a, b) {
        (Ty::Any, x) | (x, Ty::Any) => x,
        (Ty::Opt(x), Ty::Opt(y)) => Ty::Opt(Box::new(join(*x, *y))),
        (Ty::List(x), Ty::List(y)) => Ty::List(Box::new(join(*x, *y))),
        (Ty::Res(a1, b1), Ty::Res(a2, b2)) => Ty::Res(Box::new(join(*a1, *a2)), Box::new(join(*b1, *b2))),
        (a, _) => a,
    }
}

#[derive(Clone)]
pub struct Sig {
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub needs: Vec<String>,
    pub module: String, // defining module; empty for builtins
}

pub(crate) fn builtin(name: &str) -> Option<Sig> {
    let (params, ret, needs): (Vec<Ty>, Ty, &[&str]) = match name {
        "now" => (vec![], Ty::Int, &["Clock"]),
        "print" => (vec![Ty::Text], Ty::Unit, &["Console"]),
        "read_file" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["Filesystem"]),
        "to_text" => (vec![Ty::Int], Ty::Text, &[]),
        "to_decimal" => (vec![Ty::Int], Ty::Dec, &[]),
        "decimal_to_text" => (vec![Ty::Dec], Ty::Text, &[]),
        "write_file" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Unit), Box::new(Ty::Text)), &["Filesystem"]),
        "temp_path" => (vec![Ty::Text], Ty::Text, &["Filesystem"]),
        "split_words" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "count" => (vec![Ty::List(Box::new(Ty::Any))], Ty::Int, &[]),
        "split_lines" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "split_text" => (vec![Ty::Text, Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "range" => (vec![Ty::Int], Ty::List(Box::new(Ty::Int)), &[]),
        "contains" => (vec![Ty::List(Box::new(Ty::Text)), Ty::Text], Ty::Bool, &[]),
        "to_integer" => (vec![Ty::Text], Ty::Opt(Box::new(Ty::Int)), &[]),
        "starts_with" => (vec![Ty::Text, Ty::Text], Ty::Bool, &[]),
        "strip_prefix" => (vec![Ty::Text, Ty::Text], Ty::Text, &[]),
        "sql_text" => (vec![Ty::Text], Ty::Text, &[]),
        "column" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Int], Ty::Text, &[]),
        "env_or" => (vec![Ty::Text, Ty::Text], Ty::Text, &["Env"]),
        "http_serve" => (vec![Ty::Int, Ty::Text, Ty::Int], Ty::Unit, &["Http"]),
        "json_get" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "json_set" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Text, &[]),
        "s3_presign" => (vec![Ty::Text, Ty::Text, Ty::Int], Ty::Text, &["Env", "Clock"]),
        "join_text" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Text], Ty::Text, &[]),
        "row_fields" => (vec![Ty::Int, Ty::Int], Ty::List(Box::new(Ty::Opt(Box::new(Ty::Text)))), &["Native"]),
        "mutex" => (vec![], Ty::Mutex, &[]),
        "rwlock" => (vec![], Ty::RwLock, &[]),
        "pause" => (vec![Ty::Int], Ty::Unit, &["Clock"]),
        _ => return None,
    };
    Some(Sig { params, ret, needs: needs.iter().map(|s| s.to_string()).collect(), module: String::new() })
}

/// Test doubles a test may `bind` a capability to: provider -> (capability, argument types).
pub fn provider(name: &str) -> Option<(&'static str, Vec<Ty>)> {
    match name {
        "FixedClock" => Some(("Clock", vec![Ty::Int])),
        "MemConsole" => Some(("Console", vec![])),
        "MemFs" => Some(("Filesystem", vec![])),
        "RealNative" => Some(("Native", vec![])),
        "RealDatabase" => Some(("Database", vec![])),
        _ => None,
    }
}

/// Ambient-authority paths the checker rejects, mapped to the capability to declare instead.
pub(crate) fn ambient(head: &str) -> Option<&'static str> {
    match head {
        "fs" => Some("Filesystem"),
        "time" => Some("Clock"),
        "io" => Some("Console"),
        "net" => Some("Network"),
        "os" => Some("Process"),
        "env" => Some("Env"),
        "rand" => Some("Random"),
        _ => None,
    }
}
