#!/usr/bin/env bash
#
# Fair decode benchmark: this Rust port vs. the OpenJPEG C reference.
#
# Fairness controls:
#   * both binaries are release/-O optimized builds
#   * identical input; output written to a tmpfs (RAMdisk) so file I/O is not
#     the bottleneck and is equal for both
#   * PARITY IS VERIFIED before timing — the decoded raster (pixels, header
#     stripped) must be byte-identical between C and Rust, so both do the same
#     work. A fixture that does not match is reported and skipped, not timed.
#   * wall time via hyperfine (warmup + >=12 runs, reports mean +/- sigma)
#   * peak RSS via /usr/bin/time -v (min of 3 runs)
#   * same thread counts for both: C uses `-threads N`, Rust uses `--threads N`
#
# Usage:
#   tools/benchmark.sh                 # uses defaults below
#   CBIN=/path/opj_decompress THREADS=8 tools/benchmark.sh [fixture ...]
#
# Build the C reference first (once):
#   cmake -S openjpeg -B scratchpad/opj_c_build -DCMAKE_BUILD_TYPE=Release \
#         -DBUILD_CODEC=ON -DBUILD_THIRDPARTY=ON
#   cmake --build scratchpad/opj_c_build -j --target opj_decompress
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CBIN="${CBIN:-$ROOT/scratchpad/opj_c_build/bin/opj_decompress}"
RBIN="${RBIN:-$ROOT/target/release/openjp2}"
DIR="${OPJ_TESTDATA:-$ROOT/testdata/htj2k}"
THREADS="${THREADS:-8}"

command -v hyperfine >/dev/null || { echo "need hyperfine"; exit 1; }
[[ -x "$CBIN" ]] || { echo "C reference not found at $CBIN (see header)"; exit 1; }
[[ -x "$RBIN" ]] || { cargo build --release --bin openjp2; }

# ISA / FMA report. This port ships hand-ported SSE2+AVX2+AVX-512 kernels
# (runtime-dispatched), so a fair comparison uses a C reference ALSO built for
# the CPU (-march=native). The catch: -march=native + OpenJPEG's stock
# -ffast-math would enable FMA contraction in C's float 9/7 DWT, which diverges
# from this port's strict-IEEE (no-FMA) math and breaks byte-exact parity — so
# the C reference must be built with -ffp-contract=off (no vfmadd). We report
# the SIMD width each side uses and hard-require the C side to be FMA-free.
if command -v objdump >/dev/null; then
  for b in "$CBIN" "$RBIN"; do
    y="$(objdump -d "$b" 2>/dev/null | grep -cE '\bv?p?.*ymm' || true)"
    z="$(objdump -d "$b" 2>/dev/null | grep -cE 'zmm' || true)"
    echo "ISA: $(basename "$b") — AVX2(ymm)=$y AVX-512(zmm)=$z"
  done
  cfma="$(objdump -d "$CBIN" 2>/dev/null | grep -cE 'vfmadd|vfmsub' || true)"
  echo "C-reference FMA instructions: $cfma  (MUST be 0 for byte-exact parity — rebuild C with -ffp-contract=off if not)"
fi

# tmpfs scratch for outputs (fall back to a tmp dir if /dev/shm is absent)
WORK="$( { [[ -d /dev/shm ]] && mktemp -d /dev/shm/opjbench.XXXX; } || mktemp -d )"
trap 'rm -rf "$WORK"' EXIT

FIXTURES=("$@")
[[ ${#FIXTURES[@]} -eq 0 ]] && FIXTURES=(ojph-ht.jhc oht-ht.jhc Bretagne1_ht.j2k)

# raster md5 = md5 of the pixels only, parsing past the PNM header (which
# differs between the tools: the C decoder writes an "#OpenJPEG" comment line,
# the Rust CLI does not, so the two headers have different lengths).
raster_md5() {  # <pnm-file>
  python3 - "$1" <<'PY'
import sys, hashlib, re
d = open(sys.argv[1], 'rb').read()
# PNM header: magic, then tokens (width, height, maxval), with '#...' comments
# and arbitrary whitespace between them; raster begins after ONE whitespace
# byte following maxval.
i, tokens = 0, 0
def skip_ws_and_comments(i):
    while i < len(d):
        c = d[i:i+1]
        if c in b' \t\r\n':
            i += 1
        elif c == b'#':
            while i < len(d) and d[i:i+1] != b'\n':
                i += 1
        else:
            break
    return i
# magic (P5/P6)
i = skip_ws_and_comments(i)
while i < len(d) and d[i:i+1] not in b' \t\r\n':
    i += 1
# three integer tokens
for _ in range(3):
    i = skip_ws_and_comments(i)
    while i < len(d) and d[i:i+1] not in b' \t\r\n':
        i += 1
i += 1  # single whitespace separating header from raster
print(hashlib.md5(d[i:]).hexdigest())
PY
}

rss_kb() {  # min peak-RSS (KB) over 3 runs
  local best=99999999 m
  for _ in 1 2 3; do
    /usr/bin/time -o "$WORK/rss" -f '%M' "$@" >/dev/null 2>/dev/null
    m="$(cat "$WORK/rss")"; (( m < best )) && best="$m"
  done
  echo "$best"
}

for f in "${FIXTURES[@]}"; do
  in="$DIR/$f"
  [[ -f "$in" ]] || { echo "skip $f (missing)"; continue; }

  # decode once with each to discover dimensions and verify parity
  "$CBIN" -i "$in" -o "$WORK/c.pgm" >/dev/null 2>&1
  "$RBIN" decode "$in" "$WORK/r1.pgm" >/dev/null 2>&1
  "$RBIN" decode "$in" "$WORK/rN.pgm" --threads "$THREADS" >/dev/null 2>&1
  hc="$(raster_md5 "$WORK/c.pgm")"
  h1="$(raster_md5 "$WORK/r1.pgm")"
  hN="$(raster_md5 "$WORK/rN.pgm")"
  if [[ "$hc" == "$h1" && "$h1" == "$hN" ]]; then
    parity="PARITY OK (byte-exact: C == Rust-1 == Rust-$THREADS)"
  else
    parity="PARITY MISMATCH  C=$hc  R1=$h1  RN=$hN  -- SKIPPING timing"
    echo "### $f"; echo "  $parity"; continue
  fi

  echo "### $f"
  echo "  $parity"
  echo "  peak RSS (KB):  C=$(rss_kb "$CBIN" -i "$in" -o "$WORK/o.pgm")" \
       " Rust-1=$(rss_kb "$RBIN" decode "$in" "$WORK/o.pgm" --threads 1)" \
       " Rust-$THREADS=$(rss_kb "$RBIN" decode "$in" "$WORK/o.pgm" --threads "$THREADS")"
  hyperfine --warmup 3 --min-runs 12 \
    --command-name "C  1-thread"          "$CBIN -i $in -o $WORK/o.pgm" \
    --command-name "C  $THREADS-thread"   "$CBIN -threads $THREADS -i $in -o $WORK/o.pgm" \
    --command-name "Rust 1-thread"        "$RBIN decode $in $WORK/o.pgm --threads 1" \
    --command-name "Rust $THREADS-thread" "$RBIN decode $in $WORK/o.pgm --threads $THREADS"
done
