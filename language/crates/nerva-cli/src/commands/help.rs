//! `nerva --help`, `-h`, `help`: the readable summary for a person. The one-line `USAGE` stays for errors and tools.
use std::io::IsTerminal;

const COMMANDS: [(&str, &[(&str, &str)]); 6] = [
    (
        "The loop",
        &[
            ("check <path>", "type, effect, layer and format checks; rewrites files into canonical form"),
            ("test <path>", "run the tests; --coverage[=N] lists what no test reached"),
            ("run <path>", "interpret the program (arguments after -- reach args())"),
            ("build <path> --out=<file>", "one self-contained executable (--transpile: native code through Rust, experimental)"),
        ],
    ),
    (
        "Start",
        &[
            ("new <dir> [--service|--from <ref>..]", "a layered project; --service: HTTP; --from (repeat): solutions (--with --without --bind)"),
            ("docs [topic]", "the language reference (nerva docs --list; docs std <name> for one library)"),
        ],
    ),
    (
        "Understand code",
        &[
            ("explain <path> <symbol>", "signature, callers, callees, layer and tests; --refs lists every use"),
            ("definition <path> <symbol>", "file, line and column of a declaration (code, package, std); for editors"),
            ("usecases <path>", "every usecase, in plain words, for readers who are not reading code"),
            ("inspect <path> <symbol>", "the declaration as JSON"),
            ("graph <path>", "the call and test graph as JSON"),
            ("impact <path> --changed=a,b", "which tests a change reaches"),
            ("review <path> <commit>", "what changed since a commit: product, business, plumbing, needs review"),
        ],
    ),
    (
        "Change code",
        &[
            ("rename <path> <symbol> <new>", "rename at every use, or refuse and write nothing"),
            ("add-param <path> <fn> <name: Type>", "new parameter, --value for every caller; also remove-param"),
            ("add-field <path> <Record> <name: Type>", "new field, --value for every construction; also remove-field"),
            ("remove <path> <symbol>", "delete an unused function (and its tests) or type"),
        ],
    ),
    (
        "Packages",
        &[
            ("fetch <path>", "install the dependencies in nerva.toml"),
            ("solution explain|prompt <path>", "SOLUTION.json (what a solution uses; --write) or the ARCHITECTURE.md prompt"),
            ("solution plugin add|list", "add a class to a solution plugin point, or list them"),
            ("solution add <ref> [<path>]", "adopt a solution into an existing app"),
            ("solution fill|slots|detach", "slot skeleton (name.slot), list slots, stop using one solution"),
            ("package <path>", "build a package"),
            ("publish <path>", "upload a package to a registry (--registry=<name|url>)"),
            ("login [<registry>]", "store an API key (read from stdin) for a registry"),
            ("logout [<registry>]", "forget the stored API key"),
            ("registry add|remove|default|list", "named registries (global in ~/.nerva/config.toml, or [registries] in nerva.toml)"),
        ],
    ),
    (
        "Toolchain",
        &[
            ("toolchain list", "the installed toolchains"),
            ("toolchain fetch [version]", "download one"),
            ("+<version> <command> ...", "run a command with one installed version"),
            ("--version", "print the version"),
        ],
    ),
];

const OPTIONS: [(&str, &str); 13] = [
    ("--format=json", "machine-readable output (check, usecases, explain, review)"),
    ("--read-only", "check and build: write nothing, fail with E0901 on unformatted files"),
    ("--dry-run", "check, rename and the other code changes: show what would change, change nothing"),
    ("--value=<expr>", "add-param, add-field: what existing callers pass"),
    ("--coverage[=N]", "test: coverage report; exit 1 when a metric is under N%"),
    ("--test=<id,...>", "test: run only these tests (ids are <file>::<name>)"),
    ("--affected --changed=a,b", "test: only the tests a change to these symbols reaches"),
    ("--category=pure|unpure", "test: select by whether a test needs capabilities"),
    ("--scope=unit|integration|acceptance", "test: select by scope"),
    ("--watch", "check: re-check when a file changes"),
    ("--dump=ast|ir", "check: print the syntax tree or the lowered program"),
    ("--refs", "explain: list every use of the symbol"),
    ("--symbol=<s> --to=<new>", "rename: the same as the positional form, with the path last"),
];

const EXAMPLES: [&str; 5] = [
    "nerva new shop --service      # a layered HTTP service, ready to test and run",
    "nerva check .                 # check the project here (and format it)",
    "nerva test . --coverage=90    # run the tests, fail under 90% coverage",
    "nerva rename . Order Invoice  # rename a type at every use",
    "nerva docs std json           # how one library works",
];

/// `--help`, `-h` or the word `help` before any `--` (after it the words belong to the program being run).
pub(crate) fn wanted(args: &[String]) -> bool {
    let own = args.iter().take_while(|a| *a != "--");
    own.clone().any(|a| a == "--help" || a == "-h") || args.first().is_some_and(|a| a == "help")
}

pub(crate) fn render(color: bool) -> String {
    let paint = |code: &str, s: &str| if color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() };
    let (bold, cyan, dim) = (|s: &str| paint("1", s), |s: &str| paint("36", s), |s: &str| paint("2", s));
    let width = COMMANDS.iter().flat_map(|g| g.1.iter().map(|c| c.0.len())).max().unwrap_or(0);
    let mut out = format!("{} {}\n{}\n\n", bold("nerva"), crate::toolchain::VERSION, dim("A typed, effect-tracked language for programs written and maintained by agents."));
    out.push_str(&format!("{}\n  nerva <command> <path> [options]\n  nerva docs [topic]        {}\n\n", bold("USAGE"), dim("the reference an agent reads")));
    for (group, commands) in COMMANDS {
        out.push_str(&format!("{}\n", bold(&group.to_uppercase())));
        for (name, about) in commands.iter() {
            out.push_str(&format!("  {}{}  {about}\n", cyan(name), " ".repeat(width - name.len())));
        }
        out.push('\n');
    }
    out.push_str(&format!("{}\n", bold("OPTIONS")));
    let ow = OPTIONS.iter().map(|o| o.0.len()).max().unwrap_or(0);
    for (flag, about) in OPTIONS {
        out.push_str(&format!("  {}{}  {about}\n", cyan(flag), " ".repeat(ow - flag.len())));
    }
    out.push_str(&format!("\n{}\n", bold("EXAMPLES")));
    for e in EXAMPLES {
        out.push_str(&format!("  {e}\n"));
    }
    out.push_str(&format!("\n{}\n", dim("Exit codes: 0 ok, 1 findings or a refusal, 2 wrong usage.\nDiagnostics read `file:line:col: error[CODE]: message` with a `fix:` line; `nerva docs errors` lists every code.")));
    out
}

pub(super) fn run() -> i32 {
    let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    print!("{}", render(color));
    0
}
