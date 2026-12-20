//! `HttpClientOps` host primitives (RFC-050): one HTTP or HTTPS request. Shortcut: the system trust roots of `ureq` only, no `NERVA_CA_BUNDLE`, no proxy settings; add them when a service needs a private CA.
use super::*;

impl<'a> Interp<'a> {
    pub(super) fn webclient(&self, name: &str, a: &[Value]) -> R {
        match (&self.caps.webclient, self.caps.host) {
            (Some(m), _) => {
                let as_bytes = name.ends_with("_bytes");
                let Some(Value::Str(url)) = a.first() else { return Err(Ctl::Fail(ErrorKind::Internal, format!("{name}: needs a url, and for post a content type and a body"))) };
                Ok(match m.get(url.as_str()).map(|s| s.as_bytes().to_vec()).ok_or_else(|| format!("{url}: no answer is set for this url")).and_then(|b| if as_bytes { Ok(Value::Bytes(Arc::new(b))) } else { String::from_utf8(b).map(Value::Str).map_err(|_| format!("{url}: stream did not contain valid UTF-8")) }) {
                    Ok(v) => Value::OkV(Box::new(v)),
                    Err(e) => Value::ErrV(Box::new(Value::Str(e))),
                })
            }
            (None, true) => nerva_runtime::host::webclient(name, a).map_err(Ctl::from),
            _ => Err(Ctl::Fail(ErrorKind::Capability, "HttpClient is not available".into())),
        }
    }
}
