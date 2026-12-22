//! `nerva review <path> <base-commit>` (RFC-037 D6): what changed since a commit, split so a reviewer reads business
//! logic in full and skims plumbing. Read-only: it never formats, places or writes, and never runs base code.
use super::{analyse_parsed, Ctx};
use crate::load::{parse_inputs, read_inputs, user_files, Input, TABLE};
use crate::output::emit;
use nerva_check::graph::{build, impact};
use report::{Business, NeedsReview, Plumbing, Product, Report, Summary};
use std::collections::{BTreeMap, BTreeSet};
use units::{diff, units, Change, Diff, Unit};

mod git;
mod group;
mod report;
mod units;

/// Diagnostics of the layer rules (`docs/agent/layers.md`); one in the head is always worth a human.
const LAYER_CODES: &[&str] = &["E0501", "E0502", "E0505", "E0506", "E0510", "E0520", "E0511", "E0512", "E0513", "E0514", "E0515", "E0516", "E0517", "E0518", "E0519", "E0614", "W0711"];

/// One entry per usecase whose class or functions differ; a file move alone changes nothing a user can do.
fn product(diffs: &[Diff], base: &[Unit], head: &[Unit]) -> Vec<Product> {
    let names: BTreeSet<&str> = diffs
        .iter()
        .filter(|d| d.change != Change::Moved)
        .map(Diff::unit)
        .filter(|u| u.kind == "usecase" || u.owner == "usecase")
        .map(|u| u.name.split('.').next().unwrap_or(""))
        .collect();
    let find = |v: &[Unit], n: &str| v.iter().find(|u| u.kind == "usecase" && u.name == n).map(|u| (u.file.clone(), u.description.clone().unwrap_or_default()));
    names
        .into_iter()
        .filter_map(|n| {
            let (b, h) = (find(base, n), find(head, n));
            let change = match (&b, &h) {
                (None, _) => "new",
                (_, None) => "removed",
                (Some(b), Some(h)) if b.1 != h.1 => "description changed",
                _ => "behaviour changed",
            };
            let was = (change == "description changed").then(|| b.as_ref().map(|b| b.1.clone())).flatten();
            let (file, description) = h.or(b)?;
            Some(Product { name: n.to_string(), file, change, description, was })
        })
        .collect()
}

fn all_units(raw: &nerva_parser::Program, text_of: impl Fn(&str) -> Option<String>) -> Vec<Unit> {
    raw.files.iter().filter(|f| !f.external).flat_map(|f| units(f, &text_of(&f.name).unwrap_or_default())).collect()
}

/// The needs a function had before, to compare with its needs now; `None` when a gain is a normal addition: a new
/// usecase, or a new private function in one. A new public function is compared with its usecase's existing needs.
fn needs_before(d: &Diff, base_units: &[Unit]) -> Option<BTreeSet<String>> {
    if let Some(b) = d.base {
        return Some(b.needs.clone());
    }
    let h = d.head?;
    if h.owner != "usecase" {
        return Some(BTreeSet::new());
    }
    let prefix = format!("{}.", h.name.split('.').next().unwrap_or(""));
    let siblings: Vec<&Unit> = base_units.iter().filter(|u| u.name.starts_with(&prefix)).collect();
    (!siblings.is_empty() && h.sig.starts_with("public")).then(|| siblings.iter().flat_map(|u| u.needs.iter().cloned()).collect())
}

/// The need a read key (`env_or("A")`) already implies; `config_load` has none.
fn read_need(key: &str) -> Option<&'static str> {
    match key.split('(').next() {
        Some("env_or" | "env_get" | "env_list") => Some("Env"),
        Some("args") => Some("Args"),
        _ => None,
    }
}

