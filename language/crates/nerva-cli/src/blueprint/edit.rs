//! Small textual edits of an app's `nerva.toml`, so adopting a blueprint keeps the app's own comments and layout.

/// Sets `key = value` (value already TOML text) in `[table]` (`""` is the top level): replaces the key's line, or adds a line
/// at the end of the table, or adds the table.
pub fn set_key(text: &str, table: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let header = |l: &str| l.trim().starts_with('[');
    let start = if table.is_empty() { Some(0) } else { lines.iter().position(|l| l.trim() == format!("[{table}]")).map(|n| n + 1) };
    let new = format!("{key} = {value}");
    let Some(start) = start else {
        let tail = format!("[{table}]\n{new}\n");
        return if text.trim().is_empty() { tail } else { format!("{}\n\n{tail}", text.trim_end()) };
    };
    let end = lines[start..].iter().position(|l| header(l)).map_or(lines.len(), |n| start + n);
    if let Some(n) = (start..end).find(|n| lines[*n].contains('=') && lines[*n].split('=').next().is_some_and(|k| k.trim() == key)) {
        lines[n] = new;
    } else {
        let at = (start..end).rev().find(|n| !lines[*n].trim().is_empty()).map_or(start, |n| n + 1);
        lines.insert(at, new);
        // a top-level key is followed by a blank line before the first table
        if table.is_empty() && lines.get(at + 1).is_some_and(|l| header(l)) {
            lines.insert(at + 1, String::new());
        }
    }
    lines.join("\n") + "\n"
}

/// A TOML value as inline text (`{ ref = "a.b@1" }` for a table).
pub fn inline(v: &toml::Value) -> String {
    match v {
        toml::Value::Table(t) => format!("{{ {} }}", t.iter().map(|(k, v)| format!("{k} = {}", inline(v))).collect::<Vec<_>>().join(", ")),
        toml::Value::Array(a) => format!("[{}]", a.iter().map(inline).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

/// The `[plugins.<name>]` section of `nerva.toml` rewritten to `active`.
pub fn with_plugins(manifest: &str, name: &str, active: &std::collections::BTreeMap<String, Vec<String>>) -> String {
    let header = format!("[plugins.{name}]");
    let mut out = String::new();
    let mut skipping = false;
    for line in manifest.lines() {
        if line.trim().starts_with('[') {
            skipping = line.trim() == header;
        }
        if !skipping {
            out += line;
            out.push('\n');
        }
    }
    let body: String = active.iter().map(|(k, v)| format!("{k} = {}\n", toml::Value::Array(v.iter().map(|c| toml::Value::from(c.as_str())).collect()))).collect();
    if !body.is_empty() {
        out = format!("{}\n\n{header}\n{body}", out.trim_end());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_to_an_existing_table_a_new_table_and_the_top_level() {
        let t = "# mine\n[project]\ntype = \"app\"\n\n[packages]\na = \"x\"\n";
        let t = set_key(t, "project", "nerva", "\"1\"");
        assert!(t.contains("type = \"app\"\nnerva = \"1\"\n"), "{t}");
        let t = set_key(&t, "blueprints", "s", "\"o.s@1\"");
        assert!(t.ends_with("[blueprints]\ns = \"o.s@1\"\n") && t.starts_with("# mine"), "{t}");
        let t = set_key(&t, "packages", "b", "\"y\"");
        assert!(t.contains("a = \"x\"\nb = \"y\"\n"), "{t}");
        let t = set_key(&t, "packages", "b", "\"z\"");
        assert!(t.contains("b = \"z\"") && !t.contains("\"y\""));
        let t = set_key(&t, "", "default-registry", "\"r\"");
        assert!(t.starts_with("# mine\ndefault-registry = \"r\"\n\n[project]"), "{t}");
    }

    #[test]
    fn inline_tables() {
        let v: toml::Value = toml::from_str("a = { ref = \"o.p@1\", x = [1, 2] }").map(|t: toml::Table| t["a"].clone()).unwrap();
        assert_eq!(inline(&v), "{ ref = \"o.p@1\", x = [1, 2] }");
    }
}
