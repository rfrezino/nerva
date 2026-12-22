//! `nerva add-param|remove-param|add-field|remove-field|remove` (RFC-060): signature, record and dead-code changes.
//! The reference table says where; the tokens at those positions say how far an argument list or a block reaches.
//! The result is re-checked in memory and written only if it passes, all or nothing.
use super::rename::{diag, recheck, write_changes, Change, NOWHERE};
use super::Ctx;
use crate::load::{read_inputs, Input};
use crate::output::emit;
use nerva_check::{Refs, Site};
use nerva_diagnostics::Diagnostic;
use nerva_lexer::{Tok, Token};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

/// One splice: replace characters `from..to` of a file with `text`.
type Edit = (usize, usize, String);
type Refusal = Box<Diagnostic>;

struct Src {
    chars: Vec<char>,
    toks: Vec<Token>,
    off: Vec<usize>,
    lines: Vec<usize>,
}

/// One entry of a parenthesised or braced list: its first token, and its `name:` label if it has one.
struct Item {
    first: usize,
    end: usize,
    label: Option<String>,
}

impl Src {
    fn new(name: &str, text: &str) -> Src {
        let chars: Vec<char> = text.chars().collect();
        let mut lines = vec![0];
        lines.extend(chars.iter().enumerate().filter(|(_, c)| **c == '\n').map(|(i, _)| i + 1));
        let toks = nerva_lexer::lex(name, text).0;
        let off = toks.iter().map(|t| lines.get(t.line as usize - 1).map_or(chars.len(), |l| l + t.col as usize - 1).min(chars.len())).collect();
        Src { chars, toks, off, lines }
    }
    fn at(&self, s: &Site) -> usize {
        self.lines[s.line as usize - 1] + s.col as usize - 1
    }
    fn sym(&self, i: usize, s: &str) -> bool {
        matches!(self.toks.get(i).map(|t| &t.tok), Some(Tok::Sym(x)) if *x == s)
    }
    fn ident(&self, i: usize) -> Option<&str> {
        match self.toks.get(i).map(|t| &t.tok) {
            Some(Tok::Ident(s)) => Some(s),
            _ => None,
        }
    }
    /// The token that holds the name written at `site` (`Class.fn` is one token).
    fn token_at(&self, site: &Site) -> usize {
        let at = self.at(site);
        self.off.iter().take_while(|o| **o <= at).count().saturating_sub(1)
    }
    /// The `open` bracket right after the name at `site`, stepping over `<T>`.
    fn opener(&self, site: &Site, open: &str) -> Option<usize> {
        let mut i = self.token_at(site) + 1;
        if self.sym(i, "<") {
            while i < self.toks.len() && !self.sym(i, ">") {
                i += 1;
            }
            i += 1;
        }
        self.sym(i, open).then_some(i)
    }
    fn close(&self, open: usize) -> Option<usize> {
        let mut depth = 0;
        for i in open..self.toks.len() {
            if ["(", "[", "{"].iter().any(|s| self.sym(i, s)) {
                depth += 1;
            } else if [")", "]", "}"].iter().any(|s| self.sym(i, s)) {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
        }
        None
    }
    /// The entries between `open` and its closer. `types`: `<` and `>` are brackets (a declaration), not comparisons.
    fn list(&self, open: usize, types: bool) -> Option<(Vec<Item>, usize)> {
        let close = self.close(open)?;
        let (mut items, mut depth, mut first) = (vec![], 0i32, open + 1);
        for i in open + 1..=close {
            if i < close && (["(", "[", "{"].iter().any(|s| self.sym(i, s)) || (types && self.sym(i, "<"))) {
                depth += 1;
            } else if i < close && ([")", "]", "}"].iter().any(|s| self.sym(i, s)) || (types && self.sym(i, ">"))) {
                depth -= 1;
            } else if i == close || (depth == 0 && self.sym(i, ",")) {
                if i > first {
                    let label = self.ident(first).filter(|_| self.sym(first + 1, ":")).map(String::from);
                    items.push(Item { first, end: i, label });
                }
                first = i + 1;
            }
        }
        Some((items, close))
    }
    fn append(&self, close: usize, what: &str) -> Edit {
        let lead = if self.sym(close - 1, ",") || self.sym(close - 1, "(") || self.sym(close - 1, "{") { "" } else { ", " };
        (self.off[close], self.off[close], format!("{lead}{what}"))
    }
    fn delete(&self, open: usize, items: &[Item], k: usize, close: usize) -> Edit {
        let (from, to) = match (items.len(), items.get(k + 1)) {
            (1, _) => (self.off[open] + 1, self.off[close]),
            (_, Some(next)) => (self.off[items[k].first], self.off[next.first]),
            _ => (self.off[items[k - 1].end], self.off[close]),
        };
        (from, to, String::new())
    }
    /// Dropping the value would also drop whatever it does when it runs.
    fn has_effect(&self, item: &Item) -> bool {
        (item.first..item.end).any(|i| self.sym(i, "(") || self.sym(i, "?") || self.ident(i) == Some("spawn"))
    }
    /// The whole lines of a declaration or test that starts on the line of `from` and ends at token `last`,
    /// with the comment lines right above it.
    fn block(&self, from: usize, last: usize) -> (usize, usize) {
        let mut line = self.lines.iter().take_while(|l| **l <= from).count() - 1;
        while line > 0 && self.chars[self.lines[line - 1]..self.lines[line]].iter().collect::<String>().trim_start().starts_with("//") {
            line -= 1;
        }
        let after = self.lines.iter().find(|l| **l > self.off[last]).copied().unwrap_or(self.chars.len());
        (self.lines[line], after)
    }
}

struct Plan<'a> {
    refs: &'a Refs,
    sources: &'a [(String, String)],
    what: String,
    srcs: BTreeMap<String, Src>,
    edits: BTreeMap<String, Vec<Edit>>,
    deleted: Vec<String>,
}

