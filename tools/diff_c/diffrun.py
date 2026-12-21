#!/usr/bin/env python3
"""Randomized differential test: libopenjp2 (C) vs the openjp2 crate. Run via tools/diff_c.sh.

  diffrun.py run OUT SEED SECONDS   random encode (cenc vs rdump enc) + decode (cdump vs rdump)
  diffrun.py conf FILE...           random reduce/region/layers/components decodes of existing files

Each finding is saved as OUT/finding_NNN_<kind>/ with spec.txt, samples.bin, the codestreams and
README.txt (reproduce: cenc spec.txt samples.bin out.j2k; rdump.bin enc spec.txt samples.bin out.j2k;
cdump/rdump.bin FILE OUT reduce layers region comps tile|threads). Kinds: enc_status (one encoder
fails), enc_Ccrash, enc_bytes[_LL_C<lossless?>R<lossless?>], shared_lossy (identical but lossy in a
lossless configuration), dec_status, dec_data, *_crash (Rust panic/timeout).

Known differences (README "Known differences from OpenJPEG") are mostly avoided by the generator
(origins not a multiple of the sub-sampling, tile-parts with LRCP/RLCP, mixed signedness in JP2);
the rest still show up as enc_bytes_LL_C0R1 / enc_Ccrash (C writes a lossy stream or crashes).
"""
import os, sys, random, struct, subprocess, shutil, time, math

D = os.environ["DIFF_BIN"]
CENC, CDUMP, RDUMP = f"{D}/cenc", f"{D}/cdump", f"{D}/rdump.bin"
MODE = sys.argv[1] if len(sys.argv) > 1 else "run"
OUT = sys.argv[2] if MODE == "run" and len(sys.argv) > 2 else f"{D}/runs/conf"
SEED = int(sys.argv[3]) if MODE == "run" and len(sys.argv) > 3 else int(time.time())
DURATION = float(sys.argv[4]) if MODE == "run" and len(sys.argv) > 4 else 600
os.makedirs(OUT, exist_ok=True)
WORK = f"{OUT}/work"; os.makedirs(WORK, exist_ok=True)
stats = {"cases": 0, "enc_both_err": 0, "enc_eq": 0, "dec": 0, "findings": 0}

def run(cmd, timeout=120):
    try:
        p = subprocess.run(cmd, capture_output=True, timeout=timeout)
        return p.returncode, (p.stdout + p.stderr).decode(errors="replace")
    except subprocess.TimeoutExpired:
        return "TIMEOUT", ""

