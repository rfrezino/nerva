//! `BLUEPRINT.json` (RFC-053): what a blueprint uses, collected from `nerva.toml`, `nerva.lock` and the code, so it cannot drift.
use super::{features, plugins};
use crate::project::{project_type, ProjectType};
use nerva_parser::{walk_fn, Expr, ExprKind, FnDecl, Item, Member, Program, Visit};
use std::path::Path;

pub const SCHEMA_VERSION: i64 = 2;

pub struct Part {
    pub reference: String,
    pub requirement: String,
    pub version: String,
    pub kind: String,
    pub sha256: String,
    pub registry: String,
}

pub struct SlotFact {
    /// `<blueprint name>.<snake_case(class)>`: what a declaration says after `fills`.
    pub id: String,
    /// `usecase` (the app writes a `usecase` class), `contract` (the app writes an `infra` class that satisfies it) or `class` (a plain class the blueprint ships in an editable file and the app keeps).
    pub kind: &'static str,
    pub contract: Option<String>,
    pub class: String,
    /// The contract's file, or the starter class's file.
    pub file: String,
    /// Where the app writes its class.
    pub write_to: String,
    pub operations: Vec<(String, String)>,
}

pub struct Setting {
    pub name: String,
    pub function: String,
    pub file: String,
    pub default: Option<String>,
}

pub struct FeatureFact {
    pub name: String,
    pub default: bool,
    pub description: String,
    pub dependencies: Vec<String>,
    pub files: Vec<String>,
    /// `Contract=Implementation`, each a `bind` line of `composition/`.
    pub binds: Vec<String>,
    /// `Contract=Fallback` used when the feature is off.
    pub otherwise: Vec<String>,
    /// `point=Class`: classes in the feature's files that add an implementation to a plugin point.
    pub plugs: Vec<String>,
}

pub struct PointFact {
    pub name: String,
    pub contract: String,
    pub operations: Vec<(String, String)>,
    /// Classes plugged by the features that are on by default.
    pub default: Vec<String>,
    pub conformance: String,
    /// The conformance test as written in the blueprint (`{class}` and `{module}` where they go): what `plugin add` fills in.
    pub conformance_template: String,
    pub add_command: String,
}

pub struct Facts {
    pub name: String,
    pub version: String,
    pub description: String,
    pub nerva: String,
    pub parts: Vec<Part>,
    pub provides: Vec<(String, String)>,
    /// Contracts the blueprint needs from the app or from another blueprint.
    pub requires: Vec<String>,
    /// `owner.name@requirement` of blueprints that `add` adopts along with this one.
    pub includes: Vec<String>,
    pub slots: Vec<SlotFact>,
    pub features: Vec<FeatureFact>,
    pub plugin_points: Vec<PointFact>,
    /// Generated files (dispatchers) that are missing or differ from what the code says: `--write` rewrites them, `package` refuses.
    pub stale: Vec<(String, String)>,
    pub settings: Vec<Setting>,
    pub read_first: Vec<String>,
    /// The exact files `new --from` / `blueprint add` copy into the app (RFC-055): what the blueprint owns there.
    pub owns_paths: Vec<String>,
    pub owns_app: Vec<String>,
    /// The text of `GUIDANCE.md`: what the blueprint uses, versions, how agents use it.
    pub guidance: String,
}

/// Files of a blueprint that are not copied into an app: its own manifest and docs, the composition (merged into the app's
/// one composition) and the starters (the app writes its own). `new --from` and `owns.paths` both use this, so they cannot drift.
pub fn is_scaffolded(path: &str, starters: &[String]) -> bool {
    !matches!(path, "nerva.toml" | "ARCHITECTURE.md" | "GUIDANCE.md" | "BLUEPRINT.json" | "README.md") && !path.starts_with("composition/") && !starters.iter().any(|s| s == path)
}

