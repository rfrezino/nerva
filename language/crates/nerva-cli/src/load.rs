use nerva_diagnostics::Diagnostic;
use nerva_parser::{Program, SourceFile};
use crate::registry::semver::{Req, Version};
use std::collections::HashMap;
use std::path::Path;

/// Standard library written in Nerva, always loaded; used with `import std.<name>`.
pub(crate) const PRELUDE: &[(&str, &str)] = &[("std/http.nrv", include_str!("../std/http.nrv")), ("std/config.nrv", include_str!("../std/config.nrv")), ("std/infra/http.nrv", include_str!("../std/infra/http.nrv")), ("std/infra/config.nrv", include_str!("../std/infra/config.nrv")), ("std/json.nrv", include_str!("../std/json.nrv")), ("std/infra/json.nrv", include_str!("../std/infra/json.nrv")), ("std/datetime.nrv", include_str!("../std/datetime.nrv")), ("std/infra/datetime.nrv", include_str!("../std/infra/datetime.nrv")), ("std/url.nrv", include_str!("../std/url.nrv")), ("std/infra/url.nrv", include_str!("../std/infra/url.nrv")), ("std/encoding.nrv", include_str!("../std/encoding.nrv")), ("std/infra/encoding.nrv", include_str!("../std/infra/encoding.nrv")), ("std/list.nrv", include_str!("../std/list.nrv")), ("std/infra/list.nrv", include_str!("../std/infra/list.nrv")), ("std/text.nrv", include_str!("../std/text.nrv")), ("std/infra/text.nrv", include_str!("../std/infra/text.nrv")), ("std/num.nrv", include_str!("../std/num.nrv")), ("std/infra/num.nrv", include_str!("../std/infra/num.nrv")), ("std/path.nrv", include_str!("../std/path.nrv")), ("std/infra/path.nrv", include_str!("../std/infra/path.nrv")), ("std/tokens.nrv", include_str!("../std/tokens.nrv")), ("std/infra/tokens.nrv", include_str!("../std/infra/tokens.nrv")), ("std/fmt.nrv", include_str!("../std/fmt.nrv")), ("std/infra/fmt.nrv", include_str!("../std/infra/fmt.nrv")), ("std/csv.nrv", include_str!("../std/csv.nrv")), ("std/infra/csv.nrv", include_str!("../std/infra/csv.nrv")), ("std/map.nrv", include_str!("../std/map.nrv")), ("std/infra/map.nrv", include_str!("../std/infra/map.nrv")), ("std/set.nrv", include_str!("../std/set.nrv")), ("std/infra/set.nrv", include_str!("../std/infra/set.nrv")), ("std/char.nrv", include_str!("../std/char.nrv")), ("std/infra/char.nrv", include_str!("../std/infra/char.nrv")), ("std/duration.nrv", include_str!("../std/duration.nrv")), ("std/infra/duration.nrv", include_str!("../std/infra/duration.nrv")), ("std/regex.nrv", include_str!("../std/regex.nrv")), ("std/infra/regex.nrv", include_str!("../std/infra/regex.nrv")), ("std/error.nrv", include_str!("../std/error.nrv")), ("std/infra/error.nrv", include_str!("../std/infra/error.nrv")), ("std/jsonlines.nrv", include_str!("../std/jsonlines.nrv")), ("std/infra/jsonlines.nrv", include_str!("../std/infra/jsonlines.nrv")), ("std/hash.nrv", include_str!("../std/hash.nrv")), ("std/infra/hash.nrv", include_str!("../std/infra/hash.nrv")), ("std/log.nrv", include_str!("../std/log.nrv")), ("std/infra/log.nrv", include_str!("../std/infra/log.nrv")), ("std/webclient.nrv", include_str!("../std/webclient.nrv")), ("std/infra/webclient.nrv", include_str!("../std/infra/webclient.nrv")), ("std/process.nrv", include_str!("../std/process.nrv")), ("std/infra/process.nrv", include_str!("../std/infra/process.nrv")), ("std/route.nrv", include_str!("../std/route.nrv")), ("std/infra/route.nrv", include_str!("../std/infra/route.nrv")), ("std/bytes.nrv", include_str!("../std/bytes.nrv")), ("std/infra/bytes.nrv", include_str!("../std/infra/bytes.nrv")), ("std/option.nrv", include_str!("../std/option.nrv")), ("std/infra/option.nrv", include_str!("../std/infra/option.nrv")), ("std/result.nrv", include_str!("../std/result.nrv")), ("std/infra/result.nrv", include_str!("../std/infra/result.nrv"))];

