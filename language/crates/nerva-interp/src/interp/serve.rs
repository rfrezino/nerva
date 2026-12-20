use super::*;

impl<'a> Interp<'a> {
    /// Serves HTTP on 127.0.0.1 one request at a time, calling `handler(method, path, body)` or, when the handler
    /// declares a fourth parameter, `handler(method, path, body, auth)` with the `Authorization` header value
    /// (empty when absent), or with a fifth, `handler(method, path, body, auth, query)` with the raw query string
    /// without the `?` (empty when absent, still percent-encoded). `path` never contains the query. It returns an `HttpResponse`. Shortcut: sequential, no keep-alive, no TLS, only the
    /// Authorization header is passed on, bodies up to 4 MiB; binary responses go through the `@bytes` body (see
    /// `http_bytes` in the prelude); upgrade with the concurrency work (RFC-012) when a
    /// handler must not block the next request. `limit` 0 means forever.
    pub(super) fn handler_arity(&self, handler: &str) -> Result<usize, Ctl> {
        self.arity(handler).filter(|n| matches!(n, 3..=5)).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("http_serve handler `{handler}` must exist and take 3 (method, path, body), 4 (plus auth) or 5 (plus query) parameters")))
    }

    pub(super) fn line_handler_check(&self, handler: &str) -> Result<(), Ctl> {
        self.arity(handler).filter(|n| *n == 1).map(|_| ()).ok_or_else(|| Ctl::Fail(ErrorKind::Internal, format!("tcp_serve handler `{handler}` must exist and take 1 parameter (line: text)")))
    }

    /// Serves lines on 127.0.0.1 (or NET_BIND) one connection at a time: each line goes to `handler(line)` and the
    /// returned text plus a newline is written back. Shortcut: sequential, no TLS, no idle timeout beyond 30 s; upgrade
    /// with the concurrency work (RFC-012). `limit` is the number of connections served, 0 means forever.
    pub(super) fn tcp_serve(&mut self, port: i64, handler: &str, limit: i64) -> R {
        use std::io::{BufRead, Write};
        self.line_handler_check(handler)?;
        let bind = std::env::var("NET_BIND").unwrap_or_else(|_| "127.0.0.1".into());
        let listener = std::net::TcpListener::bind((bind.as_str(), port as u16)).map_err(|e| Ctl::Fail(ErrorKind::Io, format!("cannot listen on {bind}:{port}: {e}")))?;
        eprintln!("listening on tcp://{bind}:{port}");
        let mut served = 0;
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(30)));
            let Ok(reader) = stream.try_clone() else { continue };
            for line in std::io::BufReader::new(reader).lines() {
                let Ok(line) = line else { break };
                let line = line.strip_suffix('\r').unwrap_or(&line).to_string();
                match self.call(handler, vec![Value::Str(line)]) {
                    Ok(Value::Str(out)) => {
                        if stream.write_all(format!("{out}\n").as_bytes()).is_err() {
                            break;
                        }
                    }
                    Ok(_) | Err(Ctl::Ret(_) | Ctl::Continue | Ctl::Break | Ctl::Tail(..)) => {
                        eprintln!("handler must return text");
                        break;
                    }
                    Err(Ctl::Fail(_, m)) => {
                        eprintln!("handler failed: {m}");
                        break;
                    }
                }
            }
            served += 1;
            if limit > 0 && served >= limit {
                break;
            }
        }
        Ok(Value::Unit)
    }

    pub(super) fn serve(&mut self, port: i64, handler: &str, limit: i64) -> R {
        use std::io::{Read, Write};
        let arity = self.handler_arity(handler)?;
        // 127.0.0.1 unless HTTP_BIND says otherwise (a container sets 0.0.0.0 and publishes the port itself)
        let bind = std::env::var("HTTP_BIND").unwrap_or_else(|_| "127.0.0.1".into());
        let listener = std::net::TcpListener::bind((bind.as_str(), port as u16)).map_err(|e| Ctl::Fail(ErrorKind::Io, format!("cannot listen on {bind}:{port}: {e}")))?;
        eprintln!("listening on http://{bind}:{port}");
        let mut served = 0;
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
            let mut buf = vec![];
            let (mut head_end, mut want) = (None, 0usize);
            let mut chunk = [0u8; 4096];
            while buf.len() < MAX_BODY {
                let Ok(n) = stream.read(&mut chunk) else { break };
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if head_end.is_none() {
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
                        want = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                        head_end = Some(i + 4);
                    }
                }
                if head_end.is_some_and(|h| buf.len() >= h + want) {
                    break;
                }
            }
            let Some(h) = head_end else { continue };
            let head = String::from_utf8_lossy(&buf[..h]).to_string();
            let (method, path, auth, query) = parse_head(&head);
            let body = String::from_utf8_lossy(&buf[h..(h + want).min(buf.len())]).to_string();
            // access log on stderr: method, path, status, time; never the body or the Authorization header
            let (started, what) = (std::time::Instant::now(), format!("{method} {path}"));
            let mut args = vec![Value::Str(method), Value::Str(path), Value::Str(body)];
            if arity >= 4 {
                args.push(Value::Str(auth));
            }
            if arity == 5 {
                args.push(Value::Str(query));
            }
            let (status, ctype, disp, out) = match self.call(handler, args) {
                Ok(Value::Rec(_, f)) => match (f.iter().find(|(k, _)| k == "status"), f.iter().find(|(k, _)| k == "body")) {
                    (Some((_, Value::Int(s))), Some((_, Value::Str(b)))) => match b.strip_prefix("@bytes\n") {
                        None => (*s, "application/json".to_string(), String::new(), b.clone().into_bytes()),
                        Some(rest) => match parse_bytes(rest) {
                            Some((c, d, data)) => (*s, c, d, data),
                            None => malformed(),
                        },
                    },
                    _ => malformed(),
                },
                Ok(_) | Err(Ctl::Ret(_) | Ctl::Continue | Ctl::Break | Ctl::Tail(..)) => (500, "application/json".into(), String::new(), b"{\"error\":\"handler must return an HttpResponse\"}".to_vec()),
                Err(Ctl::Fail(_, m)) => {
                    eprintln!("handler failed: {m}");
                    (500, "application/json".into(), String::new(), b"{\"error\":\"internal error\"}".to_vec())
                }
            };
            let resp = render(status, &ctype, &disp, &out);
            let _ = stream.write_all(&resp);
            eprintln!("{what} -> {status} ({} ms)", started.elapsed().as_millis());
            served += 1;
            if limit > 0 && served >= limit {
                break;
            }
        }
        Ok(Value::Unit)
    }
}

