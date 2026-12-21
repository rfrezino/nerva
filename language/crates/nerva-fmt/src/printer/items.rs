use super::*;

impl Printer {
    pub(crate) fn items(&mut self, items: &[Item]) {
        for (i, item) in items.iter().enumerate() {
            let (line, is_import) = match item {
                Item::Import(x) => (x.pos.line, true),
                Item::Type(x) => (x.pos.line, false),
                Item::Record(x) => (x.pos.line, false),
                Item::Fn(x) => (x.pos.line, false),
                Item::Test(x) => (x.pos.line, false),
                Item::Contract(x) => (x.pos.line, false),
                Item::Implementation(x) => (x.pos.line, false),
                Item::Class(x) => (x.pos.line, false),
                Item::TestFor(x) => (x.pos.line, false),
                Item::Application(x) => (x.pos.line, false),
            };
            let prev_import = i > 0 && matches!(items[i - 1], Item::Import(_));
            let has_comment = self.comments.front().is_some_and(|c| c.line < line);
            if i > 0 && !(is_import && prev_import && !has_comment) {
                self.out.push('\n');
            }
            self.flush(line, 0);
            self.item(item);
        }
        self.flush(u32::MAX, 0);
    }

    pub(super) fn item(&mut self, item: &Item) {
        match item {
            Item::Import(i) => {
                self.out.push_str(&format!("import {}", i.path));
                if let (Some(f), Some(v), Some(a)) = (&i.from, &i.version, &i.alias) {
                    self.out.push_str(&format!(" from {f} version \"{v}\" as {a}"));
                }
                self.trail(i.pos.line);
                self.out.push('\n');
            }
            Item::Type(t) => match t.alias() {
                Some(inner) => {
                    self.out.push_str(&format!("type {} = {}", t.name, ty(inner)));
                    self.trail(t.pos.line);
                    self.out.push('\n');
                }
                None => {
                    // a short list keeps its `|`, so a malformed enum still fails the check (E0206)
                    let names: Vec<String> = t.variants().iter().map(|v| if v.payload.is_empty() { v.name.clone() } else { format!("{}({})", v.name, v.payload.iter().map(crate::helpers::ty).collect::<Vec<_>>().join(", ")) }).collect();
                    let tail = if names.len() < 2 { " |" } else { "" };
                    let one = format!("type {} = {}{tail}", t.name, names.join(" | "));
                    if one.len() <= WIDTH {
                        self.out.push_str(&one);
                        self.trail(t.pos.line);
                    } else {
                        self.out.push_str(&format!("type {} =", t.name));
                        for n in names {
                            self.out.push_str(&format!("\n  | {n}"));
                        }
                    }
                    self.out.push('\n');
                }
            },
            Item::Record(r) => {
                // always one field per line (a record with no fields stays on one line)
                if r.fields.is_empty() {
                    self.out.push_str(&format!("type {} {{}}", generic_name(&r.name, &r.type_params)));
                    self.trail(r.pos.line);
                } else {
                    self.out.push_str(&format!("type {} {{", generic_name(&r.name, &r.type_params)));
                    self.trail(r.pos.line);
                    self.out.push('\n');
                    for f in &r.fields {
                        self.out.push_str(&format!("  {}: {},\n", f.name, ty(&f.ty)));
                    }
                    self.out.push('}');
                }
                self.out.push('\n');
            }
            Item::Fn(f) => {
                self.fn_decl(f, 0);
                self.out.push('\n');
            }
            Item::Test(t) => {
                self.out.push_str(&test_head(t));
                self.block(&t.body, 0, false);
                self.out.push('\n');
            }
            Item::Contract(c) => {
                self.out.push_str(&format!("contract {} {{\n", c.name));
                for o in &c.ops {
                    self.flush(o.pos.line, 1);
                    self.out.push_str(&format!("  {}", signature("fn", &o.name, &o.params, &o.ret, &o.needs)));
                    self.trail(o.pos.line);
                    self.out.push('\n');
                }
                self.flush(c.end.line, 1);
                self.out.push_str("}\n");
            }
            Item::Implementation(i) => {
                self.out.push_str(&format!("implementation {} satisfies {} {{\n", i.name, names(&i.contracts)));
                for (k, f) in i.fns.iter().enumerate() {
                    if k > 0 {
                        self.out.push('\n');
                    }
                    self.flush(f.pos.line, 1);
                    self.pad(1);
                    self.fn_decl(f, 1);
                    self.out.push('\n');
                }
                self.out.push_str("}\n");
            }
            Item::Class(c) => {
                let from = c.lib.as_ref().map_or(String::new(), |l| format!(" from \"{l}\""));
                let ext = c.extends.as_ref().map_or(String::new(), |p| format!(" extends {p}"));
                let desc = c.description.as_ref().map_or(String::new(), |d| format!(" {}", description_literal(d)));
                let kw = c.kind.keyword();
                let fills = c.fills.as_ref().map_or(String::new(), |f| format!(" fills {f}"));
                let needs = if c.needs.is_empty() { String::new() } else { format!(" needs {}", c.needs.iter().map(|n| n.name.as_str()).collect::<Vec<_>>().join(", ")) };
                if c.satisfies.is_empty() {
                    let from = if c.kind.is_class() { String::new() } else { from };
                    self.out.push_str(&format!("{kw} {}{desc}{ext}{fills}{needs}{from} {{\n", c.name));
                } else {
                    self.out.push_str(&format!("{kw} {}{desc}{ext} satisfies {}{fills}{needs}{from} {{\n", c.name, names(&c.satisfies)));
                }
                self.cur_class = c.name.clone();
                self.class_members(c);
                self.cur_class.clear();
                if !c.members.is_empty() {
                    self.out.push('\n');
                }
                self.out.push_str("}\n");
            }
            Item::TestFor(t) => {
                self.out.push_str(&format!("test for {} {{\n", t.target));
                if let Some(setup) = &t.setup {
                    self.flush(setup.pos.line, 1);
                    self.pad(1);
                    self.out.push_str("setup ");
                    self.block(setup, 1, false);
                    self.out.push('\n');
                }
                if let Some(teardown) = &t.teardown {
                    if t.setup.is_some() {
                        self.out.push('\n');
                    }
                    self.flush(teardown.pos.line, 1);
                    self.pad(1);
                    self.out.push_str("teardown ");
                    self.block(teardown, 1, false);
                    self.out.push('\n');
                }
                for (k, c) in t.tests.iter().enumerate() {
                    if k > 0 || t.setup.is_some() || t.teardown.is_some() {
                        self.out.push('\n');
                    }
                    self.flush(c.pos.line, 1);
                    self.pad(1);
                    self.out.push_str(&test_head(c));
                    if let Some(e) = &c.each {
                        self.each_rows(e, 1);
                    }
                    self.block(&c.body, 1, false);
                    self.out.push('\n');
                }
                self.flush(t.end.line, 1);
                self.out.push_str("}\n");
            }
            Item::Application(a) => {
                self.out.push_str(&format!("composition {} {{\n", a.name));
                for b in &a.binds {
                    self.flush(b.contract_pos.line, 1);
                    self.out.push_str(&format!("  bind {} to {}", b.contract, b.implementation));
                    self.trail(b.contract_pos.line);
                    self.out.push('\n');
                }
                for s in a.start.iter().chain(&a.extra_starts) {
                    self.flush(s.pos.line, 1);
                    self.out.push_str(&format!("  start {}", s.name));
                    self.trail(s.pos.line);
                    self.out.push('\n');
                }
                self.out.push_str("}\n");
            }
        }
    }
}

