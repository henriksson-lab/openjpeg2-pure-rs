#!/usr/bin/env python3
"""Delta-minimize a reproducer while it keeps panicking at the same location.
Uses the regress test binary (no libFuzzer; the catcher swallows panics, so
-minimize_crash cannot be used).
Usage: fuzz/minimize.py <target> <input> <out> [expect-substring]
  expect-substring defaults to the original 'file:line' of the panic."""
import os, re, subprocess, sys, glob, tempfile

target, src, out = sys.argv[1:4]
here = os.path.dirname(os.path.abspath(__file__))
bins = [b for b in glob.glob(f"{here}/regress/target/debug/deps/repro-*") if not b.endswith(".d")]
BIN = max(bins, key=os.path.getmtime)
tmp = tempfile.mkdtemp()
path = os.path.join(tmp, f"{target}-min.bin")

def loc(data):
    open(path, "wb").write(data)
    try:
        r = subprocess.run([BIN, "replay_one", "--exact", "--nocapture"], env={**os.environ, "REPRO_ONE": path},
                           capture_output=True, text=True, timeout=60)
    except subprocess.TimeoutExpired:
        return "TIMEOUT"
    m = re.search(r"panicked at (\S+):(\d+):\d+:\n(.*)", r.stderr)
    return f"{m.group(1)}:{m.group(2)} {m.group(3)}" if m else ("rc=%d" % r.returncode if r.returncode else None)

data = open(src, "rb").read()
first = loc(data)
want = sys.argv[4] if len(sys.argv) > 4 else (first.split(" ")[0] if first else None)
assert first and want in first, f"input does not reproduce: {first}"
print("target:", first)
ok = lambda d: (l := loc(d)) is not None and want in l
n = 2
while len(data) >= 2:
    chunk = max(1, len(data) // n)
    progress = False
    for i in range(0, len(data), chunk):
        cand = data[:i] + data[i + chunk:]
        if cand and ok(cand):
            data = cand; progress = True; break
    if not progress:
        if chunk == 1: break
        n = min(len(data), n * 2)
# zero bytes where possible (smaller-valued inputs are easier to read)
for i in range(len(data)):
    if data[i] != 0:
        cand = data[:i] + b"\0" + data[i + 1:]
        if ok(cand): data = cand
open(out, "wb").write(data)
print(f"{len(data)} bytes -> {out}: {loc(data)}")
