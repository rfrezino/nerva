use super::*;

impl Ck {
    /// Checks one pattern against the type it matches and binds the names it introduces.
    pub(super) fn bind_pat(&mut self, p: &Pat, t: &Ty, pos: Pos) {
        match p {
            Pat::Wild => {}
            Pat::Var { name, pos } => {
                self.decl_local(name, *pos, "local");
                self.bind(name, t.clone())
            }
            Pat::Bool { value } => {
                if !compat(t, &Ty::Bool) {
                    self.push(self.d("E0201", pos, format!("pattern `{value}` does not match {t}")));
                }
            }
            Pat::Int { .. } | Pat::Str { .. } => {
                let (lit, ty) = if matches!(p, Pat::Int { .. }) { ("integer", Ty::Int) } else { ("text", Ty::Text) };
                if !compat(t, &ty) {
                    self.push(self.d("E0201", pos, format!("a {lit} pattern does not match {t}")));
                }
            }
            Pat::Ctor { name, binding, pos: ppos } if self.variants.contains_key(name) => {
                let vt = self.use_variant(name, *ppos);
                let payload: Option<Vec<Ty>> = self.variant_payload.get(name).cloned().map(|p| p.iter().map(|t| self.resolve(t)).collect());
                if !compat(t, &vt) {
                    self.push(self.d("E0201", pos, format!("pattern `{name}` does not match {t}")));
                }
                match (payload, binding) {
                    (None, Some(_)) => self.push(self.d("E0201", pos, format!("variant `{name}` has no value to match"))),
                    (Some(pt), Some(b)) => match (&**b, pt.as_slice()) {
                        (Pat::Tuple { items }, pts) if items.len() == pts.len() => items.iter().zip(pts).for_each(|(i, t)| self.bind_pat(i, t, pos)),
                        (Pat::Tuple { items }, pts) => self.push(self.d("E0201", pos, format!("variant `{name}` carries {} values, the pattern has {}", pts.len(), items.len()))),
                        (b, [one]) => self.bind_pat(b, one, pos),
                        (_, pts) => self.push(self.d("E0201", pos, format!("variant `{name}` carries {} values: write `{name}(..., ...)`", pts.len()))),
                    },
                    _ => {}
                }
            }
            Pat::Tuple { .. } => {}
            Pat::Ctor { name, binding, .. } => {
                let payload = match (name.as_str(), t) {
                    ("Some", Ty::Opt(x)) | ("Ok", Ty::Res(x, _)) | ("Err", Ty::Res(_, x)) => Some(Some((**x).clone())),
                    ("None", Ty::Opt(_)) => Some(None),
                    ("Some" | "Ok" | "Err", Ty::Any) => Some(Some(Ty::Any)),
                    ("None", Ty::Any) => Some(None),
                    _ => None,
                };
                match (payload, binding) {
                    (None, _) => self.push(self.d("E0201", pos, format!("pattern `{name}` does not match {t}"))),
                    (Some(Some(inner)), Some(b)) => self.bind_pat(b, &inner, pos),
                    (Some(None), Some(_)) => self.push(self.d("E0201", pos, format!("`{name}` has no value to match"))),
                    _ => {}
                }
            }
        }
    }

    pub(super) fn match_expr(&mut self, scrut: &Expr, arms: &[Arm], pos: Pos) -> Ty {
        let st = self.expr(scrut);
        let (mut out, mut first) = (Ty::Any, true);
        for arm in arms {
            self.scopes.push(HashMap::new());
            self.bind_pat(&arm.pat, &st, arm.pos);
            let bt = self.expr(&arm.body);
            self.scopes.pop();
            if first {
                out = bt;
                first = false;
            } else if compat(&out, &bt) {
                out = join(out, bt);
            } else {
                self.push(self.d("E0201", arm.body.pos, format!("match arms differ: {out} and {bt}")));
            }
        }
        let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
        let payloads: HashMap<String, Vec<Ty>> = self.variant_payload.clone().into_iter().map(|(v, ts)| (v, ts.iter().map(|t| self.resolve(t)).collect())).collect();
        let missing = missing_patterns(&pats, &st, &self.enums, &payloads);
        if !missing.is_empty() {
            self.push(self.d("E0203", pos, format!("match is not exhaustive, missing: {}", missing.join(", "))).fix("add the missing arms or a `_` arm"));
        }
        out
    }
}

static WILD: Pat = Pat::Wild;

/// What the patterns leave uncovered for a value of type `t`, written as the pattern that would cover it.
/// A constructor's inner patterns are checked recursively, so `Ok(Some(x))` alone misses `Ok(None)` and `Err`.
fn missing_patterns(pats: &[&Pat], t: &Ty, enums: &HashMap<String, Vec<String>>, payloads: &HashMap<String, Vec<Ty>>) -> Vec<String> {
    if pats.iter().any(|p| matches!(p, Pat::Wild | Pat::Var { .. })) {
        return vec![];
    }
    let inner = |ctor: &str| -> Option<Vec<&Pat>> {
        let found: Vec<&Pat> = pats
            .iter()
            .filter_map(|p| match p {
                Pat::Ctor { name, binding, .. } if name == ctor => Some(binding.as_deref().unwrap_or(&WILD)),
                _ => None,
            })
            .collect();
        (!found.is_empty()).then_some(found)
    };
    let with_payload = |ctor: &str, payload: &Ty| match inner(ctor) {
        None => vec![ctor.to_string()],
        Some(ps) => missing_patterns(&ps, payload, enums, payloads).into_iter().map(|m| format!("{ctor}({m})")).collect(),
    };
    match t {
        Ty::Bool => ["true", "false"]
            .iter()
            .filter(|v| !pats.iter().any(|p| matches!(p, Pat::Bool { value } if value.to_string() == **v)))
            .map(|v| v.to_string())
            .collect(),
        Ty::Opt(x) => {
            let mut m = with_payload("Some", x);
            if inner("None").is_none() {
                m.push("None".into());
            }
            m
        }
        Ty::Res(a, b) => {
            let mut m = with_payload("Ok", a);
            m.extend(with_payload("Err", b));
            m
        }
        Ty::Named(n) if enums.contains_key(n) => {
            enums[n]
                .iter()
                .flat_map(|v| match payloads.get(v) {
                    Some(pts) if pts.len() == 1 => with_payload(v, &pts[0]),
                    // several values: a pattern covers the variant when none of its parts is refutable (a literal or a nested constructor is not compared)
                    Some(_) => {
                        let covered = pats.iter().any(|p| matches!(p, Pat::Ctor { name, binding, .. } if name == v && match binding.as_deref() { None => true, Some(Pat::Tuple { items }) => items.iter().all(|i| matches!(i, Pat::Wild | Pat::Var { .. })), _ => false }));
                        if covered { vec![] } else { vec![format!("{v}(..)")] }
                    }
                    None if pats.iter().any(|p| matches!(p, Pat::Ctor { name, .. } if name == v)) => vec![],
                    None => vec![v.clone()],
                })
                .collect()
        }
        Ty::Any => vec![],
        _ => vec!["_".into()],
    }
}
