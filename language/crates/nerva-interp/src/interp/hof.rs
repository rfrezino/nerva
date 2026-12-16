use super::*;

impl<'a> Interp<'a> {
    /// `map|filter|all|any(xs, Class.fn)` and `fold(xs, init, Class.fn)` (a left fold; the callback takes `(acc, elem)`): the
    /// checker guarantees a list and a function name of the right arity.
    /// `all` and `any` stop at the first element that decides the result.
    pub(super) fn hof(&mut self, name: &str, args: &[Value]) -> R {
        if name == "fold" {
            let (Value::List(items), Value::Str(f)) = (&args[0], &args[2]) else {
                return Err(Ctl::Fail(ErrorKind::Internal, "fold needs a list, a start value and a function name".into()));
            };
            return items.iter().try_fold(args[1].clone(), |acc, item| self.call(f, vec![acc, item.clone()]));
        }
        if matches!(name, "std_try_fold" | "std_map_with") {
            let (Value::List(items), Value::Str(f)) = (&args[0], &args[2]) else {
                return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs a list and a function name")));
            };
            if name == "std_map_with" {
                let out = items.iter().map(|item| self.call(f, vec![args[1].clone(), item.clone()])).collect::<Result<Vec<_>, _>>()?;
                return Ok(Value::list(out));
            }
            let mut acc = args[1].clone();
            for item in items.iter() {
                match self.call(f, vec![acc, item.clone()])? {
                    Value::OkV(v) => acc = *v,
                    other => return Ok(other),
                }
            }
            return Ok(Value::OkV(Box::new(acc)));
        }
        if name == "std_result_map_err" {
            let Value::Str(f) = &args[1] else { return Err(Ctl::Fail(ErrorKind::Internal, "map_err needs a function name".into())) };
            return match &args[0] {
                Value::ErrV(e) => Ok(Value::ErrV(Box::new(self.call(f, vec![(**e).clone()])?))),
                v => Ok(v.clone()),
            };
        }
        let (Value::List(items), Value::Str(f)) = (&args[0], &args[1]) else {
            return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs a list and a function name")));
        };
        if matches!(name, "std_group_by" | "std_count_by" | "std_sort_by" | "std_sort_by_desc" | "std_find_by" | "std_filter_by" | "std_remove_by" | "std_replace_by") {
            return self.keyed(name, items, f, args.get(2));
        }
        let mut out = vec![];
        for item in items.iter() {
            let r = self.call(f, vec![item.clone()])?;
            match (name, r) {
                ("map", v) => out.push(v),
                ("filter", Value::Bool(true)) => out.push(item.clone()),
                ("filter", _) => {}
                ("all", Value::Bool(false)) => return Ok(Value::Bool(false)),
                ("any", Value::Bool(true)) => return Ok(Value::Bool(true)),
                _ => {}
            }
        }
        Ok(match name {
            "all" => Value::Bool(true),
            "any" => Value::Bool(false),
            _ => Value::list(out),
        })
    }

    /// `sort_by(xs, key)` (stable, ascending by an integer or text key) and `find_by|filter_by|remove_by(xs, key, v)`,
    /// `replace_by(xs, key, item)`: the key function is called once per element.
    fn keyed(&mut self, name: &str, items: &[Value], f: &str, third: Option<&Value>) -> R {
        let keys = items.iter().map(|i| self.call(f, vec![i.clone()])).collect::<Result<Vec<_>, _>>()?;
        let pairs = keys.into_iter().zip(items.iter().cloned());
        Ok(match (name, third) {
            ("std_group_by" | "std_count_by", _) => {
                let mut groups: std::collections::BTreeMap<Key, Vec<Value>> = std::collections::BTreeMap::new();
                for (k, item) in pairs {
                    let key = Key::of(&k).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("{name}: a key is an integer, text, bool or enum variant")))?;
                    groups.entry(key).or_default().push(item);
                }
                let by_count = name == "std_count_by";
                Value::Map(groups.into_iter().map(|(k, v)| (k, if by_count { Value::Int(v.len() as i64) } else { Value::list(v) })).collect())
            }
            ("std_sort_by" | "std_sort_by_desc", _) => {
                let mut v: Vec<_> = pairs.collect();
                let desc = name == "std_sort_by_desc";
                // stable either way: equal keys keep their input order, so sorting by the last key first, then the first, sorts by both
                v.sort_by(|a, b| {
                    let o = match (&a.0, &b.0) {
                        (Value::Int(x), Value::Int(y)) => x.cmp(y),
                        (Value::Str(x), Value::Str(y)) => x.cmp(y),
                        (Value::Dec(m, s), Value::Dec(n, t)) => crate::ops::dec_cmp((*m, *s), (*n, *t)).unwrap_or(std::cmp::Ordering::Equal),
                        _ => std::cmp::Ordering::Equal,
                    };
                    if desc { o.reverse() } else { o }
                });
                Value::list(v.into_iter().map(|p| p.1).collect())
            }
            ("std_find_by", Some(k)) => pairs.into_iter().find(|p| &p.0 == k).map_or(Value::NoneV, |p| Value::SomeV(Box::new(p.1))),
            ("std_filter_by", Some(k)) => Value::list(pairs.filter(|p| &p.0 == k).map(|p| p.1).collect()),
            ("std_remove_by", Some(k)) => Value::list(pairs.filter(|p| &p.0 != k).map(|p| p.1).collect()),
            ("std_replace_by", Some(item)) => {
                let k = self.call(f, vec![item.clone()])?;
                Value::list(pairs.map(|p| if p.0 == k { item.clone() } else { p.1 }).collect())
            }
            _ => return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs a key to compare"))),
        })
    }

    /// `index_of(xs, v)`: the position of the first element equal to `v`.
    pub(super) fn index_of(&self, args: &[Value]) -> R {
        let Value::List(items) = &args[0] else { return Err(Ctl::Fail(ErrorKind::Internal, "index_of needs a list".into())) };
        Ok(items.iter().position(|x| x == &args[1]).map_or(Value::NoneV, |i| Value::SomeV(Box::new(Value::Int(i as i64)))))
    }
}
