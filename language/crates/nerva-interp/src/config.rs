//! The application config store (RFC-025): loaded once from `KEY=value` entries and a schema, then read-only.
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    Text,
    Integer,
    Bool,
    Secret,
}

impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "text" => Kind::Text,
            "integer" => Kind::Integer,
            "bool" => Kind::Bool,
            "secret" => Kind::Secret,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Integer => "integer",
            Kind::Bool => "bool",
            Kind::Secret => "secret",
        }
    }
}

/// Raw values by key; the kind is `None` for a `FixedConfig` double, which types a value on read.
#[derive(Default, Debug)]
pub(crate) struct ConfigStore(HashMap<String, (Option<Kind>, String)>);

fn check(kind: Kind, v: &str) -> bool {
    match kind {
        Kind::Integer => v.parse::<i64>().is_ok(),
        Kind::Bool => v == "true" || v == "false",
        _ => true,
    }
}

impl ConfigStore {
    /// A store with every `KEY=value` line readable and no schema.
    pub(crate) fn fixed(entries: &str) -> ConfigStore {
        ConfigStore(entries.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), (None, v.trim().to_string()))).collect())
    }

    /// Validates `entries` against `schema`; the one `Err` lists every problem, one per line, never a secret value.
    pub(crate) fn load(entries: &[String], schema: &[String]) -> Result<ConfigStore, String> {
        let given: HashMap<&str, &str> = entries.iter().filter_map(|e| e.split_once('=')).collect(); // later entries win
        let (mut store, mut problems) = (HashMap::new(), vec![]);
        for line in schema {
            let (decl, default) = match line.split_once('=') {
                Some((d, v)) => (d, Some(v)),
                None => (line.as_str(), None),
            };
            let Some((name, kind)) = decl.split_once(':').and_then(|(n, t)| Some((n.trim(), Kind::parse(t.trim())?))) else {
                problems.push(format!("bad schema line `{line}`: expected NAME:type or NAME:type=default"));
                continue;
            };
            let Some(v) = given.get(name).copied().or(default) else {
                problems.push(format!("{name} is required ({}) but not set", kind.name()));
                continue;
            };
            if check(kind, v) {
                store.insert(name.to_string(), (Some(kind), v.to_string()));
            } else if kind == Kind::Integer {
                problems.push(format!("{name} must be an integer, found `{v}`"));
            } else {
                problems.push(format!("{name} must be true or false, found `{v}`"));
            }
        }
        if problems.is_empty() { Ok(ConfigStore(store)) } else { Err(problems.join("\n")) }
    }

    /// The raw value of `key` read as `want`; an error names the key.
    pub(crate) fn get(&self, key: &str, want: Kind) -> Result<&str, String> {
        let (kind, v) = self.0.get(key).ok_or_else(|| format!("config key `{key}` is not declared"))?;
        match kind {
            Some(k) if *k != want => Err(format!("config key `{key}` is {}, read as {}", k.name(), want.name())),
            _ if !check(want, v) => Err(format!("config key `{key}` is not a valid {}", want.name())),
            _ => Ok(v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn defaults_overrides_and_undeclared_keys() {
        let s = ConfigStore::load(&v(&["PORT=1", "PORT=9", "HOME=/x"]), &v(&["PORT:integer=8080", "HOST:text=a"])).unwrap();
        assert_eq!(s.get("PORT", Kind::Integer), Ok("9"));
        assert_eq!(s.get("HOST", Kind::Text), Ok("a"));
        assert!(s.get("HOME", Kind::Text).is_err());
    }

    #[test]
    fn all_problems_and_no_secret_in_them() {
        let e = ConfigStore::load(&v(&["N=abc", "B=maybe", "S=hunter2"]), &v(&["N:integer", "B:bool", "M:text", "S:secret"])).unwrap_err();
        assert_eq!(e.lines().count(), 3);
        assert!(e.contains("N must be an integer") && e.contains("B must be true or false") && e.contains("M is required"));
        assert!(!e.contains("hunter2"));
    }

    #[test]
    fn typed_reads() {
        let s = ConfigStore::load(&v(&["P=abc"]), &v(&["P:secret"])).unwrap();
        assert!(s.get("P", Kind::Text).is_err());
        assert!(ConfigStore::fixed("A=1 B=x").get("B", Kind::Integer).is_err());
        assert_eq!(ConfigStore::fixed("A=1").get("A", Kind::Integer), Ok("1"));
    }
}
