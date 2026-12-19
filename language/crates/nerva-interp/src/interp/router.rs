//! `std_router_handle(routes, method, path, body, auth)`: the typed route table (`std.route`) dispatched in one place.
//! A route is `RouteEntry { method, path, handler, description, status, failure }`; the handler's signature says what the
//! request must carry: `:name` path parameters by name, a `Token` parameter takes the bearer token, the one other
//! parameter is the JSON body (a `text` body is the raw request text, and the Ok of a `raw: true` route is text written as is).
use super::json::quote;
use super::*;

fn response(status: i64, body: String) -> Value {
    Value::Rec("HttpResponse".into(), vec![("status".into(), Value::Int(status)), ("body".into(), Value::Str(body))])
}

fn failure_body(msg: &str) -> String {
    format!("{{\"error\":{}}}", quote(msg))
}

/// `Some(params)` when `pattern` (`/a/:id/b`) matches `path`; a segment `:name(a|b)` also needs one of the listed values.
fn matches(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let (ps, xs): (Vec<&str>, Vec<&str>) = (pattern.trim_matches('/').split('/').collect(), path.trim_matches('/').split('/').collect());
    if ps.len() != xs.len() {
        return None;
    }
    let mut out = vec![];
    for (p, x) in ps.iter().zip(xs) {
        match p.strip_prefix(':') {
            Some(name) => {
                // `:kind(contracts=contract|packages=package)` takes only the listed segments and gives the handler the value after `=`
                let (name, allowed) = name.split_once('(').map_or((name, None), |(n, a)| (n, Some(a.trim_end_matches(')'))));
                let value = match allowed {
                    None => Some(x),
                    Some(a) => a.split('|').find_map(|v| match v.split_once('=') {
                        Some((seg, val)) => (seg == x).then_some(val),
                        None => (v == x).then_some(x),
                    }),
                };
                let Some(value) = value.filter(|_| !x.is_empty()) else { return None };
                out.push((name.to_string(), value.to_string()));
            }
            None if *p == x => {}
            None => return None,
        }
    }
    Some(out)
}

fn field<'v>(rec: &'v Value, name: &str) -> Option<&'v Value> {
    let Value::Rec(_, fs) = rec else { return None };
    fs.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

fn text(rec: &Value, name: &str) -> String {
    match field(rec, name) {
        Some(Value::Str(s)) => s.clone(),
        _ => String::new(),
    }
}

impl<'a> Interp<'a> {
    pub(super) fn router(&mut self, args: &[Value]) -> R {
        let (Some(Value::List(routes)), Some(Value::Str(method)), Some(Value::Str(path)), Some(Value::Str(body)), Some(Value::Str(auth))) = (args.first(), args.get(1), args.get(2), args.get(3), args.get(4)) else {
            return Err(Ctl::Fail(ErrorKind::Internal, "std_router_handle needs routes and four texts".into()));
        };
        let mut other_method = false;
        let mut found = None;
        for r in routes.iter() {
            let Some(params) = matches(&text(r, "path"), path.split('?').next().unwrap_or(path)) else { continue };
            if text(r, "method") == *method {
                found = Some((r, params));
                break;
            }
            other_method = true;
        }
        let Some((route, params)) = found else {
            return Ok(if other_method { response(405, failure_body("method not allowed")) } else { response(404, failure_body("not found")) });
        };
        let handler = text(route, "handler");
        let Some(decl) = self.fns.get(handler.as_str()).copied() else { return Err(Ctl::Fail(ErrorKind::Internal, format!("route handler `{handler}` does not exist"))) };
        let mut call_args = vec![];
        let mut body_used = false;
        for p in &decl.params {
            if let Some((_, raw)) = params.iter().find(|(n, _)| *n == p.name) {
                let literal = if self.is_integer(&p.ty) { raw.clone() } else { quote(raw) };
                match self.decode_raw(&literal, &p.ty) {
                    Ok(v) => call_args.push(v),
                    Err(e) => return Ok(response(422, failure_body(&format!("path parameter `{}`: {e}", p.name)))),
                }
            } else if p.ty.name == "Token" {
                call_args.push(Value::Str(auth.strip_prefix("Bearer ").unwrap_or(auth).to_string()));
            } else {
                body_used = true;
                if self.is_named(&p.ty, "text") {
                    call_args.push(Value::Str(body.clone()));
                    continue;
                }
                let raw = if body.trim().is_empty() { "null" } else { body.as_str() };
                match self.decode_raw(raw, &p.ty) {
                    Ok(v) => call_args.push(v),
                    Err(e) => return Ok(response(422, failure_body(&format!("body: {e}")))),
                }
            }
        }
        let _ = body_used;
        let status = match field(route, "status") {
            Some(Value::Int(n)) => *n,
            _ => 200,
        };
        Ok(match self.call(&handler, call_args)? {
            Value::OkV(v) if status == 204 => {
                let _ = v;
                response(204, String::new())
            }
            Value::OkV(v) => match (&*v, field(route, "raw")) {
                (Value::Str(raw), Some(Value::Bool(true))) => response(status, raw.clone()),
                _ => response(status, self.encode_value(&v)?),
            },
            Value::ErrV(e) => {
                let failure = text(route, "failure");
                if failure.is_empty() {
                    match &*e {
                        Value::Str(m) => match m.split_once(':').and_then(|(s, rest)| Some((s.parse::<i64>().ok()?, rest))) {
                            Some((s, rest)) => response(s, failure_body(rest)),
                            None => response(500, failure_body(m)),
                        },
                        other => response(500, failure_body(&show(other))),
                    }
                } else {
                    self.call(&failure, vec![*e])?
                }
            }
            other => return Err(Ctl::Fail(ErrorKind::Internal, format!("route handler `{handler}` returned {}, not a Result", show(&other)))),
        })
    }

    fn is_integer(&self, t: &TypeRef) -> bool {
        self.is_named(t, "integer")
    }

    /// `t` is `name` or an alias chain ending in it.
    fn is_named(&self, t: &TypeRef, name: &str) -> bool {
        t.name == name || self.aliases.get(t.name.as_str()).is_some_and(|inner| self.is_named(inner, name))
    }
}