/// A JSON value that keeps the order its keys were written in (`serde_json` sorts them without a feature that would change every other JSON the toolchain prints).
pub enum J {
    S(String),
    I(i64),
    B(bool),
    A(Vec<J>),
    O(Vec<(&'static str, J)>),
}

impl J {
    fn s(v: &str) -> J {
        J::S(v.to_string())
    }

    fn strs(v: &[String]) -> J {
        J::A(v.iter().map(|s| J::s(s)).collect())
    }

    /// `pretty`: 2-space indent; otherwise one line.
    pub fn render(&self, pretty: bool) -> String {
        let mut out = String::new();
        self.write(&mut out, pretty, 0);
        out
    }

    fn write(&self, out: &mut String, pretty: bool, depth: usize) {
        let pad = |out: &mut String, d: usize| {
            if pretty {
                out.push('\n');
                out.push_str(&"  ".repeat(d));
            }
        };
        match self {
            J::S(s) => out.push_str(&serde_json::to_string(s).unwrap_or_default()),
            J::I(i) => out.push_str(&i.to_string()),
            J::B(b) => out.push_str(if *b { "true" } else { "false" }),
            J::A(items) if items.is_empty() => out.push_str("[]"),
            J::A(items) => {
                out.push('[');
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    pad(out, depth + 1);
                    v.write(out, pretty, depth + 1);
                }
                pad(out, depth);
                out.push(']');
            }
            J::O(fields) => {
                out.push('{');
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    pad(out, depth + 1);
                    out.push_str(&format!("\"{k}\":{}", if pretty { " " } else { "" }));
                    v.write(out, pretty, depth + 1);
                }
                pad(out, depth);
                out.push('}');
            }
        }
    }
}

impl Facts {
    /// The `BLUEPRINT.json` document, keys in the order of the spec.
    pub fn json(&self) -> J {
        J::O(vec![
            ("schema_version", J::I(SCHEMA_VERSION)),
            ("blueprint", J::O(vec![("name", J::s(&self.name)), ("version", J::s(&self.version)), ("description", J::s(&self.description)), ("nerva", J::s(&self.nerva))])),
            ("parts", J::A(self.parts.iter().map(|p| J::O(vec![("ref", J::s(&p.reference)), ("requirement", J::s(&p.requirement)), ("version", J::s(&p.version)), ("kind", J::s(&p.kind)), ("sha256", J::s(&p.sha256)), ("registry", J::s(&p.registry))])).collect())),
            ("provides", J::A(self.provides.iter().map(|(c, i)| J::O(vec![("contract", J::s(c)), ("implementation", J::s(i))])).collect())),
            ("requires", J::strs(&self.requires)),
            ("includes", J::strs(&self.includes)),
            ("slots", J::A(self.slots.iter().map(slot_json).collect())),
            ("features", J::A(self.features.iter().map(feature_json).collect())),
            ("plugin_points", J::A(self.plugin_points.iter().map(point_json).collect())),
            ("settings", J::A(self.settings.iter().map(setting_json).collect())),
            ("read_first", J::strs(&self.read_first)),
            ("owns", J::O(vec![("paths", J::strs(&self.owns_paths)), ("app", J::strs(&self.owns_app))])),
            ("guidance", J::s(&self.guidance)),
            ("architecture", J::O(vec![("file", J::s("ARCHITECTURE.md")), ("headings", J::A(super::architecture::HEADINGS.iter().map(|h| J::s(h)).collect()))])),
        ])
    }

    /// The file `nerva blueprint explain --write` writes: pretty, trailing newline.
    pub fn file_text(&self) -> String {
        self.json().render(true) + "\n"
    }
}

fn slot_json(s: &SlotFact) -> J {
    let mut f = vec![("id", J::s(&s.id)), ("kind", J::s(s.kind))];
    if let Some(c) = &s.contract {
        f.push(("contract", J::s(c)));
    }
    f.push(("class", J::s(&s.class)));
    f.push(("file", J::s(&s.file)));
    f.push(("write_to", J::s(&s.write_to)));
    f.push(("operations", J::A(s.operations.iter().map(|(n, g)| J::O(vec![("name", J::s(n)), ("signature", J::s(g))])).collect())));
    J::O(f)
}

fn feature_json(f: &FeatureFact) -> J {
    let adds = J::O(vec![("dependencies", J::strs(&f.dependencies)), ("files", J::strs(&f.files)), ("binds", J::strs(&f.binds)), ("otherwise", J::strs(&f.otherwise)), ("plugs", J::strs(&f.plugs))]);
    J::O(vec![("name", J::s(&f.name)), ("default", J::B(f.default)), ("description", J::s(&f.description)), ("adds", adds)])
}

