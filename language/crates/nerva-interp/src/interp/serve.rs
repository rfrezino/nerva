use super::*;

fn rt(r: Result<Value, RtError>) -> R {
    r.map_err(Ctl::from)
}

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

    pub(super) fn tcp_serve(&mut self, port: i64, handler: &str, limit: i64) -> R {
        self.line_handler_check(handler)?;
        rt(nerva_runtime::net::tcp_serve(port, limit, &mut |args| self.call(handler, args).map_err(RtError::from)))
    }

    pub(super) fn serve(&mut self, port: i64, handler: &str, limit: i64) -> R {
        let arity = self.handler_arity(handler)?;
        rt(nerva_runtime::net::http_serve(port, arity, limit, &mut |args| self.call(handler, args).map_err(RtError::from)))
    }
}
