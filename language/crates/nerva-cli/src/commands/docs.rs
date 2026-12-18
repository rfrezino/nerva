//! `nerva docs [<topic>|all|--list]` (RFC-017): the agent-facing language docs, compiled into the toolchain.
//! The sources are `docs/agent/*.md`; `{{version}}` is replaced by the toolchain version when printed.

/// (name, description, text). The first entry is the default topic.
const TOPICS: &[(&str, &str, &str)] = &[
    ("core", "the language in one page (default)", include_str!("../../../../../docs/agent/core.md")),
    ("syntax", "every declaration, statement, expression and built-in function", include_str!("../../../../../docs/agent/syntax.md")),
    ("std", "the standard library: an index; `nerva docs std <name>` (json, list, text, ...) for one library, `std all` for all", include_str!("../../../../../docs/agent/std.md")),
    ("types", "types, records, aliases, Option, Result, matching", include_str!("../../../../../docs/agent/types.md")),
    ("effects", "needs, capabilities and their test doubles", include_str!("../../../../../docs/agent/effects.md")),
    ("layers", "layers, contracts, satisfies and composition", include_str!("../../../../../docs/agent/layers.md")),
    ("tests", "test files, blocks, selection and failures", include_str!("../../../../../docs/agent/tests.md")),
    ("errors", "the Result idiom, reading diagnostics, every error code", include_str!("../../../../../docs/agent/errors.md")),
    ("commands", "every command and the check, test, run loop", include_str!("../../../../../docs/agent/commands.md")),
    ("blueprints", "blueprints: BLUEPRINT.json, slots (E0622), explain and prompt", include_str!("../../../../../docs/agent/blueprints.md")),
];

pub(super) fn run(args: &[String]) -> i32 {
    let rest = &args[1..];
    let topics: Vec<&String> = rest.iter().filter(|a| !a.starts_with("--")).collect();
    // `--format=json` is accepted and ignored: the docs are prose
    let std_sub = topics.len() == 2 && topics[0] == "std";
    if (topics.len() > 1 && !std_sub) || topics.len() > 2 || rest.iter().any(|a| a.starts_with("--") && a != "--list" && a != "--format=json") {
        eprintln!("usage: nerva docs [<topic>|--list] | nerva docs std [<library>|all]");
        return 2;
    }
    if rest.iter().any(|a| a == "--list") {
        for (name, about, _) in TOPICS {
            println!("{name:<8} {about}");
        }
        println!("{:<8} every page above, in one output", "all");
        return 0;
    }
    let want = topics.first().map_or("core", |t| t.as_str());
    if want == "all" {
        let pages: Vec<&str> = TOPICS.iter().map(|t| t.2).collect();
        print!("{}", pages.join("\n").replace("{{version}}", crate::toolchain::VERSION));
        return 0;
    }
    if want == "std" {
        let full = TOPICS.iter().find(|t| t.0 == "std").map_or("", |t| t.2);
        return match topics.get(1).map(|t| t.as_str()) {
            Some("all") => {
                print!("{full}");
                0
            }
            Some(lib) => std_library(full, lib),
            None => {
                print!("{}", std_index(full));
                0
            }
        };
    }
    let Some((_, _, text)) = TOPICS.iter().find(|t| t.0 == want) else {
        let names: Vec<&str> = TOPICS.iter().map(|t| t.0).collect();
        eprintln!("nerva docs: no topic named `{want}` (topics: {})", names.join(", "));
        return 1;
    };
    print!("{}", text.replace("{{version}}", crate::toolchain::VERSION));
    0
}

/// The contracts of the standard library, from the embedded sources: `(module, contract, operations)`.
fn std_contracts() -> Vec<(String, String, Vec<String>)> {
    let mut out = vec![];
    for (path, src) in crate::load::PRELUDE {
        let Some(module) = path.strip_prefix("std/").and_then(|p| p.strip_suffix(".nrv")).filter(|m| !m.contains('/')) else { continue };
        let mut cur: Option<(String, Vec<String>)> = None;
        for line in src.lines() {
            if let Some(name) = line.strip_prefix("contract ") {
                cur = Some((name.split_whitespace().next().unwrap_or("").to_string(), vec![]));
            } else if let (Some((_, ops)), Some(f)) = (cur.as_mut(), line.trim_start().strip_prefix("fn ")) {
                ops.push(f.split('(').next().unwrap_or("").to_string());
            } else if line.starts_with('}') {
                if let Some((name, ops)) = cur.take() {
                    out.push((module.to_string(), name, ops));
                }
            }
        }
    }
    out
}

/// The opening paragraph of `std.md`, then one line per library; the details of one library are `nerva docs std <name>`.
fn std_index(full: &str) -> String {
    let head: String = full.lines().take_while(|l| !l.starts_with('|')).collect::<Vec<_>>().join("\n");
    let mut out = format!("{}\n\nOne line per library: `import std.<module>`, the contract, its operations. `nerva docs std <name>` prints the details of one (for example `nerva docs std json`, `nerva docs std list`); `nerva docs std all` prints every library in full.\n\n", head.trim_end());
    for (module, contract, ops) in std_contracts() {
        out.push_str(&format!("- `import std.{module}`: `{contract}`: {}\n", ops.join(", ")));
    }
    out
}

/// The rows of `std.md` that describe one library: its module or contract name appears in the row's opening.
fn std_library(full: &str, lib: &str) -> i32 {
    let want = lib.to_lowercase();
    // the name cell (`json (`import std.json`)`) or the contract the row opens with (`the `ListOps` contract`)
    let matches = |l: &str| {
        let low = l.to_lowercase();
        let cell = low.trim_start_matches("| ").split(" | ").next().unwrap_or("");
        let contract = low.split("the `").nth(1).and_then(|r| r.split('`').next()).unwrap_or("");
        cell.contains(&want) || contract.trim_end_matches("ops") == want || contract == want
    };
    let rows: Vec<&str> = full.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| Library") && !l.starts_with("|---")).filter(|l| matches(l)).collect();
    if rows.is_empty() && std_contracts().iter().any(|c| c.0 == want) {
        println!("`{lib}` has no page of its own: its operations are in the index (`nerva docs std`) and it is used in `nerva docs effects`");
        return 0;
    }
    if rows.is_empty() {
        let mods: Vec<String> = std_contracts().into_iter().map(|c| c.0).collect();
        eprintln!("nerva docs: no standard library matches `{lib}` (modules: {})", mods.join(", "));
        return 1;
    }
    for r in rows {
        println!("{r}\n");
    }
    0
}
