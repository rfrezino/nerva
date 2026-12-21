//! `[solution.plugins]` (RFC-053): a point where anyone can add one more implementation of a contract.
//! The language binds one class per contract and an `infra` is never called directly (E0505, E0506), so a plugin is a plain class
//! in `infra/` (a helper a sibling `infra` may call) with the functions of the point's contract, and a generated `infra` dispatcher
//! (`<Contract>Dispatch`, satisfying the solution's `<Contract>s`) routes a request to the class whose `provider()` matches.
use nerva_parser::{DeclKind, Item, Member, Program, TypeRef};

pub struct PointDef {
    pub name: String,
    pub contract: String,
    /// The conformance test as text, `{class}` and `{module}` filled in by `conformance`.
    pub template: String,
}

pub struct Op {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub ret: Option<String>,
}

pub struct Point {
    pub def: PointDef,
    pub set: String,
    pub dispatcher: String,
    /// `infra/<contract>_dispatch.nrv`.
    pub file: String,
    pub contract_file: String,
    pub set_file: String,
    pub ops: Vec<Op>,
    pub set_ops: Vec<Op>,
}

const KEYS: [&str; 2] = ["contract", "conformance"];

pub fn parse(table: Option<&toml::Value>) -> Result<Vec<PointDef>, String> {
    let Some(t) = table else { return Ok(vec![]) };
    let t = t.as_table().ok_or("[solution.plugins] must be a table of `name = { ... }`")?;
    let mut out = vec![];
    for (name, v) in t {
        let v = v.as_table().ok_or_else(|| format!("[solution.plugins] {name}: must be a table"))?;
        if let Some(k) = v.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(format!("[solution.plugins] {name}: unknown key `{k}` (allowed: {})", KEYS.join(", ")));
        }
        let text = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from).ok_or_else(|| format!("[solution.plugins] {name}: `{k}` is required (text)"));
        let template = text("conformance")?;
        if !template.contains("{class}") || !template.contains("{module}") {
            return Err(format!("[solution.plugins] {name}: `conformance` is a test file with `{{class}}` and `{{module}}` where the class and its module go"));
        }
        out.push(PointDef { name: name.clone(), contract: text("contract")?, template });
    }
    Ok(out)
}

fn ty(t: &TypeRef) -> String {
    if t.args.is_empty() { t.name.clone() } else { format!("{}<{}>", t.name, t.args.iter().map(ty).collect::<Vec<_>>().join(", ")) }
}

fn contract(p: &Program, name: &str) -> Option<(String, Vec<Op>)> {
    p.files.iter().find_map(|f| {
        f.items.iter().find_map(|i| match i {
            Item::Contract(c) if c.name == name => Some((f.name.clone(), c.ops.iter().map(|o| Op { name: o.name.clone(), params: o.params.iter().map(|a| (a.name.clone(), ty(&a.ty))).collect(), ret: o.ret.as_ref().map(ty) }).collect())),
            _ => None,
        })
    })
}

/// The point with its contract and the set contract `<Contract>s` read from the program.
pub fn point(p: &Program, def: PointDef) -> Result<Point, String> {
    let (contract_file, ops) = contract(p, &def.contract).ok_or_else(|| format!("[solution.plugins] {}: contract `{}` is not declared in the project", def.name, def.contract))?;
    let set = format!("{}s", def.contract);
    let (set_file, set_ops) = contract(p, &set).ok_or_else(|| format!("[solution.plugins] {}: declare the contract `{set}` in domain/ (the dispatcher satisfies it): `names()` and each operation of `{}` with a `provider` first parameter", def.name, def.contract))?;
    if !ops.iter().any(|o| o.name == "provider" && o.params.is_empty() && o.ret.is_some()) {
        return Err(format!("[solution.plugins] {}: contract `{}` needs `fn provider() -> <Name type>`", def.name, def.contract));
    }
    let dispatcher = format!("{}Dispatch", def.contract);
    let file = format!("infra/{}.nrv", nerva_check::snake_case(&dispatcher));
    Ok(Point { def, set, dispatcher, file, contract_file, set_file, ops, set_ops })
}

/// The classes of `file` that have every function of the contract (public, same names): the plugins that file adds.
pub fn classes_in(p: &Program, point: &Point, file: &str) -> Vec<String> {
    let mut out = vec![];
    for f in p.files.iter().filter(|f| f.name == file && !f.external) {
        for i in &f.items {
            if let Item::Class(c) = i {
                let has = |n: &str| c.members.iter().any(|m| matches!(m, Member::Fn(d) if d.name == n && d.visibility.is_public()));
                if c.kind == DeclKind::Class && point.ops.iter().all(|o| has(&o.name)) {
                    out.push(c.name.clone());
                }
            }
        }
    }
    out
}

