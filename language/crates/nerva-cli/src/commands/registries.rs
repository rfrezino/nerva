//! `nerva registry add|remove|default|list` and `nerva login|logout`: named registries and API keys (RFC-052).
use crate::registry::{self, config::{self, Registries}};
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

pub(super) fn run(args: &[String]) -> i32 {
    let rest: Vec<&str> = args.iter().skip(1).filter(|a| !a.starts_with("--")).map(String::as_str).collect();
    let done = match (args[0].as_str(), rest.as_slice()) {
        ("registry", ["add", name, url]) => Registries::add(name, url).map(|_| println!("added {name} = {url}")),
        ("registry", ["remove", name]) => Registries::remove(name).map(|_| println!("removed {name} and its API key")),
        ("registry", ["default", name]) => Registries::set_default(name).map(|_| println!("default registry: {name}")),
        ("registry", ["list"]) => list(),
        ("login", []) => login(args, None),
        ("login", [name]) => login(args, Some(name)),
        ("logout", [name]) => logout(name),
        ("logout", []) => logout_default(args),
        _ => Err("usage: nerva registry add <name> <url> | remove <name> | default <name> | list; nerva login [<registry>]; nerva logout [<registry>]".into()),
    };
    match done {
        Ok(()) => 0,
        Err(m) => {
            eprintln!("nerva {}: {m}", args[0]);
            1
        }
    }
}

fn list() -> Result<(), String> {
    let regs = Registries::load(Path::new("."))?;
    let rows = regs.list();
    if rows.is_empty() {
        println!("no registries; the built-in one is {} (add one with `nerva registry add <name> <url>`)", config::LOCAL);
    }
    for (name, url, default) in rows {
        let key = regs.key_of(&url);
        println!("{name}  {url}{}{}", if default { "  (default)" } else { "" }, if config::token(&key).is_some() { "  (logged in)" } else { "" });
    }
    Ok(())
}

fn target(args: &[String], name: Option<&&str>) -> Result<(String, String), String> {
    let regs = Registries::load(Path::new("."))?;
    match name {
        Some(n) => regs.find(n),
        None => regs.pick(args),
    }
}

/// The key is read from stdin (one line), never from an argument that lands in shell history.
fn login(args: &[String], name: Option<&&str>) -> Result<(), String> {
    let (url, key) = target(args, name)?;
    if std::io::stdin().is_terminal() {
        eprint!("API key for {key} (create one in the registry's Settings): ");
        let _ = std::io::stderr().flush();
    }
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    let token = line.trim();
    if token.is_empty() {
        return Err("no API key given on stdin".into());
    }
    let me = registry::get(&format!("{}/me", registry::api(&url)), Some(token)).map_err(|m| format!("the registry did not accept that key: {m}"))?;
    config::save_token(&key, token)?;
    println!("logged in to {key} as {}", me["email"].as_str().unwrap_or("?"));
    Ok(())
}

fn logout(name: &&str) -> Result<(), String> {
    let (_, key) = Registries::load(Path::new("."))?.find(name)?;
    forget(&key)
}

fn logout_default(args: &[String]) -> Result<(), String> {
    forget(&target(args, None)?.1)
}

fn forget(key: &str) -> Result<(), String> {
    println!("{}", if config::forget_token(key)? { format!("logged out of {key}") } else { format!("no API key stored for {key}") });
    Ok(())
}