fn point_json(p: &PointFact) -> J {
    let ops = J::A(p.operations.iter().map(|(n, g)| J::O(vec![("name", J::s(n)), ("signature", J::s(g))])).collect());
    // `implementations` is filled by the registry page from the contract's `satisfied_by`; offline it is empty
    J::O(vec![("name", J::s(&p.name)), ("contract", J::s(&p.contract)), ("operations", ops), ("default", J::strs(&p.default)), ("conformance", J::s(&p.conformance)), ("conformance_template", J::s(&p.conformance_template)), ("add_command", J::s(&p.add_command)), ("implementations", J::A(vec![]))])
}

fn setting_json(s: &Setting) -> J {
    let mut f = vec![("name", J::s(&s.name)), ("function", J::s(&s.function)), ("file", J::s(&s.file))];
    if let Some(d) = &s.default {
        f.push(("default", J::s(d)));
    }
    J::O(f)
}

/// Reads of the environment with a literal name: `env_or("PORT", "8080")`, `env_get("X")`, `config_load(lines, ["KEY"])`.
struct Reads<'a> {
    function: String,
    file: &'a str,
    out: &'a mut Vec<Setting>,
}

impl Visit for Reads<'_> {
    fn expr(&mut self, e: &Expr) {
        let ExprKind::Call { callee, args, .. } = &e.kind else { return };
        let lit = |a: Option<&Expr>| match a.map(|a| &a.kind) {
            Some(ExprKind::Str { value }) => Some(value.clone()),
            _ => None,
        };
        let mut push = |name: String, default: Option<String>| {
            let s = Setting { name, function: self.function.clone(), file: self.file.to_string(), default };
            if !self.out.iter().any(|o| o.name == s.name && o.file == s.file && o.function == s.function) {
                self.out.push(s);
            }
        };
        match callee.as_str() {
            "env_or" => lit(args.first()).into_iter().for_each(|n| push(n, lit(args.get(1)))),
            "env_get" => lit(args.first()).into_iter().for_each(|n| push(n, None)),
            "config_load" => {
                if let Some(ExprKind::List { items }) = args.get(1).map(|a| &a.kind) {
                    items.iter().filter_map(|i| lit(Some(i))).for_each(|n| push(n, None));
                }
            }
            _ => {}
        }
    }
}

fn settings(p: &Program) -> Vec<Setting> {
    let mut out = vec![];
    let mut files: Vec<_> = p.files.iter().filter(|f| !f.external && (f.name.starts_with("host/") || f.name.starts_with("composition/"))).collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    for f in files {
        let mut walk = |function: String, d: &FnDecl| walk_fn(&mut Reads { function, file: &f.name, out: &mut out }, d);
        for i in &f.items {
            match i {
                Item::Fn(d) => walk(d.name.clone(), d),
                Item::Class(c) => c.members.iter().for_each(|m| {
                    if let Member::Fn(d) = m {
                        walk(format!("{}.{}", c.name, d.name), d);
                    }
                }),
                _ => {}
            }
        }
    }
    out
}

fn provides(p: &Program) -> Vec<(String, String)> {
    let mut files: Vec<_> = p.files.iter().filter(|f| !f.external && f.name.starts_with("composition/")).collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files.iter().flat_map(|f| &f.items).filter_map(|i| if let Item::Application(a) = i { Some(a) } else { None }).flat_map(|a| a.binds.iter().map(|b| (b.contract.clone(), b.implementation.clone()))).collect()
}

fn contract_ops(p: &Program, contract: &str) -> Option<(String, Vec<(String, String)>)> {
    p.files.iter().find_map(|f| {
        f.items.iter().find_map(|i| match i {
            Item::Contract(c) if c.name == contract => Some((f.name.clone(), c.ops.iter().map(|o| (o.name.clone(), nerva_check::signature(&o.name, &o.params, &o.ret))).collect())),
            _ => None,
        })
    })
}

fn starters(table: &toml::Table) -> Vec<String> {
    table.get("blueprint").and_then(|b| b.get("starter")).and_then(|s| s.as_array()).into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()
}

