//! `nerva blueprint prompt <path>`: a fixed prompt for writing `ARCHITECTURE.md`, filled with what the tool knows. No model is called.
use super::{architecture::HEADINGS, manifest::Facts};

/// What to put under each required heading (RFC-053), in the order of `HEADINGS`.
const GUIDE: [&str; 8] = [
    "what kind of system this is for, and what it is not for",
    "each choice (database, cache, auth, where secrets come from) with the reason and the alternative that was refused",
    "what lives in which folder and which way dependencies point",
    "every package and contract used, and the contract each `bind` satisfies",
    "what an app writes and what it should not touch",
    "where the app plugs in (the slots), with an example class for each",
    "the settings it reads, how it fails and what it logs",
    "the one `bind` line to change, and what must still hold",
];

pub fn render(f: &Facts) -> String {
    let list = |items: Vec<String>| if items.is_empty() { "  (none)\n".to_string() } else { items.iter().map(|i| format!("  - {i}\n")).collect() };
    let mut o = format!("You are writing ARCHITECTURE.md for the Nerva blueprint {}@{}.\nGoal: an agent or a person who has never seen this blueprint reads the file and knows what it is for, what to write, and what not to touch.\n\nFacts the toolchain knows (do not contradict them, do not invent others):\n", f.name, f.version);
    o += &format!("- description: {}\n", f.description);
    o += &format!("- parts:\n{}", list(f.parts.iter().map(|p| format!("{}@{} ({}, wanted {})", p.reference, p.version, p.kind, p.requirement)).collect()));
    o += &format!("- binds (contract -> implementation):\n{}", list(f.provides.iter().map(|(c, i)| format!("{c} -> {i}")).collect()));
    o += &format!("- slots the app fills:\n{}", list(f.slots.iter().map(|s| format!("{} slot `{}` (the declaration says `fills {}`), written in {}: {}", s.kind, s.class, s.id, s.write_to, s.operations.iter().map(|o| o.1.clone()).collect::<Vec<_>>().join("; "))).collect()));
    o += &format!("- features (chosen with `nerva new --from <ref> --with=<name> --without=<name>`):\n{}", list(f.features.iter().map(|x| format!("{} ({}): {}; adds files {}, binds {}", x.name, if x.default { "on by default" } else { "off by default" }, x.description, x.files.join(" "), x.binds.join(" "))).collect()));
    o += &format!("- plugin points (more implementations of a contract):\n{}", list(f.plugin_points.iter().map(|x| format!("{} for contract `{}`: {}; default {}; add with `{}`", x.name, x.contract, x.operations.iter().map(|o| o.1.clone()).collect::<Vec<_>>().join("; "), x.default.join(", "), x.add_command)).collect()));
    o += &format!("- settings read:\n{}", list(f.settings.iter().map(|s| format!("{} (in {}){}", s.name, s.function, s.default.as_ref().map(|d| format!(", default {d:?}")).unwrap_or_default())).collect()));
    o += &format!("- requires (contracts from the app or another blueprint): {}\n- includes: {}\n", f.requires.join(", "), f.includes.join(", "));
    o += &format!("- the app owns: {}\n- copied into the app once: {}\n", f.owns_app.join(", "), f.owns_paths.join(", "));
    o += "\nWrite these level-2 headings (`## Name`), all of them, in this order. `nerva publish` checks that they exist; it does not read your prose, so the prose is for the reader:\n";
    for (h, g) in HEADINGS.iter().zip(GUIDE) {
        o += &format!("## {h}: {g}\n");
    }
    o += "\nRules:\n- Name only parts, contracts, slots and settings from the facts above.\n- In Decisions, name the alternative that was refused for each choice.\n- In Extension points, show one example class for every slot.\n- Keep it short enough to read in one sitting.\n\nAlso write GUIDANCE.md next to it (not empty): what the blueprint uses, the versions that matter, and how an agent should use it; `nerva blueprint add` merges it into the app's ARCHITECTURE.md.\n\nSave the result as ARCHITECTURE.md next to nerva.toml, run `nerva blueprint explain <path> --write`, then `nerva publish <path>`.\n";
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_every_heading() {
        let f = Facts { name: "acme.site".into(), version: "0.1.0".into(), description: "d".into(), nerva: String::new(), parts: vec![], provides: vec![], slots: vec![], features: vec![], plugin_points: vec![], stale: vec![], settings: vec![], read_first: vec![], owns_paths: vec![], owns_app: vec![], requires: vec![], includes: vec![], guidance: String::new() };
        let p = render(&f);
        assert!(HEADINGS.iter().all(|h| p.contains(&format!("## {h}"))));
    }
}
