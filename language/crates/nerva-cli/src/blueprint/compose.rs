//! Merging a blueprint's composition into the app's one composition (RFC-055). A program has one composition that binds or
//! starts (E0615, E0611), so an adopted blueprint contributes its `import`, `bind` and `start` lines instead of a file.
//! shortcut: line-based, it assumes the one-`composition`-block layout the toolchain writes and `nerva fmt` keeps; upgrade to a
//! parse of the composition when a blueprint needs more than these three kinds of line.

/// The `bind Contract to Impl` and `start ...` lines and the imports of a blueprint's composition file.
#[derive(Default, Debug, PartialEq)]
pub struct Lines {
    pub imports: Vec<String>,
    pub binds: Vec<(String, String)>,
    pub start: Option<String>,
}

pub fn parse(text: &str) -> Result<Lines, String> {
    let mut out = Lines::default();
    for l in text.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("//") || l == "}" || (l.starts_with("composition ") && l.ends_with('{')) {
            continue;
        } else if l.starts_with("import ") {
            out.imports.push(l.to_string());
        } else if let Some(b) = l.strip_prefix("bind ").and_then(|b| b.split_once(" to ")) {
            out.binds.push((b.0.trim().to_string(), b.1.trim().to_string()));
        } else if let Some(s) = l.strip_prefix("start ") {
            if out.start.replace(s.trim().to_string()).is_some() {
                return Err("a composition has one `start`".into());
            }
        } else {
            return Err(format!("`{l}` is in the composition: a blueprint's composition may hold only `import`, `bind` and `start` lines (put the code in a host or a class in its own file)"));
        }
    }
    Ok(out)
}

/// `app` (the app's composition file, if it has one) with the lines of `bp` added. A contract the app already binds is a
/// conflict unless it is in `replace` (then the blueprint's bind takes its place). A second `start` is refused.
pub fn merge(app: Option<&str>, bp: &str, replace: &[String]) -> Result<String, String> {
    let add = parse(bp)?;
    let Some(app) = app else {
        let mut out: String = add.imports.iter().map(|i| format!("{i}\n")).collect();
        out += &format!("\ncomposition App {{\n{}", add.binds.iter().map(|(c, i)| format!("  bind {c} to {i}\n")).collect::<String>());
        if let Some(s) = &add.start {
            out += &format!("  start {s}\n");
        }
        return Ok(out + "}\n");
    };
    let mut lines: Vec<String> = app.lines().map(String::from).collect();
    let header = lines.iter().position(|l| l.trim().starts_with("composition ") && l.trim().ends_with('{'));
    let Some(header) = header else {
        // a file with no composition (the `main` of `nerva new`): the block goes after it
        let mut out = app.trim_end().to_string() + "\n";
        for i in &add.imports {
            if !lines.iter().any(|l| l.trim() == i) {
                out = format!("{i}\n{out}");
            }
        }
        return Ok(out + "\n" + &merge(None, &without_imports(bp), replace)?);
    };
    let close = lines.iter().rposition(|l| l.trim() == "}").filter(|c| *c > header).ok_or("the composition block is not closed")?;
    let have = parse(app)?;
    if add.start.is_some() && have.start.is_some() {
        return Err(format!("the app already starts `{}`: a composition has one `start` (E0611); detach that blueprint or drop its start first", have.start.unwrap_or_default()));
    }
    let mut body: Vec<String> = lines[header + 1..close].to_vec();
    for (c, i) in &add.binds {
        let at = body.iter().position(|l| l.trim().strip_prefix("bind ").and_then(|b| b.split_once(" to ")).is_some_and(|b| b.0.trim() == c));
        match at {
            Some(n) if replace.contains(c) => body[n] = format!("  bind {c} to {i}"),
            Some(n) => return Err(format!("`{c}` is already bound (`{}`); adopt with --bind={c} to use {i} instead", body[n].trim())),
            None => {
                let before = body.iter().position(|l| l.trim().starts_with("start ")).unwrap_or(body.len());
                body.insert(before, format!("  bind {c} to {i}"));
            }
        }
    }
    if let Some(s) = &add.start {
        body.push(format!("  start {s}"));
    }
    let mut imports: Vec<String> = vec![];
    for i in &add.imports {
        if !lines.iter().any(|l| l.trim() == i) {
            imports.push(i.clone());
        }
    }
    let tail: Vec<String> = lines.split_off(close);
    lines.truncate(header + 1);
    lines.extend(body);
    lines.extend(tail);
    let first_import = lines.iter().position(|l| l.trim().starts_with("import ")).unwrap_or(0);
    for (n, i) in imports.into_iter().enumerate() {
        lines.insert(first_import + n, i);
    }
    Ok(lines.join("\n") + "\n")
}

fn without_imports(text: &str) -> String {
    text.lines().filter(|l| !l.trim().starts_with("import ")).collect::<Vec<_>>().join("\n")
}

/// The contracts a composition text binds, as (contract, implementation).
pub fn binds(text: &str) -> Vec<(String, String)> {
    parse(text).map(|l| l.binds).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "import infra.a\n\ncomposition Site {\n  bind A to AImpl\n  start Server\n}\n";
    const B: &str = "import infra.b\nimport infra.a\n\ncomposition Other {\n  bind B to BImpl\n}\n";

    #[test]
    fn creates_the_composition_when_the_app_has_none() {
        assert_eq!(merge(None, A, &[]).unwrap(), "import infra.a\n\ncomposition App {\n  bind A to AImpl\n  start Server\n}\n");
    }

    #[test]
    fn a_second_blueprint_adds_its_binds_before_start_and_dedupes_imports() {
        let first = merge(None, A, &[]).unwrap();
        let both = merge(Some(&first), B, &[]).unwrap();
        assert_eq!(both, "import infra.b\nimport infra.a\n\ncomposition App {\n  bind A to AImpl\n  bind B to BImpl\n  start Server\n}\n");
        assert_eq!(both.matches("import infra.a").count(), 1);
    }

    #[test]
    fn a_bound_contract_is_a_conflict_unless_replaced() {
        let first = merge(None, A, &[]).unwrap();
        let other = "composition X {\n  bind A to Better\n}\n";
        assert!(merge(Some(&first), other, &[]).unwrap_err().contains("--bind=A"));
        assert!(merge(Some(&first), other, &["A".into()]).unwrap().contains("bind A to Better") && !merge(Some(&first), other, &["A".into()]).unwrap().contains("AImpl"));
    }

    #[test]
    fn a_second_start_is_refused() {
        let first = merge(None, A, &[]).unwrap();
        assert!(merge(Some(&first), "composition X {\n  start Other\n}\n", &[]).unwrap_err().contains("one `start`"));
        assert!(parse("composition X {\n  start A\n  start B\n}\n").is_err());
    }

    #[test]
    fn other_content_is_refused_and_a_file_without_a_block_gets_one() {
        assert!(parse("class Main {\n}\n").is_err());
        let main = "class Main {\n  fn main() -> unit needs Console { print(\"x\") }\n}\n";
        let out = merge(Some(main), A, &[]).unwrap();
        assert!(out.starts_with("import infra.a\nclass Main") && out.contains("composition App {\n  bind A to AImpl"), "{out}");
    }
}