pub fn module(file: &str) -> String {
    file.trim_end_matches(".nrv").replace('/', ".")
}

pub fn class_file(class: &str) -> String {
    format!("infra/{}.nrv", nerva_check::snake_case(class))
}

pub fn conformance_path(class: &str) -> String {
    format!("tests/infra/{}.nrvt", nerva_check::snake_case(class))
}

pub fn conformance(def: &PointDef, class: &str) -> String {
    def.template.replace("{class}", class).replace("{module}", &module(&class_file(class)))
}

/// The `test "..." { }` blocks of the rendered conformance test, without the `test for` wrapper and the imports: what a plugin's own
/// test file must contain (it may hold more tests).
pub fn conformance_cases(def: &PointDef, class: &str) -> String {
    let text = conformance(def, class);
    let start = text.find("test for ").and_then(|i| text[i..].find('{').map(|j| i + j + 1)).unwrap_or(0);
    let end = text.rfind('}').unwrap_or(text.len());
    text[start..end.max(start)].trim_matches('\n').to_string()
}

/// `provider` as text: a newtype is unwrapped with `raw`.
fn plain(expr: String, ty: &str) -> String {
    if ty == "text" { expr } else { format!("raw({expr})") }
}

/// The dispatcher for `classes` (class, file). Set operations are `names() -> N` and `<op>(provider: P, ...) -> Option<R>`.
pub fn render(pt: &Point, classes: &[(String, String)]) -> Result<String, String> {
    let provider_ret = pt.ops.iter().find(|o| o.name == "provider").and_then(|o| o.ret.clone()).unwrap_or_default();
    let mut imports = vec![module(&pt.contract_file), module(&pt.set_file)];
    imports.extend(classes.iter().map(|c| module(&c.1)));
    imports.dedup();
    let mut seen = vec![];
    imports.retain(|i| !seen.contains(i) && { seen.push(i.clone()); true });
    let mut o = String::new();
    for i in &imports {
        o += &format!("import {i}\n");
    }
    o += &format!("\ninfra {} \"Generated by nerva (solution plugin add, new --from), do not edit: routes a request to the active {} classes by provider name\" satisfies {} {{\n", pt.dispatcher, pt.def.contract, pt.set);
    let mut fns = vec![];
    for op in &pt.set_ops {
        let params = op.params.iter().map(|(n, t)| format!("{n}: {t}")).collect::<Vec<_>>().join(", ");
        let ret = op.ret.clone().ok_or_else(|| format!("`{}.{}` needs a result", pt.set, op.name))?;
        let head = format!("  fn {}({params}) -> {ret} {{", op.name);
        if op.name == "names" && op.params.is_empty() {
            let joined = if classes.is_empty() { "\"\"".to_string() } else { classes.iter().map(|c| plain(format!("{}.provider()", c.0), &provider_ret)).collect::<Vec<_>>().join(" + \",\" + ") };
            let value = if ret == "text" { joined } else { format!("{ret}({joined})") };
            // the formatter keeps a body on the signature's line up to 100 columns (nerva-fmt WIDTH), else one line below it
            let one = format!("{head} {value} }}");
            fns.push(if one.chars().count() <= 100 { one } else { format!("{head}\n    {value}\n  }}") });
            continue;
        }
        let (Some(first), Some(inner)) = (op.params.first(), ret.strip_prefix("Option<")) else {
            return Err(format!("`{}.{}` must be `names()` or take `provider` first and return Option<...>", pt.set, op.name));
        };
        if first.0 != "provider" || !pt.ops.iter().any(|c| c.name == op.name && c.ret.as_deref() == Some(&ret) && c.params.len() + 1 == op.params.len()) {
            return Err(format!("`{}.{}` must be `{}` with `provider: {provider_ret}` as the first parameter (it is not an operation of `{}`)", pt.set, op.name, op.name, pt.def.contract));
        }
        let _ = inner;
        let args = op.params.iter().skip(1).map(|p| p.0.clone()).collect::<Vec<_>>().join(", ");
        if classes.is_empty() {
            fns.push(format!("{head} None }}"));
            continue;
        }
        let mut body = format!("{head}\n");
        for (c, _) in classes {
            body += &format!("    if {} == {} {{\n      return {c}.{}({args})\n    }}\n", plain("provider".into(), &first.1), plain(format!("{c}.provider()"), &provider_ret), op.name);
        }
        body += "    None\n  }";
        fns.push(body);
    }
    o += &fns.join("\n\n");
    o += "\n}\n";
    // the generated file is kept canonical by the formatter, so `check --read-only` accepts it
    Ok(nerva_fmt::format(&pt.file, &o).unwrap_or(o))
}
