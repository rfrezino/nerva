//! `HttpClientOps` host primitives (RFC-050): one HTTP or HTTPS request. Shortcut: the system trust roots of `ureq` only, no `NERVA_CA_BUNDLE`, no proxy settings; add them when a service needs a private CA.
use super::*;
use std::io::Read;
use std::time::Duration;

fn send(method: &str, url: &str, content_type: &str, body: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build();
    let req = agent.request(method, url);
    let res = if method == "POST" { req.set("Content-Type", content_type).send_string(body) } else { req.call() };
    match res {
        Ok(r) => {
            let mut out = String::new();
            // Capped at 4 MiB so a hostile server cannot fill memory.
            r.into_reader().take(4 << 20).read_to_string(&mut out).map_err(|e| format!("{url}: {e}"))?;
            Ok(out)
        }
        Err(ureq::Error::Status(code, r)) => {
            let mut out = String::new();
            let _ = r.into_reader().take(4096).read_to_string(&mut out);
            Err(format!("{code}: {out}"))
        }
        Err(e) => Err(format!("{url}: {e}")),
    }
}

impl<'a> Interp<'a> {
    pub(super) fn webclient(&self, name: &str, a: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name}: needs text arguments (url, and for post a content type and a body)"));
        let texts = a.iter().map(|v| if let Value::Str(s) = v { Ok(s.as_str()) } else { Err(bad()) }).collect::<Result<Vec<_>, _>>()?;
        let url = *texts.first().ok_or_else(bad)?;
        let res = match (&self.caps.webclient, self.caps.host) {
            (Some(m), _) => m.get(url).cloned().ok_or_else(|| format!("{url}: no answer is set for this url")),
            (None, true) if name == "std_http_post" => send("POST", url, texts.get(1).ok_or_else(bad)?, texts.get(2).ok_or_else(bad)?),
            (None, true) => send("GET", url, "", ""),
            _ => return Err(Ctl::Fail(ErrorKind::Capability, "HttpClient is not available".into())),
        };
        Ok(match res {
            Ok(s) => Value::OkV(Box::new(Value::Str(s))),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        })
    }
}