fn slots(p: &Program, table: &toml::Table, dir: &Path, prefix: &str) -> Result<Vec<SlotFact>, String> {
    let starters = starters(table);
    if let Some(missing) = starters.iter().find(|s| !dir.join(s).is_file()) {
        return Err(format!("[blueprint] starter lists `{missing}`, which does not exist"));
    }
    let list = table.get("blueprint").and_then(|b| b.get("slots")).and_then(|s| s.as_array()).cloned().unwrap_or_default();
    let mut out = vec![];
    for s in &list {
        let text = |k: &str| s.get(k).and_then(|v| v.as_str()).map(String::from);
        let (kind, contract, class) = match (text("usecase"), text("contract"), text("class")) {
            (Some(u), None, _) => ("usecase", None, u),
            (None, Some(c), Some(k)) => ("contract", Some(c), k),
            (None, None, Some(k)) => ("class", None, k),
            _ => return Err("[blueprint] slots: each slot is `{ usecase = \"Name\", file = \"usecase/name.nrv\" }`, `{ contract = \"Name\", class = \"Class\" }` or `{ class = \"Name\", file = \"host/name.nrv\" }`".into()),
        };
        let (file, write_to, operations) = if let Some(c) = &contract {
            let (f, ops) = contract_ops(p, c).ok_or_else(|| format!("[blueprint] slots: contract `{c}` is not declared in the project"))?;
            (f, format!("infra/{}.nrv", nerva_check::snake_case(&class)), ops)
        } else {
            let f = text("file").ok_or_else(|| format!("[blueprint] slots: the usecase slot `{class}` needs `file` (its starter class)"))?;
            if !dir.join(&f).is_file() {
                return Err(format!("[blueprint] slots: the starter file `{f}` of slot `{class}` does not exist"));
            }
            let want_kind = if kind == "usecase" { nerva_parser::DeclKind::Usecase } else { nerva_parser::DeclKind::Class };
            let ops = nerva_check::class_signatures(p, want_kind, &class);
            if ops.is_empty() {
                return Err(format!("[blueprint] slots: `{f}` has no `{} {class}` with public functions", want_kind.keyword()));
            }
            (f.clone(), f, ops)
        };
        out.push(SlotFact { id: format!("{prefix}.{}", nerva_check::snake_case(&class)), kind, contract, class, file, write_to, operations });
    }
    Ok(out)
}

fn nrv_in(dir: &Path, folder: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir.join(folder)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "nrv")).filter_map(|p| Some(format!("{folder}/{}", p.file_name()?.to_string_lossy()))).collect();
    v.sort();
    v
}

fn read_first(dir: &Path, slots: &[SlotFact]) -> Vec<String> {
    let mut v: Vec<String> = ["ARCHITECTURE.md", "README.md", "nerva.toml"].into_iter().filter(|f| dir.join(f).is_file()).map(String::from).collect();
    v.extend(slots.iter().map(|s| s.file.clone()));
    for folder in ["composition", "host", "infra"] {
        v.extend(nrv_in(dir, folder));
    }
    let mut seen = vec![];
    v.retain(|f| dir.join(f).is_file() && !seen.contains(f) && { seen.push(f.clone()); true });
    v
}

/// The `bind` lines of every own composition file as `Contract=Implementation`.
fn composition_binds(p: &Program) -> Vec<String> {
    p.files.iter().filter(|f| !f.external && f.name.starts_with("composition/")).flat_map(|f| &f.items).filter_map(|i| if let Item::Application(a) = i { Some(a) } else { None }).flat_map(|a| a.binds.iter().map(|b| format!("{}={}", b.contract, b.implementation))).collect()
}

type Extras = (Vec<FeatureFact>, Vec<PointFact>, Vec<(String, String)>);

