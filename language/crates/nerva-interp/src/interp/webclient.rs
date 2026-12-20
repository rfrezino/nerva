//! `HttpClientOps` host primitives (RFC-050): one HTTP or HTTPS request. Shortcut: the system trust roots of `ureq` only, no `NERVA_CA_BUNDLE`, no proxy settings; add them when a service needs a private CA.
use super::*;
use std::io::Read;
use std::time::Duration;

fn send(method: &str, url: &str, content_type: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build();
    let req = agent.request(method, url);
    let res = if method == "POST" { req.set("Content-Type", content_type).send_bytes(body) } else { req.call() };
    match res {
        Ok(r) => {
            let mut out = Vec::new();
            // Capped at 4 MiB so a hostile server cannot fill memory.
            r.into_reader().take(4 << 20).read_to_end(&mut out).map_err(|e| format!("{url}: {e}"))?;
            Ok(out)
        }
        Err(ureq::Error::Status(code, r)) => {
            let mut out = Vec::new();
            let _ = r.into_reader().take(4096).read_to_end(&mut out);
            Err(format!("{code}: {}", String::from_utf8_lossy(&out)))
        }
        Err(e) => Err(format!("{url}: {e}")),
    }
}

impl<'a> Interp<'a> {
    pub(super) fn webclient(&self, name: &str, a: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name}: needs a url, and for post a content type and a body"));
        let as_bytes = name.ends_with("_bytes");
        let text = |i: usize| match a.get(i) { Some(Value::Str(s)) => Ok(s.as_str()), _ => Err(bad()) };
        let url = text(0)?;
        let body = |i: usize| match a.get(i) {
            Some(Value::Str(s)) if !as_bytes => Ok(s.as_bytes().to_vec()),
            Some(Value::Bytes(b)) if as_bytes => Ok(b.to_vec()),
            _ => Err(bad()),
        };
        let res = match (&self.caps.webclient, self.caps.host) {
            (Some(m), _) => m.get(url).map(|s| s.as_bytes().to_vec()).ok_or_else(|| format!("{url}: no answer is set for this url")),
            (None, true) if name.starts_with("std_http_post") => send("POST", url, text(1)?, &body(2)?),
            (None, true) => send("GET", url, "", &[]),
            _ => return Err(Ctl::Fail(ErrorKind::Capability, "HttpClient is not available".into())),
        };
        Ok(match res.and_then(|b| if as_bytes { Ok(Value::Bytes(Arc::new(b))) } else { String::from_utf8(b).map(|s| Value::Str(s)).map_err(|_| format!("{url}: stream did not contain valid UTF-8")) }) {
            Ok(v) => Value::OkV(Box::new(v)),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        })
    }
}