pub(crate) const USAGE: &str = "usage: nerva [+version] check|fmt|test|run|graph|impact|inspect|explain|definition|rename|add-param|remove-param|add-field|remove-field|remove|review|usecases|routes|new|build|package|publish|fetch <path> | nerva solution explain|prompt <path> | nerva solution plugin add <point> <Class> [<path>] | nerva solution plugin list [<path>] | nerva solution slots [<path>] | nerva solution add <ref> [<path>] | nerva solution fill <name.slot> [<path>] | nerva solution detach <name> [<path>] | nerva registry add|remove|default|list | nerva login|logout [<registry>] | nerva toolchain list|fetch [<version>] | nerva docs [<topic>|--list] | nerva --version | nerva --help [--format=json] [--dump=ast|ir] [--affected] [--changed=a,b] [--category=pure|unpure] [--test=<id,...>] [--coverage[=<N>]] [--watch] [--scope=unit|integration|acceptance] [--out=<file>] [--transpile] [--refs] [--dry-run] [--read-only] [--service] [--from <owner.name>[@req]] [--symbol=<symbol>] (review: nerva review <path> <base-commit>) [--to=<new-name>] [--value=<expr>] [--registry=<name|url>] [--write] [--with=<f,...>] [--without=<f,...>] [--bind=<Contract>]";

fn collect(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for p in rd.flatten().map(|e| e.path()) {
        if p.is_dir() {
            // dot-folders (.nerva/deps, .git) are not the project's own sources
            if !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
                collect(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "nrv" || x == "nrvt") {
            out.push(p);
        }
    }
}

/// The synthetic input that carries the package instance table (see `read_packages`).
pub(crate) const TABLE: &str = ".nerva/instances";

/// One source file before parsing: module name, text, and whether it is external (a package, not the app's own).
pub(crate) type Input = (String, String, bool);

/// Reads the application's files (relative module names for a directory: layers come from them), then the
/// files of the `nerva.toml` packages. Unreadable files and clashes come back as diagnostics.
pub(crate) fn read_inputs(path: &Path) -> (Vec<Input>, Vec<Diagnostic>) {
    let (inputs, diags, _) = read_inputs_with_origins(path);
    (inputs, diags)
}

/// `read_inputs`, and where on disk each package file (by its module-style name) came from.
pub(crate) fn read_inputs_with_origins(path: &Path) -> (Vec<Input>, Vec<Diagnostic>, Vec<(String, std::path::PathBuf)>) {
    let mut origins = vec![];
    let mut paths = vec![];
    if path.is_dir() {
        collect(path, &mut paths);
        paths.sort();
    } else {
        paths.push(path.to_path_buf());
    }
    let (mut inputs, mut diags) = (vec![], vec![]);
    for p in paths {
        let name = if path.is_dir() {
            p.strip_prefix(path).unwrap_or(&p).to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/")
        } else {
            p.file_name().map_or(String::new(), |n| n.to_string_lossy().into())
        };
        match std::fs::read_to_string(&p) {
            Ok(src) => inputs.push((name, src, false)),
            Err(_) => diags.push(Diagnostic::error("E0005", &name, 1, 1, "cannot read file")),
        }
    }
    if path.is_dir() {
        read_packages(path, &mut inputs, &mut diags, &mut origins);
    }
    (inputs, diags, origins)
}

/// Rewrites each own file that parses into canonical form (RFC-030); returns the names rewritten.
/// A file that does not lex or parse is left alone: its syntax error is the report.
pub(crate) fn autoformat(path: &Path) -> (Vec<String>, Vec<Diagnostic>) {
    let (inputs, _) = read_inputs(path);
    let (mut done, mut diags) = (vec![], vec![]);
    for (name, canon) in canonical_all(&inputs) {
        match write_own(path, &name, &canon) {
            Ok(()) => done.push(name),
            Err(d) => diags.push(d),
        }
    }
    (done, diags)
}

/// The canonical text of each own file that differs from what is on disk. Every file is parsed once so that a call's arguments can
/// be named from the declaration it calls (RFC-054), then the own ones are printed. A file that does not parse is left out.
pub(crate) fn canonical_all(inputs: &[Input]) -> Vec<(String, String)> {
    let mut files: Vec<SourceFile> = vec![];
    for (name, src) in PRELUDE {
        let (toks, _) = nerva_lexer::lex(name, src);
        if let Ok(items) = nerva_parser::parse(name, toks) {
            files.push(SourceFile { name: name.to_string(), items, external: true });
        }
    }
    for (name, src, external) in inputs.iter().filter(|i| i.0 != TABLE) {
        let (toks, errs) = nerva_lexer::lex(name, src);
        if errs.is_empty() {
            if let Ok(items) = nerva_parser::parse(name, toks) {
                files.push(SourceFile { name: name.clone(), items, external: *external });
            }
        }
    }
    nerva_parser::resolve_names(&mut files);
    let mut out = vec![];
    for (name, src, _) in inputs.iter().filter(|i| !i.2 && i.0 != TABLE) {
        let Some(parsed) = files.iter().find(|f| &f.name == name && !f.external) else { continue };
        let Ok(canon) = nerva_fmt::format_items(name, src, &parsed.items) else { continue };
        if &canon != src {
            out.push((name.clone(), canon));
        }
    }
    out
}

/// Replaces one own file: a temp file beside it with the same permissions, then an atomic rename.
fn write_own(path: &Path, name: &str, text: &str) -> Result<(), Diagnostic> {
    let disk = if path.is_dir() { path.join(name) } else { path.to_path_buf() };
    let ext = disk.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = disk.with_extension(format!("{ext}.tmp-{}", std::process::id()));
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::set_permissions(&tmp, std::fs::metadata(&disk)?.permissions()))
        .and_then(|_| std::fs::rename(&tmp, &disk))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            Diagnostic::error("E0005", name, 1, 1, format!("cannot write `{name}`: {e}")).fix("check the permissions of the file and retry, or use `--read-only`")
        })
}