impl Printer {
    /// Members in canonical order. A member owns the comments after the previous member (in source order) up to
    /// its last line, including a trailing comment on that line; comments after the last member stay last.
    fn class_members(&mut self, c: &nerva_parser::ClassDecl) {
        // right after the opening brace: a blank line goes here unless a comment opens the class
        let start = self.out.len();
        let span = |m: &Member| match m {
            Member::Fn(f) => (f.pos.line, if f.foreign.is_some() { f.pos.line } else { f.body.end.line }),
            Member::Test(t) => (t.pos.line, t.body.end.line),
            Member::Field(f) => (f.pos.line, f.pos.line),
        };
        // the comments before the first member are the class's: they stay at the top, whatever the order of the members
        let first = c.members.iter().map(|m| span(m).0).min().unwrap_or(u32::MAX);
        let mut lead = VecDeque::new();
        while self.comments.front().is_some_and(|k| k.line < first) {
            lead.push_back(self.comments.pop_front().unwrap());
        }
        let has_lead = !lead.is_empty();
        let kept = std::mem::replace(&mut self.comments, lead);
        self.flush(u32::MAX, 1);
        self.comments = kept;
        if has_lead && !c.members.is_empty() {
            self.out.push('\n');
        }
        let mut owned: Vec<(VecDeque<Comment>, Option<Comment>)> = vec![];
        for m in &c.members {
            let (_, end) = span(m);
            let mut mine = VecDeque::new();
            let mut trail = None;
            while self.comments.front().is_some_and(|k| k.line <= end) {
                let k = self.comments.pop_front().unwrap();
                if k.trailing && k.line == end && trail.is_none() {
                    trail = Some(k);
                } else {
                    mine.push_back(k);
                }
            }
            owned.push((mine, trail));
        }
        let rest = std::mem::take(&mut self.comments);
        let (tail, after): (VecDeque<Comment>, VecDeque<Comment>) = rest.into_iter().partition(|k| k.line <= c.end.line);
        let mut prev_field = false;
        for (n, &i) in crate::order::class_member_order(&c.members, c.kind).iter().enumerate() {
            let is_field = matches!(c.members[i], Member::Field(_));
            // consecutive fields sit together; everything else is separated by one blank line
            if n > 0 && !(is_field && prev_field) {
                self.out.push('\n');
            }
            prev_field = is_field;
            let (mine, trail) = std::mem::take(&mut owned[i]);
            self.comments = mine;
            let m = &c.members[i];
            let before = self.out.len();
            self.flush(span(m).0, 1);
            // comments leading the first member are the class's: a blank line closes them, so a second pass agrees
            if n == 0 && self.out.len() > before {
                self.out.push('\n');
            }
            if n == 0 && self.out.len() == start {
                self.out.push('\n');
            }
            self.pad(1);
            match m {
                Member::Fn(f) => self.fn_decl(f, 1),
                Member::Test(t) => {
                    self.out.push_str(&test_head(t));
                    // a test is outside the class: it names the class (`Class.f`), never `Self`
                    let class = std::mem::take(&mut self.cur_class);
                    self.block(&t.body, 1, false);
                    self.cur_class = class;
                }
                Member::Field(f) => {
                    if !f.visibility.is_public() {
                        self.out.push_str(f.visibility.keyword());
                        self.out.push(' ');
                    }
                    if f.readonly {
                        self.out.push_str("readonly ");
                    }
                    self.out.push_str(&format!("field {}: {}", f.name, ty(&f.ty)));
                    if let Some(e) = &f.init {
                        self.out.push_str(" = ");
                        self.expr(e, 0, 1);
                    }
                }
            }
            if let Some(k) = trail {
                self.out.push_str(&format!("  {}", k.text));
            }
            self.out.push('\n');
            self.flush(u32::MAX - 1, 1);
        }
        self.comments = tail;
        self.flush(u32::MAX - 1, 1);
        self.comments = after;
    }

