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
                self.out.push('\n');
            }
            Item::Type(t) => self.out.push_str(&format!("type {} = {}\n", t.name, ty(&t.inner))),
            Item::Record(r) => {
                let one = format!("type {} {{ {} }}", r.name, params(&r.fields));
                if one.len() <= WIDTH {
                    self.out.push_str(&one);
                } else {
                    self.out.push_str(&format!("type {} {{\n", r.name));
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
                self.out.push_str(&format!("test {} ", t.name));
                self.block(&t.body, 0, false);
                self.out.push('\n');
            }
            Item::Contract(c) => {
                self.out.push_str(&format!("contract {} {{\n", c.name));
                for o in &c.ops {
                    self.flush(o.pos.line, 1);
                    self.out.push_str(&format!("  {}\n", signature("fn", &o.name, &o.params, &o.ret, &[])));
                }
                self.flush(u32::MAX - 1, 1);
                self.out.push_str("}\n");
            }
            Item::Implementation(i) => {
                self.out.push_str(&format!("implementation {} satisfies {} {{\n", i.name, i.contract));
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
                match &c.satisfies {
                    Some(contract) => self.out.push_str(&format!("class {} satisfies {contract}{from} {{\n", c.name)),
                    None => self.out.push_str(&format!("class {} {{\n", c.name)),
                }
                for (k, m) in c.members.iter().enumerate() {
                    if k > 0 {
                        self.out.push('\n');
                    }
                    let line = match m {
                        Member::Fn(f) => f.pos.line,
                        Member::Test(t) => t.pos.line,
                    };
                    self.flush(line, 1);
                    self.pad(1);
                    match m {
                        Member::Fn(f) => self.fn_decl(f, 1),
                        Member::Test(t) => {
                            self.out.push_str(&format!("test {} ", t.name));
                            self.block(&t.body, 1, false);
                        }
                    }
                    self.out.push('\n');
                }
                self.flush(u32::MAX - 1, 1);
                self.out.push_str("}\n");
            }
            Item::TestFor(t) => {
                self.out.push_str(&format!("test for {} {{\n", t.target));
                for (k, c) in t.tests.iter().enumerate() {
                    if k > 0 {
                        self.out.push('\n');
                    }
                    self.flush(c.pos.line, 1);
                    self.pad(1);
                    self.out.push_str(&format!("test {} ", c.name));
                    self.block(&c.body, 1, false);
                    self.out.push('\n');
                }
                self.flush(u32::MAX - 1, 1);
                self.out.push_str("}\n");
            }
            Item::Application(a) => {
                self.out.push_str(&format!("application {} {{\n", a.name));
                for b in &a.binds {
                    self.flush(b.contract_pos.line, 1);
                    self.out.push_str(&format!("  bind {} to {}\n", b.contract, b.implementation));
                }
                if let Some(s) = &a.start {
                    self.flush(s.pos.line, 1);
                    self.out.push_str(&format!("  start {}\n", s.name));
                }
                self.out.push_str("}\n");
            }
        }
    }
}