/// RFC-048: the imports the compiler already names. Adds `import M` where a name is defined in exactly one other module
/// (E0101 "not imported", unique because names are program-wide) and removes an import that is never used (W0706).
/// `diags` are the diagnostics of the current files; returns `file: +module -module` per file changed, after writing them.
pub(crate) fn fix_imports(path: &Path, diags: &[Diagnostic]) -> Vec<String> {
    use std::collections::BTreeMap;
    let mut adds: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut drops: BTreeMap<String, Vec<(u32, String)>> = BTreeMap::new();
    for d in diags {
        if d.code == "E0101" && d.message.ends_with("which is not imported") {
            let Some(m) = d.suggested_fix.as_deref().and_then(|f| f.strip_prefix("add `import ")).and_then(|f| f.strip_suffix('`')) else { continue };
            // a usecase never imports a plumbing layer: leave that to the layer error instead of writing a wrong import
            if (d.file.starts_with("usecase/") || d.file.starts_with("domain/")) && ["infra.", "host.", "composition."].iter().any(|p| m.starts_with(p)) {
                continue;
            }
            let e = adds.entry(d.file.clone()).or_default();
            if !e.iter().any(|x| x == m) {
                e.push(m.to_string());
            }
        } else if d.code == "W0706" {
            if let Some(m) = &d.symbol {
                drops.entry(d.file.clone()).or_default().push((d.line, m.clone()));
            }
        }
    }
    let mut done = vec![];
    let names: std::collections::BTreeSet<&String> = adds.keys().chain(drops.keys()).collect();
    for name in names {
        let disk = if path.is_dir() { path.join(name) } else { path.to_path_buf() };
        let Ok(src) = std::fs::read_to_string(&disk) else { continue };
        let mut lines: Vec<String> = src.lines().map(String::from).collect();
        let mut note = vec![];
        for (line, m) in drops.get(name).into_iter().flatten() {
            if lines.get(*line as usize - 1).is_some_and(|l| l.trim() == format!("import {m}")) {
                lines[*line as usize - 1] = String::new();
                note.push(format!("-{m}"));
            }
        }
        let have: Vec<String> = lines.iter().filter_map(|l| l.trim().strip_prefix("import ").map(|m| m.trim().to_string())).collect();
        let mut top: Vec<String> = vec![];
        let mut want: Vec<&String> = adds.get(name).into_iter().flatten().filter(|m| !have.contains(m)).collect();
        want.sort();
        for m in want {
            top.push(format!("import {m}"));
            note.push(format!("+{m}"));
        }
        if note.is_empty() {
            continue;
        }
        let text = top.into_iter().chain(lines.into_iter()).collect::<Vec<_>>().join("\n") + "\n";
        if write_own(path, name, &text).is_ok() {
            done.push(format!("{name}: {}", note.join(" ")));
        }
    }
    done
}

