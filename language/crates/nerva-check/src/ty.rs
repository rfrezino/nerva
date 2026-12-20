use std::fmt;

pub const CAPS: &[&str] = &[
    "Console", "Filesystem", "Clock", "Random", "Net", "Http", "HttpClient", "Env", "Args", "Process", "Logging", "Config", "State", "Database", "Crypto", "Native",
];

#[derive(Clone, PartialEq, Debug)]
pub enum Ty {
    Int,
    Dec,
    Text,
    Bytes, // `bytes`: an immutable sequence of octets (RFC-058)
    Bool,
    Unit,
    Secret, // a config value that never prints; `reveal` turns it into text
    Opt(Box<Ty>),
    List(Box<Ty>),
    Res(Box<Ty>, Box<Ty>),
    Named(String),
    /// A type parameter of the function or record being checked (RFC-059): opaque, equal only to itself.
    Param(String),
    /// A generic record applied to arguments: `Pair<integer, text>` (RFC-059).
    Generic(String, Vec<Ty>),
    Map(Box<Ty>, Box<Ty>), // `Map<K, V>`: immutable, ordered by key (RFC-043)
    Set(Box<Ty>),          // `Set<T>`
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
            Ty::Bytes => write!(f, "bytes"),
            Ty::Bool => write!(f, "bool"),
            Ty::Unit => write!(f, "unit"),
            Ty::Secret => write!(f, "Secret"),
            Ty::Opt(t) => write!(f, "Option<{t}>"),
            Ty::Map(k, v) => write!(f, "Map<{k}, {v}>"),
            Ty::Set(t) => write!(f, "Set<{t}>"),
            Ty::List(t) => write!(f, "List<{t}>"),
            Ty::Res(t, e) => write!(f, "Result<{t}, {e}>"),
            Ty::Named(n) | Ty::Param(n) => write!(f, "{n}"),
            Ty::Generic(n, args) => write!(f, "{n}<{}>", args.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ")),
            Ty::Task(t) => write!(f, "Handle<{t}>"),
            Ty::Mutex => write!(f, "Mutex"),
            Ty::RwLock => write!(f, "RwLock"),
            Ty::Any => write!(f, "_"),
        }
    }
}

thread_local! {
    /// class -> parent of the program being checked (RFC-035 D4); `compat` is a free function, so it reads this.
    static PARENTS: std::cell::RefCell<std::collections::HashMap<String, String>> = Default::default();
}

pub(crate) fn set_parents(m: std::collections::HashMap<String, String>) {
    PARENTS.with(|p| *p.borrow_mut() = m);
}

/// `sub` is a strict descendant of `sup`.
pub(crate) fn is_subclass(sub: &str, sup: &str) -> bool {
    PARENTS.with(|p| {
        let p = p.borrow();
        let mut cur = sub;
        for _ in 0..p.len() + 1 {
            match p.get(cur) {
                Some(parent) if parent == sup => return true,
                Some(parent) => cur = parent,
                None => return false,
            }
        }
        false
    })
}

/// `got` may be used where `exp` is expected: equal, or a descendant class, also inside list, option and result.
pub(crate) fn compat(a: &Ty, b: &Ty) -> bool {
    match (a, b) {
        (Ty::Any, _) | (_, Ty::Any) => true,
        (Ty::Named(x), Ty::Named(y)) => x == y || is_subclass(x, y),
        (Ty::Opt(x), Ty::Opt(y)) | (Ty::List(x), Ty::List(y)) | (Ty::Task(x), Ty::Task(y)) => compat(x, y),
        (Ty::Res(a1, b1), Ty::Res(a2, b2)) | (Ty::Map(a1, b1), Ty::Map(a2, b2)) => compat(a1, a2) && compat(b1, b2),
        (Ty::Set(x), Ty::Set(y)) => compat(x, y),
        (Ty::Generic(n, xs), Ty::Generic(m, ys)) => n == m && xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| compat(x, y)),
        _ => a == b,
    }
}