/// Largest request the server reads.
const MAX_BODY: usize = 4 << 20;

fn malformed() -> (i64, String, String, Vec<u8>) {
    (500, "application/json".into(), String::new(), b"{\"error\":\"handler returned a malformed response\"}".to_vec())
}

/// Parses the rest of an `@bytes` body: content type, disposition, hex data, one per line. None when a header
/// value could split the response (CR/LF is impossible inside a line, but a missing line or bad hex is not).
fn parse_bytes(rest: &str) -> Option<(String, String, Vec<u8>)> {
    let mut l = rest.splitn(3, '\n');
    let (c, d, h) = (l.next()?, l.next()?, l.next()?);
    if c.contains('\r') || d.contains('\r') || h.contains('\n') {
        return None;
    }
    Some((c.into(), d.into(), hex::decode(h).ok()?))
}

/// One HTTP/1.1 response: status line, Content-Type, optional Content-Disposition, Content-Length, Connection: close, body.
fn render(status: i64, content_type: &str, disposition: &str, body: &[u8]) -> Vec<u8> {
    let mut head = format!("HTTP/1.1 {status} {}\r\n", reason(status));
    if !matches!(status, 204 | 304) {
        head += &format!("Content-Type: {content_type}\r\n");
    }
    if !disposition.is_empty() {
        head += &format!("Content-Disposition: {disposition}\r\n");
    }
    head += &format!("Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let mut out = head.into_bytes();
    out.extend_from_slice(body);
    out
}

/// Splits a request head into (method, path without query, Authorization value, raw query without `?`); the last two are empty when absent.
fn parse_head(head: &str) -> (String, String, String, String) {
    let mut lines = head.lines();
    let mut parts = lines.next().unwrap_or("").split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let auth = lines.find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("authorization")).map(|(_, v)| v.trim().to_string())).unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    (method.into(), path.into(), auth, query.into())
}

fn reason(status: i64) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        422 => "Unprocessable Entity",
        _ => "Internal Server Error",
    }
}

#[cfg(test)]
mod http_tests {
    use super::*;

    #[test]
    fn head_gives_method_path_auth_and_query() {
        let (m, p, a, q) = parse_head("POST /api/v1/x?q=1&r=a%20b HTTP/1.1\r\nHost: h\r\nAUTHORIZATION:  Bearer AbC \r\n\r\n");
        assert_eq!((m.as_str(), p.as_str(), a.as_str(), q.as_str()), ("POST", "/api/v1/x", "Bearer AbC", "q=1&r=a%20b"));
        let bare = parse_head("GET / HTTP/1.1\r\n\r\n");
        assert_eq!((bare.2.as_str(), bare.3.as_str()), ("", ""));
    }

    #[test]
    fn reasons_cover_the_registry_statuses() {
        for (s, r) in [(401, "Unauthorized"), (403, "Forbidden"), (409, "Conflict"), (422, "Unprocessable Entity"), (500, "Internal Server Error")] {
            assert_eq!(reason(s), r);
        }
    }

    #[test]
    fn no_content_type_for_204_and_304() {
        let h = |s| String::from_utf8(render(s, "application/json", "", b"")).unwrap();
        assert!(h(200).contains("Content-Type: application/json\r\n"));
        assert!(!h(204).contains("Content-Type") && h(204).starts_with("HTTP/1.1 204 No Content\r\n"));
        assert!(!h(304).contains("Content-Type") && h(304).starts_with("HTTP/1.1 304 Not Modified\r\n"));
    }

    #[test]
    fn render_keeps_raw_bytes_and_counts_them() {
        let r = render(200, "application/gzip", "attachment; filename=\"a.nrvpkg\"", &[0, 0xff, 0x1f, 0x8b]);
        let at = r.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        assert_eq!(&r[at..], &[0, 0xff, 0x1f, 0x8b]);
        let head = String::from_utf8(r[..at].to_vec()).unwrap();
        assert!(head.contains("Content-Length: 4\r\n") && head.contains("Content-Disposition: attachment; filename=\"a.nrvpkg\"\r\n"));
        let plain = String::from_utf8(render(200, "application/json", "", b"{}")).unwrap();
        assert!(!plain.contains("Content-Disposition"));
    }

    #[test]
    fn bytes_body_round_trips_and_rejects_bad_input() {
        assert_eq!(parse_bytes("application/gzip\nattachment\n1f8b00ff"), Some(("application/gzip".into(), "attachment".into(), vec![0x1f, 0x8b, 0, 0xff])));
        assert_eq!(parse_bytes("a/b\n\n").map(|x| x.2), Some(vec![]));
        assert!(parse_bytes("a/b\n\nzz").is_none());
        assert!(parse_bytes("a/b\r\nX: y\n1f").is_none());
        assert!(parse_bytes("a/b\nd\r\n1f").is_none());
        assert!(parse_bytes("a/b").is_none());
    }
}