/// Lexes and parses the prelude plus `inputs`. Returns the program, load/parse diagnostics and the
/// (name, source) of each user file that parsed.
pub(crate) fn parse_inputs(inputs: &[Input]) -> (Program, Vec<Diagnostic>, Vec<(String, String)>) {
    let (mut files, mut diags, mut sources) = (vec![], vec![], vec![]);
    for (name, src) in PRELUDE {
        let (toks, _) = nerva_lexer::lex(name, src);
        match nerva_parser::parse(name, toks) {
            Ok(items) => files.push(SourceFile { name: name.to_string(), items, external: true }),
            Err(d) => diags.push(d),
        }
    }
    let table = inputs.iter().find(|i| i.0 == TABLE).map(|i| Table::decode(&i.1));
    let mut texts: HashMap<String, String> = HashMap::new();
    for (name, src, external) in inputs.iter().filter(|i| i.0 != TABLE) {
        texts.insert(name.clone(), src.clone());
        let (toks, errs) = nerva_lexer::lex(name, src);
        if !errs.is_empty() {
            diags.extend(errs);
            if !external {
                continue;
            }
        }
        match nerva_parser::parse(name, toks) {
            Ok(items) => {
                if !external {
                    sources.push((name.clone(), src.clone()));
                }
                files.push(SourceFile { name: name.clone(), items, external: *external });
            }
            Err(d) => diags.push(d),
        }
    }
    diags.extend(nerva_parser::resolve_names(&mut files));
    let aliases = resolve_imports(&mut files, &mut diags, table.as_ref());
    if let Some(t) = &table {
        mangle(&mut files, t, &aliases, &texts, &mut diags);
    }
    // syntax errors name files that never parsed, so the line is quoted here from every text read
    for d in &mut diags {
        d.source = texts.get(&d.file).and_then(|t| t.lines().nth(d.line.saturating_sub(1) as usize)).map(|l| l.trim_end().to_string());
    }
    (Program { files }, diags, sources)
}

/// An aliased import after resolution: file, alias, the instance it selects and the module it names.
type Alias = (String, String, String, String);

/// Package files live under `<layer>/<package>/<rest>` (see `read_packages`), so an import written for the package
/// alone (`usecase.rows`) is rewritten here, on the parsed program, to the one module that provides it
/// (`usecase.mysql.rows`). User files on disk stay as written. With an instance
/// table (registry dependencies) a file only sees the instances of its scope: the app's roots, or for a package
/// file the dependencies its lock entry lists; `import <m> from <owner.name> version "<req>" as <alias>` picks one.
fn resolve_imports(files: &mut [SourceFile], diags: &mut Vec<Diagnostic>, table: Option<&Table>) -> Vec<Alias> {
    let module = |name: &str| nerva_check::strip_ext(name).replace('/', ".");
    let is_layer = |m: &str| m.split('.').next().is_some_and(|h| nerva_check::LAYERS.contains(&h) || h == nerva_check::COMPOSITION);
    let known: std::collections::HashSet<String> = files.iter().map(|f| module(&f.name)).collect();
    // unqualified module -> the qualified package modules that provide it
    let mut provided: HashMap<String, Vec<String>> = Default::default();
    for f in files.iter().filter(|f| f.external) {
        let m = module(&f.name);
        let segs: Vec<&str> = m.split('.').collect();
        if segs.len() >= 3 && is_layer(&m) {
            provided.entry(format!("{}.{}", segs[0], segs[2..].join("."))).or_default().push(m.clone());
        }
    }
    let mut aliases = vec![];
    for f in files.iter_mut() {
        let me = module(&f.name);
        let own_pkg = (f.external && is_layer(&me)).then(|| me.split('.').nth(1).unwrap_or("").to_string());
        let visible: Option<Vec<&Inst>> = table.map(|t| t.visible(f.external.then(|| own_pkg.as_deref().and_then(|p| t.by_seg(p))).flatten()));
        let sees = |m: &str| visible.as_ref().is_none_or(|v| m.split('.').nth(1).is_none_or(|seg| table.is_none_or(|t| t.by_seg(seg).is_none()) || v.iter().any(|i| i.seg == seg)));
        for item in f.items.iter_mut() {
            let nerva_parser::Item::Import(im) = item else { continue };
            if let (Some(from), Some(req), Some(alias)) = (im.from.clone(), im.version.clone(), im.alias.clone()) {
                let err = |diags: &mut Vec<Diagnostic>, m: String| diags.push(Diagnostic::error("E0005", &f.name, im.pos.line, im.pos.col, m));
                let req = match Req::parse(&req) {
                    Ok(r) => r,
                    Err(m) => {
                        err(diags, format!("import of `{from}`: {m}"));
                        continue;
                    }
                };
                let mine: Vec<&&Inst> = visible.iter().flatten().filter(|i| i.key == from && i.version.is_some()).collect();
                let hit: Vec<&&Inst> = mine.iter().filter(|i| i.version.as_ref().is_some_and(|v| req.matches(v))).copied().collect();
                let have = || mine.iter().filter_map(|i| i.version.as_ref().map(|v| v.to_string())).collect::<Vec<_>>().join(", ");
                let [inst] = hit[..] else {
                    err(diags, if hit.is_empty() { format!("no `{from}` matching `{}` in scope; have {}", req.text, if mine.is_empty() { "none".into() } else { have() }) } else { format!("ambiguous: `{from}` `{}` matches {}; narrow the version", req.text, have()) });
                    continue;
                };
                match provided.get(&im.path).and_then(|c| c.iter().find(|m| m.split('.').nth(1) == Some(inst.seg.as_str()))) {
                    Some(m) => {
                        im.path = m.clone();
                        aliases.push((f.name.clone(), alias, inst.id.clone(), m.clone()));
                    }
                    None => err(diags, format!("`{}` has no module `{}`", inst.id, im.path)),
                }
                continue;
            }
            if known.contains(&im.path) {
                continue;
            }
            let Some(all) = provided.get(&im.path) else { continue };
            let seen: Vec<&String> = all.iter().filter(|c| sees(c)).collect();
            let same: Vec<&String> = seen.iter().copied().filter(|c| own_pkg.as_deref().is_some_and(|p| c.split('.').nth(1) == Some(p))).collect();
            let cands = if same.is_empty() { seen } else { same };
            if let [one] = cands[..] {
                im.path = one.clone();
            } else {
                let mut names: Vec<&String> = cands;
                names.sort();
                diags.push(Diagnostic::error("E0005", &f.name, im.pos.line, im.pos.col, format!("ambiguous import `{}`: write one of {} or pick a version with `import {} from <owner.name> version \"<requirement>\" as <alias>`", im.path, names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", "), im.path)));
            }
        }
    }
    aliases
}

