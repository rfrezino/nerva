/// The level-2 headings every blueprint's `ARCHITECTURE.md` must carry (RFC-053).
pub const HEADINGS: [&str; 8] = ["Context", "Decisions", "Layers", "Parts", "You own / the blueprint owns", "Extension points", "Operations", "Replacing a part"];

/// The required headings `text` lacks. A heading is a `## ` line outside code fences, with an optional `N. ` prefix.
pub fn missing(text: &str) -> Vec<&'static str> {
    let mut fenced = false;
    let mut found = vec![];
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            if let Some(h) = line.strip_prefix("## ") {
                let h = h.trim();
                let h = match h.split_once(". ") {
                    Some((n, rest)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => rest.trim(),
                    _ => h,
                };
                found.push(h.to_string());
            }
        }
    }
    HEADINGS.into_iter().filter(|h| !found.iter().any(|f| f == h)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(prefix: bool) -> String {
        HEADINGS.iter().enumerate().map(|(i, h)| if prefix { format!("## {}. {h}\ntext\n", i + 1) } else { format!("## {h}\ntext\n") }).collect()
    }

    #[test]
    fn all_present() {
        assert!(missing(&doc(false)).is_empty());
        assert!(missing(&doc(true)).is_empty());
    }

    #[test]
    fn one_missing() {
        assert_eq!(missing(&doc(false).replace("## Operations", "## Ops")), vec!["Operations"]);
    }

    #[test]
    fn fenced_and_deeper_headings_do_not_count() {
        assert_eq!(missing(&format!("```\n{}```\n", doc(false))).len(), 8);
        assert_eq!(missing(&doc(false).replace("## Layers", "### Layers")), vec!["Layers"]);
    }
}
