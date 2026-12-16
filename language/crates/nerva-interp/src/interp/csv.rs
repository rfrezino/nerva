//! CSV text (RFC-043, RFC 4180): comma separated, `"` quoting with `""`, fields may hold newlines, LF or CRLF rows.
//! Strict: an unterminated quote or text after a closing quote is an `Err`. Empty lines are skipped.
use super::*;

fn parse(t: &str) -> Result<Vec<Vec<String>>, String> {
    let mut rows = vec![];
    let (mut row, mut field) = (vec![], String::new());
    let (mut quoted, mut was_quoted, mut line) = (false, false, 1);
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => {
                quoted = false;
                if !matches!(chars.peek(), None | Some(',' | '\n' | '\r')) {
                    return Err(format!("line {line}: text after a closing quote"));
                }
            }
            (true, c) => {
                if c == '\n' {
                    line += 1;
                }
                field.push(c);
            }
            (false, '"') if field.is_empty() && !was_quoted => {
                quoted = true;
                was_quoted = true;
            }
            (false, '"') => return Err(format!("line {line}: a quote inside an unquoted field")),
            (false, ',') => {
                row.push(std::mem::take(&mut field));
                was_quoted = false;
            }
            (false, '\r') if chars.peek() == Some(&'\n') => {}
            (false, '\n') => {
                if !(row.is_empty() && field.is_empty() && !was_quoted) {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                was_quoted = false;
                line += 1;
            }
            (false, c) => field.push(c),
        }
    }
    if quoted {
        return Err(format!("line {line}: unterminated quote"));
    }
    if !(row.is_empty() && field.is_empty() && !was_quoted) {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

fn write(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|r| r.iter().map(|f| if f.contains([',', '"', '\n', '\r']) { format!("\"{}\"", f.replace('"', "\"\"")) } else { f.clone() }).collect::<Vec<_>>().join(",") + "\n")
        .collect()
}

impl<'a> Interp<'a> {
    pub(super) fn csv(&self, name: &str, args: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name} needs text or a list of rows"));
        match (name, args.first()) {
            ("std_csv_parse", Some(Value::Str(t))) => Ok(match parse(t) {
                Ok(rows) => Value::OkV(Box::new(Value::list(rows.into_iter().map(|r| Value::list(r.into_iter().map(Value::Str).collect())).collect()))),
                Err(e) => Value::ErrV(Box::new(Value::Str(e))),
            }),
            ("std_csv_write", Some(Value::List(rows))) => {
                let rows = rows
                    .iter()
                    .map(|r| match r {
                        Value::List(fs) => fs.iter().map(|f| if let Value::Str(s) = f { Ok(s.clone()) } else { Err(bad()) }).collect::<Result<Vec<_>, _>>(),
                        _ => Err(bad()),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Value::Str(write(&rows)))
            }
            _ => Err(bad()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(t: &str) -> Vec<Vec<&'static str>> {
        parse(t).unwrap().into_iter().map(|r| r.into_iter().map(|f| &*Box::leak(f.into_boxed_str())).collect()).collect()
    }

    #[test]
    fn rfc4180_shapes() {
        assert_eq!(p("a,b\n1,2\n"), vec![vec!["a", "b"], vec!["1", "2"]]);
        assert_eq!(p("a,b\r\n1,2"), vec![vec!["a", "b"], vec!["1", "2"]]);
        assert_eq!(p("\"x,y\",\"say \"\"hi\"\"\"\n"), vec![vec!["x,y", "say \"hi\""]]);
        assert_eq!(p("\"two\nlines\",z\n"), vec![vec!["two\nlines", "z"]]);
        assert_eq!(p("a,,c\n"), vec![vec!["a", "", "c"]]);
        assert_eq!(p("a,\n"), vec![vec!["a", ""]]);
        assert_eq!(p("\"\"\n"), vec![vec![""]]);
        assert_eq!(p("a\n\n\nb\n"), vec![vec!["a"], vec!["b"]]);
        assert!(p("").is_empty());
    }

    #[test]
    fn errors_and_round_trip() {
        assert!(parse("\"open").is_err());
        assert!(parse("\"a\"b\n").is_err());
        assert!(parse("a\"b\n").is_err());
        let rows = vec![vec!["a,b".to_string(), "q\"r".to_string(), "".to_string()], vec!["x\ny".to_string()]];
        assert_eq!(parse(&write(&rows)).unwrap(), rows);
    }
}