/// What `read_packages` found: every package instance, and the app's roots (None: no lock, everything visible).
/// Registry instances come from `.nerva/deps/<owner>.<name>@<version>/`; legacy folders and `[packages]` dirs are
/// unversioned, always visible. `scope` lists the instance ids a package instance may import (None: all).
struct Table {
    roots: Option<Vec<String>>,
    insts: Vec<Inst>,
}

#[derive(Clone)]
struct Inst {
    id: String,
    key: String,
    version: Option<Version>,
    seg: String,
    scope: Option<Vec<String>>,
}

impl Table {
    /// One line per instance, so a built binary (which has no project directory) carries its own table.
    fn encode(&self) -> String {
        let list = |l: &Option<Vec<String>>| l.as_ref().map_or("*".to_string(), |l| l.join(","));
        let mut out = format!("roots\t{}\n", list(&self.roots));
        for i in &self.insts {
            out += &format!("inst\t{}\t{}\t{}\t{}\t{}\n", i.id, i.key, i.version.as_ref().map_or("-".to_string(), |v| v.to_string()), i.seg, list(&i.scope));
        }
        out
    }

    fn decode(text: &str) -> Table {
        let list = |s: &str| (s != "*").then(|| s.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect::<Vec<_>>());
        let mut t = Table { roots: None, insts: vec![] };
        for l in text.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            match f[..] {
                ["roots", r] => t.roots = list(r),
                ["inst", id, key, v, seg, scope] => t.insts.push(Inst { id: id.into(), key: key.into(), version: Version::parse(v).ok(), seg: seg.into(), scope: list(scope) }),
                _ => {}
            }
        }
        t
    }

    fn by_seg(&self, seg: &str) -> Option<&Inst> {
        self.insts.iter().find(|i| i.seg == seg)
    }

    fn multi(&self, key: &str) -> bool {
        self.insts.iter().filter(|i| i.key == key).count() > 1
    }

    /// The instances a file may import: the app's roots (user files) or the instance's own scope, plus itself and
    /// every unversioned package.
    fn visible(&self, from: Option<&Inst>) -> Vec<&Inst> {
        let scope = match from {
            Some(i) => i.scope.as_ref(),
            None => self.roots.as_ref(),
        };
        self.insts.iter().filter(|i| i.version.is_none() || scope.is_none_or(|s| s.contains(&i.id)) || from.is_some_and(|f| f.id == i.id)).collect()
    }

    /// `_v0_2_0` for an instance of a package that the project has in several versions.
    fn suffix(&self, i: &Inst) -> Option<String> {
        let v = i.version.as_ref().filter(|_| self.multi(&i.key))?;
        Some(format!("_v{}", v.to_string().replace(|c: char| !c.is_alphanumeric(), "_")))
    }
}

