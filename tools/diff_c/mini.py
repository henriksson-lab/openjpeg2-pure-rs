#!/usr/bin/env python3
"""Greedy spec minimizer (drops lines while the predicate holds). usage: mini.py spec samples kind
kind: encfail (C ok, R err) | encbytes (both ok, bytes differ) | cfail (C err/crash, R ok)
      | rselfdec (R encodes, R cannot decode its own output)"""
import sys, subprocess, os, struct
D = os.environ["DIFF_BIN"]  # set by tools/diff_c.sh
spec = open(sys.argv[1]).read().split("\n"); spec = [l for l in spec if l]
samples = open(sys.argv[2], "rb").read(); kind = sys.argv[3]
T = f"{D}/mini_tmp"; os.makedirs(T, exist_ok=True)
def run(c):
    p = subprocess.run(c, capture_output=True, timeout=120); return p.returncode
def test(sp):
    open(f"{T}/s.txt", "w").write("\n".join(sp) + "\n")
    for f in ("c.j2k", "r.j2k"):
        if os.path.exists(f"{T}/{f}"): os.remove(f"{T}/{f}")
    c = run([f"{D}/cenc", f"{T}/s.txt", sys.argv[2], f"{T}/c.j2k"])
    r = run([f"{D}/rdump.bin", "enc", f"{T}/s.txt", sys.argv[2], f"{T}/r.j2k"])
    if kind == "encfail": return c == 0 and r != 0
    if kind == "cfail": return c != 0 and r == 0
    if kind == "rselfdec":
        if r != 0: return False
        return run([f"{D}/rdump.bin", f"{T}/r.j2k", f"{T}/x.dump", "0", "0", "-", "-", "0"]) != 0
    if kind == "encbytes":
        return c == 0 and r == 0 and open(f"{T}/c.j2k", "rb").read() != open(f"{T}/r.j2k", "rb").read()
assert test(spec), "predicate does not hold initially"
changed = True
while changed:
    changed = False
    for i in range(len(spec)):
        if i >= len(spec): break
        k = spec[i].split()[0]
        if k in ("image", "comp"): continue
        cand = spec[:i] + spec[i + 1:]
        # keep prcw/prch pairs
        if k in ("prcw", "prch"):
            cand = [l for l in spec if not l.startswith(("prcw", "prch"))]
        if test(cand): spec = cand; changed = True; break
print("\n".join(spec))