impl Plan<'_> {
    fn no(&self, code: &str, at: Option<&Site>, why: impl std::fmt::Display, fix: &str) -> Refusal {
        Box::new(diag(code, at, NOWHERE, format!("cannot {}: {why}; nothing was written", self.what), fix, self.sources))
    }
    fn src(&mut self, at: &Site) -> Result<&Src, Refusal> {
        if !self.srcs.contains_key(&at.file) {
            let Some((name, text)) = self.sources.iter().find(|(n, _)| *n == at.file) else {
                return Err(self.no("E1103", Some(at), format!("`{}` is not one of the project's own files", at.file), "change only your own declarations"));
            };
            self.srcs.insert(name.clone(), Src::new(name, text));
        }
        Ok(&self.srcs[&at.file])
    }
    fn push(&mut self, file: &str, e: Edit) {
        self.edits.entry(file.to_string()).or_default().push(e);
    }
    fn unreadable(&self, at: &Site) -> Refusal {
        self.no("E1104", Some(at), "this use is not a plain call, so it cannot be edited safely (a function passed by name, a handler, a `start`)", "change this use by hand, or wrap the function in a new one")
    }
    /// The one declaration `sym` names.
    fn key(&self, sym: &str) -> Result<String, Refusal> {
        let keys = self.refs.resolve(sym);
        match keys.as_slice() {
            [k] => {
                let d = &self.refs.decls[k];
                if d.external || d.foreign {
                    return Err(self.no("E1103", d.sites.first(), format!("`{sym}` is defined in a package, the prelude or foreign code"), "change only your own declarations"));
                }
                Ok(k.clone())
            }
            [] => Err(self.no("E1101", None, format!("nothing is named `{sym}`"), "use `Class.fn`, `Contract.op`, `Record.field` or a type name")),
            _ => Err(self.no("E1101", self.refs.decls[&keys[0]].sites.first(), format!("`{sym}` names {} declarations", keys.len()), "qualify it")),
        }
    }

    /// Every declaration and use that has to change with the signature of `key`: its overrides, and the
    /// implementations of an operation, are sites of it.
    fn signature_sites(&self, sym: &str, key: &str) -> Result<Vec<Site>, Refusal> {
        let decl = &self.refs.decls[key];
        let at = decl.sites.first();
        if !matches!(decl.kind, "function" | "operation") {
            return Err(self.no("E1101", at, format!("`{sym}` is not a function or contract operation"), "name it as `Class.fn` or `Contract.op`"));
        }
        if let Some(root) = self.refs.overrides.get(key) {
            return Err(self.no("E1105", at, format!("it overrides `{}`", root.trim_start_matches("fn:")), "change the root function; its overrides follow"));
        }
        if let Some(op) = self.refs.impl_ops.get(sym).and_then(|o| o.first()) {
            return Err(self.no("E1104", at, format!("it implements `{}`", op.trim_start_matches("op:")), "change the contract operation; its implementations follow"));
        }
        if let Some((f, _)) = self.refs.impl_ops.iter().find(|(_, ops)| ops.len() > 1 && ops.iter().any(|o| o == key)) {
            return Err(self.no("E1104", at, format!("`{f}` implements more than one contract with this operation"), "split the implementation, then retry"));
        }
        if let Some(h) = self.refs.unresolved_handlers.first() {
            return Err(self.no("E1104", Some(h), "a server handler here may name any function", "pass the handler as `Class.fn`, then retry"));
        }
        Ok(self.refs.family_sites(key).into_iter().filter(|s| !matches!(s.kind, "test_fn" | "self")).collect())
    }

    /// The parameter list of one declaration: its brackets, entries and names.
    fn params(&mut self, at: &Site) -> Result<(usize, Vec<Item>, usize, Vec<String>), Refusal> {
        let src = self.src(at)?;
        let Some((open, (items, close))) = src.opener(at, "(").and_then(|o| Some((o, src.list(o, true)?))) else {
            return Err(self.unreadable(at));
        };
        let names = items.iter().map(|i| src.ident(i.first).unwrap_or("").to_string()).collect();
        Ok((open, items, close, names))
    }

    fn call_at(&mut self, s: &Site) -> Result<usize, Refusal> {
        match self.src(s)?.opener(s, "(") {
            Some(open) if matches!(s.kind, "call" | "spawn" | "test_target") => Ok(open),
            _ => Err(self.unreadable(s)),
        }
    }

    fn add_param(&mut self, sym: &str, name: &str, ty: &str, value: Option<&str>) -> Result<(), Refusal> {
        let key = self.key(sym)?;
        let sites = self.signature_sites(sym, &key)?;
        let (decls, uses): (Vec<Site>, Vec<Site>) = sites.into_iter().partition(|s| s.kind == "declaration");
        let fns = std::iter::once(key.split_once(':').map_or("", |x| x.1).to_string())
            .chain(self.refs.impl_ops.iter().filter(|(_, ops)| ops.contains(&key)).map(|(f, _)| f.clone()));
        let taken = fns.into_iter().any(|f| self.refs.decls.contains_key(&format!("local:{f}#{name}")));
        let mut names = vec![];
        for at in &decls {
            let (_, _, close, own) = self.params(at)?;
            if taken || own.iter().any(|n| n == name) {
                return Err(self.no("E1102", Some(at), format!("`{name}` is already a name in this function"), "choose another name"));
            }
            let e = self.src(at)?.append(close, &format!("{name}: {ty}"));
            self.push(&at.file, e);
            if names.is_empty() {
                names = own;
            }
        }
        for s in uses {
            let open = self.call_at(&s)?;
            let Some(value) = value else {
                return Err(self.no("E1102", Some(&s), "callers need a value for the new parameter", "add `--value=<expression>`"));
            };
            let src = self.src(&s)?;
            let Some((args, close)) = src.list(open, false) else { return Err(self.unreadable(&s)) };
            let mut new = vec![];
            if args.is_empty() {
                new.push(src.append(close, value));
            } else {
                // two or more arguments are named (E0634), so label the ones that were positional
                for (i, a) in args.iter().enumerate().filter(|(_, a)| a.label.is_none()) {
                    let Some(n) = names.get(i) else { return Err(self.unreadable(&s)) };
                    new.push((src.off[a.first], src.off[a.first], format!("{n}: ")));
                }
                new.push(src.append(close, &format!("{name}: {value}")));
            }
            new.into_iter().for_each(|e| self.push(&s.file, e));
        }
        Ok(())
    }

    fn remove_param(&mut self, sym: &str, name: &str) -> Result<(), Refusal> {
        let key = self.key(sym)?;
        let sites = self.signature_sites(sym, &key)?;
        let (decls, uses): (Vec<Site>, Vec<Site>) = sites.into_iter().partition(|s| s.kind == "declaration");
        let root = self.refs.decls[&key].sites[0].clone();
        let Some(k) = self.params(&root)?.3.iter().position(|n| n == name) else {
            return Err(self.no("E1101", Some(&root), format!("there is no parameter `{name}`"), "name one of the declared parameters"));
        };
        // an implementation may spell the parameter differently from its contract
        let mut spellings = vec![];
        for at in &decls {
            let (open, items, close, names) = self.params(at)?;
            let Some(item) = items.get(k) else { return Err(self.unreadable(at)) };
            let refs = self.refs;
            let src = self.src(at)?;
            let pos = src.off[item.first];
            let e = src.delete(open, &items, k, close);
            let read = refs.decls.iter().filter(|(_, d)| d.kind == "parameter").filter(|(_, d)| d.sites.iter().any(|s| s.file == at.file && src.at(s) == pos));
            if let Some(used) = read.filter_map(|(key, _)| refs.uses.get(key).and_then(|u| u.first())).next() {
                return Err(self.no("E1104", Some(used), format!("the body still reads `{}`", names[k]), "remove the reads first"));
            }
            spellings.push(names[k].clone());
            self.push(&at.file, e);
        }
        for s in uses {
            let open = self.call_at(&s)?;
            let src = self.src(&s)?;
            let Some((args, close)) = src.list(open, false) else { return Err(self.unreadable(&s)) };
            let named = args.iter().position(|a| a.label.as_ref().is_some_and(|l| spellings.contains(l)));
            let Some(i) = named.or_else(|| args.get(k).filter(|a| a.label.is_none()).map(|_| k)) else {
                return Err(self.unreadable(&s));
            };
            let (effect, e) = (src.has_effect(&args[i]), src.delete(open, &args, i, close));
            if effect {
                return Err(self.no("E1104", Some(&s), "the removed argument makes a call, and dropping it would drop what it does", "bind it with `let` above the call, then retry"));
            }
            self.push(&s.file, e);
        }
        Ok(())
    }

    fn record(&self, name: &str) -> Result<(String, Site), Refusal> {
        let key = format!("record:{name}");
        match self.refs.decls.get(&key) {
            Some(d) if !d.external && !d.sites.is_empty() => Ok((key, d.sites[0].clone())),
            _ => Err(self.no("E1101", None, format!("`{name}` is not a record type of this project"), "name a `type Name { ... }` record")),
        }
    }

    /// The field entries of a record declaration.
    fn fields(&mut self, at: &Site) -> Result<(usize, Vec<Item>, usize), Refusal> {
        let src = self.src(at)?;
        let found = src.opener(at, "{").and_then(|o| src.list(o, true).map(|(i, c)| (o, i, c)));
        found.ok_or_else(|| self.unreadable(at))
    }

    fn add_field(&mut self, record: &str, name: &str, ty: &str, value: Option<&str>) -> Result<(), Refusal> {
        let (key, at) = self.record(record)?;
        let (_, fields, close) = self.fields(&at)?;
        let src = self.src(&at)?;
        let names: Vec<String> = fields.iter().map(|f| src.ident(f.first).unwrap_or("").to_string()).collect();
        if names.iter().any(|n| n == name) {
            return Err(self.no("E1102", Some(&at), format!("`{record}` already has a field `{name}`"), "choose another name"));
        }
        let e = self.src(&at)?.append(close, &format!("{name}: {ty}"));
        self.push(&at.file, e);
        for s in self.refs.sites(&key).into_iter().filter(|s| s.kind == "call") {
            let src = self.src(&s)?;
            let Some((open, (args, close))) = src.opener(&s, "(").and_then(|o| Some((o, src.list(o, false)?))) else {
                return Err(self.unreadable(&s));
            };
            // `T(..r, f: v)` copies the new field from `r`
            if src.sym(open + 1, "..") {
                continue;
            }
            let Some(value) = value else {
                return Err(self.no("E1102", Some(&s), "constructions need a value for the new field", "add `--value=<expression>`"));
            };
            let mut new = vec![];
            if args.is_empty() {
                new.push(src.append(close, value));
            } else {
                for (i, a) in args.iter().enumerate().filter(|(_, a)| a.label.is_none()) {
                    let Some(n) = names.get(i) else { return Err(self.unreadable(&s)) };
                    new.push((src.off[a.first], src.off[a.first], format!("{n}: ")));
                }
                new.push(src.append(close, &format!("{name}: {value}")));
            }
            new.into_iter().for_each(|e| self.push(&s.file, e));
        }
        Ok(())
    }

    fn remove_field(&mut self, record: &str, name: &str) -> Result<(), Refusal> {
        let (key, at) = self.record(record)?;
        let (open, fields, close) = self.fields(&at)?;
        let src = self.src(&at)?;
        let Some(k) = fields.iter().position(|f| src.ident(f.first) == Some(name)) else {
            return Err(self.no("E1101", Some(&at), format!("`{record}` has no field `{name}`"), "name one of the declared fields"));
        };
        let e = src.delete(open, &fields, k, close);
        self.push(&at.file, e);
        // the labels this change deletes: (file, offset); any other use of the field reads it
        let mut labels = vec![];
        for s in self.refs.sites(&key).into_iter().filter(|s| s.kind == "call") {
            let src = self.src(&s)?;
            let Some((open, (args, close))) = src.opener(&s, "(").and_then(|o| Some((o, src.list(o, false)?))) else {
                return Err(self.unreadable(&s));
            };
            let update = src.sym(open + 1, "..");
            let found = args.iter().position(|a| a.label.as_deref() == Some(name)).or_else(|| args.get(k).filter(|a| !update && a.label.is_none()).map(|_| k));
            let Some(i) = found else {
                if update {
                    continue;
                }
                return Err(self.unreadable(&s));
            };
            let (effect, label, e) = (src.has_effect(&args[i]), src.off[args[i].first], src.delete(open, &args, i, close));
            if effect {
                return Err(self.no("E1104", Some(&s), "the removed value makes a call, and dropping it would drop what it does", "bind it with `let` above, then retry"));
            }
            labels.push((s.file.clone(), label));
            self.push(&s.file, e);
        }
        for s in self.refs.uses.get(&format!("field:{record}.{name}")).cloned().unwrap_or_default() {
            let src = self.src(&s)?;
            if !labels.contains(&(s.file.clone(), src.at(&s))) {
                return Err(self.no("E1104", Some(&s), format!("`{record}.{name}` is still read here"), "remove the reads first"));
            }
        }
        Ok(())
    }

    fn remove(&mut self, sym: &str) -> Result<(), Refusal> {
        let key = self.key(sym)?;
        let decl = &self.refs.decls[&key];
        let (kind, at) = (decl.kind, decl.sites[0].clone());
        if !matches!(kind, "function" | "record" | "newtype") {
            return Err(self.no("E1101", Some(&at), format!("`{sym}` is a {kind}; `remove` deletes functions and types"), "delete its file by hand"));
        }
        if kind == "function" && (self.refs.overrides.contains_key(&key) || self.refs.overrides.values().any(|r| *r == key) || self.refs.impl_ops.contains_key(sym)) {
            return Err(self.no("E1104", Some(&at), "it is part of an override or implements a contract", "remove the contract operation or the override family by hand"));
        }
        let src = self.src(&at)?;
        let name = src.token_at(&at);
        let last = if kind == "function" {
            src.opener(&at, "(").and_then(|o| src.close(o)).and_then(|c| (c..src.toks.len()).find(|i| src.sym(*i, "{"))).and_then(|o| src.close(o))
        } else if let Some(open) = src.opener(&at, "{") {
            src.close(open)
        } else {
            // an alias or enum: its line, and the `|` lines that continue it
            let line = src.toks[name].line;
            (name..src.toks.len()).take_while(|i| src.toks[*i].line == line || src.sym(*i, "|") || src.sym(i - 1, "|")).last()
        };
        let Some(last) = last else { return Err(self.unreadable(&at)) };
        let mut gone: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
        gone.entry(at.file.clone()).or_default().push(src.block(src.at(&at), last));
        let uses = self.refs.uses.get(&key).cloned().unwrap_or_default();
        // the tests of a function go with it
        for s in uses.iter().filter(|s| s.kind == "test_fn") {
            let src = self.src(s)?;
            let mut end = (src.token_at(s)..src.toks.len()).find(|i| src.sym(*i, "{")).and_then(|o| src.close(o));
            while let Some(e) = end.filter(|e| src.sym(e + 1, "{")) {
                end = src.close(e + 1);
            }
            let Some(end) = end else { return Err(self.unreadable(s)) };
            gone.entry(s.file.clone()).or_default().push(src.block(src.at(s), end));
        }
        for s in &uses {
            let src = self.src(s)?;
            let pos = src.at(s);
            if !gone.get(&s.file).is_some_and(|r| r.iter().any(|(a, b)| (*a..*b).contains(&pos))) {
                return Err(self.no("E1104", Some(s), format!("`{sym}` is still used here"), "remove the use first (`nerva explain <path> <symbol> --refs` lists them all)"));
            }
        }
        for (file, ranges) in gone {
            let src = &self.srcs[&file];
            let tests = (0..src.toks.len()).filter(|i| src.ident(*i) == Some("test") && (matches!(src.toks[i + 1].tok, Tok::Str(_)) || src.ident(i + 1) == Some("fn"))).count();
            if file.ends_with(".nrvt") && tests == ranges.len() {
                self.deleted.push(file);
            } else {
                ranges.into_iter().for_each(|(a, b)| self.push(&file, (a, b, String::new())));
            }
        }
        Ok(())
    }
}

