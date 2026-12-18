//! Named registries and API keys, like Cargo's `[registries]` and `credentials.toml`.
//! Registries live in `~/.nerva/config.toml` (global) and in the `[registries]` table of a project's `nerva.toml`
//! (the project wins on the same name); `default-registry` names the one used when nothing else says. API keys live in
//! `~/.nerva/credentials.toml` (mode 0600). Shortcut: the files are rewritten whole, so comments in them are lost.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) const LOCAL: &str = "http://127.0.0.1:8080";

#[derive(Default)]
pub(crate) struct Registries {
    urls: BTreeMap<String, String>,
    default: Option<String>,
}

fn table(path: &Path) -> Result<toml::Table, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => t.parse::<toml::Table>().map_err(|_| format!("{} is not valid TOML", path.display())),
        Err(_) => Ok(toml::Table::new()),
    }
}

fn read_into(r: &mut Registries, t: &toml::Table) {
    for (k, v) in t.get("registries").and_then(|r| r.as_table()).into_iter().flatten() {
        if let Some(u) = v.as_str() {
            r.urls.insert(k.clone(), u.to_string());
        }
    }
    if let Some(d) = t.get("default-registry").and_then(|d| d.as_str()) {
        r.default = Some(d.to_string());
    }
}

fn global_file(name: &str) -> Result<PathBuf, String> {
    crate::toolchain::home().map(|h| h.join(name)).ok_or_else(|| "cannot find the home folder (set NERVA_HOME)".to_string())
}

impl Registries {
    /// The global file, then the project's manifest on top.
    pub(crate) fn load(project: &Path) -> Result<Registries, String> {
        let mut r = Registries::default();
        if let Ok(f) = global_file("config.toml") {
            read_into(&mut r, &table(&f)?);
        }
        read_into(&mut r, &table(&project.join("nerva.toml"))?);
        Ok(r)
    }

    pub(crate) fn global() -> Result<Registries, String> {
        let mut r = Registries::default();
        read_into(&mut r, &table(&global_file("config.toml")?)?);
        Ok(r)
    }

    /// The key an API key is stored under for a registry URL: its name when it has one, else the URL.
    pub(crate) fn key_of(&self, url: &str) -> String {
        self.urls.iter().find(|(_, u)| u.trim_end_matches('/') == url).map(|(n, _)| n.clone()).unwrap_or_else(|| url.to_string())
    }

    pub(crate) fn list(&self) -> Vec<(String, String, bool)> {
        self.urls.iter().map(|(n, u)| (n.clone(), u.clone(), self.default.as_deref() == Some(n))).collect()
    }

    /// A registry given by name or as a URL: its URL without a trailing slash, and the key its API key is stored under.
    pub(crate) fn find(&self, name_or_url: &str) -> Result<(String, String), String> {
        if name_or_url.contains("://") {
            return Ok((name_or_url.trim_end_matches('/').into(), name_or_url.trim_end_matches('/').into()));
        }
        let url = self.urls.get(name_or_url).ok_or_else(|| format!("unknown registry `{name_or_url}`: add it with `nerva registry add {name_or_url} <url>` or a [registries] entry in nerva.toml"))?;
        Ok((url.trim_end_matches('/').into(), name_or_url.into()))
    }

    /// The registry for a command: `--registry=`, then `NERVA_REGISTRY`, then `default-registry`, then the local one.
    pub(crate) fn pick(&self, args: &[String]) -> Result<(String, String), String> {
        let asked = args.iter().find_map(|a| a.strip_prefix("--registry=")).map(str::to_string).or_else(|| std::env::var("NERVA_REGISTRY").ok().filter(|v| !v.is_empty())).or_else(|| self.default.clone());
        self.find(asked.as_deref().unwrap_or(LOCAL))
    }

    pub(crate) fn add(name: &str, url: &str) -> Result<(), String> {
        if name.is_empty() || name.contains("://") || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(format!("`{name}` is not a registry name (letters, digits, - and _)"));
        }
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(format!("`{url}` is not an http(s) URL"));
        }
        edit(|t| {
            t.entry("registries").or_insert_with(|| toml::Value::Table(Default::default())).as_table_mut().map(|r| r.insert(name.into(), url.trim_end_matches('/').into()));
            Ok(())
        })
    }

    pub(crate) fn remove(name: &str) -> Result<(), String> {
        edit(|t| {
            let gone = t.get_mut("registries").and_then(|r| r.as_table_mut()).and_then(|r| r.remove(name)).is_some();
            if !gone {
                return Err(format!("the global config has no registry `{name}`"));
            }
            if t.get("default-registry").and_then(|d| d.as_str()) == Some(name) {
                t.remove("default-registry");
            }
            Ok(())
        })?;
        tokens(|t| {
            t.remove(name);
        })
    }

    pub(crate) fn set_default(name: &str) -> Result<(), String> {
        if !Registries::global()?.urls.contains_key(name) {
            return Err(format!("the global config has no registry `{name}`"));
        }
        edit(|t| {
            t.insert("default-registry".into(), name.into());
            Ok(())
        })
    }
}

fn edit(f: impl FnOnce(&mut toml::Table) -> Result<(), String>) -> Result<(), String> {
    let path = global_file("config.toml")?;
    let mut t = table(&path)?;
    f(&mut t)?;
    write_private(&path, &t.to_string())
}

fn write_private(path: &Path, text: &str) -> Result<(), String> {
    let bad = |e: std::io::Error| format!("cannot write {}: {e}", path.display());
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(bad)?;
    let tmp = path.with_extension("tmp");
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    std::io::Write::write_all(&mut open.open(&tmp).map_err(bad)?, text.as_bytes()).map_err(bad)?;
    std::fs::rename(&tmp, path).map_err(bad)
}

fn tokens(f: impl FnOnce(&mut toml::Table)) -> Result<(), String> {
    let path = global_file("credentials.toml")?;
    let mut t = table(&path)?;
    let mut inner = t.remove("tokens").and_then(|v| if let toml::Value::Table(t) = v { Some(t) } else { None }).unwrap_or_default();
    f(&mut inner);
    t.insert("tokens".into(), toml::Value::Table(inner));
    write_private(&path, &t.to_string())
}

/// The API key for a registry key: `NERVA_TOKEN` (CI) first, then the stored one.
pub(crate) fn token(key: &str) -> Option<String> {
    if let Some(t) = std::env::var("NERVA_TOKEN").ok().filter(|t| !t.is_empty()) {
        return Some(t);
    }
    let t = table(&global_file("credentials.toml").ok()?).ok()?;
    t.get("tokens")?.get(key)?.as_str().map(str::to_string)
}

pub(crate) fn save_token(key: &str, token: &str) -> Result<(), String> {
    tokens(|t| {
        t.insert(key.into(), token.into());
    })
}

pub(crate) fn forget_token(key: &str) -> Result<bool, String> {
    let had = token_stored(key);
    tokens(|t| {
        t.remove(key);
    })?;
    Ok(had)
}

fn token_stored(key: &str) -> bool {
    global_file("credentials.toml").ok().and_then(|p| table(&p).ok()).and_then(|t| t.get("tokens")?.get(key).map(|_| ())).is_some()
}
