use crate::toolchain::{ensure, find_project, home, installed, read_pin, VERSION};

/// `nerva toolchain list` and `nerva toolchain fetch [<version>]`; they always run in the launcher itself.
pub(super) fn run(args: &[String]) -> i32 {
    let cwd = std::env::current_dir().unwrap_or_default();
    let project = find_project(&cwd);
    let pin = project.as_deref().map(read_pin).transpose().map(Option::flatten);
    match args.get(1).map(String::as_str) {
        Some("list") => {
            let pin = pin.ok().flatten();
            for v in home().map(|h| installed(&h)).unwrap_or_default() {
                let tags = [(pin.as_deref() == Some(&v), " (pinned)"), (v == VERSION, " (running)")];
                println!("{v}{}", tags.iter().filter(|t| t.0).map(|t| t.1).collect::<String>());
            }
            0
        }
        Some("fetch") => {
            let pin = match pin {
                Ok(p) => p,
                Err(m) => {
                    eprintln!("nerva toolchain fetch: {m}");
                    return 1;
                }
            };
            let Some(v) = args.get(2).filter(|a| !a.starts_with("--")).cloned().or_else(|| pin.clone()) else {
                eprintln!("nerva toolchain fetch: no version given and no [project] nerva pin found");
                return 1;
            };
            let Some(h) = home() else {
                eprintln!("nerva toolchain fetch: no home directory (set NERVA_HOME)");
                return 1;
            };
            let lock = project.filter(|_| pin.as_deref() == Some(&v)).map(|p| p.join("nerva.lock"));
            match ensure(&h, &v, lock.as_deref(), true) {
                Ok(_) => {
                    println!("toolchain {v} installed");
                    0
                }
                Err(m) => {
                    eprintln!("nerva toolchain fetch: {m}");
                    1
                }
            }
        }
        _ => {
            eprintln!("usage: nerva toolchain list|fetch [<version>]");
            2
        }
    }
}