pub(super) fn run(c: Ctx) -> i32 {
    let Ctx { args, path, json, raw, prog, diags, sources, failed, .. } = c;
    let Some(base_arg) = args.iter().skip(1).filter(|a| !a.starts_with("--")).nth(1) else {
        eprintln!("review needs <path> <base-commit>");
        return 2;
    };
    let commit = match git::resolve(path, base_arg) {
        Ok(c) => c,
        Err(m) => {
            eprintln!("nerva review: {m}");
            return 2;
        }
    };
    if failed {
        emit(json, diags, None);
        return 1;
    }
    let base_files = match git::files_at(path, &commit) {
        Ok(f) => f,
        Err(m) => {
            eprintln!("nerva review: {m}");
            return 2;
        }
    };
    // packages and the instance table are not tracked (`.nerva/deps`), so the base uses the head's
    let mut inputs: Vec<Input> = base_files.iter().map(|(n, t)| (n.clone(), t.clone(), false)).collect();
    inputs.extend(read_inputs(std::path::Path::new(path)).0.into_iter().filter(|i| i.2 || i.0 == TABLE));
    let (braw, bd, bsources) = parse_inputs(&inputs);
    let (braw, _, bdiags, ..) = analyse_parsed(braw, bd, bsources);
    let base_checks = !bdiags.iter().any(|d| d.is_error());

    let lookup = |v: &[(String, String)]| { let v = v.to_vec(); move |n: &str| v.iter().find(|(f, _)| f == n).map(|(_, t)| t.clone()) };
    let (base_units, head_units) = (all_units(&braw, lookup(&base_files)), all_units(&raw, lookup(&sources)));
    let diffs = diff(&base_units, &head_units);

    let user = user_files(&prog);
    let graph = build(&user);
    let mut incomplete = false;
    let mut tests_of = |d: &Diff| -> Vec<String> {
        let Some(name) = d.head.and_then(|u| u.impact.clone()) else { return vec![] };
        // nothing could depend on a type that did not exist yet; the graph has no node for it
        if d.change == Change::Added && matches!(d.unit().kind, "type" | "record") {
            return vec![];
        }
        let i = impact(&user, &graph, &[name]);
        incomplete |= i.confidence == "incomplete";
        i.tests
    };

    let mut needs: BTreeSet<NeedsReview> = BTreeSet::new();
    let mut flag = |u: &Unit, reason: String| {
        needs.insert(NeedsReview { file: u.file.clone(), name: u.name.clone(), reason });
    };
    let (mut business, mut plumbing) = (vec![], vec![]);
    for d in &diffs {
        let u = d.unit();
        let from = d.base.filter(|b| d.head.is_some_and(|h| h.file != b.file)).map(|b| b.file.clone());
        let tests = tests_of(d);
        let mut flagged = false;
        let mut raise = |u: &Unit, r: String| {
            flagged = true;
            flag(u, r);
        };
        if let (Some(b), Some(h)) = (d.base, d.head) {
            for op in b.ops.keys().chain(h.ops.keys()).collect::<BTreeSet<_>>() {
                match (b.ops.get(op), h.ops.get(op)) {
                    (Some(x), Some(y)) if x != y => raise(h, format!("contract operation `{op}` signature changed: {x} -> {y}")),
                    (None, Some(_)) => raise(h, format!("contract gained operation `{op}`")),
                    (Some(_), None) => raise(h, format!("contract lost operation `{op}`")),
                    _ => {}
                }
            }
            if h.owner == "usecase" && h.name.ends_with(".run") && b.sig != h.sig {
                raise(h, format!("usecase run signature changed: {} -> {}", b.sig, h.sig));
            }
            if h.kind == "usecase" && b.description != h.description {
                let how = match (&b.description, &h.description) {
                    (None, _) => "added",
                    (_, None) => "removed",
                    _ => "changed",
                };
                raise(h, format!("usecase description {how}"));
            }
            if h.start != b.start && h.kind == "composition" {
                raise(h, format!("start target changed: {} -> {}", b.start.as_deref().unwrap_or("none"), h.start.as_deref().unwrap_or("none")));
            }
            if !h.business && b.sig != h.sig {
                raise(h, "public signature or contract membership changed".into());
            }
        }
        if let Some(h) = d.head {
            let gained: Vec<String> = needs_before(d, &base_units).map(|before| h.needs.difference(&before).cloned().collect()).unwrap_or_default();
            if !gained.is_empty() {
                raise(h, format!("gained needs {}", gained.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
            }
            if !h.business {
                // what the program reads at start shows in no signature (RFC-038 D5); a read whose need is new is already reported above
                let reads: Vec<&str> = h
                    .reads
                    .iter()
                    .filter(|(k, n)| **n > d.base.and_then(|b| b.reads.get(*k)).copied().unwrap_or(0))
                    .filter(|(k, _)| !read_need(k).is_some_and(|n| gained.iter().any(|g| g == n)))
                    .map(|(k, _)| k.as_str())
                    .collect();
                if !reads.is_empty() {
                    raise(h, format!("gained reads {}", reads.join(", ")));
                }
            }
        }
        if u.kind == "composition" {
            let none = BTreeMap::new();
            let (b, h) = (d.base.map_or(&none, |b| &b.binds), d.head.map_or(&none, |h| &h.binds));
            for k in b.keys().chain(h.keys()).collect::<BTreeSet<_>>() {
                match (b.get(k), h.get(k)) {
                    (None, Some(y)) => raise(u, format!("bind added: {k} to {y}")),
                    (Some(x), Some(y)) if x != y => raise(u, format!("bind changed: {k} from {x} to {y}")),
                    (Some(x), None) => raise(u, format!("bind removed: {k} to {x}")),
                    _ => {}
                }
            }
        }
        if u.business {
            let moved = d.change == Change::Moved;
            business.push(Business {
                name: u.name.clone(),
                file: u.file.clone(),
                kind: u.kind,
                layer: u.layer.clone(),
                change: d.change.text(),
                description: u.description.clone(),
                pure: u.pure,
                before: if moved { None } else { d.base.map(|b| b.text.clone()) },
                after: d.head.map(|h| h.text.clone()),
                from,
                tests,
            });
        } else {
            let moved = from.as_ref().map(|f| format!("moved: {f} -> {}; ", u.file)).unwrap_or_default();
            // without a checked base nothing about a plumbing change is known to be safe
            let sentence = if !base_checks {
                flag(u, "base does not check, treated as needs review".into());
                "base does not check, treated as needs review".to_string()
            } else {
                match d.change {
                    Change::Added => "added".to_string(),
                    Change::Removed => "removed".to_string(),
                    Change::Moved => format!("moved: {} -> {}", from.as_deref().unwrap_or(""), u.file),
                    Change::Body | Change::MovedChanged if flagged => format!("{moved}changed, see NEEDS REVIEW"),
                    Change::Body | Change::MovedChanged => format!("{moved}body changed, contract signature unchanged"),
                }
            };
            plumbing.push(Plumbing { name: u.name.clone(), file: u.file.clone(), kind: u.kind, layer: u.layer.clone(), change: d.change.text(), sentence, from, tests });
        }
    }
    for d in diags.iter().filter(|d| LAYER_CODES.contains(&d.code.as_str())) {
        needs.insert(NeedsReview { file: d.file.clone(), name: d.symbol.clone().unwrap_or_else(|| d.code.clone()), reason: format!("{}: {}", d.code, d.message) });
    }
    let test_texts = |v: &[(String, String)]| v.iter().filter(|(n, _)| n.starts_with("tests/")).cloned().collect::<BTreeMap<String, String>>();
    let (bt, ht) = (test_texts(&base_files), test_texts(&sources));
    let tests_changed = bt.keys().chain(ht.keys()).collect::<BTreeSet<_>>().into_iter().filter(|k| bt.get(*k) != ht.get(*k)).count();
    let needs_review: Vec<NeedsReview> = needs.into_iter().collect();
    // a test is a line `test "name"`; names are compared across every test file, so moving one is not a change
    let names = |t: &BTreeMap<String, String>| t.values().flat_map(|v| v.lines()).filter_map(|l| l.trim().strip_prefix("test \"")?.split('"').next().map(String::from)).collect::<BTreeSet<_>>();
    let (before, after) = (names(&bt), names(&ht));
    let report = Report {
        check: group::checks(&diffs, &needs_review),
        tests_added: after.difference(&before).cloned().collect(),
        tests_removed: before.difference(&after).cloned().collect(),
        product: product(&diffs, &base_units, &head_units),
        summary: Summary { confidence: if incomplete { "incomplete" } else { "complete" }, business: business.len(), plumbing: plumbing.len(), needs_review: needs_review.len(), tests_changed, base_checks },
        business,
        plumbing,
        needs_review,
    };
    if json {
        emit(true, diags, Some(serde_json::to_value(&report).unwrap()));
    } else {
        emit(false, diags, None);
        report.print();
    }
    (!base_checks) as i32
}
