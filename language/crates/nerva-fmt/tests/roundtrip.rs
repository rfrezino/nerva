use std::path::{Path, PathBuf};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for p in rd.flatten().map(|e| e.path()) {
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|x| x == "nrv") {
            out.push(p);
        }
    }
}

/// Every Nerva source in the repo that parses: formatting is idempotent and keeps the program's shape.
#[test]
fn every_source_in_the_repo_round_trips() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut files = vec![];
    for d in ["examples", "packages", "language/conformance/cases", "language/crates/nerva-cli/std"] {
        collect(&root.join(d), &mut files);
    }
    let mut checked = 0;
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        let name = f.to_string_lossy().to_string();
        let Ok(once) = nerva_fmt::format(&name, &src) else { continue }; // syntax-error fixtures
        assert_eq!(nerva_fmt::format(&name, &once).unwrap(), once, "not idempotent: {name}");
        let shape = |s: &str| {
            let (toks, _) = nerva_lexer::lex(&name, s);
            nerva_fmt::shape(&nerva_parser::parse(&name, toks).unwrap())
        };
        assert_eq!(shape(&src), shape(&once), "shape changed: {name}");
        checked += 1;
    }
    assert!(checked > 40, "only {checked} files checked");
}
