use nerva_parser::SourceFile;
use serde_json::{json, Value};

const IR_VERSION: u32 = 1;

/// `{params, returns, needs, pure}` of one function, as `nerva explain` shows it.
pub(crate) fn signature(d: &nerva_parser::FnDecl) -> Value {
    let params: Vec<Value> = d.params.iter().map(|p| json!({"name": p.name, "type": ty(&p.ty)})).collect();
    json!({"params": params, "returns": d.ret.as_ref().map(ty), "needs": d.needs.iter().map(|n| &n.name).collect::<Vec<_>>(), "pure": d.needs.is_empty(), "visibility": vis(d)})
}

fn vis(d: &nerva_parser::FnDecl) -> &'static str {
    d.visibility.keyword()
}

/// The fields of a class with their visibility, `readonly` and whether an initialiser sets them.
pub(crate) fn class_fields(d: &nerva_parser::RecordDecl) -> Vec<Value> {
    d.class.iter().flatten().map(|f| json!({"name": f.name, "type": ty(&f.ty), "visibility": f.visibility.keyword(), "readonly": f.readonly, "initialiser": f.init.is_some()})).collect()
}

pub(crate) fn ty(t: &nerva_parser::TypeRef) -> String {
    if t.args.is_empty() { t.name.clone() } else { format!("{}<{}>", t.name, t.args.iter().map(ty).collect::<Vec<_>>().join(", ")) }
}

/// Declaration-level IR: signatures, needs, imports and bindings per module. Bodies are not included
/// (shortcut: no typed expression IR yet; add it when a native backend or the self-hosted compiler needs it).
pub(crate) fn ir(files: &[&SourceFile]) -> Value {
    use nerva_parser::Item;
    let params = |ps: &[nerva_parser::Param]| ps.iter().map(|p| json!({"name": p.name, "type": ty(&p.ty)})).collect::<Vec<_>>();
    let func = |d: &nerva_parser::FnDecl| { let mut v = json!({"name": d.name, "params": params(&d.params), "returns": d.ret.as_ref().map(ty), "pure": d.needs.is_empty(), "unsafe": d.foreign.is_some(), "visibility": vis(d), "needs": d.needs.iter().map(|n| &n.name).collect::<Vec<_>>()}); if d.is_override { v["override"] = json!(true); } v };
    let modules: Vec<Value> = files.iter().map(|f| {
        let mut decls = vec![];
        let mut imports = vec![];
        for i in &f.items {
            match i {
                Item::Import(d) => imports.push(json!(d.path)),
                Item::Type(d) => decls.push(match d.alias() {
                    Some(inner) => json!({"kind": "newtype", "name": d.name, "inner": ty(inner)}),
                    None => json!({"kind": "enum", "name": d.name, "variants": d.variants().iter().map(|v| &v.name).collect::<Vec<_>>()}),
                }),
                Item::Record(d) if d.class.is_some() => decls.push(json!({"kind": "class_fields", "name": d.name, "extends": d.extends, "fields": class_fields(d)})),
                Item::Record(d) => decls.push(json!({"kind": "record", "name": d.name, "fields": params(&d.fields)})),
                Item::Fn(d) => decls.push({ let mut v = func(d); v["kind"] = json!("fn"); v }),
                Item::Test(d) => decls.push(json!({"kind": "test", "name": d.name})),
                Item::Contract(d) => decls.push(json!({"kind": "contract", "name": d.name, "ops": d.ops.iter().map(|o| json!({"name": o.name, "params": params(&o.params), "returns": o.ret.as_ref().map(ty)})).collect::<Vec<_>>()})),
                Item::Implementation(d) => decls.push(json!({"kind": "implementation", "name": d.name, "satisfies": d.contracts.iter().map(|c| &c.name).collect::<Vec<_>>(), "fns": d.fns.iter().map(func).collect::<Vec<_>>()})),
                Item::Class(_) | Item::TestFor(_) => {}
                Item::Application(d) => decls.push(json!({"kind": "application", "name": d.name, "binds": d.binds.iter().map(|b| json!({"contract": b.contract, "implementation": b.implementation})).collect::<Vec<_>>(), "start": d.start.as_ref().map(|n| &n.name)})),
            }
        }
        // per class: what it reaches outside the program (the union of its functions' `needs`)
        let mut classes: std::collections::BTreeMap<String, (Vec<String>, std::collections::BTreeSet<String>)> = Default::default();
        for i in &f.items {
            match i {
                Item::Fn(d) => {
                    if let Some((c, _)) = d.name.split_once('.') {
                        classes.entry(c.to_string()).or_default().1.extend(d.needs.iter().map(|n| n.name.clone()));
                    }
                }
                Item::Implementation(d) => {
                    let e = classes.entry(d.name.clone()).or_default();
                    e.0 = d.contracts.iter().map(|c| c.name.clone()).collect();
                    e.1.extend(d.fns.iter().flat_map(|f| f.needs.iter().map(|n| n.name.clone())));
                }
                _ => {}
            }
        }
        let usecases: std::collections::BTreeMap<&str, (&str, Option<&str>)> = f.items.iter().filter_map(|i| if let Item::Class(c) = i { Some((c.name.as_str(), (c.kind.keyword(), c.description.as_deref()))) } else { None }).collect();
        let classes: Vec<Value> = classes.into_iter().map(|(name, (satisfies, ext))| {
            let mut v = json!({"name": name, "satisfies": satisfies, "pure": ext.is_empty(), "external": ext});
            if let Some((kind, d)) = usecases.get(name.as_str()) {
                v["decl_kind"] = json!(kind);
                if d.is_some() || *kind == "usecase" {
                    v["description"] = json!(d.map(nerva_parser::description_text).unwrap_or_default());
                }
            }
            v
        }).collect();
        json!({"module": nerva_check::module_of(&f.name), "layer": nerva_check::layer_of(&f.name), "imports": imports, "classes": classes, "declarations": decls})
    }).collect();
    json!({"ir_version": IR_VERSION, "bodies": "omitted", "modules": modules})
}
