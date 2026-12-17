use std::path::Path;

/// The files of `nerva new <dir> --service`: the layered service of `nerva docs effects` ("Serving HTTP"), with tests and a `run.sh`.
const SERVICE: [(&str, &str); 9] = [
    ("domain/hit_store.nrv", include_str!("../../templates/service/domain/hit_store.nrv")),
    ("usecase/hit_api.nrv", include_str!("../../templates/service/usecase/hit_api.nrv")),
    ("infra/state_hit_store.nrv", include_str!("../../templates/service/infra/state_hit_store.nrv")),
    ("host/server.nrv", include_str!("../../templates/service/host/server.nrv")),
    ("composition/main.nrv", include_str!("../../templates/service/composition/main.nrv")),
    ("tests/usecase/hit_api.nrvt", include_str!("../../templates/service/tests/usecase/hit_api.nrvt")),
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