pub(crate) fn join(a: Ty, b: Ty) -> Ty {
    match (a, b) {
        (Ty::Any, x) | (x, Ty::Any) => x,
        (Ty::Opt(x), Ty::Opt(y)) => Ty::Opt(Box::new(join(*x, *y))),
        (Ty::List(x), Ty::List(y)) => Ty::List(Box::new(join(*x, *y))),
        (Ty::Map(k1, v1), Ty::Map(k2, v2)) => Ty::Map(Box::new(join(*k1, *k2)), Box::new(join(*v1, *v2))),
        (Ty::Set(x), Ty::Set(y)) => Ty::Set(Box::new(join(*x, *y))),
        (Ty::Generic(n, xs), Ty::Generic(m, ys)) if n == m && xs.len() == ys.len() => Ty::Generic(n, xs.into_iter().zip(ys).map(|(x, y)| join(x, y)).collect()),
        (Ty::Res(a1, b1), Ty::Res(a2, b2)) => Ty::Res(Box::new(join(*a1, *a2)), Box::new(join(*b1, *b2))),
        (Ty::Named(x), Ty::Named(y)) if is_subclass(&x, &y) => Ty::Named(y),
        (a, _) => a,
    }
}

/// Does `t` mention a type parameter?
pub(crate) fn has_param(t: &Ty) -> bool {
    match t {
        Ty::Param(_) => true,
        Ty::Opt(x) | Ty::List(x) | Ty::Task(x) | Ty::Set(x) => has_param(x),
        Ty::Res(a, b) | Ty::Map(a, b) => has_param(a) || has_param(b),
        Ty::Generic(_, xs) => xs.iter().any(has_param),
        _ => false,
    }
}

/// Bind the type parameters in `p` from the type `a` that was passed for it. The first binding of a parameter wins;
/// a later argument of another type is then reported against it by the ordinary check. `Any` binds nothing.
pub(crate) fn unify(p: &Ty, a: &Ty, s: &mut std::collections::HashMap<String, Ty>) {
    match (p, a) {
        (_, Ty::Any) => {}
        (Ty::Param(n), _) => {
            s.entry(n.clone()).or_insert_with(|| a.clone());
        }
        (Ty::Opt(x), Ty::Opt(y)) | (Ty::List(x), Ty::List(y)) | (Ty::Task(x), Ty::Task(y)) | (Ty::Set(x), Ty::Set(y)) => unify(x, y, s),
        (Ty::Res(a1, b1), Ty::Res(a2, b2)) | (Ty::Map(a1, b1), Ty::Map(a2, b2)) => {
            unify(a1, a2, s);
            unify(b1, b2, s);
        }
        (Ty::Generic(n, xs), Ty::Generic(m, ys)) if n == m => xs.iter().zip(ys).for_each(|(x, y)| unify(x, y, s)),
        _ => {}
    }
}

/// `subst` when `on`, else `t` unchanged (a call to an ordinary function).
pub(crate) fn subst_if(on: bool, t: &Ty, s: &std::collections::HashMap<String, Ty>) -> Ty {
    if on { subst(t, s) } else { t.clone() }
}

/// `t` with each bound type parameter replaced; one that nothing bound (an empty list, `None`) becomes `Any`.
pub(crate) fn subst(t: &Ty, s: &std::collections::HashMap<String, Ty>) -> Ty {
    let go = |x: &Ty| Box::new(subst(x, s));
    match t {
        Ty::Param(n) => s.get(n).cloned().unwrap_or(Ty::Any),
        Ty::Opt(x) => Ty::Opt(go(x)),
        Ty::List(x) => Ty::List(go(x)),
        Ty::Task(x) => Ty::Task(go(x)),
        Ty::Set(x) => Ty::Set(go(x)),
        Ty::Res(a, b) => Ty::Res(go(a), go(b)),
        Ty::Map(a, b) => Ty::Map(go(a), go(b)),
        Ty::Generic(n, xs) => Ty::Generic(n.clone(), xs.iter().map(|x| subst(x, s)).collect()),
        other => other.clone(),
    }
}

#[derive(Clone)]
pub struct Sig {
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub needs: Vec<String>,
    pub module: String, // defining module; empty for builtins
    pub visibility: nerva_parser::Visibility,
    pub class: String, // owning class of a `private` fn; empty for builtins and contract ops
}

