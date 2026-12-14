use super::*;

impl Ck {
    /// Composition checks (RFC-006): bindings are valid, complete for what `start` reaches, and acyclic.
    pub(super) fn check_app(&mut self, a: &AppDecl, p: &Program) {
        self.in_fn = a.name.clone();
        if layer_of(&self.module).is_some_and(|l| l != COMPOSITION) {
            self.push(self.d("E0605", a.pos, "`composition` belongs in the composition root").symbol(&a.name));
        }
        // the entry is never picked implicitly: only the first composition that starts or binds may do so
        let declares = |c: &AppDecl| c.start.is_some() || !c.binds.is_empty();
        let first = p.files.iter().flat_map(|f| &f.items).find_map(|i| match i { Item::Application(c) if declares(c) => Some(c), _ => None });
        if declares(a) && first.is_some_and(|f| f.name != a.name) {
            let msg = format!("composition `{}` declares `start` or `bind`, but `{}` already does: only one composition may", a.name, first.map_or("", |f| f.name.as_str()));
            self.push(self.d("E0615", a.pos, msg).symbol(&a.name).fix("keep one composition; to change implementations, swap its `bind` line"));
        }
        let mut bound: HashMap<String, String> = HashMap::new();
        for b in &a.binds {
            if CAPS.contains(&b.contract.as_str()) && !self.contracts.contains_key(&b.contract) {
                let msg = format!("composition binds capability `{}`; capabilities come from the host", b.contract);
                self.push(self.d("E0607", b.contract_pos, msg).symbol(&b.contract).fix(format!("remove the bind, or bind a contract of your own that needs {}", b.contract)));
                continue;
            }
            let Some(ci) = self.contracts.get(&b.contract).cloned() else {
                self.push(self.d("E0102", b.contract_pos, format!("unknown contract `{}`", b.contract)).symbol(&b.contract));
                continue;
            };
            self.visible(&b.contract, &ci.module, b.contract_pos);
            self.use_type(&b.contract, b.contract_pos, "bind");
            if self.impls.contains_key(&b.implementation) {
                self.use_type(&b.implementation, b.impl_pos, "bind");
            }
            if self.kinds.get(&b.implementation) == Some(&DeclKind::Usecase) {
                self.push(self.d("E0513", b.impl_pos, format!("`{}` is a usecase: a usecase is never a bind target", b.implementation)).symbol(&b.implementation).fix("bind an implementation of the contract; a usecase is not a contract"));
                continue;
            }
            match self.impls.get(&b.implementation).cloned() {
                None => self.push(self.d("E0102", b.impl_pos, format!("unknown implementation `{}`", b.implementation)).symbol(&b.implementation)),
                Some(ii) if !ii.contracts.contains(&b.contract) => {
                    self.visible(&b.implementation, &ii.module, b.impl_pos);
                    let msg = format!("`{}` satisfies `{}`, not `{}`", b.implementation, ii.contracts.join("`, `"), b.contract);
                    self.push(self.d("E0603", b.impl_pos, msg).symbol(&b.implementation));
                }
                Some(ii) => {
                    self.visible(&b.implementation, &ii.module, b.impl_pos);
                    if bound.insert(b.contract.clone(), b.implementation.clone()).is_some() {
                        self.push(self.d("E0602", b.contract_pos, format!("`{}` is bound twice", b.contract)).symbol(&b.contract));
                    }
                }
            }
        }
        let fns: HashMap<&str, &FnDecl> = p.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Fn(f) = i { Some((f.name.as_str(), f)) } else { None }).collect();
        let impl_fns: HashMap<&str, &ImplDecl> = p.files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Implementation(m) = i { Some((m.name.as_str(), m)) } else { None }).collect();
        if let Some(first) = &a.start {
            for s in &a.extra_starts {
                let msg = format!("composition `{}` has two `start` lines (`{}` and `{}`); only one is kept", a.name, first.name, s.name);
                if self.kinds.get(&s.name) == Some(&DeclKind::Host) {
                    self.use_type(&s.name, s.pos, "start");
                }
                self.push(self.d("E0611", s.pos, msg).symbol(&s.name).fix("one start per composition; keep one"));
            }
        }
        let at = a.start.as_ref().map_or(a.pos, |s| s.pos);
        let start_fn = a.start_fn().unwrap_or_default();
        if let Some(s) = &a.start {
            let bare = !s.name.contains('.');
            let head = s.name.split('.').next().unwrap_or_default();
            let is_host = self.kinds.get(head) == Some(&DeclKind::Host);
            if bare && !is_host {
                let msg = format!("`start` names a host or `Class.fn`; `{}` is not a host", s.name);
                self.push(self.d("E0515", s.pos, msg).symbol(&s.name).fix("name a host, or start `Class.fn`"));
            } else if bare {
                self.use_type(&s.name, s.pos, "start");
            } else if fns.contains_key(s.name.as_str()) {
                self.use_fn(&s.name, s.pos, "start");
            }
            if !bare || is_host {
                match fns.get(start_fn.as_str()) {
                    // a host without `run` is E0517 already
                    None if is_host && bare => {}
                    None => self.push(self.d("E0101", s.pos, format!("unknown function `{}`", s.name)).symbol(&s.name)),
                    Some(_) if is_host && !bare && !s.name.ends_with(".run") => {
                        let msg = format!("`start {}`: a host starts through its `run`", s.name);
                        self.push(self.d("E0515", s.pos, msg).symbol(&s.name).fix(format!("write `start {head}`")));
                    }
                    Some(f) if !f.params.is_empty() => self.push(self.d("E0202", s.pos, "the start function takes no arguments").symbol(&s.name)),
                    Some(f) if !f.visibility.is_public() => {
                        let v = f.visibility.keyword();
                        self.push(self.d("E0609", s.pos, format!("`{start_fn}` is {v} to class `{head}`")).symbol(&s.name).fix(format!("make `{start_fn}` public by removing `{v}`, or start a public function")));
                    }
                    Some(_) => {}
                }
            }
        }
        // everything `start` can reach: declared needs of reached fns must be bound
        let mut missing = std::collections::BTreeSet::new();
        let (mut seen, mut stack): (std::collections::HashSet<String>, Vec<&FnDecl>) = (Default::default(), vec![]);
        if let Some(f) = fns.get(start_fn.as_str()) {
            stack.push(f);
        }
        while let Some(f) = stack.pop() {
            for n in &f.needs {
                if self.contracts.get(&n.name).is_some_and(|c| !c.module.starts_with("std.")) && !bound.contains_key(&n.name) {
                    missing.insert(n.name.clone());
                }
            }
            let mut calls = vec![];
            graph::calls_block(&f.body, &mut calls);
            for c in calls {
                if !seen.insert(c.clone()) {
                    continue;
                }
                if let Some((head, op)) = c.split_once('.').filter(|_| !fns.contains_key(c.as_str())) {
                    // `obj.f(x)` on an instance: every instance function named `f` may run
                    stack.extend(fns.values().filter(|g| g.params.first().is_some_and(|p| p.name == "self") && g.name.rsplit('.').next() == Some(op.rsplit('.').next().unwrap_or(op))));
                    if let Some(m) = bound.get(head).and_then(|i| impl_fns.get(i.as_str())).and_then(|m| m.fns.iter().find(|f| f.name == op)) {
                        stack.push(m);
                    }
                } else if let Some(g) = fns.get(c.as_str()) {
                    stack.push(g);
                }
            }
        }
        for c in missing {
            self.push(self.d("E0601", at, format!("no binding for contract `{c}`")).symbol(&c).fix(format!("add `bind {c} to <implementation>`")));
        }
        // binding cycles: contract -> contracts its bound implementation needs
        // only the operations of that contract count: a class bound under two contracts may use one from the other
        let ops: HashMap<String, Vec<String>> = self.contracts.iter().map(|(n, c)| (n.clone(), c.ops.keys().cloned().collect())).collect();
        let deps = |c: &String| -> Vec<String> {
            let Some(m) = bound.get(c).and_then(|i| impl_fns.get(i.as_str())) else { return vec![] };
            let mine = |f: &&FnDecl| ops.get(c).is_some_and(|o| o.contains(&f.name));
            let mut d: Vec<String> = m.fns.iter().filter(mine).flat_map(|f| f.needs.iter().map(|n| n.name.clone())).filter(|n| bound.contains_key(n)).collect();
            d.sort();
            d.dedup();
            d
        };
        let mut names: Vec<&String> = bound.keys().collect();
        names.sort();
        for start in names {
            let (mut path, mut stack) = (vec![start.clone()], vec![deps(start)]);
            while let Some(top) = stack.last_mut() {
                match top.pop() {
                    None => {
                        stack.pop();
                        path.pop();
                    }
                    Some(n) if &n == start => {
                        let cyc = format!("{} -> {}", path.join(" -> "), start);
                        self.push(self.d("E0604", a.pos, format!("binding cycle: {cyc}")).symbol(start));
                        return;
                    }
                    Some(n) if !path.contains(&n) => {
                        stack.push(deps(&n));
                        path.push(n);
                    }
                    Some(_) => {}
                }
            }
        }
    }
}
