use nerva_diagnostics::Diagnostic;
use nerva_lexer::lex_with_comments;
use nerva_parser::*;
use crate::printer::Printer;

pub(crate) const WIDTH: usize = 100;

pub fn format(file: &str, src: &str) -> Result<String, Diagnostic> {
    let (toks, errs, comments) = lex_with_comments(file, src);
    if let Some(e) = errs.into_iter().next() {
        return Err(e);
    }
    let items = nerva_parser::parse(file, toks)?;
    print_items(comments, &items)
}

/// Prints `items` (the parsed `src`, possibly rewritten since, such as call arguments named) in canonical form, with `src`'s comments.
pub fn format_items(file: &str, src: &str, items: &[Item]) -> Result<String, Diagnostic> {
    let (_, errs, comments) = lex_with_comments(file, src);
    if let Some(e) = errs.into_iter().next() {
        return Err(e);
    }
    print_items(comments, items)
}

fn print_items(comments: Vec<nerva_lexer::Comment>, items: &[Item]) -> Result<String, Diagnostic> {
    let mut p = Printer { out: String::new(), comments: comments.into(), cur_class: String::new(), static_fn: false, wrap: false };
    p.items(items);
    Ok(p.out)
}

/// The AST with every position removed, to compare programs regardless of layout.
pub fn shape(items: &[Item]) -> String {
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                m.retain(|k, _| !matches!(k.as_str(), "pos" | "end" | "cap_pos" | "impl_pos" | "contract_pos"));
                // a description is compared by value: the printer re-lays a `"""` block (RFC-038 Decision 4)
                if let Some(serde_json::Value::String(d)) = m.get_mut("description").filter(|d| d.as_str().is_some_and(|d| d.contains('\n'))) {
                    *d = nerva_parser::description_text(d);
                }
                m.values_mut().for_each(strip);
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(crate::order::canonical(items)).unwrap();
    strip(&mut v);
    v.to_string()
}