/// Names declared at the top level of a file (type, record, contract, class, fn).
fn declared(f: &SourceFile) -> Vec<String> {
    use nerva_parser::Item::*;
    f.items.iter().flat_map(|i| match i {
        Type(x) => std::iter::once(x.name.clone()).chain(x.variants().iter().map(|v| v.name.clone())).collect(),
        Record(x) => vec![x.name.clone()],
        Contract(x) => vec![x.name.clone()],
        Class(x) => vec![x.name.clone()],
        Fn(x) => vec![x.name.clone()],
        _ => vec![],
    }).collect()
}

/// Names are global in the checker and interpreter, so the declared names of every instance of a multi-instance
/// package get a `_v<maj>_<min>_<patch>` suffix, in that instance's files and in every file that imports it; an
/// import alias (`x01.Rows.f` becomes `Rows_v0_1_0.f`) is dropped. Done on the token stream (identifiers only, so
/// strings and comments are safe), then the file is parsed again. shortcut: source rewrite, diagnostic columns on
/// rewritten lines can drift, and a local or parameter named like a top-level fn of the same instance is renamed
/// by use but not by `name:`; upgrade with an AST walker.
fn mangle(files: &mut [SourceFile], table: &Table, aliases: &[Alias], texts: &HashMap<String, String>, diags: &mut Vec<Diagnostic>) {
    let module = |name: &str| nerva_check::strip_ext(name).replace('/', ".");
    let inst_of = |m: &str| -> Option<&Inst> { m.split('.').nth(1).and_then(|seg| table.by_seg(seg)) };
    let by_mod: HashMap<String, Vec<String>> = files.iter().map(|f| (module(&f.name), declared(f))).collect();
    let mut by_inst: HashMap<String, Vec<String>> = HashMap::new();
    for f in files.iter().filter(|f| f.external) {
        if let Some(i) = inst_of(&module(&f.name)) {
            by_inst.entry(i.id.clone()).or_default().extend(declared(f));
        }
    }
    for f in files.iter_mut() {
        let me = module(&f.name);
        let mut names: HashMap<String, String> = HashMap::new();
        let mut add = |i: &Inst| {
            if let Some(sfx) = table.suffix(i) {
                for n in by_inst.get(&i.id).into_iter().flatten() {
                    names.entry(n.clone()).or_insert_with(|| format!("{n}{sfx}"));
                }
            }
        };
        if let Some(i) = f.external.then(|| inst_of(&me)).flatten() {
            add(i);
        }
        for item in &f.items {
            if let nerva_parser::Item::Import(im) = item {
                if let Some(i) = inst_of(&im.path) {
                    add(i);
                }
            }
        }
        let mine: HashMap<&str, (&str, &str)> = aliases.iter().filter(|a| a.0 == f.name).map(|a| (a.1.as_str(), (a.2.as_str(), a.3.as_str()))).collect();
        if names.is_empty() && mine.is_empty() {
            continue;
        }
        let Some(src) = texts.get(&f.name) else { continue };
        let (toks, _) = nerva_lexer::lex(&f.name, src);
        let mut edits: Vec<(u32, u32, usize, String)> = vec![];
        let mut depth = 0;
        for (n, t) in toks.iter().enumerate() {
            let prev = n.checked_sub(1).map(|p| &toks[p].tok);
            match &t.tok {
                nerva_lexer::Tok::Sym("{") => depth += 1,
                nerva_lexer::Tok::Sym("}") => depth -= 1,
                nerva_lexer::Tok::Ident(id) => {
                    let member = matches!(prev, Some(nerva_lexer::Tok::Sym("."))) || matches!(toks.get(n + 1).map(|t| &t.tok), Some(nerva_lexer::Tok::Sym(":")));
                    let class_fn = depth > 0 && matches!(prev, Some(nerva_lexer::Tok::Ident(k)) if k == "fn");
                    if member || class_fn {
                        continue;
                    }
                    let (head, rest) = id.split_once('.').map_or((id.as_str(), None), |(h, r)| (h, Some(r)));
                    let new = if let (Some((iid, m)), Some(rest)) = (mine.get(head), rest) {
                        let (name, tail) = rest.split_once('.').map_or((rest, None), |(a, b)| (a, Some(b)));
                        if !by_mod.get(*m).is_some_and(|d| d.iter().any(|x| x == name)) {
                            diags.push(Diagnostic::error("E0101", &f.name, t.line, t.col, format!("`{name}` is not declared in module `{m}`")));
                            continue;
                        }
                        let sfx = table.insts.iter().find(|i| i.id == *iid).and_then(|i| table.suffix(i)).unwrap_or_default();
                        format!("{name}{sfx}{}", tail.map_or(String::new(), |t| format!(".{t}")))
                    } else if let Some(m) = names.get(head) {
                        format!("{m}{}", rest.map_or(String::new(), |r| format!(".{r}")))
                    } else {
                        continue;
                    };
                    edits.push((t.line, t.col, id.chars().count(), new));
                }
                _ => {}
            }
        }
        if edits.is_empty() {
            continue;
        }
        let mut lines: Vec<Vec<char>> = src.split('\n').map(|l| l.chars().collect()).collect();
        edits.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
        for (line, col, len, new) in edits {
            let l = &mut lines[line as usize - 1];
            l.splice(col as usize - 1..col as usize - 1 + len, new.chars());
        }
        let text = lines.iter().map(|l| l.iter().collect::<String>()).collect::<Vec<_>>().join("\n");
        let (toks, _) = nerva_lexer::lex(&f.name, &text);
        match nerva_parser::parse(&f.name, toks) {
            Ok(mut items) => {
                // imports keep what resolution decided
                let old: Vec<_> = f.items.iter().filter(|i| matches!(i, nerva_parser::Item::Import(_))).cloned().collect();
                for (new, old) in items.iter_mut().filter(|i| matches!(i, nerva_parser::Item::Import(_))).zip(old) {
                    *new = old;
                }
                f.items = items;
            }
            Err(d) => diags.push(d),
        }
    }
}

