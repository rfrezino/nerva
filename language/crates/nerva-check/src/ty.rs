use std::fmt;

pub const CAPS: &[&str] = &[
    "Console", "Filesystem", "Clock", "Random", "Network", "Http", "Env", "Args", "Process", "Logging", "Config", "State", "Database", "Crypto", "Native",
];

#[derive(Clone, PartialEq, Debug)]
pub enum Ty {
    Int,
    Dec,
    Text,
    Bool,
    Unit,
    Secret, // a config value that never prints; `reveal` turns it into text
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
            Ty::Secret => write!(f, "Secret"),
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
    pub private: bool,
    pub class: String, // owning class of a `private` fn; empty for builtins and contract ops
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
        "config_load" => (vec![Ty::List(Box::new(Ty::Text)), Ty::List(Box::new(Ty::Text))], Ty::Res(Box::new(Ty::Unit), Box::new(Ty::Text)), &[]),
        "config_text" => (vec![Ty::Text], Ty::Text, &["Config"]),
        "config_integer" => (vec![Ty::Text], Ty::Int, &["Config"]),
        "config_bool" => (vec![Ty::Text], Ty::Bool, &["Config"]),
        "config_secret" => (vec![Ty::Text], Ty::Secret, &["Config"]),
        "reveal" => (vec![Ty::Secret], Ty::Text, &[]),
        "state_get" => (vec![Ty::Text, Ty::Text], Ty::Text, &["State"]),
        "state_set" => (vec![Ty::Text, Ty::Text], Ty::Unit, &["State"]),
        "env_or" => (vec![Ty::Text, Ty::Text], Ty::Text, &["Env"]),
        "http_serve" => (vec![Ty::Int, Ty::Text, Ty::Int], Ty::Unit, &["Http"]),
        "json_get" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "json_kind" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "json_items" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "json_kinds" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "json_array" => (vec![Ty::List(Box::new(Ty::Text))], Ty::Text, &[]),
        "json_valid" => (vec![Ty::Text], Ty::Bool, &[]),
        "json_set" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Text, &[]),
        "s3_presign" => (vec![Ty::Text, Ty::Text, Ty::Int], Ty::Text, &["Env", "Clock"]),
        "join_text" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Text], Ty::Text, &[]),
        "row_fields" => (vec![Ty::Int, Ty::Int], Ty::List(Box::new(Ty::Opt(Box::new(Ty::Text)))), &["Native"]),
        "mutex" => (vec![], Ty::Mutex, &[]),
        "rwlock" => (vec![], Ty::RwLock, &[]),
        "args" => (vec![], Ty::List(Box::new(Ty::Text)), &["Args"]),
        "read_stdin" => (vec![], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["Console"]),
        "out" | "err" => (vec![Ty::Text], Ty::Unit, &["Console"]),
        "length" | "text_bytes" => (vec![Ty::Text], Ty::Int, &[]),
        "char_code" => (vec![Ty::Text], Ty::Int, &[]),
        "char_from" => (vec![Ty::Int], Ty::Text, &[]),
        "env_get" => (vec![Ty::Text], Ty::Opt(Box::new(Ty::Text)), &["Env"]),
        "env_list" => (vec![], Ty::List(Box::new(Ty::Text)), &["Env"]),
        "translate" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Text, &[]),
        "delete_chars" | "squeeze_chars" => (vec![Ty::Text, Ty::Text], Ty::Text, &[]),
        "zip_text" => (vec![Ty::List(Box::new(Ty::Text)), Ty::List(Box::new(Ty::Text)), Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "sort_lines" => (vec![Ty::List(Box::new(Ty::Text)), Ty::Bool, Ty::Bool, Ty::Bool], Ty::List(Box::new(Ty::Text)), &[]),
        "reject_prefix" => (vec![Ty::List(Box::new(Ty::Text)), Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "trim" | "upper" | "lower" => (vec![Ty::Text], Ty::Text, &[]),
        "ends_with" | "contains_text" => (vec![Ty::Text, Ty::Text], Ty::Bool, &[]),
        "find" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Int)), &[]),
        "substring" => (vec![Ty::Text, Ty::Int, Ty::Int], Ty::Text, &[]),
        "replace" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Text, &[]),
        "chars" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "repeat" => (vec![Ty::Text, Ty::Int], Ty::Text, &[]),
        "compare" => (vec![Ty::Text, Ty::Text], Ty::Int, &[]),
        "div" | "rem" => (vec![Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "random_int" => (vec![Ty::Int, Ty::Int], Ty::Int, &["Random"]),
        "abs" => (vec![Ty::Int], Ty::Int, &[]),
        "min" | "max" => (vec![Ty::Int, Ty::Int], Ty::Int, &[]),
        // element types follow the list argument: see `Ck::call`
        "append" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::List(Box::new(Ty::Any)), &[]),
        "concat" => (vec![Ty::List(Box::new(Ty::Any)), Ty::List(Box::new(Ty::Any))], Ty::List(Box::new(Ty::Any)), &[]),
        "get" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Int], Ty::Opt(Box::new(Ty::Any)), &[]),
        "slice" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Int, Ty::Int], Ty::List(Box::new(Ty::Any)), &[]),
        "reverse" => (vec![Ty::List(Box::new(Ty::Any))], Ty::List(Box::new(Ty::Any)), &[]),
        // the callback is a function name, typed in `Ck::fn_arg`
        "map" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::List(Box::new(Ty::Any)), &[]),
        "filter" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::List(Box::new(Ty::Any)), &[]),
        "all" | "any" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::Bool, &[]),
        "sort_text" => (vec![Ty::List(Box::new(Ty::Text))], Ty::List(Box::new(Ty::Text)), &[]),
        "sort_integer" => (vec![Ty::List(Box::new(Ty::Int))], Ty::List(Box::new(Ty::Int)), &[]),
        "append_file" | "rename" | "copy_file" | "make_link" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Unit), Box::new(Ty::Text)), &["Filesystem"]),
        "remove_file" | "remove_dir" | "create_dir" | "create_dir_all" | "touch" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Unit), Box::new(Ty::Text)), &["Filesystem"]),
        "list_dir" => (vec![Ty::Text], Ty::Res(Box::new(Ty::List(Box::new(Ty::Text))), Box::new(Ty::Text)), &["Filesystem"]),
        "path_kind" => (vec![Ty::Text], Ty::Text, &["Filesystem"]),
        "file_size" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &["Filesystem"]),
        "read_link" | "canonicalize" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["Filesystem"]),
        "current_dir" => (vec![], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["Filesystem"]),
        "pause" => (vec![Ty::Int], Ty::Unit, &["Clock"]),
        _ => return None,
    };
    Some(Sig { params, ret, needs: needs.iter().map(|s| s.to_string()).collect(), module: String::new(), private: false, class: String::new() })
}

