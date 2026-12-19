//! A blueprint's guidance in the app's `ARCHITECTURE.md` (RFC-055): one marked block per adopted blueprint, replaced when the
//! blueprint is adopted again and removed when it is detached. Text outside the markers is the app's.
use serde_json::Value;

fn begin(name: &str) -> String {
    format!("<!-- nerva:blueprint {name} begin -->")
}

fn end(name: &str) -> String {
    format!("<!-- nerva:blueprint {name} end -->")
}

fn list(v: &Value, f: impl Fn(&Value) -> Option<String>) -> String {
    let items: Vec<String> = v.as_array().into_iter().flatten().filter_map(f).collect();
    if items.is_empty() { "none".into() } else { items.join(", ") }
}

fn block(name: &str, version: &str, usage: &Value) -> String {
    let text = |v: &Value| v.as_str().map(String::from);
    let pair = |v: &Value| Some(format!("{} -> {}", v["contract"].as_str()?, v["implementation"].as_str()?));
    format!(
        "{}\n## Blueprint {name}\n\n{}\n\n- version: {version}\n- provides: {}\n- requires: {}\n- slots: {}\n- owns (copied once, yours now): {}\n{}\n",
        begin(name),
        usage["guidance"].as_str().unwrap_or("").trim(),
        list(&usage["provides"], pair),
        list(&usage["requires"], text),
        list(&usage["slots"], |s| s["id"].as_str().map(String::from)),
        list(&usage["owns"]["paths"], text),
        end(name)
    )
}

/// `md` (the app's `ARCHITECTURE.md`, if any) with the block of blueprint `name` written or replaced.
pub fn upsert(md: Option<&str>, name: &str, version: &str, usage: &Value) -> String {
    let new = block(name, version, usage);
    let md = md.map(str::to_string).unwrap_or_else(|| "# Architecture\n".to_string());
    let (b, e) = (begin(name), end(name));
    if let (Some(s), Some(t)) = (md.find(&b), md.find(&e)) {
        return format!("{}{}{}", &md[..s], new.trim_end(), &md[t + e.len()..]);
    }
    format!("{}\n\n{new}", md.trim_end())
}

/// `md` without the block of blueprint `name`.
pub fn remove(md: &str, name: &str) -> String {
    let (b, e) = (begin(name), end(name));
    let (Some(s), Some(t)) = (md.find(&b), md.find(&e)) else { return md.to_string() };
    let mut out = format!("{}{}", md[..s].trim_end(), &md[t + e.len()..]);
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    format!("{}\n", out.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(g: &str) -> Value {
        serde_json::json!({"guidance": g, "provides": [{"contract": "A", "implementation": "AImpl"}], "requires": [], "slots": [{"id": "x.a"}], "owns": {"paths": ["infra/a.nrv"]}})
    }

    #[test]
    fn inserts_replaces_and_removes_one_block() {
        let md = upsert(None, "x", "0.1.0", &usage("Use A."));
        assert!(md.starts_with("# Architecture") && md.contains("Use A.") && md.contains("provides: A -> AImpl") && md.contains("slots: x.a"));
        let again = upsert(Some(&md), "x", "0.2.0", &usage("Use A twice."));
        assert!(again.contains("Use A twice.") && !again.contains("Use A.\n") && again.matches("begin -->").count() == 1 && again.contains("version: 0.2.0"));
        assert_eq!(remove(&again, "x").trim_end(), "# Architecture");
    }

    #[test]
    fn two_blueprints_keep_separate_blocks() {
        let md = upsert(Some(&upsert(None, "x", "1", &usage("X guidance"))), "y", "1", &usage("Y guidance"));
        let only_y = remove(&md, "x");
        assert!(only_y.contains("Y guidance") && !only_y.contains("X guidance"));
        assert!(remove(&md, "y").contains("X guidance"));
    }
}
