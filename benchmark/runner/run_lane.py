#!/usr/bin/env python3
"""Run one benchmark lane: build phase, then change phase (same session), scoring each with the hidden suite.
usage: run_lane.py <go|python|nerva> <run-number> [--model M] [--max-turns N] [--budget-usd X] [--timeout-min N] [--dry-run]
Last stdout line: path of results/<lane>-<run>.json. Metrics come from the claude CLI, never from the agent."""
import argparse, json, os, re, shutil, signal, socket, subprocess, sys, tempfile, time

BENCH = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO = os.path.dirname(BENCH)
CYCLE = re.compile(r"\b(go (test|vet|build)|pytest|python3? -m (pytest|unittest)|nerva (check|test|run|build))\b")

LANE_NOTE = {
    "go": "Use Go (standard library only).",
    "python": "Use Python 3 (standard library only).",
    "nerva": ("Use Nerva, a new programming language you do not know. The `nerva` CLI is installed; use `nerva check` and `nerva test` as you work. Do not read the repository's docs/ folder."),
}
HARNESS = ("\n\nAlso create an executable `./run.sh` in the project root that starts the server (building first if needed) "
           "on the port in $PORT and keeps running in the foreground. Work only inside the current directory.")

def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0)); return s.getsockname()[1]

def toolchain_ok(lane):
    return shutil.which({"go": "go", "python": "python3", "nerva": "nerva"}[lane]) is not None

def claude(prompt, a, cwd, session, raw_path):
    if a.lane == "nerva":
        prompt = "FIRST, before reading anything else or writing any code, run `nerva docs` and read all of its output: it is the language reference for the installed version (deeper pages: `nerva docs --list`, then `nerva docs <topic>`). Then " + prompt[0].lower() + prompt[1:]
    cmd = ["claude", "-p", prompt, "--model", a.model, "--output-format", "stream-json", "--verbose",
           "--max-turns", str(a.max_turns), "--max-budget-usd", str(a.budget_usd),
           "--setting-sources", "project", "--disable-slash-commands", "--strict-mcp-config",
           "--permission-mode", "bypassPermissions"]  # allow everything (user's choice); --dangerously-skip-permissions was ignored by this CLI
    if session: cmd += ["--resume", session]
    env = dict(os.environ, CLAUDE_CODE_DISABLE_AUTO_MEMORY="1", ASDF_GOLANG_VERSION=os.environ.get("ASDF_GOLANG_VERSION", "1.27.3"))
    out, timed_out = "", False
    p = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True)
    try:
        out, _ = p.communicate(timeout=a.timeout_min * 60)
    except subprocess.TimeoutExpired:
        timed_out = True; os.killpg(p.pid, signal.SIGKILL); out, _ = p.communicate()
    open(raw_path, "w").write(out)
    res, sid, tools, cycles = {}, session, 0, 0
    for line in out.splitlines():
        try: d = json.loads(line)
        except ValueError: continue
        if d.get("type") == "system" and d.get("subtype") == "init": sid = d.get("session_id", sid)
        elif d.get("type") == "assistant":
            for b in d["message"]["content"]:
                if b.get("type") == "tool_use":
                    tools += 1
                    if b["name"] == "Bash" and CYCLE.search(b["input"].get("command", "")): cycles += 1
        elif d.get("type") == "result": res = d
    u = res.get("usage", {})
    return sid, {"timedOut": timed_out, "isError": res.get("is_error", True), "durationMs": res.get("duration_ms"),
                 "apiMs": res.get("duration_api_ms"), "costUsd": res.get("total_cost_usd"), "turns": res.get("num_turns"),
                 "inputTokens": u.get("input_tokens"), "outputTokens": u.get("output_tokens"),
                 "cacheReadTokens": u.get("cache_read_input_tokens"), "cacheWriteTokens": u.get("cache_creation_input_tokens"),
                 "toolCalls": tools, "checkTestCycles": cycles, "finalText": (res.get("result") or "")[:500]}

def score(phase, workdir):
    port = free_port(); run_sh = os.path.join(workdir, "run.sh")
    if not os.access(run_sh, os.X_OK): return {"total": 0, "passed": 0, "error": "no executable run.sh", "failures": []}
    srv = subprocess.Popen([run_sh], cwd=workdir, env=dict(os.environ, PORT=str(port)), start_new_session=True,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(120):  # up to 60 s for a build step
            try: socket.create_connection(("127.0.0.1", port), 0.5).close(); break
            except OSError: time.sleep(0.5)
        else: return {"total": 0, "passed": 0, "error": "server never listened", "failures": []}
        r = subprocess.run([sys.executable, os.path.join(BENCH, "acceptance", "run.py"), "--phase", phase, "--base", f"http://127.0.0.1:{port}"],
                           capture_output=True, text=True, timeout=120)
        return json.loads(r.stdout.strip().splitlines()[-1])
    except Exception as e:
        return {"total": 0, "passed": 0, "error": f"scoring crashed: {e}", "failures": []}
    finally:
        try: os.killpg(srv.pid, signal.SIGKILL)
        except PermissionError: srv.kill()  # macOS can refuse killpg for an exec'd binary

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("lane", choices=["go", "python", "nerva"]); ap.add_argument("run", type=int)
    ap.add_argument("--model", default=os.environ.get("BENCH_MODEL", "claude-sonnet-5-5"))
    ap.add_argument("--max-turns", type=int, default=60); ap.add_argument("--budget-usd", type=float, default=10)
    ap.add_argument("--timeout-min", type=int, default=30); ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    os.makedirs(os.path.join(BENCH, "results"), exist_ok=True)
    base = os.path.join(BENCH, "results", f"{a.lane}-{a.run}")
    result = {"lane": a.lane, "run": a.run, "model": a.model, "dryRun": a.dry_run, "ok": False}
    problems = [m for m, c in [("toolchain missing", toolchain_ok(a.lane)), ("claude missing", shutil.which("claude")),
                               ("spec missing", os.path.exists(os.path.join(BENCH, "spec", "PROJECT.md")))] if not c]
    if problems or a.dry_run:
        result.update(ok=not problems, error="; ".join(problems))
    else:
        work = tempfile.mkdtemp(prefix=f"bench-{a.lane}-{a.run}-"); result["workdir"] = work
        spec = lambda n: open(os.path.join(BENCH, "spec", n)).read()
        sid, build = claude(spec("PROJECT.md") + "\n\n" + LANE_NOTE[a.lane] + HARNESS, a, work, None, base + ".build.jsonl")
        build["acceptance"] = score("build", work)
        sid, change = claude(spec("CHANGE.md"), a, work, sid, base + ".change.jsonl")
        change["acceptance"] = score("change", work)
        result["phases"] = {"build": build, "change": change}
        rate = lambda p: (p["acceptance"]["passed"] / p["acceptance"]["total"]) if p["acceptance"].get("total") else 0.0
        S = lambda k: sum((p.get(k) or 0) for p in (build, change))
        result.update(ok=not (build["isError"] and change["isError"]), buildPassRate=rate(build), changePassRate=rate(change),
                      durationMs=S("durationMs"), costUsd=S("costUsd"), inputTokens=S("inputTokens"), outputTokens=S("outputTokens"))
    json.dump(result, open(base + ".json", "w"), indent=1)
    print(base + ".json")

if __name__ == "__main__":
    main()
