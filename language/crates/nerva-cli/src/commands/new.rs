use std::path::Path;

pub(super) fn run(path: &str) -> i32 {
    let dir = Path::new(path);
    if dir.exists() {
        eprintln!("{path} already exists; nerva new needs a path that does not exist yet (create files by hand in an existing folder)");
        return 2;
    }
    let layers = ["domain", "application", "infrastructure", "delivery", "composition", "tests"];
    for l in layers {
        std::fs::create_dir_all(dir.join(l)).unwrap();
    }
    std::fs::write(dir.join("composition/main.nrv"), "class Main {\n  fn main() -> unit needs Console { print(\"hello\") }\n}\n").unwrap();
    println!("created {path}; try: nerva run {path}");
    return 0;
}
