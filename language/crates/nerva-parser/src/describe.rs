/// A usecase description as shown to a reader: the stored text without the layout of a `"""` block
/// (one leading newline, the common indent and trailing blank space are dropped).
pub fn description_text(raw: &str) -> String {
    let raw = raw.strip_prefix("\r\n").or_else(|| raw.strip_prefix('\n')).unwrap_or(raw);
    let indent = raw.lines().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let lines: Vec<&str> = raw.lines().map(|l| if l.len() >= indent { &l[indent..] } else { l.trim_start() }).collect();
    lines.join("\n").trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::description_text;

    #[test]
    fn single_line() {
        assert_eq!(description_text("Charge a customer"), "Charge a customer");
    }

    #[test]
    fn triple_quoted_drops_indent_and_edges() {
        assert_eq!(description_text("\n  a\n  b\n"), "a\nb");
        assert_eq!(description_text("\n  a\n    b\n  "), "a\n  b");
    }

    #[test]
    fn no_leading_newline() {
        assert_eq!(description_text("a\n  b"), "a\n  b");
    }

    #[test]
    fn blank_only() {
        assert_eq!(description_text("\n   \n"), "");
    }
}
