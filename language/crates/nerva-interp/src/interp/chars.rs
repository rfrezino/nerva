//! Character classes (RFC-043 `CharOps`): true only when the text is exactly one character of the class (Unicode aware).
use super::*;

impl<'a> Interp<'a> {
    pub(super) fn chars_op(&self, name: &str, a: &[Value]) -> R {
        let Some(Value::Str(t)) = a.first() else { return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))) };
        let mut it = t.chars();
        let c = match (it.next(), it.next()) {
            (Some(c), None) => Some(c),
            _ => None,
        };
        Ok(match name {
            "std_digit_value" => c.and_then(|c| c.to_digit(10)).map_or(Value::NoneV, |d| Value::SomeV(Box::new(Value::Int(i64::from(d))))),
            _ => Value::Bool(c.is_some_and(|c| match name {
                "std_is_digit" => c.is_ascii_digit(),
                "std_is_alpha" => c.is_alphabetic(),
                "std_is_alphanumeric" => c.is_alphanumeric(),
                "std_is_upper" => c.is_uppercase(),
                "std_is_lower" => c.is_lowercase(),
                "std_is_space" => c.is_whitespace(),
                _ => c.is_ascii_punctuation(),
            })),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rust_classes_are_what_we_document() {
        assert!('é'.is_alphabetic() && 'é'.is_lowercase() && 'É'.is_uppercase());
        assert!(!'٣'.is_ascii_digit() && '٣'.is_alphanumeric()); // an Arabic-Indic digit is not a Nerva digit
        assert!('\u{a0}'.is_whitespace());
    }
}