def gen(rng):
    spec = []
    W = rng.choice([rng.randint(1, 8), rng.randint(1, 70), rng.randint(1, 70), rng.randint(30, 200)])
    H = rng.choice([rng.randint(1, 8), rng.randint(1, 70), rng.randint(1, 70), rng.randint(30, 200)])
    if rng.random() < 0.1: W = 1
    if rng.random() < 0.1: H = 1
    X0 = Y0 = 0
    if rng.random() < 0.3:
        X0 = rng.choice([rng.randint(0, 40), rng.randint(0, 1000)]); Y0 = rng.choice([rng.randint(0, 40), rng.randint(0, 1000)])
    NC = rng.choice([1, 1, 1, 2, 3, 3, 3, 4, 5])
    comps = []
    prec = rng.choice([8, 8, 8, rng.randint(1, 16), 12, 16, rng.randint(1, 24)])
    sg = rng.random() < 0.2
    for i in range(NC):
        dx = dy = 1
        if rng.random() < 0.25:
            dx, dy = rng.choice([1, 2, 2, 3, 4]), rng.choice([1, 2, 2, 3, 4])
        if rng.random() < 0.95 and (X0 % dx or Y0 % dy):
            dx, dy = 1, 1  # C encoder is broken for origins not multiple of dx (known difference)
        p, s = prec, sg
        if rng.random() < 0.2: p = rng.randint(1, 16); s = rng.random() < 0.3
        comps.append((dx, dy, p, int(s)))
    jp2 = int(rng.random() < 0.3)
    if jp2 and len(set(c[3] for c in comps)) > 1 and rng.random() < 0.95:
        comps = [(a, b, p, comps[0][3]) for (a, b, p, _) in comps]  # known: bpcc for mixed signedness
    cs = 0
    if NC == 1: cs = 2
    elif NC >= 3: cs = rng.choice([1, 1, 3, 0])
    if jp2 and cs == 0: cs = rng.choice([1, 2, 3, 0])  # 0 unspecified
    spec.append(f"image {W} {H} {X0} {Y0} {NC} {cs}")
    for c in comps: spec.append("comp %d %d %d %d" % c)
    spec.append(f"jp2 {jp2}")
    # samples
    mode_s = rng.choice(["noise", "smooth", "const", "sparse", "edges"])
    samples = bytearray(); comp_dims = []
    for (dx, dy, p, s) in comps:
        cx0, cy0 = -(-X0 // dx), -(-Y0 // dy)
        w = -(-(X0 + W) // dx) - cx0; h = -(-(Y0 + H) // dy) - cy0
        comp_dims.append((w, h))
        lo, hi = (-(1 << (p - 1)), (1 << (p - 1)) - 1) if s else (0, (1 << p) - 1)
        vals = []
        for y in range(h):
            for x in range(w):
                if mode_s == "noise": v = rng.randint(lo, hi)
                elif mode_s == "smooth": v = lo + ((x * 7 + y * 3) * (hi - lo) // max(1, 7 * w + 3 * h))
                elif mode_s == "const": v = (lo + hi) // 2
                elif mode_s == "sparse": v = rng.randint(lo, hi) if rng.random() < 0.05 else lo
                else: v = hi if ((x // 4 + y // 4) % 2) else lo
                vals.append(v)
        samples += struct.pack(f"<{len(vals)}i", *vals)
    # coding params
    tiled = rng.random() < 0.3
    if tiled:
        tdx = rng.randint(max(1, W // 4), W + 5); tdy = rng.randint(max(1, H // 4), H + 5)
        tdx = max(tdx, 1); tdy = max(tdy, 1)
        tx0 = rng.randint(max(0, X0 - tdx + 1), X0); ty0 = rng.randint(max(0, Y0 - tdy + 1), Y0)
        spec.append(f"tiles {tx0} {ty0} {tdx} {tdy}")
        ntx = -(-(X0 + W - tx0) // tdx); nty = -(-(Y0 + H - ty0) // tdy)
        mind = min(tdx, tdy)
    else:
        ntx = nty = 1; mind = min(W, H)
        if rng.random() < 0.1 and (X0 or Y0):
            spec.append(f"tileorigin {rng.randint(0, X0)} {rng.randint(0, Y0)}")
    maxres = max(1, min(8, int(math.log2(max(1, mind))) + 1))
    numres = rng.randint(1, maxres) if rng.random() < 0.8 else rng.randint(1, 8)
    spec.append(f"numres {numres}")
    irrev = int(rng.random() < 0.4)
    spec.append(f"irrev {irrev}")
    nl = 1
    r = rng.random()
    if r < 0.4:
        nl = rng.randint(1, 4)
        rates = sorted([round(rng.uniform(1.5, 80), 2) for _ in range(nl)], reverse=True)
        if rng.random() < 0.4: rates[-1] = 0
        spec.append("rates " + ",".join(str(x) for x in rates))
    elif r < 0.55:
        nl = rng.randint(1, 3)
        q = sorted([round(rng.uniform(20, 60), 2) for _ in range(nl)])
        if rng.random() < 0.3: q[-1] = 0
        spec.append("quality " + ",".join(str(x) for x in q))
    else:
        spec.append("rates 0")
    while True:
        cw, ch = 1 << rng.randint(2, 10), 1 << rng.randint(2, 10)
        if cw * ch <= 4096: break
    if rng.random() < 0.5: cw, ch = 64, 64
    spec.append(f"cblk {cw} {ch}")
    ht = rng.random() < 0.15
    if ht: spec.append("mode 64")
    elif rng.random() < 0.4: spec.append(f"mode {rng.randint(0, 63)}")
    csty = 0
    if rng.random() < 0.2: csty |= 2
    if rng.random() < 0.2: csty |= 4
    if csty: spec.append(f"csty {csty}")
    if rng.random() < 0.3:
        n = rng.randint(1, numres)
        pw = [1 << rng.randint(2 if i == 0 else 1, 8) for i in range(n)]
        ph = [1 << rng.randint(2 if i == 0 else 1, 8) for i in range(n)]
        spec.append("prcw " + ",".join(map(str, pw))); spec.append("prch " + ",".join(map(str, ph)))
    prog = rng.randint(0, 4)
    spec.append(f"prog {prog}")
    if rng.random() < 0.15:
        for _ in range(rng.randint(1, 3)):
            t = rng.randint(0, ntx * nty) if rng.random() < 0.5 else 0
            r0 = rng.randint(0, numres - 1); r1 = rng.randint(r0 + 1, numres + (1 if rng.random() < 0.1 else 0))
            c0 = rng.randint(0, NC - 1); c1 = rng.randint(c0 + 1, NC)
            spec.append(f"poc {t} {r0} {c0} {rng.randint(1, nl)} {r1} {c1} {rng.randint(0, 4)}")
    if rng.random() < 0.2 and (prog >= 2 or rng.random() < 0.05): spec.append("tp " + rng.choice("RLC"))
    if NC >= 3:
        same = comps[0][:3] == comps[1][:3] == comps[2][:3]
        spec.append(f"mct {1 if (same and rng.random() < 0.7) else 0}")
    else:
        spec.append("mct 0")
    if rng.random() < 0.1:
        rc = rng.randint(0, NC - 1)
        # prec + shift beyond ~28 bits makes both encoders write streams no decoder accepts
        top = 12 if rng.random() < 0.05 else max(0, min(12, 28 - comps[rc][2]))
        spec.append(f"roi {rc} {rng.randint(0, top)}")
    if rng.random() < 0.2: spec.append("extra PLT=YES")
    if rng.random() < 0.2: spec.append("extra TLM=YES")
    if rng.random() < 0.1: spec.append(f"extra GUARD_BITS={rng.randint(0, 7)}")
    if rng.random() < 0.05: spec.append(f"max_cs_size {rng.randint(100, 5000)}")
    if rng.random() < 0.05: spec.append(f"max_comp_size {rng.randint(100, 5000)}")
    if rng.random() < 0.03: spec.append(f"rsiz {rng.choice([3, 4, 0x400 | rng.randint(0, 11), 0x500 | rng.randint(0, 11)])}")
    if rng.random() < 0.1: spec.append("comment hello diff")
    if rng.random() < 0.15: spec.append(f"threads {rng.choice([2, 3])}")  # output must not depend on it
    return spec, bytes(samples), dict(W=W, H=H, X0=X0, Y0=Y0, NC=NC, numres=numres, nl=nl, comps=comps)

def parse_dump(path, rust):
    b = open(path, "rb").read()
    lines = []; pos = 0
    first = b[:b.index(b"\n")].decode(); n = int(first.split("n=")[1].split()[0])
    pos = b.index(b"\n") + 1
    hdr = [first]
    comps = []
    for i in range(n):
        e = b.index(b"\n", pos); l = b[pos:e].decode(); pos = e + 1; hdr.append(l)
        kv = dict(x.split("=") for x in l.split()[2:])
        comps.append(kv)
    datas = []
    for kv in comps:
        sz = int(kv["w"]) * int(kv["h"]) * 4
        datas.append(b[pos:pos + sz]); pos += sz
    return hdr, comps, datas

CSMAP = {"-1": "Unknown", "0": "Unknown", "1": "Srgb", "2": "Greyscale", "3": "Sycc", "4": "Eycc", "5": "Cmyk"}

def compare(cpath, rpath):
    ch, cc, cd = parse_dump(cpath, False); rh, rc, rd = parse_dump(rpath, True)
    diffs = []
    if len(cc) != len(rc): return [f"ncomps C={len(cc)} R={len(rc)}"]
    ccs = ch[0].split("cs=")[1]; rcs = rh[0].split("cs=")[1]
    if CSMAP.get(ccs, ccs) != rcs: diffs.append(f"colorspace C={ccs} R={rcs}")
    for i, (a, b) in enumerate(zip(cc, rc)):
        for k in ("w", "h", "dx", "dy", "prec", "sgnd"):
            if a[k] != b[k]: diffs.append(f"comp{i}.{k} C={a[k]} R={b[k]}")
        if not diffs and cd[i] != rd[i]:
            n = len(cd[i]) // 4
            ca = struct.unpack(f"<{n}i", cd[i]); ra = struct.unpack(f"<{len(rd[i])//4}i", rd[i])
            nd = sum(1 for x, y in zip(ca, ra) if x != y)
            first = next(j for j, (x, y) in enumerate(zip(ca, ra)) if x != y) if nd else -1
            diffs.append(f"comp{i} data differs at {nd}/{n} samples, first idx {first} (C={ca[first]} R={ra[first]})")
    return diffs

def known_shared(spec):
    """Shared (C and Rust identical) defects already reported: partial user POCs, and tile-parts
    with a position-driven progression and explicit precincts (packets dropped)."""
    keys = {l.split(" ", 1)[0] for l in spec}
    if "poc" in keys: return "poc_partial"
    if "tp" in keys and any(l in ("prog 2", "prog 3", "prog 4") for l in spec) and "prcw" in keys:
        return "tp_spatial_precincts"
    return None

def finding(kind, casedir, msg, files):
    if kind.startswith(("undecodable", "shared_lossy")):
        k = known_shared(msg.split("\n"))
        if k:
            stats[k] = stats.get(k, 0) + 1; return
    stats["findings"] += 1
    fd = f"{OUT}/finding_{stats['findings']:03d}_{kind}"
    os.makedirs(fd, exist_ok=True)
    for f in files:
        if os.path.exists(f): shutil.copy(f, fd)
    open(f"{fd}/README.txt", "w").write(msg + "\n")
    print(f"FINDING {kind}: {fd}: {msg[:300]}", flush=True)

def is_lossless(spec):
    d = {l.split(" ", 1)[0]: l.split(" ", 1)[1] for l in spec if " " in l}
    if d.get("irrev") == "1" or d.get("mode") == "64" or "poc" in d or "roi" in d or "max_cs_size" in d or "max_comp_size" in d or "rsiz" in d: return False
    if any(l.startswith("extra GUARD_BITS") for l in spec): return False  # too few guard bits may clip
    if "quality" in d: return d["quality"].split(",")[-1] == "0"
    return d.get("rates", "0").split(",")[-1] == "0"

def lossless_of(cs, sampf):
    t = f"{WORK}/ll.dump"
    if os.path.exists(t): os.remove(t)
    rc, _ = run([RDUMP, cs, t, "0", "0", "-", "-", "0"])
    if rc != 0: return False
    b = open(t, "rb").read(); n = int(b.split(b"n=")[1].split()[0]); p = 0
    for i in range(n + 1): p = b.index(b"\n", p) + 1
    return b[p:] == open(sampf, "rb").read()

def rand_decode(rng, info, cdump_args_first=False):
    W, H, X0, Y0, NC = info["W"], info["H"], info["X0"], info["Y0"], info["NC"]
    reduce = rng.randint(0, info["numres"] - 1) if rng.random() < 0.5 else 0
    layers = rng.randint(0, info["nl"] + 1) if rng.random() < 0.4 else 0
    region = "-"
    if rng.random() < 0.4:
        x0 = rng.randint(X0, X0 + W - 1); y0 = rng.randint(Y0, Y0 + H - 1)
        x1 = rng.randint(x0 + 1, X0 + W); y1 = rng.randint(y0 + 1, Y0 + H)
        region = f"{x0},{y0},{x1},{y1}"
    comps = "-"
    if rng.random() < 0.25:
        k = rng.randint(1, NC); comps = ",".join(map(str, rng.sample(range(NC), k)))
    threads = rng.choice([0, 0, 1, 3])
    return [str(reduce), str(layers), region, comps], threads

def main():
    rng = random.Random(SEED)
    t_end = time.time() + DURATION
    i = 0
    while time.time() < t_end:
        i += 1
        cseed = rng.randrange(1 << 30)
        crng = random.Random(cseed)
        spec, samples, info = gen(crng)
        cd = f"{WORK}/c"
        specf, sampf = f"{WORK}/spec.txt", f"{WORK}/samples.bin"
        open(specf, "w").write("\n".join(spec) + "\n"); open(sampf, "wb").write(samples)
        ext = "jp2" if "jp2 1" in spec else "j2k"
        cout, rout = f"{WORK}/c.{ext}", f"{WORK}/r.{ext}"
        for f in (cout, rout):
            if os.path.exists(f): os.remove(f)
        stats["cases"] += 1
        crc, cmsg = run([CENC, specf, sampf, cout])
        rrc, rmsg = run([RDUMP, "enc", specf, sampf, rout])
        tag = f"seed={SEED} case={i} cseed={cseed}"
        if crc == "TIMEOUT" or rrc == "TIMEOUT" or (rrc not in (0, 1)) or "panicked" in rmsg:
            if not (crc == "TIMEOUT" and rrc == "TIMEOUT"):
                finding("enc_crash", cd, f"{tag}\nC rc={crc} {cmsg}\nR rc={rrc} {rmsg}\n" + "\n".join(spec), [specf, sampf])
                continue
        if crc != 0 and rrc != 0:
            stats["enc_both_err"] += 1; continue
        if crc == 0 and rrc != 0:
            vp = subprocess.run([RDUMP, "enc", specf, sampf, f"{WORK}/v.{ext}"], capture_output=True,
                                env=dict(os.environ, RDUMP_VERBOSE="1"))
            known = {b"Invalid precinct size": "prec_exp0", b"tile-parts per tile": "tp_over_255"}
            hit = [v for k, v in known.items() if k in vp.stderr]
            if hit:  # C writes an undecodable / wrapped stream there (known difference)
                stats[hit[0]] = stats.get(hit[0], 0) + 1; continue
            rmsg += vp.stderr.decode(errors="replace")
        if (crc == 0) != (rrc == 0):
            k = "enc_status" if crc in (0, 1) else "enc_Ccrash"
            if crc == 0 and is_lossless(spec): k += "_CLL%d" % int(lossless_of(cout, sampf))
            finding(k, cd, f"{tag}\nC rc={crc} {cmsg.strip()}\nR rc={rrc} {rmsg.strip()}\n" + "\n".join(spec), [specf, sampf, cout, rout])
            if crc != 0: continue
        elif open(cout, "rb").read() != open(rout, "rb").read():
            a, b = open(cout, "rb").read(), open(rout, "rb").read()
            first = next((j for j in range(min(len(a), len(b))) if a[j] != b[j]), min(len(a), len(b)))
            kind = "enc_bytes"
            if is_lossless(spec):
                lc, lr = lossless_of(cout, sampf), lossless_of(rout, sampf)
                kind = f"enc_bytes_LL_C{int(lc)}R{int(lr)}"
            finding(kind, cd, f"{tag}\nC len={len(a)} R len={len(b)} first diff at byte {first}\n" + "\n".join(spec), [specf, sampf, cout, rout])
        else:
            stats["enc_eq"] += 1
            if is_lossless(spec) and not lossless_of(cout, sampf):
                finding("shared_lossy", cd, f"{tag}\nboth encoders byte-identical but not lossless in a lossless config\n" + "\n".join(spec), [specf, sampf, cout])
        # a successfully encoded stream must decode (HT mode 64 excepted: OpenJPEG has no HT encoder)
        if "mode 64" not in spec and run([RDUMP, cout, f"{WORK}/u.dump", "0", "0", "-", "-", "0"])[0] != 0:
            c_ok = run([CDUMP, cout, f"{WORK}/u.dump", "0", "0", "-", "-", "-1"])[0] == 0
            finding("undecodable_C%d" % int(c_ok), cd, f"{tag}\nC-encoded stream: Rust decode fails, C decode ok={c_ok}\n"
                    + "\n".join(spec), [specf, sampf, cout])
        # decode C's codestream with both under random settings
        srcs = [cout]
        if rrc == 0 and os.path.exists(rout) and os.path.exists(cout) and open(cout, "rb").read() != open(rout, "rb").read():
            srcs.append(rout)
        for k in range(3 * len(srcs)):
            cout_k = srcs[k % len(srcs)]
            args, threads = rand_decode(crng, info)
            cdmp, rdmp = f"{WORK}/c.dump", f"{WORK}/r.dump"
            for f in (cdmp, rdmp):
                if os.path.exists(f): os.remove(f)
            c1, m1 = run([CDUMP, cout_k, cdmp] + args + ["-1"])
            r1, m2 = run([RDUMP, cout_k, rdmp] + args + [str(threads)])
            stats["dec"] += 1
            dtag = f"{tag} file={os.path.basename(cout_k)} decode reduce={args[0]} layers={args[1]} region={args[2]} comps={args[3]} threads={threads}"
            if r1 not in (0, 1) or "panicked" in m2 or r1 == "TIMEOUT":
                finding("dec_crash", cd, f"{dtag}\nC rc={c1} {m1.strip()}\nR rc={r1} {m2.strip()}\n" + "\n".join(spec), [specf, sampf, cout_k]); break
            if c1 != 0 and r1 != 0: continue
            if (c1 == 0) != (r1 == 0):
                finding("dec_status", cd, f"{dtag}\nC rc={c1} {m1.strip()}\nR rc={r1} {m2.strip()}\n" + "\n".join(spec), [specf, sampf, cout_k]); continue
            dif = compare(cdmp, rdmp)
            if dif:
                finding("dec_data", cd, f"{dtag}\n" + "\n".join(dif) + "\n" + "\n".join(spec), [specf, sampf, cout_k, cdmp, rdmp])
        if i % 50 == 0:
            print(f"[{time.strftime('%H:%M:%S')}] {stats}", flush=True)
    print("DONE", stats, flush=True)


def conf(files, n=12):
    rng = random.Random(SEED)
    for f in files:
        rc, out = run([RDUMP, "info", f])
        if rc != 0:
            print(f"{os.path.basename(f)}: R header error: {out.strip()[:120]}"); continue
        x0, y0, W, H, NC, NR, NL = map(int, out.split())
        big = W * H > 3_000_000
        ok = 0
        for k in range(n):
            reduce = rng.randint(0, NR - 1) if rng.random() < 0.6 else 0
            layers = rng.randint(0, NL + 1) if rng.random() < 0.3 else 0
            region = "-"
            if big or rng.random() < 0.5:
                rw = rng.randint(1, min(W, 300 if big else W)); rh = rng.randint(1, min(H, 300 if big else H))
                rx = rng.randint(x0, x0 + W - rw); ry = rng.randint(y0, y0 + H - rh)
                region = f"{rx},{ry},{rx + rw},{ry + rh}"
            comps = "-"
            if NC > 1 and rng.random() < 0.3:
                comps = ",".join(map(str, rng.sample(range(NC), rng.randint(1, NC))))
            th = rng.choice([0, 2])
            args = [str(reduce), str(layers), region, comps]
            cd_, rd_ = f"{WORK}/c.dump", f"{WORK}/r.dump"
            for p in (cd_, rd_):
                if os.path.exists(p): os.remove(p)
            c1, m1 = run([CDUMP, f, cd_] + args + ["-1"], timeout=600)
            r1, m2 = run([RDUMP, f, rd_] + args + [str(th)], timeout=600)
            tag = f"{f} reduce={reduce} layers={layers} region={region} comps={comps} threads={th}"
            if c1 != 0 or r1 != 0:
                if c1 != r1: print(f"STATUS {tag}: C={c1} {m1.strip()[:200]} R={r1} {m2.strip()[:200]}", flush=True)
                continue
            d = compare(cd_, rd_)
            if d: print(f"DATA {tag}: {d[:3]}", flush=True)
            else: ok += 1
        print(f"{os.path.basename(f)}: {ok}/{n} identical", flush=True)

if MODE == "conf":
    conf(sys.argv[2:])
else:
    main()
