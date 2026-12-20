use super::*;
use crate::config::Kind;

/// A runtime primitive's failure becomes the interpreter's one failure kind.
fn rt(r: Result<Value, RtError>) -> R {
    r.map_err(Ctl::from)
}

impl<'a> Interp<'a> {
    /// `Class(a, b)`: the arguments fill the fields without an initialiser in order; the others run their initialiser
    /// (no `self`, no other field, so an empty scope), all in declaration order.
    fn construct(&mut self, class: &str, decls: &[&FieldDecl], args: Vec<Value>) -> R {
        let mut args = args.into_iter();
        let mut fields = Vec::with_capacity(decls.len());
        for d in decls {
            let v = match &d.init {
                Some(init) => {
                    let saved = std::mem::replace(&mut self.env, vec![Scope::default()]);
                    let r = self.eval(init);
                    self.env = saved;
                    r?
                }
                None => args.next().ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("`{class}` constructor needs a value for `{}`", d.name)))?,
            };
            fields.push((d.name.clone(), v));
        }
        Ok(Value::Obj(ObjRef(Arc::new(ObjData { class: class.to_string(), fields: Mutex::new(fields) }))))
    }

    pub(crate) fn call(&mut self, name: &str, args: Vec<Value>) -> R {
        self.dispatch(name, args, false)
    }

    /// Like `call`, but a user function is not run: it comes back as `Ctl::Tail` for the trampoline in `dispatch`.
    pub(super) fn call_tail(&mut self, name: &str, args: Vec<Value>) -> R {
        self.dispatch(name, args, true)
    }

    /// `Class.f` when only an ancestor defines `f` (`extends`): the nearest definition above `Class`.
    fn inherited_fn(&self, name: &str) -> Option<&'a FnDecl> {
        let (class, f) = name.split_once('.')?;
        let mut cur = self.records.get(class)?.extends.as_deref();
        for _ in 0..64 {
            let c = cur?;
            if let Some(d) = self.fns.get(format!("{c}.{f}").as_str()) {
                return Some(d);
            }
            cur = self.records.get(c)?.extends.as_deref();
        }
        None
    }

    /// The field declarations of a class, ancestors first.
    fn chain_decls(&self, class: &str) -> Vec<&'a FieldDecl> {
        let mut chain = vec![];
        let mut cur = Some(class);
        for _ in 0..64 {
            let Some(r) = cur.and_then(|c| self.records.get(c)) else { break };
            chain.push(r.class.iter().flatten().collect::<Vec<&'a FieldDecl>>());
            cur = r.extends.as_deref();
        }
        chain.into_iter().rev().flatten().collect()
    }

    pub(super) fn user_fn(&self, name: &str) -> Result<&'a FnDecl, Ctl> {
        if let Some(f) = self.fns.get(name).copied().or_else(|| self.inherited_fn(name)) {
            return Ok(f);
        }
        if let Some((contract, op)) = name.split_once('.') {
            let imp = self.bindings.get(contract).ok_or_else(|| Ctl::Fail(ErrorKind::Capability, format!("no binding for `{contract}`")))?;
            self.impls[imp.as_str()].fns.iter().find(|f| f.name == op).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("`{imp}` has no `{op}`")))
        } else {
            Err(Ctl::Fail(ErrorKind::Internal, format!("unknown fn `{name}`")))
        }
    }

    fn dispatch(&mut self, name: &str, mut args: Vec<Value>, tail: bool) -> R {
        match name {
            // `Class.method` and `Record.field` are never built-ins: skip the long list of name comparisons below
            _ if name.contains('.') => {}
            "map" | "filter" | "all" | "any" | "fold" | "std_group_by" | "std_count_by" | "std_sort_by" | "std_sort_by_desc" | "std_find_by" | "std_filter_by" | "std_remove_by" | "std_replace_by" | "std_result_map_err" | "std_try_fold" | "std_map_with" if !self.fns.contains_key(name) => return self.hof(name, &args),
            "std_list_get_or" if !self.fns.contains_key(name) => {
                let (Value::List(xs), Value::Int(i)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "get_or needs a list and an index".into())) };
                return Ok(usize::try_from(*i).ok().and_then(|i| xs.get(i)).cloned().unwrap_or_else(|| args[2].clone()));
            }
            "std_index_of" if !self.fns.contains_key(name) => return self.index_of(&args),
            "Some" => return Ok(Value::SomeV(Box::new(args.remove(0)))),
            "Ok" => return Ok(Value::OkV(Box::new(args.remove(0)))),
            "Err" => return Ok(Value::ErrV(Box::new(args.remove(0)))),
            "raw" => return Ok(args.remove(0)),
            "std_date_valid" | "std_date_make" | "std_date_year" | "std_date_month" | "std_date_day" | "std_date_weekday" | "std_date_add_days" | "std_date_diff_days" | "std_date_from_unix" | "std_date_is_leap" | "std_offset_parse" | "std_offset_format" | "std_rfc3339_parse" | "std_rfc3339_format" | "std_local_date" | "std_local_time" | "std_date_is_weekend" | "std_date_iso_week" | "std_date_add_business_days" | "std_date_day_of_year" | "std_date_quarter" | "std_date_start_of_month" | "std_date_months_between" | "std_date_days_in_month" | "std_date_end_of_month" | "std_date_add_months" | "std_timestamp_add" | "std_timestamp_diff" | "std_date_to_unix" | "std_date_format_timestamp" | "std_date_parse_timestamp" if !self.fns.contains_key(name) => return rt(nerva_runtime::datetime::call(name, &args)),
            "std_percent_encode" | "std_percent_decode" | "std_query_get" | "std_query_keys" | "std_query_encode" | "std_url_scheme" | "std_url_host" | "std_url_port" | "std_url_path" | "std_url_query" | "std_url_fragment" if !self.fns.contains_key(name) => return rt(nerva_runtime::url::call(name, &args)),
            "std_hex_encode" | "std_hex_decode" | "std_base64_encode" | "std_base64_decode" | "std_base64url_encode" | "std_base64url_decode" | "std_random_token" | "std_random_uuid" if !self.fns.contains_key(name) => return self.encoding(name, &args),
            "std_regex_valid" | "std_regex_matches" | "std_regex_find" | "std_regex_find_all" | "std_regex_captures" | "std_regex_replace" | "std_regex_split" | "std_regex_escape" if !self.fns.contains_key(name) => return rt(nerva_runtime::regexops::call(name, &args)),
            "std_error_wrap" | "std_error_outer" | "std_error_root" | "std_error_chain" | "std_error_unwrap" if !self.fns.contains_key(name) => return rt(nerva_runtime::errorops::call(name, &args)),
            "std_jsonl_parse" | "std_jsonl_write" | "std_jsonl_to_array" | "std_jsonl_from_array" if !self.fns.contains_key(name) => return rt(nerva_runtime::jsonlines::call(name, &args)),
            "std_duration_format" | "std_duration_parse" if !self.fns.contains_key(name) => return rt(nerva_runtime::durations::call(name, &args)),
            "std_clamp" | "std_checked_add" | "std_checked_sub" | "std_checked_mul" | "std_sign" | "std_isqrt" | "std_lcm" | "std_sum" | "std_sum_decimal" | "std_min_decimal" | "std_max_decimal" | "std_min_of" | "std_max_of" | "std_div_euclid" | "std_rem_euclid" | "std_gcd" | "std_checked_div" | "std_checked_rem" | "std_pow" | "std_saturating_add" | "std_saturating_sub" | "std_parse_decimal" if !self.fns.contains_key(name) => return rt(nerva_runtime::numops::call(name, &args)),
            "std_is_digit" | "std_is_alpha" | "std_is_alphanumeric" | "std_is_upper" | "std_is_lower" | "std_is_space" | "std_is_punctuation" | "std_digit_value" if !self.fns.contains_key(name) => return rt(nerva_runtime::chars::call(name, &args)),
            "std_sha256" | "std_sha512" | "std_crc32" | "std_hmac_sha256" | "std_sha256_bytes" | "std_sha512_bytes" | "std_crc32_bytes" | "std_hmac_sha256_bytes" | "std_secure_equals" | "std_rsa_verify_sha256" if !self.fns.contains_key(name) => return rt(nerva_runtime::hashops::call(name, &args)),
            n if n.starts_with("std_bytes_") && !self.fns.contains_key(n) => return rt(nerva_runtime::bytes::call(name, &args)),
            n if n.starts_with("std_map_") || n.starts_with("std_set_") || n.starts_with("std_option_") || n.starts_with("std_result_") => return rt(nerva_runtime::collections::call(name, &args)),
            "std_fixed" | "std_thousands" | "std_bytes" | "std_ordinal" | "std_percent" if !self.fns.contains_key(name) => return rt(nerva_runtime::fmtops::call(name, &args)),
            "std_csv_parse" | "std_csv_write" if !self.fns.contains_key(name) => return rt(nerva_runtime::csv::call(name, &args)),
            "std_json_at" | "std_json_text_at" | "std_json_integer_at" | "std_json_decimal_at" | "std_json_bool_at" | "std_json_length_at" | "std_json_keys_at" | "std_json_set_at" | "std_json_remove_at" | "std_json_merge" | "std_json_compact" if !self.fns.contains_key(name) => return rt(nerva_runtime::jsonpath::call(name, &args)),
            "std_json_pretty" if !self.fns.contains_key(name) => return self.json_pretty(&args),
            "std_router_handle" if !self.fns.contains_key(name) => return self.router(&args),
            "std_to_json" | "std_from_json" | "std_from_json_list" if !self.fns.contains_key(name) => return self.json(name, &args),
            "to_decimal" => {
                return match &args[0] {
                    Value::Int(n) => Ok(Value::Dec(*n as i128, 0)),
                    _ => Err(Ctl::Fail(ErrorKind::Internal, "to_decimal needs an integer".into())),
                };
            }
            "decimal_to_text" => {
                let Value::Dec(m, s) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "decimal_to_text needs a decimal".into())) };
                let digits = format!("{:0>width$}", m.unsigned_abs(), width = *s as usize + 1);
                let (int, frac) = digits.split_at(digits.len() - *s as usize);
                let sign = if *m < 0 { "-" } else { "" };
                return Ok(Value::Str(if *s == 0 { format!("{sign}{int}") } else { format!("{sign}{int}.{frac}") }));
            }
            "to_text" => {
                return match &args[0] {
                    Value::Int(n) => Ok(Value::Str(n.to_string())),
                    _ => Err(Ctl::Fail(ErrorKind::Internal, "to_text needs an integer".into())),
                };
            }
            "monotonic_ms" => {
                // milliseconds on a clock that never goes back, for measuring elapsed time; the origin is unspecified. Under `FixedClock(n)` it is `n * 1000`.
                return match (self.caps.clock, self.caps.host) {
                    (Some(n), _) => Ok(Value::Int(n.saturating_mul(1000))),
                    (None, true) => {
                        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                        Ok(Value::Int(START.get_or_init(std::time::Instant::now).elapsed().as_millis() as i64))
                    }
                    _ => Err(Ctl::Fail(ErrorKind::Capability, "Clock is not available".into())),
                };
            }
            "now" => {
                return match (self.caps.clock, self.caps.host) {
                    (Some(n), _) => Ok(Value::Int(n)),
                    (None, true) => Ok(Value::Int(
                        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64),
                    )),
                    _ => Err(Ctl::Fail(ErrorKind::Capability, "Clock is not available".into())),
                };
            }
            "std_zone_valid" | "std_zone_offset" | "std_zone_to_unix" if !self.fns.contains_key(name) => return rt(nerva_runtime::zones::call(name, &args)),
            "std_http_get" | "std_http_post" | "std_http_get_bytes" | "std_http_post_bytes" if !self.fns.contains_key(name) => return self.webclient(name, &args),
            "std_process_run" | "std_process_run_within" if !self.fns.contains_key(name) => return self.process(name, &args),
            "std_log_write" if !self.fns.contains_key(name) => {
                let (Value::Str(level), Value::Str(msg)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "log needs a level and a message".into())) };
                match &self.caps.logs {
                    Some(l) => l.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{level} {msg}")),
                    None if self.caps.host => eprintln!("{level} {msg}"),
                    None => {}
                }
                return Ok(Value::Unit);
            }
            "std_log_lines" if !self.fns.contains_key(name) => {
                let l = self.caps.logs.as_ref().map(|l| l.lock().unwrap_or_else(|e| e.into_inner()).clone()).unwrap_or_default();
                return Ok(Value::list(l.into_iter().map(Value::Str).collect()));
            }
            "print" => {
                if let (true, Value::Str(s)) = (self.caps.host, &args[0]) {
                    println!("{s}");
                }
                return Ok(Value::Unit);
            }
            "args" | "env_get" | "env_list" | "read_stdin" | "out" | "err" | "random_int" => return self.io(name, &args),
            "append_file" | "remove_file" | "remove_dir" | "create_dir" | "create_dir_all" | "rename" | "copy_file" | "list_dir" | "path_kind" | "file_size" | "read_link" | "canonicalize" | "current_dir" | "make_link" | "touch" => return self.fs(name, &args),
            "read_bytes" | "write_bytes" | "append_bytes" => return self.bytes_io(name, &args),
            "std_split_text" => {
                let (Value::Str(t), Value::Str(sep)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "split_text needs text and a separator".into())) };
                if sep.is_empty() {
                    return Err(Ctl::Fail(ErrorKind::Internal, "split_text needs a non-empty separator".into()));
                }
                return Ok(Value::list(t.split(sep.as_str()).map(|w| Value::Str(w.into())).collect()));
            }
            "range" => {
                let Value::Int(n) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "range needs an integer".into())) };
                return Ok(Value::list((0..*n).map(Value::Int).collect()));
            }
            "contains" => {
                let (Value::List(l), x) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "contains needs a list".into())) };
                return Ok(Value::Bool(l.contains(x)));
            }
            "to_integer" => {
                let Value::Str(t) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "to_integer needs text".into())) };
                return Ok(t.parse::<i64>().map_or(Value::NoneV, |n| Value::SomeV(Box::new(Value::Int(n)))));
            }
            "std_starts_with" => {
                let (Value::Str(t), Value::Str(p)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "starts_with needs text".into())) };
                return Ok(Value::Bool(t.starts_with(p.as_str())));
            }
            "std_remove_prefix" => {
                let (Value::Str(t), Value::Str(p)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "strip_prefix needs text".into())) };
                return Ok(Value::Str(t.strip_prefix(p.as_str()).unwrap_or(t).to_string()));
            }
            "sql_text" => {
                let Value::Str(t) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "sql_text needs text".into())) };
                return Ok(Value::Str(sql_quote(t)));
            }
            "column" => {
                let (Value::List(l), Value::Int(i)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "column needs a list and an integer".into())) };
                return Ok(Value::Str(match l.get(*i as usize) {
                    Some(Value::Str(s)) => s.clone(),
                    Some(Value::SomeV(x)) => if let Value::Str(s) = &**x { s.clone() } else { String::new() },
                    _ => String::new(),
                }));
            }
            "state_get" | "state_set" => {
                let (Value::Str(k), Value::Str(v)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text").into())) };
                let mut m = self.caps.state.lock().unwrap_or_else(|e| e.into_inner());
                if name == "state_set" {
                    m.insert(k.clone(), v.clone());
                    return Ok(Value::Unit);
                }
                return Ok(Value::Str(m.get(k).cloned().unwrap_or_else(|| v.clone())));
            }
            "state_delete" => {
                let Value::Str(k) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "state_delete needs text".into())) };
                self.caps.state.lock().unwrap_or_else(|e| e.into_inner()).remove(k);
                return Ok(Value::Unit);
            }
            "state_keys" => {
                let mut ks: Vec<String> = self.caps.state.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect();
                ks.sort();
                return Ok(Value::List(ks.into_iter().map(Value::Str).collect::<Vec<_>>().into()));
            }
            "env_or" => {
                let (Value::Str(k), Value::Str(d)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "env_or needs text".into())) };
                // only the real machine has an environment; a test sees the default, or its FixedEnv
                if let Some(e) = &self.caps.env {
                    return Ok(Value::Str(e.get(k).cloned().unwrap_or_else(|| d.clone())));
                }
                return Ok(Value::Str(if self.caps.host { std::env::var(k).unwrap_or_else(|_| d.clone()) } else { d.clone() }));
            }
            "config_load" => {
                let strs = |v: &Value| match v {
                    Value::List(l) => l.iter().map(|x| if let Value::Str(s) = x { Ok(s.clone()) } else { Err(Ctl::Fail(ErrorKind::Internal, "config_load needs lists of text".into())) }).collect::<Result<Vec<_>, _>>(),
                    _ => Err(Ctl::Fail(ErrorKind::Internal, "config_load needs lists of text".into())),
                };
                let (entries, schema) = (strs(&args[0])?, strs(&args[1])?);
                let mut cell = self.caps.config.lock().unwrap_or_else(|e| e.into_inner());
                if cell.is_some() {
                    return Err(Ctl::Fail(ErrorKind::Config, "config already loaded".into()));
                }
                return Ok(match ConfigStore::load(&entries, &schema) {
                    Ok(s) => {
                        *cell = Some(s);
                        Value::OkV(Box::new(Value::Unit))
                    }
                    Err(problems) => Value::ErrV(Box::new(Value::Str(problems))),
                });
            }
            "config_text" | "config_integer" | "config_bool" | "config_secret" => {
                let Value::Str(key) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))) };
                let kind = match name {
                    "config_text" => Kind::Text,
                    "config_integer" => Kind::Integer,
                    "config_bool" => Kind::Bool,
                    _ => Kind::Secret,
                };
                let cell = self.caps.config.lock().unwrap_or_else(|e| e.into_inner());
                let store = cell.as_ref().ok_or_else(|| Ctl::Fail(ErrorKind::Config, format!("config key `{key}` read before the config was loaded")))?;
                let v = store.get(key, kind).map_err(|m| Ctl::Fail(ErrorKind::Config, m))?;
                return Ok(match kind {
                    Kind::Text => Value::Str(v.into()),
                    Kind::Integer => Value::Int(v.parse().unwrap_or(0)),
                    Kind::Bool => Value::Bool(v == "true"),
                    Kind::Secret => Value::Secret(Secret::new(v)),
                });
            }
            "reveal" => {
                let Value::Secret(s) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "reveal needs a Secret".into())) };
                return Ok(Value::Str(s.reveal().to_string()));
            }
            "http_serve" => {
                let (Value::Int(port), Value::Str(handler), Value::Int(limit)) = (&args[0], &args[1], &args[2]) else { return Err(Ctl::Fail(ErrorKind::Internal, "http_serve needs a port, a handler name and a request limit".into())) };
                if self.caps.http {
                    self.handler_arity(handler)?;
                    return Ok(Value::Unit);
                }
                if !self.caps.host {
                    return Err(Ctl::Fail(ErrorKind::Capability, "http_serve needs the real machine; tests cannot open a port".into()));
                }
                return self.serve(*port, handler, *limit);
            }
            "tcp_serve" => {
                let (Value::Int(port), Value::Str(handler), Value::Int(limit)) = (&args[0], &args[1], &args[2]) else { return Err(Ctl::Fail(ErrorKind::Internal, "tcp_serve needs a port, a handler name and a connection limit".into())) };
                if self.caps.net {
                    self.line_handler_check(handler)?;
                    return Ok(Value::Unit);
                }
                if !self.caps.host {
                    return Err(Ctl::Fail(ErrorKind::Capability, "tcp_serve needs the real machine; tests cannot open a port".into()));
                }
                return self.tcp_serve(*port, handler, *limit);
            }
            "std_json_get" => {
                let (Value::Str(doc), Value::Str(k)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "std_json_get needs text".into())) };
                let found = serde_json::from_str::<serde_json::Value>(doc).ok().and_then(|v| match v.get(k.as_str())? {
                    serde_json::Value::String(s) => Some(s.clone()),
                    serde_json::Value::Number(n) => Some(n.to_string()),
                    serde_json::Value::Bool(b) => Some(b.to_string()),
                    serde_json::Value::Null => None,
                    nested => Some(nested.to_string()),
                });
                return Ok(found.map_or(Value::NoneV, |s| Value::SomeV(Box::new(Value::Str(s)))));
            }
            "std_json_kind" => {
                let (Value::Str(doc), Value::Str(k)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "std_json_kind needs text".into())) };
                // the JSON type of a top-level field, which std_json_get erases; none when the key is absent or doc is not an object
                let kind = serde_json::from_str::<serde_json::Value>(doc).ok().and_then(|v| {
                    Some(match v.get(k.as_str())? {
                        serde_json::Value::String(_) => "string",
                        serde_json::Value::Number(_) => "number",
                        serde_json::Value::Bool(_) => "boolean",
                        serde_json::Value::Null => "null",
                        serde_json::Value::Object(_) => "object",
                        serde_json::Value::Array(_) => "array",
                    })
                });
                return Ok(kind.map_or(Value::NoneV, |s| Value::SomeV(Box::new(Value::Str(s.into())))));
            }
            "std_json_valid" => {
                let Value::Str(doc) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "std_json_valid needs text".into())) };
                return Ok(Value::Bool(serde_json::from_str::<serde_json::Value>(doc).is_ok()));
            }
            "std_json_items" => {
                let Value::Str(doc) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "std_json_items needs text".into())) };
                // a JSON array becomes its elements as text (strings unquoted, objects and arrays as JSON); anything else is empty
                let items = match serde_json::from_str::<serde_json::Value>(doc) {
                    Ok(serde_json::Value::Array(a)) => a.into_iter().map(|v| Value::Str(match v { serde_json::Value::String(s) => s, o => o.to_string() })).collect(),
                    _ => vec![],
                };
                return Ok(Value::List(items.into()));
            }
            "std_json_kinds" => {
                let Value::Str(doc) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "std_json_kinds needs text".into())) };
                // one parse for every element of a JSON array (the per-element form of std_json_kind); anything else is empty
                let kinds = match serde_json::from_str::<serde_json::Value>(doc) {
                    Ok(serde_json::Value::Array(a)) => a.iter().map(|v| Value::Str(match v {
                        serde_json::Value::String(_) => "string",
                        serde_json::Value::Number(_) => "number",
                        serde_json::Value::Bool(_) => "boolean",
                        serde_json::Value::Null => "null",
                        serde_json::Value::Object(_) => "object",
                        serde_json::Value::Array(_) => "array",
                    }.into())).collect(),
                    _ => vec![],
                };
                return Ok(Value::List(kinds.into()));
            }
            "std_json_array" => {
                let Value::List(items) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "std_json_array needs a list of text".into())) };
                // each item becomes a JSON string, escaped once, in one pass
                let strs = items.iter().map(|v| match v { Value::Str(s) => Ok(serde_json::Value::String(s.clone())), _ => Err(Ctl::Fail(ErrorKind::Internal, "std_json_array needs a list of text".into())) }).collect::<Result<Vec<_>, _>>()?;
                return Ok(Value::Str(serde_json::Value::Array(strs).to_string()));
            }
            "std_json_set" => {
                let (Value::Str(doc), Value::Str(k), Value::Str(v)) = (&args[0], &args[1], &args[2]) else { return Err(Ctl::Fail(ErrorKind::Internal, "std_json_set needs text".into())) };
                let mut j: serde_json::Value = serde_json::from_str(doc).map_err(|_| Ctl::Fail(ErrorKind::Internal, "std_json_set: not JSON".into()))?;
                let obj = j.as_object_mut().ok_or_else(|| Ctl::Fail(ErrorKind::Internal, "std_json_set: not a JSON object".into()))?;
                obj.insert(k.clone(), serde_json::Value::String(v.clone()));
                return Ok(Value::Str(j.to_string()));
            }
            "s3_presign" => {
                let (Value::Str(method), Value::Str(key), Value::Int(expires)) = (&args[0], &args[1], &args[2]) else { return Err(Ctl::Fail(ErrorKind::Internal, "s3_presign needs a method, a key and a lifetime".into())) };
                if !self.caps.host {
                    return Err(Ctl::Fail(ErrorKind::Capability, "s3_presign needs the real machine".into()));
                }
                let env = |k: &str| std::env::var(k).map_err(|_| Ctl::Fail(ErrorKind::Config, format!("{k} is not set")));
                let (endpoint, bucket) = (env("S3_ENDPOINT")?, env("S3_BUCKET")?);
                let (scheme, host) = endpoint.split_once("://").ok_or_else(|| Ctl::Fail(ErrorKind::Config, "S3_ENDPOINT must look like https://host".into()))?;
                let region = std::env::var("S3_REGION").unwrap_or_else(|_| "auto".into());
                let (access, secret) = (env("S3_ACCESS_KEY")?, env("S3_SECRET_KEY")?);
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                let creds = s3::Creds { access: &access, secret: &secret, region: &region };
                let path = format!("/{bucket}/{key}");
                return Ok(Value::Str(s3::presign(method, scheme, host.trim_end_matches('/'), &path, &creds, (*expires).clamp(1, 604800) as u64, &s3::amz_date(now))));
            }
            "std_join_text" => {
                let (Value::List(l), Value::Str(sep)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "join_text needs a list and text".into())) };
                // an absent value (SQL NULL) is shown as `NULL`
                let parts: Vec<String> = l.iter().map(|v| match v {
                    Value::Str(s) => s.clone(),
                    Value::SomeV(x) => if let Value::Str(s) = &**x { s.clone() } else { String::new() },
                    Value::NoneV => "NULL".into(),
                    _ => String::new(),
                }).collect();
                return Ok(Value::Str(parts.join(sep)));
            }
            "row_fields" => {
                let (Value::Int(row), Value::Int(n)) = (&args[0], &args[1]) else { return Err(Ctl::Fail(ErrorKind::Internal, "row_fields needs two integers".into())) };
                // shortcut: trusts the caller that `row` is a C `char**` with `n` entries (e.g. a MYSQL_ROW); a wrong address crashes the process
                let fields = (0..*n as usize).map(|i| unsafe {
                    let p = if *row == 0 { std::ptr::null() } else { *(*row as *const *const std::os::raw::c_char).add(i) };
                    if p.is_null() { Value::NoneV } else { Value::SomeV(Box::new(Value::Str(std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()))) }
                });
                return Ok(Value::list(fields.collect()));
            }
            "rwlock" => return Ok(Value::RwLock(RwLockRef(Arc::new(RwLock::new(()))))),
            "pause" => {
                // only the real machine waits; a test is deterministic and fast
                if let (true, Value::Int(ms)) = (self.caps.host, &args[0]) {
                    std::thread::sleep(std::time::Duration::from_millis((*ms).max(0) as u64));
                }
                return Ok(Value::Unit);
            }
            "mutex" => return Ok(Value::Lock(LockRef(Arc::new(Mutex::new(()))))),
            "join" => {
                let Value::Task(t) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "join needs a task".into())) };
                return join_task(t);
            }
            "count" => {
                let Value::List(l) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "count needs a list".into())) };
                return Ok(Value::Int(l.len() as i64));
            }
            "temp_path" => {
                let Value::Str(name) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "bad name".into())) };
                return match (&self.caps.fs, self.caps.host) {
                    (Some(_), _) => Ok(Value::Str(format!("/mem/{name}"))),
                    (None, true) => Ok(Value::Str(std::env::temp_dir().join(name).to_string_lossy().into())),
                    _ => Err(Ctl::Fail(ErrorKind::Capability, "Filesystem is not available".into())),
                };
            }
            "read_lines" => {
                let (Value::Str(path), Value::Int(offset), Value::Int(count)) = (&args[0], &args[1], &args[2]) else { return Err(Ctl::Fail(ErrorKind::Internal, "read_lines needs a path, an offset and a count".into())) };
                let res = match (&self.caps.fs, self.caps.host) {
                    (Some(m), _) => match m.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
                        Some(c) => fs::lines_from(std::io::Cursor::new(c.clone()), *offset, *count),
                        None => Err(format!("{path}: not found")),
                    },
                    (None, true) => std::fs::File::open(path).map_err(fs::oserr).and_then(|f| fs::lines_from(std::io::BufReader::new(f), *offset, *count)),
                    _ => return Err(Ctl::Fail(ErrorKind::Capability, "Filesystem is not available".into())),
                };
                return Ok(match res {
                    Ok(v) => Value::OkV(Box::new(v)),
                    Err(e) => Value::ErrV(Box::new(Value::Str(e))),
                });
            }
            "read_file" | "write_file" => {
                let Value::Str(path) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "bad path".into())) };
                let content = if let Some(Value::Str(c)) = args.get(1) { Some(c.clone()) } else { None };
                let err = |e: String| Value::ErrV(Box::new(Value::Str(e)));
                let ok = |v: Value| Value::OkV(Box::new(v));
                return match (&self.caps.fs, self.caps.host, content) {
                    (Some(m), _, Some(c)) => {
                        m.lock().unwrap_or_else(|e| e.into_inner()).insert(path.clone(), c.into_bytes());
                        Ok(ok(Value::Unit))
                    }
                    (Some(m), _, None) => Ok(m.lock().unwrap_or_else(|e| e.into_inner()).get(path).map_or_else(|| err(format!("{path}: not found")), |c| String::from_utf8(c.clone()).map_or_else(|_| err("stream did not contain valid UTF-8".into()), |s| ok(Value::Str(s))))),
                    (None, true, Some(c)) => Ok(fs::write_atomic(path, c.as_bytes()).map_or_else(|e| err(fs::oserr(e)), |_| ok(Value::Unit))),
                    (None, true, None) => Ok(std::fs::read_to_string(path).map_or_else(|e| err(fs::oserr(e)), |s| ok(Value::Str(s)))),
                    _ => Err(Ctl::Fail(ErrorKind::Capability, "Filesystem is not available".into())),
                };
            }
            _ => {
                if let Some(r) = nerva_runtime::text::pure(name, &args).map(rt) {
                    return r;
                }
            }
        }
        // `Record.field` as a function name reads that field (a key function for `sort_by`, `group_by`, ...)
        if let (Some((rec, field)), [Value::Rec(n, fs)]) = (name.split_once('.'), args.as_slice()) {
            if n == rec && self.records.contains_key(rec) && !self.fns.contains_key(name) {
                if let Some((_, v)) = fs.iter().find(|(k, _)| k == field) {
                    return Ok(v.clone());
                }
            }
        }
        if let Some(r) = self.records.get(name) {
            if r.class.is_some() {
                let decls = self.chain_decls(name);
                return self.construct(name, &decls, args);
            }
            let fields = r.fields.iter().map(|f| f.name.clone()).zip(args).collect();
            return Ok(Value::Rec(name.to_string(), fields));
        }
        if self.newtypes.contains(name) {
            return Ok(args.remove(0));
        }
        let mut f = self.user_fn(name)?;
        if let Some(fo) = &f.foreign {
            return call_foreign(f, fo, args);
        }
        if tail {
            return Err(Ctl::Tail(name.to_string(), args));
        }
        if self.depth >= self.max_depth {
            return Err(Ctl::Fail(ErrorKind::StackOverflow, "stack overflow".into()));
        }
        self.depth += 1;
        self.frames.push(f);
        // a call in tail position replaces this one: same depth, same Rust frame
        let r = loop {
            self.hit(f);
            let mut scope = Scope::default();
            for (p, v) in f.params.iter().zip(args) {
                scope.insert(p.name.clone(), v);
            }
            let saved = std::mem::replace(&mut self.env, vec![scope]);
            let r = self.block_tail(&f.body);
            self.env = saved;
            match r {
                Err(Ctl::Tail(n, a)) => match self.user_fn(&n) {
                    Ok(next) => {
                        (f, args) = (next, a);
                        *self.frames.last_mut().unwrap() = f;
                    }
                    Err(e) => break Err(e),
                },
                other => break other,
            }
        };
        self.depth -= 1;
        self.frames.pop();
        match r {
            Err(Ctl::Ret(v)) => Ok(v),
            Err(Ctl::Fail(k, m)) => {
                self.trace.push(f.name.clone());
                Err(Ctl::Fail(k, m))
            }
            other => other,
        }
    }
}

/// A MySQL string literal: quotes the text and escapes what ends or alters a literal.
/// Shortcut: correct for utf8/utf8mb4 connections, not for multibyte charsets that reuse the backslash byte (GBK, SJIS).
pub(crate) fn sql_quote(t: &str) -> String {
    let mut out = String::from("'");
    for c in t.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '"' => out.push_str("\\\""),
            '\0' => out.push_str("\\0"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\x1a' => out.push_str("\\Z"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}