pub(crate) fn load(path: &Path) -> (Program, Vec<Diagnostic>, Vec<(String, String)>) {
    let (inputs, mut diags) = read_inputs(path);
    let (prog, d, sources) = parse_inputs(&inputs);
    diags.extend(d);
    (prog, diags, sources)
}

/// `nerva.toml` in a project root: `[packages]` name = "relative/dir". A package's source files (not its
/// tests) join the program as external files, so its contracts and classes can be bound and called.
/// A file in a layer directory is loaded as `<layer>/<package>/<rest>` (`usecase/rows.nrv` of package `mysql`
/// becomes module `usecase.mysql.rows`), so two packages may both have `usecase/x.nrv`; `parse_inputs` points
/// imports at the right one. Files outside a layer directory keep their path, and a clash there is an error.
/// Registry dependencies are instances (`.nerva/deps/<owner>.<name>@<version>/`, scopes from `nerva.lock`); the
/// segment is `<owner>_<name>`, or `<owner>_<name>_v<version>` when the project has several versions of it.
/// When a versioned instance exists the instance table travels as the external input `.nerva/instances`.
fn read_packages(root: &Path, inputs: &mut Vec<Input>, diags: &mut Vec<Diagnostic>, origins: &mut Vec<(String, std::path::PathBuf)>) {
    let mut dirs: Vec<(Inst, std::path::PathBuf)> = vec![];
    let inst = |id: &str, key: &str, version: Option<Version>, scope: Option<Vec<String>>| Inst { id: id.into(), key: key.into(), version, seg: String::new(), scope };
    if let Ok(text) = std::fs::read_to_string(root.join("nerva.toml")) {
        let Ok(toml) = text.parse::<toml::Table>() else {
            diags.push(Diagnostic::error("E0005", "nerva.toml", 1, 1, "nerva.toml is not valid TOML"));
            return;
        };
        for (pkg, dir) in toml.get("packages").and_then(|p| p.as_table()).into_iter().flatten() {
            dirs.push((inst(pkg, pkg, None, None), root.join(dir.as_str().unwrap_or(""))));
        }
    }
    let lock = std::fs::read_to_string(root.join("nerva.lock")).ok().and_then(|t| t.parse::<toml::Table>().ok()).unwrap_or_default();
    let strs = |v: Option<&toml::Value>| v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>());
    let roots = strs(lock.get("roots"));
    let scope_of = |id: &str| {
        let get = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        lock.get("package").and_then(|p| p.as_array()).into_iter().flatten().filter_map(|p| p.as_table()).find(|p| format!("{}.{}@{}", get(p, "owner"), get(p, "name"), get(p, "version")) == id).and_then(|p| strs(p.get("dependencies")))
    };
    // `nerva fetch` puts registry dependencies under .nerva/deps/<owner>.<name>@<version>/ (older: <owner>.<name>/)
    if let Ok(rd) = std::fs::read_dir(root.join(".nerva/deps")) {
        let mut found: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        found.sort();
        for p in found {
            let id = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into());
            dirs.push(match id.split_once('@').and_then(|(k, v)| Some((k, Version::parse(v).ok()?))) {
                Some((k, v)) => (inst(&id, k, Some(v), scope_of(&id)), p),
                None => (inst(&id, &id, None, None), p),
            });
        }
    }
    let mut table = Table { roots, insts: dirs.iter().map(|d| d.0.clone()).collect() };
    for i in 0..table.insts.len() {
        let base = table.insts[i].key.replace(['.', '-'], "_");
        table.insts[i].seg = match table.suffix(&table.insts[i]) {
            Some(sfx) => format!("{base}{sfx}"),
            None => base,
        };
    }
    for ((_, dir), i) in dirs.iter().zip(&table.insts) {
        let (pkg, seg) = (&i.id, &i.seg);
        let mut paths = vec![];
        collect(dir, &mut paths);
        paths.sort();
        for p in paths {
            let name = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
            if name.starts_with("tests/") {
                continue;
            }
            let name = match name.split_once('/') {
                Some((head, rest)) if nerva_check::LAYERS.contains(&head) || head == nerva_check::COMPOSITION => format!("{head}/{seg}/{rest}"),
                _ => name,
            };
            if inputs.iter().any(|i| i.0 == name) || PRELUDE.iter().any(|(n, _)| *n == name) {
                diags.push(Diagnostic::error("E0005", &name, 1, 1, format!("package `{pkg}` file clashes with another file of the same path")));
                continue;
            }
            let Ok(src) = std::fs::read_to_string(&p) else { continue };
            origins.push((name.clone(), p.clone()));
            inputs.push((name, src, true));
        }
    }
    if table.insts.iter().any(|i| i.version.is_some()) {
        inputs.push((TABLE.into(), table.encode(), true));
    }
}

