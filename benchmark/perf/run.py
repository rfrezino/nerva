#!/usr/bin/env python3
"""Quick performance benchmark: each folder here is a program; time `nerva run` and the built binary.

Also times `nerva build --transpile` (generated Rust, the native path; needs cargo) and its compile time, and the same program in Python and Rust (other/, rustc -O) as a reference; each prints the same answer.

Usage: python3 benchmark/perf/run.py [runs=5]   (NERVA=<path> picks the toolchain, default target/release/nerva)
Prints the best of N wall times in ms. Output is checked against a known answer, so a fast wrong result fails.
"""
import os, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
NERVA = os.environ.get("NERVA") or os.path.join(HERE, "../../target/release/nerva")
RUNS = int(sys.argv[1]) if len(sys.argv) > 1 else 5
EXPECT = {  # computed here, not copied from a Nerva run
    "fib": str((lambda f: f(f, 27))(lambda f, n: n if n < 2 else f(f, n - 1) + f(f, n - 2))),
    "lists": str(sum(n * n for n in range(200000) if (n * n) % 2 == 0)),
    "text": str(len("".join(f"{n}," for n in range(20000)))),
    "records": f"{sum(range(200000))} {-sum(range(200000))}",
}

def best(cmd):
    times, out = [], ""
    for _ in range(RUNS):
        t = time.perf_counter()
        out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout.strip()
        times.append((time.perf_counter() - t) * 1000)
    return min(times), out

print(f"{'program':<10}{'run ms':>9}{'binary ms':>11}{'transp ms':>11}{'python ms':>11}{'rust ms':>9}{'compile s':>11}")
with tempfile.TemporaryDirectory() as tmp:
    for name, want in EXPECT.items():
        exe = os.path.join(tmp, name)
        subprocess.run([NERVA, "build", os.path.join(HERE, name), f"--out={exe}"], check=True, capture_output=True)
        row = []
        for cmd in ([NERVA, "run", os.path.join(HERE, name)], [exe]):
            ms, out = best(cmd)
            assert out == want, f"{name}: {cmd[0]} printed {out!r}, expected {want!r}"
            row.append(ms)
        tx = os.path.join(tmp, name + "_tx")
        t = time.perf_counter()
        subprocess.run([NERVA, "build", os.path.join(HERE, name), "--transpile", f"--out={tx}"], check=True, capture_output=True)
        compile_s = time.perf_counter() - t
        ms, out = best([tx])
        assert out == want, f"{name}: transpiled binary printed {out!r}, expected {want!r}"
        row.append(ms)
        rs = os.path.join(tmp, name + "_rs")
        subprocess.run(["rustc", "-O", "-o", rs, os.path.join(HERE, "other", name + ".rs")], check=True, capture_output=True)
        for cmd in (["python3", os.path.join(HERE, "other", name + ".py")], [rs]):
            ms, out = best(cmd)
            assert out == want, f"{name}: {cmd[0]} printed {out!r}, expected {want!r}"
            row.append(ms)
        print(f"{name:<10}{row[0]:>9.0f}{row[1]:>11.0f}{row[2]:>11.0f}{row[3]:>11.0f}{row[4]:>9.0f}{compile_s:>11.1f}")