/// Test doubles a test may `bind` a capability to: provider -> (capability, argument types).
pub fn provider(name: &str) -> Option<(&'static str, Vec<Ty>)> {
    match name {
        "FixedClock" => Some(("Clock", vec![Ty::Int])),
        "FixedConfig" => Some(("Config", vec![Ty::Text])),
        "MemConfig" => Some(("Config", vec![])),
        "FixedEnv" => Some(("Env", vec![Ty::Text])),
        "FixedArgs" => Some(("Args", vec![Ty::Text])),
        "FixedRandom" => Some(("Random", vec![Ty::Text])),
        "FixedStdin" => Some(("Console", vec![Ty::Text])),
        "MemConsole" => Some(("Console", vec![])),
        "MemState" => Some(("State", vec![])),
        "MemFs" => Some(("Filesystem", vec![])),
        "MemHttp" => Some(("Http", vec![])),
        "RealNative" => Some(("Native", vec![])),
        "RealDatabase" => Some(("Database", vec![])),
        _ => None,
    }
}

/// True when some test double provides `cap` (drives the coverage "no test double" label).
pub fn has_double(cap: &str) -> bool {
    ["FixedClock", "FixedConfig", "MemConfig", "FixedEnv", "FixedArgs", "FixedRandom", "FixedStdin", "MemConsole", "MemState", "MemFs", "MemHttp", "RealNative", "RealDatabase"]
        .iter()
        .any(|p| provider(p).is_some_and(|(c, _)| c == cap))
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

/// Built-ins that read the process environment or load the config store (E0606 outside the composition root).
pub(crate) const RAW_ENV: &[&str] = &["env_or", "env_get", "env_list", "args", "config_load"];