/// Features and plugin points, validated against the code and the composition.
fn extras(p: &Program, table: &toml::Table, dir: &Path, prefix: &str) -> Result<Extras, String> {
    let bp = table.get("blueprint");
    let feats = features::parse(bp.and_then(|b| b.get("features")))?;
    let defs = plugins::parse(bp.and_then(|b| b.get("plugins")))?;
    let deps: Vec<&String> = table.get("dependencies").and_then(|d| d.as_table()).map(|d| d.keys().collect()).unwrap_or_default();
    let binds = composition_binds(p);
    let mut points = vec![];
    for d in defs {
        points.push(plugins::point(p, d)?);
    }
    let mut facts = vec![];
    for f in &feats {
        if let Some(m) = f.files.iter().find(|x| !dir.join(x).is_file()) {
            return Err(format!("[blueprint.features] {}: file `{m}` does not exist", f.name));
        }
        if let Some(m) = f.dependencies.iter().find(|d| !deps.contains(d)) {
            return Err(format!("[blueprint.features] {}: dependency `{m}` is not in [dependencies]", f.name));
        }
        if let Some(o) = f.otherwise.iter().find(|o| !f.binds.iter().any(|b| b.split_once('=').map(|x| x.0) == o.split_once('=').map(|x| x.0)) || !dir.join(plugins::class_file(o.split_once('=').map(|x| x.1).unwrap_or(""))).is_file()) {
            return Err(format!("[blueprint.features] {}: `otherwise` entry `{o}` needs a bind of that contract in `binds` and the file infra/<snake fallback>.nrv", f.name));
        }
        if let Some(b) = f.binds.iter().find(|b| !binds.contains(b)) {
            return Err(format!("[blueprint.features] {}: bind `{b}` (Contract=Implementation) is not a `bind` line of composition/", f.name));
        }
        let plugs = points.iter().flat_map(|pt| f.files.iter().flat_map(|file| plugins::classes_in(p, pt, file)).map(|c| format!("{}={c}", pt.def.name))).collect();
        facts.push(FeatureFact { name: f.name.clone(), default: f.default, description: f.description.clone(), dependencies: f.dependencies.clone(), files: f.files.clone(), binds: f.binds.clone(), otherwise: f.otherwise.clone(), plugs });
    }
    let mut out = vec![];
    let mut stale = vec![];
    for pt in &points {
        let plugged = |only_default: bool| -> Vec<(String, String)> {
            feats.iter().filter(|f| !only_default || f.default).flat_map(|f| f.files.iter().flat_map(|file| plugins::classes_in(p, pt, file).into_iter().map(move |c| (c, file.clone())))).collect()
        };
        let all = plugged(false);
        for (c, _) in &all {
            let path = plugins::conformance_path(c);
            if !std::fs::read_to_string(dir.join(&path)).is_ok_and(|t| t.contains(&plugins::conformance_cases(&pt.def, c))) {
                return Err(format!("{path} must hold the tests of the point's conformance template for `{c}` (`conformance` in [blueprint.plugins] {}; the blueprint tests its own plugins with them)", pt.def.name));
            }
        }
        let want = plugins::render(pt, &all)?;
        if std::fs::read_to_string(dir.join(&pt.file)).ok().as_deref() != Some(want.as_str()) {
            stale.push((pt.file.clone(), want));
        }
        out.push(PointFact {
            name: pt.def.name.clone(),
            contract: pt.def.contract.clone(),
            operations: pt.ops.iter().map(|o| (o.name.clone(), format!("{}({}){}", o.name, o.params.iter().map(|(n, t)| format!("{n}: {t}")).collect::<Vec<_>>().join(", "), o.ret.as_ref().map(|r| format!(" -> {r}")).unwrap_or_default()))).collect(),
            default: plugged(true).into_iter().map(|c| c.0).collect(),
            conformance: "tests/infra/<snake_case_class>.nrvt".into(),
            conformance_template: pt.def.template.clone(),
            add_command: format!("nerva blueprint plugin add {prefix}.{} <Class>", pt.def.name),
        });
    }
    Ok((facts, out, stale))
}

