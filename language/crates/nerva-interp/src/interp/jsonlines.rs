//! Newline-delimited JSON (RFC-043 `JsonLines`): strict parsing per line, compact output.
use super::json::parse;
use super::*;

fn compact(s: &str) -> Result<String, String> {
    parse(s).map(|j| serde_json::to_string(&j).unwrap_or_default())
}

fn parse_lines(raw: &str) -> Result<Vec<String>, String> {
    raw.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).map(|(i, l)| compact(l).map_err(|e| format!("line {}: {e}", i + 1))).collect()
}

impl<'a> Interp<'a> {
    pub(super) fn jsonlines(&self, name: &str, a: &[Value]) -> R {
        let r: Result<Value, String> = (|| {
            Ok(match (name, a) {
                ("std_jsonl_parse", [Value::Str(raw)]) => Value::list(parse_lines(raw)?.into_iter().map(Value::Str).collect()),
                ("std_jsonl_to_array", [Value::Str(raw)]) => Value::Str(format!("[{}]", parse_lines(raw)?.join(","))),
                ("std_jsonl_write", [Value::List(items)]) => {
                    let mut out = String::new();
                    for (i, v) in items.iter().enumerate() {
                        let Value::Str(s) = v else { return Err(format!("item {}: not text", i + 1)) };
                        out.push_str(&compact(s).map_err(|e| format!("item {}: {e}", i + 1))?);
                        out.push('\n');
                    }
                    Value::Str(out)
                }
                ("std_jsonl_from_array", [Value::Str(arr)]) => match parse(arr).map_err(|e| format!("not JSON: {e}"))? {
                    serde_json::Value::Array(xs) => Value::Str(xs.iter().map(|x| serde_json::to_string(x).unwrap_or_default() + "\n").collect()),
                    other => return Err(format!("expected a JSON array, found {}", super::json::kind(&other))),
                },
                _ => return Err(format!("{name} needs text")),
            })
        })();
        Ok(match r {
            Ok(v) => Value::OkV(Box::new(v)),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_parse_strictly_with_numbers() {
        assert_eq!(parse_lines("{\"b\":1,\"a\":2}\n\n[1, 2]\r\n").unwrap(), ["{\"a\":2,\"b\":1}", "[1,2]"]);
        assert!(parse_lines("{\"a\":1}\n{oops}\n").unwrap_err().starts_with("line 2:"));
        assert!(parse_lines("{\"a\":1,\"a\":2}").is_err()); // duplicate key
        assert_eq!(parse_lines("").unwrap(), Vec::<String>::new());
    }
}
