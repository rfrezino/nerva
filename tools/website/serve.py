#!/usr/bin/env python3
"""Serves public-website/ with live reload. `make site` runs it.

Rebuilds index.html when gen.py, page.html or a doc under docs/rfcs or docs/adr changes, and reloads
open browser tabs when any file under public-website/ changes. Development only: the reload script is
injected into responses, never written to index.html.
"""
import http.server, os, subprocess, sys, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
SITE = os.path.join(ROOT, "public-website")
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
SOURCES = [HERE, os.path.join(ROOT, "docs", "rfcs"), os.path.join(ROOT, "docs", "adr")]
SNIPPET = b"<script>(function(){var v;setInterval(function(){fetch('/__version').then(function(r){return r.text()}).then(function(t){if(v&&v!==t)location.reload();v=t}).catch(function(){})},600)})()</script>"


def stamp(dirs, skip=()):
    out = 0.0
    for d in dirs:
        for base, _dirs, files in os.walk(d):
            for f in files:
                if f.endswith((".pyc", ".swp")) or f in skip:
                    continue
                out = max(out, os.path.getmtime(os.path.join(base, f)))
    return out


def rebuild_loop():
    last = stamp(SOURCES, skip=("serve.py",))
    while True:
        time.sleep(0.5)
        now = stamp(SOURCES, skip=("serve.py",))
        if now != last:
            last = now
            r = subprocess.run([sys.executable, os.path.join(HERE, "gen.py")], capture_output=True, text=True)
            print("rebuilt" if r.returncode == 0 else "build failed:\n" + r.stderr + r.stdout, flush=True)


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *a, **kw):
        super().__init__(*a, directory=SITE, **kw)

    def log_message(self, *a):
        pass

    def do_GET(self):
        if self.path == "/__version":
            body = str(stamp([SITE])).encode()
            self.send_response(200); self.send_header("Content-Type", "text/plain")
            self.send_header("Content-Length", str(len(body))); self.send_header("Cache-Control", "no-store"); self.end_headers()
            self.wfile.write(body)
            return
        if self.path.split("?")[0] in ("/", "/index.html"):
            with open(os.path.join(SITE, "index.html"), "rb") as f:
                body = f.read().replace(b"</body>", SNIPPET + b"</body>")
            self.send_response(200); self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body))); self.send_header("Cache-Control", "no-store"); self.end_headers()
            self.wfile.write(body)
            return
        super().do_GET()


if __name__ == "__main__":
    subprocess.run([sys.executable, os.path.join(HERE, "gen.py")], check=False)
    threading.Thread(target=rebuild_loop, daemon=True).start()
    print(f"http://127.0.0.1:{PORT}/  (reloads on change; Ctrl+C stops)", flush=True)
    http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