pub(crate) fn builtin(name: &str) -> Option<Sig> {
    let (params, ret, needs): (Vec<Ty>, Ty, &[&str]) = match name {
        "now" => (vec![], Ty::Int, &["Clock"]),
        "monotonic_ms" => (vec![], Ty::Int, &["Clock"]),
        "print" => (vec![Ty::Text], Ty::Unit, &["Console"]),
        "read_lines" => (vec![Ty::Text, Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::List(Box::new(Ty::Text))), Box::new(Ty::Text)), &["Filesystem"]),
        "read_file" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["Filesystem"]),
        "read_bytes" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Bytes), Box::new(Ty::Text)), &["Filesystem"]),
        "write_bytes" | "append_bytes" => (vec![Ty::Text, Ty::Bytes], Ty::Res(Box::new(Ty::Unit), Box::new(Ty::Text)), &["Filesystem"]),
        "std_bytes_from_text" => (vec![Ty::Text], Ty::Bytes, &[]),
        "std_bytes_to_text" => (vec![Ty::Bytes], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_bytes_length" => (vec![Ty::Bytes], Ty::Int, &[]),
        "std_bytes_get" => (vec![Ty::Bytes, Ty::Int], Ty::Opt(Box::new(Ty::Int)), &[]),
        "std_bytes_slice" => (vec![Ty::Bytes, Ty::Int, Ty::Int], Ty::Bytes, &[]),
        "std_bytes_concat" => (vec![Ty::Bytes, Ty::Bytes], Ty::Bytes, &[]),
        "std_bytes_from_list" => (vec![Ty::List(Box::new(Ty::Int))], Ty::Res(Box::new(Ty::Bytes), Box::new(Ty::Text)), &[]),
        "std_bytes_to_list" => (vec![Ty::Bytes], Ty::List(Box::new(Ty::Int)), &[]),
        "std_bytes_hex" | "std_bytes_base64" => (vec![Ty::Bytes], Ty::Text, &[]),
        "std_bytes_from_hex" | "std_bytes_from_base64" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Bytes), Box::new(Ty::Text)), &[]),
        "to_text" => (vec![Ty::Int], Ty::Text, &[]),
        "to_decimal" => (vec![Ty::Int], Ty::Dec, &[]),
        "decimal_to_text" => (vec![Ty::Dec], Ty::Text, &[]),
        "write_file" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Unit), Box::new(Ty::Text)), &["Filesystem"]),
        "temp_path" => (vec![Ty::Text], Ty::Text, &["Filesystem"]),
        "count" => (vec![Ty::List(Box::new(Ty::Any))], Ty::Int, &[]),
        "std_split_text" => (vec![Ty::Text, Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "range" => (vec![Ty::Int], Ty::List(Box::new(Ty::Int)), &[]),
        "contains" => (vec![Ty::List(Box::new(Ty::Text)), Ty::Text], Ty::Bool, &[]),
        "to_integer" => (vec![Ty::Text], Ty::Opt(Box::new(Ty::Int)), &[]),
        "std_starts_with" => (vec![Ty::Text, Ty::Text], Ty::Bool, &[]),
        "std_remove_prefix" => (vec![Ty::Text, Ty::Text], Ty::Text, &[]),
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
        "state_delete" => (vec![Ty::Text], Ty::Unit, &["State"]),
        "state_keys" => (vec![], Ty::List(Box::new(Ty::Text)), &["State"]),
        "env_or" => (vec![Ty::Text, Ty::Text], Ty::Text, &["Env"]),
        "http_serve" => (vec![Ty::Int, Ty::Text, Ty::Int], Ty::Unit, &["Http"]),
        "tcp_serve" => (vec![Ty::Int, Ty::Text, Ty::Int], Ty::Unit, &["Net"]),
        "std_json_at" | "std_json_text_at" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::Text))), Box::new(Ty::Text)), &[]),
        "std_json_integer_at" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::Int))), Box::new(Ty::Text)), &[]),
        "std_json_decimal_at" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::Dec))), Box::new(Ty::Text)), &[]),
        "std_json_bool_at" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::Bool))), Box::new(Ty::Text)), &[]),
        "std_json_length_at" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::Int))), Box::new(Ty::Text)), &[]),
        "std_json_keys_at" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::List(Box::new(Ty::Text))))), Box::new(Ty::Text)), &[]),
        "std_json_set_at" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_json_remove_at" | "std_json_merge" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_json_compact" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_json_get" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "std_json_kind" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "std_json_items" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "std_json_kinds" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "std_json_array" => (vec![Ty::List(Box::new(Ty::Text))], Ty::Text, &[]),
        "std_date_valid" => (vec![Ty::Text], Ty::Bool, &[]),
        "std_date_make" => (vec![Ty::Int, Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_date_year" | "std_date_month" | "std_date_day" | "std_date_weekday" | "std_date_to_unix" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_date_add_days" => (vec![Ty::Text, Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_date_diff_days" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_date_from_unix" => (vec![Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_url_scheme" | "std_url_host" | "std_url_path" | "std_url_query" | "std_url_fragment" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_url_port" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::Int))), Box::new(Ty::Text)), &[]),
        "std_query_encode" => (vec![Ty::List(Box::new(Ty::Text)), Ty::List(Box::new(Ty::Text))], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_percent_encode" => (vec![Ty::Text], Ty::Text, &[]),
        "std_percent_decode" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_query_get" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::Text))), Box::new(Ty::Text)), &[]),
        "std_query_keys" => (vec![Ty::Text], Ty::Res(Box::new(Ty::List(Box::new(Ty::Text))), Box::new(Ty::Text)), &[]),
        "std_parse_int" => (vec![Ty::Text, Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_text_before" | "std_text_after" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "std_pad_right" => (vec![Ty::Text, Ty::Int, Ty::Text], Ty::Text, &[]),
        "std_truncate" => (vec![Ty::Text, Ty::Int], Ty::Text, &[]),
        "std_duration_format" => (vec![Ty::Int], Ty::Text, &[]),
        "std_duration_parse" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_pad_left" => (vec![Ty::Text, Ty::Int, Ty::Text], Ty::Text, &[]),
        "std_eq_ignore_case" => (vec![Ty::Text, Ty::Text], Ty::Bool, &[]),
        "std_last_index_of" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Int)), &[]),
        "std_path_parent" | "std_path_file_name" | "std_path_normalize" => (vec![Ty::Text], Ty::Text, &[]),
        "std_path_extension" => (vec![Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "std_text_strip_prefix" | "std_text_strip_suffix" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "std_text_count" => (vec![Ty::Text, Ty::Text], Ty::Int, &[]),
        "std_text_lines" | "std_text_words" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "std_text_title_case" => (vec![Ty::Text], Ty::Text, &[]),
        "std_text_replace_first" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Text, &[]),
        "std_text_parse_bool" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Bool), Box::new(Ty::Text)), &[]),
        "std_text_is_blank" => (vec![Ty::Text], Ty::Bool, &[]),
        "std_path_join" => (vec![Ty::Text, Ty::Text], Ty::Text, &[]),
        "std_hex_encode" | "std_base64_encode" | "std_base64url_encode" => (vec![Ty::Text], Ty::Text, &[]),
        "std_hex_decode" | "std_base64_decode" | "std_base64url_decode" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_http_get" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["HttpClient"]),
        "std_http_post" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["HttpClient"]),
        "std_http_get_bytes" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Bytes), Box::new(Ty::Text)), &["HttpClient"]),
        "std_http_post_bytes" => (vec![Ty::Text, Ty::Text, Ty::Bytes], Ty::Res(Box::new(Ty::Bytes), Box::new(Ty::Text)), &["HttpClient"]),
        "std_process_run" => (vec![Ty::Text, Ty::List(Box::new(Ty::Text))], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["Process"]),
        "std_process_run_within" => (vec![Ty::Text, Ty::List(Box::new(Ty::Text)), Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["Process"]),
        "std_log_write" => (vec![Ty::Text, Ty::Text], Ty::Unit, &["Logging"]),
        "std_log_lines" => (vec![], Ty::List(Box::new(Ty::Text)), &["Logging"]),
        "std_random_uuid" => (vec![], Ty::Text, &["Crypto"]),
        "std_random_token" => (vec![Ty::Int], Ty::Text, &["Crypto"]),
        "std_group_by" | "std_count_by" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::Any, &[]),
        "std_clamp" => (vec![Ty::Int, Ty::Int, Ty::Int], Ty::Int, &[]),
        "std_sign" => (vec![Ty::Int], Ty::Int, &[]),
        "std_isqrt" => (vec![Ty::Int], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_lcm" => (vec![Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_sum" => (vec![Ty::List(Box::new(Ty::Int))], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_sum_decimal" => (vec![Ty::List(Box::new(Ty::Dec))], Ty::Res(Box::new(Ty::Dec), Box::new(Ty::Text)), &[]),
        "std_min_decimal" | "std_max_decimal" => (vec![Ty::List(Box::new(Ty::Dec))], Ty::Opt(Box::new(Ty::Dec)), &[]),
        "std_min_of" | "std_max_of" => (vec![Ty::List(Box::new(Ty::Int))], Ty::Opt(Box::new(Ty::Int)), &[]),
        "std_div_euclid" | "std_rem_euclid" | "std_gcd" | "std_checked_add" | "std_checked_sub" | "std_checked_mul" | "std_checked_div" | "std_checked_rem" | "std_pow" => (vec![Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_saturating_add" | "std_saturating_sub" => (vec![Ty::Int, Ty::Int], Ty::Int, &[]),
        "std_parse_decimal" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Dec), Box::new(Ty::Text)), &[]),
        "std_is_digit" | "std_is_alpha" | "std_is_alphanumeric" | "std_is_upper" | "std_is_lower" | "std_is_space" | "std_is_punctuation" => (vec![Ty::Text], Ty::Bool, &[]),
        "std_digit_value" => (vec![Ty::Text], Ty::Opt(Box::new(Ty::Int)), &[]),
        "std_regex_valid" => (vec![Ty::Text], Ty::Bool, &[]),
        "std_regex_matches" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Bool), Box::new(Ty::Text)), &[]),
        "std_regex_find" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::Text))), Box::new(Ty::Text)), &[]),
        "std_regex_find_all" | "std_regex_split" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::List(Box::new(Ty::Text))), Box::new(Ty::Text)), &[]),
        "std_regex_captures" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Opt(Box::new(Ty::List(Box::new(Ty::Text))))), Box::new(Ty::Text)), &[]),
        "std_regex_replace" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_regex_escape" => (vec![Ty::Text], Ty::Text, &[]),
        "std_error_wrap" => (vec![Ty::Text, Ty::Text], Ty::Text, &[]),
        "std_error_outer" | "std_error_root" => (vec![Ty::Text], Ty::Text, &[]),
        "std_error_chain" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "std_error_unwrap" => (vec![Ty::Text], Ty::Opt(Box::new(Ty::Text)), &[]),
        "std_jsonl_parse" => (vec![Ty::Text], Ty::Res(Box::new(Ty::List(Box::new(Ty::Text))), Box::new(Ty::Text)), &[]),
        "std_jsonl_write" => (vec![Ty::List(Box::new(Ty::Text))], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_jsonl_to_array" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_jsonl_from_array" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_sha512" => (vec![Ty::Text], Ty::Text, &[]),
        "std_crc32" => (vec![Ty::Text], Ty::Int, &[]),
        "std_sha256" => (vec![Ty::Text], Ty::Text, &[]),
        "std_hmac_sha256" => (vec![Ty::Text, Ty::Text], Ty::Text, &[]),
        "std_sha256_bytes" | "std_sha512_bytes" => (vec![Ty::Bytes], Ty::Text, &[]),
        "std_crc32_bytes" => (vec![Ty::Bytes], Ty::Int, &[]),
        "std_hmac_sha256_bytes" => (vec![Ty::Bytes, Ty::Bytes], Ty::Text, &[]),
        "std_secure_equals" => (vec![Ty::Text, Ty::Text], Ty::Bool, &[]),
        "std_rsa_verify_sha256" => (vec![Ty::Text, Ty::Text, Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Bool), Box::new(Ty::Text)), &[]),
        "std_date_format_timestamp" => (vec![Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_date_day_of_year" | "std_date_quarter" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_date_start_of_month" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_date_months_between" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_date_is_weekend" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Bool), Box::new(Ty::Text)), &[]),
        "std_date_iso_week" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_date_add_business_days" => (vec![Ty::Text, Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_offset_parse" | "std_rfc3339_parse" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_zone_valid" => (vec![Ty::Text], Ty::Bool, &[]),
        "std_zone_offset" => (vec![Ty::Text, Ty::Int], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_zone_to_unix" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_offset_format" => (vec![Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_rfc3339_format" | "std_local_date" | "std_local_time" => (vec![Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_date_is_leap" => (vec![Ty::Int], Ty::Bool, &[]),
        "std_date_days_in_month" => (vec![Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_date_end_of_month" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_date_add_months" => (vec![Ty::Text, Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_timestamp_add" => (vec![Ty::Text, Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_timestamp_diff" => (vec![Ty::Text, Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_date_parse_timestamp" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Int), Box::new(Ty::Text)), &[]),
        "std_router_handle" => (vec![Ty::List(Box::new(Ty::Named("RouteEntry".into()))), Ty::Text, Ty::Text, Ty::Text, Ty::Text], Ty::Named("HttpResponse".into()), &[]),
        "std_option_unwrap_or" | "std_result_unwrap_or" => (vec![Ty::Any, Ty::Any], Ty::Any, &[]),
        "std_option_is_some" | "std_option_is_none" | "std_result_is_ok" | "std_result_is_err" => (vec![Ty::Any], Ty::Bool, &[]),
        "std_result_ok" | "std_result_error" => (vec![Ty::Any], Ty::Any, &[]),
        "std_map_new" | "std_set_new" => (vec![], Ty::Any, &[]),
        "std_map_set" => (vec![Ty::Any, Ty::Any, Ty::Any], Ty::Any, &[]),
        "std_map_get" | "std_map_remove" | "std_set_add" | "std_set_remove" | "std_set_union" | "std_set_difference" => (vec![Ty::Any, Ty::Any], Ty::Any, &[]),
        "std_map_has" | "std_set_has" => (vec![Ty::Any, Ty::Any], Ty::Bool, &[]),
        "std_map_keys" | "std_map_values" | "std_set_items" => (vec![Ty::Any], Ty::Any, &[]),
        "std_map_count" | "std_set_count" => (vec![Ty::Any], Ty::Int, &[]),
        "std_fixed" => (vec![Ty::Dec, Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_bytes" | "std_ordinal" => (vec![Ty::Int], Ty::Text, &[]),
        "std_percent" => (vec![Ty::Int, Ty::Int, Ty::Int], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_thousands" => (vec![Ty::Int, Ty::Text], Ty::Text, &[]),
        "std_csv_parse" => (vec![Ty::Text], Ty::Res(Box::new(Ty::List(Box::new(Ty::List(Box::new(Ty::Text))))), Box::new(Ty::Text)), &[]),
        "std_csv_write" => (vec![Ty::List(Box::new(Ty::List(Box::new(Ty::Text))))], Ty::Text, &[]),
        "std_json_pretty" => (vec![Ty::Text], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &[]),
        "std_to_json" => (vec![Ty::Any], Ty::Text, &[]),
        "std_from_json" | "std_from_json_list" => (vec![Ty::Text, Ty::Any], Ty::Res(Box::new(Ty::Any), Box::new(Ty::Text)), &[]),
        "std_json_valid" => (vec![Ty::Text], Ty::Bool, &[]),
        "std_json_set" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Text, &[]),
        "s3_presign" => (vec![Ty::Text, Ty::Text, Ty::Int], Ty::Text, &["Env", "Clock"]),
        "std_join_text" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Text], Ty::Text, &[]),
        "row_fields" => (vec![Ty::Int, Ty::Int], Ty::List(Box::new(Ty::Opt(Box::new(Ty::Text)))), &["Native"]),
        "mutex" => (vec![], Ty::Mutex, &[]),
        "rwlock" => (vec![], Ty::RwLock, &[]),
        "args" => (vec![], Ty::List(Box::new(Ty::Text)), &["Args"]),
        "read_stdin" => (vec![], Ty::Res(Box::new(Ty::Text), Box::new(Ty::Text)), &["Console"]),
        "out" | "err" => (vec![Ty::Text], Ty::Unit, &["Console"]),
        "length" | "std_text_bytes" => (vec![Ty::Text], Ty::Int, &[]),
        "crc32" => (vec![Ty::Text], Ty::Int, &[]),
        "bit_and" | "bit_or" | "bit_xor" | "shift_left" | "shift_right" => (vec![Ty::Int, Ty::Int], Ty::Int, &[]),
        "std_char_code" => (vec![Ty::Text], Ty::Int, &[]),
        "std_char_from" => (vec![Ty::Int], Ty::Text, &[]),
        "env_get" => (vec![Ty::Text], Ty::Opt(Box::new(Ty::Text)), &["Env"]),
        "env_list" => (vec![], Ty::List(Box::new(Ty::Text)), &["Env"]),
        "std_translate" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Text, &[]),
        "std_delete_chars" | "std_squeeze_chars" => (vec![Ty::Text, Ty::Text], Ty::Text, &[]),
        "std_zip_text" => (vec![Ty::List(Box::new(Ty::Text)), Ty::List(Box::new(Ty::Text)), Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "std_sort_lines" => (vec![Ty::List(Box::new(Ty::Text)), Ty::Bool, Ty::Bool, Ty::Bool], Ty::List(Box::new(Ty::Text)), &[]),
        "std_reject_prefix" => (vec![Ty::List(Box::new(Ty::Text)), Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "std_trim" | "std_upper" | "std_lower" => (vec![Ty::Text], Ty::Text, &[]),
        "std_ends_with" | "std_contains_text" => (vec![Ty::Text, Ty::Text], Ty::Bool, &[]),
        "std_find" => (vec![Ty::Text, Ty::Text], Ty::Opt(Box::new(Ty::Int)), &[]),
        "std_substring" => (vec![Ty::Text, Ty::Int, Ty::Int], Ty::Text, &[]),
        "std_replace" => (vec![Ty::Text, Ty::Text, Ty::Text], Ty::Text, &[]),
        "std_chars" => (vec![Ty::Text], Ty::List(Box::new(Ty::Text)), &[]),
        "std_repeat" => (vec![Ty::Text, Ty::Int], Ty::Text, &[]),
        "std_compare" => (vec![Ty::Text, Ty::Text], Ty::Int, &[]),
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
        "std_sort_by_desc" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::List(Box::new(Ty::Any)), &[]),
        "std_sort_by" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::List(Box::new(Ty::Any)), &[]),
        "std_try_fold" | "std_map_with" => (vec![Ty::Any, Ty::Any, Ty::Any], Ty::Any, &[]),
        "std_result_map_err" => (vec![Ty::Any, Ty::Any], Ty::Any, &[]),
        "std_find_by" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any, Ty::Any], Ty::Opt(Box::new(Ty::Any)), &[]),
        "std_filter_by" | "std_remove_by" | "std_replace_by" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any, Ty::Any], Ty::List(Box::new(Ty::Any)), &[]),
        "std_list_get_or" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Int, Ty::Any], Ty::Any, &[]),
        "std_index_of" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::Opt(Box::new(Ty::Int)), &[]),
        "fold" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any, Ty::Any], Ty::Any, &[]),
        "all" | "any" => (vec![Ty::List(Box::new(Ty::Any)), Ty::Any], Ty::Bool, &[]),
        "std_sort_text" => (vec![Ty::List(Box::new(Ty::Text))], Ty::List(Box::new(Ty::Text)), &[]),
        "std_sort_integer" => (vec![Ty::List(Box::new(Ty::Int))], Ty::List(Box::new(Ty::Int)), &[]),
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
    Some(Sig { params, ret, needs: needs.iter().map(|s| s.to_string()).collect(), module: String::new(), visibility: nerva_parser::Visibility::Public, class: String::new() })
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
        "FixedToken" => Some(("Crypto", vec![Ty::Text])),
        "FixedStdin" => Some(("Console", vec![Ty::Text])),
        "MemConsole" => Some(("Console", vec![])),
        "MemLog" => Some(("Logging", vec![])),
        "FixedProcess" => Some(("Process", vec![Ty::Text])),
        "FixedHttpClient" => Some(("HttpClient", vec![Ty::Text])),
        "MemState" => Some(("State", vec![])),
        "MemFs" => Some(("Filesystem", vec![])),
        "MemHttp" => Some(("Http", vec![])),
        "MemNet" => Some(("Net", vec![])),
        "RealNative" => Some(("Native", vec![])),
        "RealDatabase" => Some(("Database", vec![])),
        _ => None,
    }
}

pub const DOUBLES: [&str; 18] = ["FixedHttpClient", "FixedClock", "FixedConfig", "MemConfig", "FixedEnv", "FixedArgs", "FixedRandom", "FixedToken", "FixedStdin", "MemConsole", "MemLog", "FixedProcess", "MemState", "MemFs", "MemHttp", "MemNet", "RealNative", "RealDatabase"];

/// True when some test double provides `cap` (drives the coverage "no test double" label).
pub fn has_double(cap: &str) -> bool {
    DOUBLES
        .iter()
        .any(|p| provider(p).is_some_and(|(c, _)| c == cap))
}

/// Ambient-authority paths the checker rejects, mapped to the capability to declare instead.
pub(crate) fn ambient(head: &str) -> Option<&'static str> {
    match head {
        "fs" => Some("Filesystem"),
        "time" => Some("Clock"),
        "io" => Some("Console"),
        "net" => Some("Net"),
        "os" => Some("Process"),
        "env" => Some("Env"),
        "rand" => Some("Random"),
        _ => None,
    }
}

/// Built-ins that read the process environment or load the config store (E0606 outside the composition root).
pub const RAW_ENV: &[&str] = &["env_or", "env_get", "env_list", "args", "config_load"];