/// Direct dependencies (the lock's roots) that no application file imports: a warning for `nerva check`.
/// Only the app's own imports count; a package another package imports is that package's business.
pub(crate) fn unused_dependencies(path: &Path, p: &Program) -> Vec<Diagnostic> {
    if !path.is_dir() {
        return vec![];
    }
    let (inputs, _) = read_inputs(path);
    let Some(table) = inputs.iter().find(|i| i.0 == TABLE).map(|i| Table::decode(&i.1)) else { return vec![] };
    let used: std::collections::HashSet<&str> = p.files.iter().filter(|f| !f.external).flat_map(|f| &f.items).filter_map(|i| match i {
        nerva_parser::Item::Import(im) => im.path.split('.').nth(1),
        _ => None,
    }).collect();
    table.roots.iter().flatten().filter_map(|id| table.insts.iter().find(|i| &i.id == id)).filter(|i| !used.contains(i.seg.as_str())).map(|i| {
        Diagnostic::warning("W0710", "nerva.toml", 1, 1, format!("dependency `{}` is never imported", i.id)).symbol(&i.id).fix("remove it from [dependencies] or import it")
    }).collect()
}

/// The application's own files: the prelude is external, stable and not part of the impact graph.
pub(crate) fn user_files(p: &Program) -> Program {
    Program { files: p.files.iter().filter(|f| !f.external).cloned().collect() }
}

/// Renames each function that W0720 reports to snake_case, through `nerva rename` (all-or-nothing, every use, the
/// tests too). A rename that is refused (the new name is taken, a handler named by text) leaves the warning.
/// Returns `old -> new` per function renamed.
pub(crate) fn fix_names(path: &Path, diags: &[Diagnostic]) -> Vec<String> {
    let Ok(exe) = std::env::current_exe() else { return vec![] };
    let mut done = vec![];
    for d in diags.iter().filter(|d| d.code == "W0720") {
        let Some(sym) = d.symbol.as_deref() else { continue };
        let (owner, bare) = sym.rsplit_once('.').map_or(("", sym), |(o, b)| (o, b));
        let new = nerva_check::snake_case(bare);
        let ok = std::process::Command::new(&exe)
            .args(["rename", &path.to_string_lossy(), sym, &new])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            done.push(format!("{sym} -> {}", if owner.is_empty() { new } else { format!("{owner}.{new}") }));
        }
    }
    done
}