/// Splices every edit in, last first, so earlier offsets stay valid.
fn splice(text: &str, mut edits: Vec<Edit>) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    edits.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    for (from, to, new) in edits {
        chars.splice(from..to, new.chars());
    }
    chars.into_iter().collect()
}

/// Adds the imports the checker names for the new text (a parameter type, a value), as `check` would (RFC-048).
fn check_with_imports(inputs: &mut [Input]) -> Vec<Diagnostic> {
    let mut errs = recheck(inputs);
    for _ in 0..3 {
        let mut added = false;
        for d in errs.iter().filter(|d| d.code == "E0101" && d.message.ends_with("which is not imported")) {
            let Some(line) = d.suggested_fix.as_deref().and_then(|f| f.strip_prefix("add `")).and_then(|f| f.strip_suffix('`')) else { continue };
            let inward = d.file.starts_with("usecase/") || d.file.starts_with("domain/");
            if inward && ["import infra.", "import host.", "import composition."].iter().any(|p| line.starts_with(p)) {
                continue;
            }
            if let Some(i) = inputs.iter_mut().find(|i| i.0 == d.file && !i.1.lines().any(|l| l == line)) {
                i.1 = format!("{line}\n{}", i.1);
                added = true;
            }
        }
        if !added {
            break;
        }
        errs = recheck(inputs);
    }
    errs
}

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, diags, sources, failed, refs, .. } = c;
    let cmd = args[0].as_str();
    let value = args.iter().find_map(|a| a.strip_prefix("--value="));
    let positional: Vec<&str> = args.iter().skip(2).filter(|a| !a.starts_with("--")).map(String::as_str).collect();
    let usage = |form: &str| {
        eprintln!("usage: nerva {cmd} <path> {form} [--dry-run] [--format=json]");
        2
    };
    let mut plan = Plan { refs: &refs, sources: &sources, what: format!("{cmd} {}", positional.join(" ")), srcs: BTreeMap::new(), edits: BTreeMap::new(), deleted: vec![] };
    let refuse = |d: Diagnostic| {
        emit(json, vec![d], None);
        1
    };
    if failed {
        let first = diags.iter().find(|d| d.is_error()).expect("a failed analysis has an error");
        let mut d = Diagnostic::error("E1104", &first.file, first.line, first.col, format!("cannot {cmd}: the project has errors before the change; nothing was written")).fix(format!("fix them, run `nerva check {path}`, then retry"));
        d.source = first.source.clone();
        let mut all = diags.clone();
        all.push(d);
        emit(json, all, None);
        return 1;
    }
    // `name: Type` of a new parameter or field
    let typed = |s: &str| s.split_once(':').map(|(n, t)| (n.trim().to_string(), t.trim().to_string())).filter(|(n, t)| !t.is_empty() && !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_') && !nerva_parser::KEYWORDS.contains(&n.as_str()));
    let planned = match (cmd, positional.as_slice()) {
        ("add-param", [f, spec]) => match typed(spec) {
            Some((n, t)) => plan.add_param(f, &n, &t, value),
            None => return usage("<Class.fn|Contract.op> \"name: Type\" [--value=<expr>]"),
        },
        ("add-param", _) => return usage("<Class.fn|Contract.op> \"name: Type\" [--value=<expr>]"),
        ("remove-param", [f, name]) => plan.remove_param(f, name),
        ("remove-param", _) => return usage("<Class.fn|Contract.op> <name>"),
        ("add-field", [r, spec]) => match typed(spec) {
            Some((n, t)) => plan.add_field(r, &n, &t, value),
            None => return usage("<Record> \"name: Type\" [--value=<expr>]"),
        },
        ("add-field", _) => return usage("<Record> \"name: Type\" [--value=<expr>]"),
        ("remove-field", [r, name]) => plan.remove_field(r, name),
        ("remove-field", _) => return usage("<Record> <name>"),
        ("remove", [sym]) => plan.remove(sym),
        _ => return usage("<symbol>"),
    };
    if let Err(d) = planned {
        return refuse(*d);
    }
    let Plan { what, edits, deleted, .. } = plan;
    let (mut inputs, _) = read_inputs(Path::new(path));
    let text_of = |n: &str| sources.iter().find(|(f, _)| f == n).map(|(_, t)| t.clone()).unwrap_or_default();
    let edited: Vec<String> = edits.keys().cloned().collect();
    for (name, e) in &edits {
        if let Some(i) = inputs.iter_mut().find(|i| i.0 == *name) {
            i.1 = splice(&text_of(name), e.clone());
        }
    }
    inputs.retain(|i| !deleted.contains(&i.0));
    let undone = |errs: &[Diagnostic]| {
        let e = &errs[0];
        let msg = format!("cannot {what}: the project would fail check afterwards ({} at {}:{}:{}: {}); nothing was written", e.code, e.file, e.line, e.col, e.message);
        let mut d = diag("E1104", None, &e.file, msg, e.suggested_fix.as_deref().unwrap_or("fix that use first, then retry"), &sources);
        (d.line, d.col, d.source) = (e.line, e.col, e.source.clone().or(d.source));
        d
    };
    let errs = check_with_imports(&mut inputs);
    if !errs.is_empty() {
        return refuse(undone(&errs));
    }
    for i in inputs.iter_mut().filter(|i| edited.contains(&i.0)) {
        if let Ok(f) = nerva_fmt::format(&i.0, &i.1) {
            i.1 = f;
        }
    }
    let errs = check_with_imports(&mut inputs);
    if !errs.is_empty() {
        return refuse(undone(&errs));
    }
    let mut changes: Vec<Change> = inputs.iter().filter(|i| edited.contains(&i.0)).map(|i| Change { name: i.0.clone(), old: Some(text_of(&i.0)), new: Some(i.1.clone()), perms_from: None }).collect();
    changes.extend(deleted.iter().map(|n| Change { name: n.clone(), old: Some(text_of(n)), new: None, perms_from: None }));
    let dry = args.iter().any(|a| a == "--dry-run");
    if !dry {
        if let Err(d) = write_changes(Path::new(path), &changes, &sources, cmd) {
            return refuse(*d);
        }
    }
    let files: Vec<_> = changes.iter().map(|c| json!({"file": c.name, "action": if c.new.is_some() { "edit" } else { "delete" }})).collect();
    let run = "nerva check <path>";
    if json {
        emit(true, vec![], Some(json!({"command": cmd, "dry_run": dry, "applied": !dry, "files": files, "run": run})));
    } else {
        for c in &changes {
            println!("{}: {}", if c.new.is_some() { "edited" } else { "deleted" }, c.name);
        }
        println!("{}run: {run}", if dry { "dry run, nothing written\n" } else { "" });
    }
    0
}