    fn each_rows(&mut self, e: &nerva_parser::Each, ind: usize) {
        self.out.push_str(&format!("each ({}) {{\n", e.names.join(", ")));
        for row in &e.rows {
            self.pad(ind + 1);
            for (k, v) in row.iter().enumerate() {
                if k > 0 {
                    self.out.push_str(", ");
                }
                self.expr(v, 0, ind + 1);
            }
            self.out.push_str(";\n");
        }
        self.pad(ind);
        self.out.push_str("} ");
    }
}

/// `A, B`: the contract list of a `satisfies`.
fn names(contracts: &[nerva_parser::ContractRef]) -> String {
    contracts.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")
}

/// A description or test name: `"""text"""` when it spans lines, else a quoted string.
/// A declaration description printed by its value (RFC-038 Decision 4): one line is `"..."`, several lines are a
/// `"""` block: lines one level under the declaration, the closing `"""` at its indentation, whatever form the source used.
fn description_literal(raw: &str) -> String {
    // a one-line value is printed as it is (a blank description stays blank for E0511)
    let v = if raw.contains('\n') { nerva_parser::description_text(raw) } else { raw.to_string() };
    if !v.contains('\n') || v.contains("\"\"\"") {
        return crate::helpers::quote(&v);
    }
    let body: Vec<String> = v.lines().map(|l| if l.is_empty() { String::new() } else { format!("  {l}") }).collect();
    format!("\"\"\"\n{}\n\"\"\"", body.join("\n"))
}

fn text_literal(t: &str) -> String {
    if t.contains('\n') && !t.contains("\"\"\"") { format!("\"\"\"{t}\"\"\"") } else { crate::helpers::quote(t) }
}

fn test_head(t: &nerva_parser::TestDecl) -> String {
    let f = t.func.as_ref().map(|f| format!("fn {f} ")).unwrap_or_default();
    let name = text_literal(&t.name);
    format!("test {f}{name} ")
}
