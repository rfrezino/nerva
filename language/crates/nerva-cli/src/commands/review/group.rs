//! NEEDS REVIEW by cause, from the code alone: a new contract gathers its binding, its implementation and the
//! functions that started calling it. Every other entry stands alone with a fixed reason to look.
use super::report::NeedsReview;
use super::units::{Change, Diff};
use std::collections::BTreeMap;

pub(super) struct Check {
    /// One sentence a person can read without opening the code.
    pub title: String,
    pub facts: Vec<String>,
    pub why: &'static str,
    pub file: String,
}

/// The entry as a sentence.
fn sentence(n: &NeedsReview) -> String {
    let (name, reason) = (&n.name, n.reason.as_str());
    if let Some(needs) = reason.strip_prefix("gained needs ") {
        format!("{name} can now use {needs}")
    } else if let Some(bind) = reason.strip_prefix("bind added: ") {
        format!("{name} now connects {bind}")
    } else if let Some(how) = reason.strip_prefix("usecase description ") {
        format!("The description of {name} was {how}")
    } else {
        format!("{name}: {reason}")
    }
}

/// `word` used as a name in `line`, not as part of a longer one.
fn mentions(line: &str, word: &str) -> bool {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == word)
}

fn why(reason: &str) -> &'static str {
    let is = |p: &str| reason.starts_with(p);
    if is("usecase description") {
        "the description is what the use case promises to its users"
    } else if is("contract ") {
        "every implementation and caller depends on this shape"
    } else if is("usecase run signature") || is("public signature") {
        "other code depends on this shape"
    } else if is("gained needs") {
        "this code can now do something it could not before"
    } else if is("gained reads") {
        "behaviour now depends on the environment it runs in"
    } else if is("bind ") {
        "a different piece of code now runs here"
    } else if is("start target") {
        "the program now starts somewhere else"
    } else if is("base does not check") {
        "nothing can be compared safely"
    } else {
        "a layer rule is broken"
    }
}

pub(super) fn checks(diffs: &[Diff], needs: &[NeedsReview]) -> Vec<Check> {
    let mut left: Vec<&NeedsReview> = needs.iter().collect();
    let mut out = vec![];
    for c in diffs.iter().filter(|d| d.change == Change::Added && d.unit().kind == "contract").map(Diff::unit) {
        let bound = diffs.iter().filter_map(|d| d.head).find_map(|u| u.binds.get(&c.name).map(|i| (i.clone(), u.file.clone())));
        // shortcut: a call is a new line naming `Contract.`; move to the call graph if aliases of contracts ever exist
        let call = format!("{}.", c.name);
        let mut callers: Vec<String> = vec![];
        let mut ops = std::collections::BTreeSet::new();
        for d in diffs {
            let Some(h) = d.head.filter(|h| h.kind == "function") else { continue };
            let old = d.base.map_or("", |b| b.text.as_str());
            let new = h.text.lines().map(str::trim).filter(|l| !l.starts_with("//") && l.contains(&call) && mentions(l, &c.name) && !old.lines().any(|o| o.trim() == *l));
            for l in new {
                ops.extend(c.ops.keys().filter(|op| l.contains(&format!("{call}{op}("))).map(|op| format!("{call}{op}")));
                if !callers.contains(&h.name) {
                    callers.push(h.name.clone());
                }
            }
        }
        let of_impl = |name: &str| bound.as_ref().is_some_and(|(i, _)| name == i || name.starts_with(&format!("{i}.")));
        let (mine, rest): (Vec<&NeedsReview>, Vec<&NeedsReview>) = left.into_iter().partition(|n| {
            n.name == c.name
                || of_impl(&n.name)
                || (n.reason.starts_with("bind ") && mentions(&n.reason, &c.name))
                || (n.reason.starts_with("gained needs") && (mentions(&n.reason, &c.name) || callers.contains(&n.name)))
        });
        left = rest;
        if mine.is_empty() && callers.is_empty() {
            continue;
        }
        let reach: Vec<String> = diffs.iter().filter_map(|d| d.head).filter(|u| u.kind == "function" && of_impl(&u.name)).flat_map(|u| u.needs.iter().cloned()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let mut facts = vec![];
        if let Some((i, file)) = &bound {
            let with = if reach.is_empty() { String::new() } else { format!(", which uses {}", reach.join(", ")) };
            facts.push(format!("{} runs {i}{with} (connected in {file})", c.name));
        }
        // every need gained by a gathered entry, so grouping hides nothing
        let mut gained: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for n in &mine {
            for need in n.reason.strip_prefix("gained needs ").into_iter().flat_map(|l| l.split(", ")).filter(|need| *need != c.name) {
                gained.entry(need).or_default().push(&n.name);
            }
        }
        facts.extend(gained.iter().map(|(need, who)| format!("can now use {need}: {}", who.join(", "))));
        // entries that are neither a gained need nor the new binding stay written out
        facts.extend(mine.iter().filter(|n| !n.reason.starts_with("gained needs") && !n.reason.starts_with("bind added")).map(|n| sentence(n)));
        let title = if callers.is_empty() {
            format!("New contract {}", c.name)
        } else {
            let what = if ops.is_empty() { c.name.clone() } else { ops.into_iter().collect::<Vec<_>>().join(", ") };
            format!("{} now calls {what}, on a new contract", callers.join(", "))
        };
        let why = if reach.is_empty() { "a different piece of code now runs here" } else { "the program reaches something it did not reach before" };
        out.push(Check { title, facts, why, file: c.file.clone() });
    }
    out.extend(left.into_iter().map(|n| Check { title: sentence(n), facts: vec![], why: why(&n.reason), file: n.file.clone() }));
    out
}
