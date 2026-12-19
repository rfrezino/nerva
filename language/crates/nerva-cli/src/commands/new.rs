use crate::blueprint::adopt;
use std::path::Path;

/// The files of `nerva new <dir> --service`: the layered service of `nerva docs effects` ("Serving HTTP"), with tests and a `run.sh`.
const SERVICE: [(&str, &str); 10] = [
    ("domain/hit_store.nrv", include_str!("../../templates/service/domain/hit_store.nrv")),
    ("usecase/record_hit.nrv", include_str!("../../templates/service/usecase/record_hit.nrv")),
    ("usecase/count_hits.nrv", include_str!("../../templates/service/usecase/count_hits.nrv")),
    ("infra/state_hit_store.nrv", include_str!("../../templates/service/infra/state_hit_store.nrv")),
    ("host/server.nrv", include_str!("../../templates/service/host/server.nrv")),
    ("composition/main.nrv", include_str!("../../templates/service/composition/main.nrv")),
    ("tests/usecase/record_hit.nrvt", include_str!("../../templates/service/tests/usecase/record_hit.nrvt")),
    ("tests/host/server.nrvt", include_str!("../../templates/service/tests/host/server.nrvt")),
    ("tests/infra/state_hit_store.nrvt", include_str!("../../templates/service/tests/infra/state_hit_store.nrvt")),
    ("run.sh", include_str!("../../templates/service/run.sh")),
];

pub(super) fn run(path: &str, service: bool) -> i32 {
    let dir = Path::new(path);
    if dir.exists() {
        eprintln!("{path} already exists; nerva new needs a path that does not exist yet (create files by hand in an existing folder)");
        return 2;
    }
    let layers = ["domain", "usecase", "infra", "host", "composition", "tests"];
    for l in layers {
        std::fs::create_dir_all(dir.join(l)).unwrap();
    }
    if service {
        for (file, text) in SERVICE {
            let target = dir.join(file);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, text).unwrap();
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        println!("created {path}, a layered HTTP service with tests; try: nerva test {path} && PORT=8080 {path}/run.sh");
        return 0;
    }
    std::fs::write(dir.join("composition/main.nrv"), "class Main {\n  fn main() -> unit needs Console { print(\"hello\") }\n}\n").unwrap();
    println!("created {path}; try: nerva run {path}");
    0
}

/// `nerva new <dir> --from <ref> [--with=a,b] [--without=c] [--bind=C] [--from <ref> ...] [--registry=<name|url>]` (RFC-053, RFC-055):
/// an app made from one or several blueprints. The flags belong to the `--from` before them. The new project is ordinary source;
/// it records `[blueprints]` and the slots it still has to fill, and nothing else ties it to the blueprints.
pub(super) fn run_from(path: &str, args: &[String]) -> i32 {
    let dir = Path::new(path);
    if dir.exists() {
        eprintln!("{path} already exists; nerva new needs a path that does not exist yet");
        return 2;
    }
    if args.iter().any(|a| a == "--service") {
        eprintln!("nerva new: --service and --from cannot be used together");
        return 2;
    }
    // each `--from <ref>` starts a group; its flags follow it
    let mut groups: Vec<(String, Vec<String>)> = vec![];
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if a == "--from" {
            let Some(r) = args.get(i + 1).filter(|r| !r.starts_with("--")) else {
                eprintln!("nerva new: --from needs a blueprint (owner.name[@requirement])");
                return 2;
            };
            groups.push((r.clone(), vec![]));
            i += 1;
        } else if let Some(r) = a.strip_prefix("--from=") {
            groups.push((r.to_string(), vec![]));
        } else if a.starts_with("--with=") || a.starts_with("--without=") || a.starts_with("--bind=") {
            let Some(g) = groups.last_mut() else {
                eprintln!("nerva new: {a} belongs after the `--from` it applies to");
                return 2;
            };
            g.1.push(a.clone());
        }
        i += 1;
    }
    if groups.is_empty() {
        eprintln!("nerva new: --from needs a blueprint (owner.name[@requirement])");
        return 2;
    }
    let fail = |m: String, code: i32| {
        eprintln!("nerva new: {m}");
        let _ = std::fs::remove_dir_all(dir);
        code
    };
    let made = ["domain", "usecase", "tests"].iter().try_for_each(|l| std::fs::create_dir_all(dir.join(l))).and_then(|_| std::fs::write(dir.join("nerva.toml"), "[project]\ntype = \"app\"\n"));
    if let Err(e) = made {
        return fail(format!("cannot create {path}: {e}"), 1);
    }
    let (mut ids, mut guides) = (vec![], String::new());
    for (reference, flags) in &groups {
        let global: Vec<String> = args.iter().filter(|a| !a.starts_with("--with") && !a.starts_with("--bind=")).cloned().collect();
        let opts = adopt::Opts { args: global, ..adopt::Opts::flags(flags) };
        match adopt::adopt(dir, reference, &opts) {
            Ok(done) => done.into_iter().for_each(|a| {
                ids.push(a.id);
                guides += &a.guide;
            }),
            Err(adopt::Fail(code, m)) => return fail(m, code),
        }
    }
    println!("created {path} from {}", ids.join(", "));
    println!("ARCHITECTURE.md has each blueprint's guidance; the blueprints' own ARCHITECTURE.md, GUIDANCE.md and BLUEPRINT.json are not copied");
    print!("{guides}");
    println!("next: nerva check {path}");
    0
}
