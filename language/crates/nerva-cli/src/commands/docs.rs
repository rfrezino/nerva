//! `nerva docs [<topic>|all|--list]` (RFC-017): the agent-facing language docs, compiled into the toolchain.
//! The sources are `docs/agent/*.md`; `{{version}}` is replaced by the toolchain version when printed.

/// (name, description, text). The first entry is the default topic.
const TOPICS: &[(&str, &str, &str)] = &[
    ("core", "the language in one page (default)", include_str!("../../../../../docs/agent/core.md")),
    ("syntax", "every declaration, statement, expression and built-in function", include_str!("../../../../../docs/agent/syntax.md")),
    ("std", "the standard library: text, lists, dates, URLs, JSON, regex, hashing and more", include_str!("../../../../../docs/agent/std.md")),
    ("types", "types, records, aliases, Option, Result, matching", include_str!("../../../../../docs/agent/types.md")),
    ("effects", "needs, capabilities and their test doubles", include_str!("../../../../../docs/agent/effects.md")),
    ("layers", "layers, contracts, satisfies and composition", include_str!("../../../../../docs/agent/layers.md")),
    ("tests", "test files, blocks, selection and failures", include_str!("../../../../../docs/agent/tests.md")),
    ("errors", "the Result idiom, reading diagnostics, every error code", include_str!("../../../../../docs/agent/errors.md")),
    ("commands", "every command and the check, test, run loop", include_str!("../../../../../docs/agent/commands.md")),
];

pub(super) fn run(args: &[String]) -> i32 {
    let rest = &args[1..];
    let topics: Vec<&String> = rest.iter().filter(|a| !a.starts_with("--")).collect();
    // `--format=json` is accepted and ignored: the docs are prose
    if topics.len() > 1 || rest.iter().any(|a| a.starts_with("--") && a != "--list" && a != "--format=json") {
        eprintln!("usage: nerva docs [<topic>|--list]");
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
    let Some((_, _, text)) = TOPICS.iter().find(|t| t.0 == want) else {
        let names: Vec<&str> = TOPICS.iter().map(|t| t.0).collect();
        eprintln!("nerva docs: no topic named `{want}` (topics: {})", names.join(", "));
        return 1;
    };
    print!("{}", text.replace("{{version}}", crate::toolchain::VERSION));
    0
}