/// Everything `BLUEPRINT.json` says about the blueprint in `dir`. Errors say what to run.
pub fn collect(dir: &Path) -> Result<Facts, String> {
    if project_type(dir)? != ProjectType::Blueprint {
        return Err("this is not a blueprint: set `[project] type = \"blueprint\"` in nerva.toml".into());
    }
    let text = std::fs::read_to_string(dir.join("nerva.toml")).map_err(|_| "no nerva.toml in the project".to_string())?;
    let table = text.parse::<toml::Table>().map_err(|_| "nerva.toml is not valid TOML".to_string())?;
    let pkg = table.get("package").and_then(|p| p.as_table()).ok_or("nerva.toml needs a [package] table")?;
    let field = |k: &str| pkg.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let nerva = table.get("project").and_then(|p| p.get("nerva")).and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| field("nerva"));
    let owner = field("owner");
    let name = if owner.is_empty() { field("name") } else { format!("{owner}.{}", field("name")) };
    let parts = crate::commands::locked_parts(dir)?;
    let (program, diags, _) = crate::load::load(dir);
    if let Some(d) = diags.iter().find(|d| d.is_error()) {
        return Err(format!("the project does not load ({}: {}); run `nerva check {}`", d.file, d.message, dir.display()));
    }
    let slots = slots(&program, &table, dir, &field("name"))?;
    let (features, plugin_points, stale) = extras(&program, &table, dir, &field("name"))?;
    let bp = table.get("blueprint");
    let list = |k: &str| bp.and_then(|b| b.get(k)).and_then(|s| s.as_array()).into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect::<Vec<_>>();
    let requires = list("requires");
    if let Some(c) = requires.iter().find(|c| contract_ops(&program, c).is_none()) {
        return Err(format!("[blueprint] requires: contract `{c}` is not declared in the project or its parts"));
    }
    let includes = list("includes");
    if let Some(i) = includes.iter().find(|i| crate::registry::parse_ref(i).is_none()) {
        return Err(format!("[blueprint] includes: `{i}` is not a blueprint reference (owner.name@requirement)"));
    }
    let guidance_file = bp.and_then(|b| b.get("guidance")).and_then(|g| g.as_str());
    let guidance = std::fs::read_to_string(dir.join(guidance_file.unwrap_or("GUIDANCE.md"))).unwrap_or_default();
    if let (Some(f), true) = (guidance_file, guidance.trim().is_empty()) {
        return Err(format!("[blueprint] guidance: `{f}` must exist and not be empty"));
    }
    let starters = starters(&table);
    let (inputs, _) = crate::load::read_inputs(dir);
    let mut owns_paths: Vec<String> = inputs.into_iter().filter(|i| !i.2 && !i.0.starts_with("tests/") && is_scaffolded(&i.0, &starters)).map(|i| i.0).collect();
    owns_paths.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    let mut owns_app: Vec<String> = ["domain/**", "usecase/**", "tests/domain/**", "tests/usecase/**"].map(String::from).to_vec();
    owns_app.extend(slots.iter().filter(|s| s.kind == "contract").map(|s| s.write_to.clone()));
    owns_app.extend(starters.iter().cloned());
    let mut seen = vec![];
    owns_app.retain(|p| !seen.contains(p) && { seen.push(p.clone()); true });
    let read_first = read_first(dir, &slots);
    Ok(Facts {
        name,
        version: field("version"),
        description: field("description"),
        nerva,
        parts,
        provides: provides(&program),
        requires,
        includes,
        slots,
        features,
        plugin_points,
        stale,
        settings: settings(&program),
        read_first,
        owns_paths,
        owns_app,
        guidance,
    })
}

/// A short readable layout of the facts (the text form of `nerva blueprint explain`).
pub fn text(f: &Facts) -> String {
    let mut o = format!("{}@{} {}\n", f.name, f.version, f.description);
    let mut section = |title: &str, lines: Vec<String>| {
        o += &format!("\n{title}\n");
        if lines.is_empty() {
            o += "  (none)\n";
        }
        for l in lines {
            o += &format!("  {l}\n");
        }
    };
    section("parts", f.parts.iter().map(|p| format!("{}@{} ({}, wanted {})", p.reference, p.version, p.kind, p.requirement)).collect());
    section("provides", f.provides.iter().map(|(c, i)| format!("{c} -> {i}")).collect());
    section("requires", f.requires.clone());
    section("includes", f.includes.clone());
    let mut slot_lines = vec![];
    for s in &f.slots {
        slot_lines.push(format!("{}: {} slot {} (write {}, read {})", s.id, s.kind, s.class, s.write_to, s.file));
        slot_lines.extend(s.operations.iter().map(|(_, g)| format!("    {g}")));
    }
    section("slots", slot_lines);
    section("features", f.features.iter().map(|x| format!("{} ({}) {}: files {}; binds {}; otherwise {}; plugs {}", x.name, if x.default { "on by default" } else { "off by default" }, x.description, x.files.join(" "), x.binds.join(" "), x.otherwise.join(" "), x.plugs.join(" "))).collect());
    section("plugin points", f.plugin_points.iter().map(|x| format!("{} ({}): default {}; add with `{}`", x.name, x.contract, x.default.join(", "), x.add_command)).collect());
    section("settings", f.settings.iter().map(|s| format!("{} in {} ({}){}", s.name, s.function, s.file, s.default.as_ref().map(|d| format!(", default {d:?}")).unwrap_or_default())).collect());
    section("read first", f.read_first.iter().enumerate().map(|(i, p)| format!("{}. {p}", i + 1)).collect());
    section("the app owns", f.owns_app.clone());
    section("the blueprint copies into the app", f.owns_paths.clone());
    o
}
