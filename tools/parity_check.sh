#!/usr/bin/env bash
#
# Parity/regression gate. Decodes every HTJ2K fixture with the Rust CLI and
# checks the md5 of the decoded PGM against a committed baseline. The baseline
# was captured when the decoder was byte-exact with the OpenJPEG C reference
# (see tools/fetch_htj2k_testdata.sh + scratchpad/opj_c_build), so a mismatch
# means a refactor changed decoded output — a regression.
#
# Usage:
#   tools/parity_check.sh [TESTDATA_DIR]     # verify against baseline
#   tools/parity_check.sh --update [DIR]     # regenerate the baseline
#
# TESTDATA_DIR defaults to $OPJ_TESTDATA or ./testdata/htj2k.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BASELINE="$ROOT/tools/parity_baseline.txt"

UPDATE=0
if [[ "${1:-}" == "--update" ]]; then UPDATE=1; shift; fi
DIR="${1:-${OPJ_TESTDATA:-$ROOT/testdata/htj2k}}"

if [[ ! -d "$DIR" ]]; then
  echo "SKIP: test data dir '$DIR' not found (run tools/fetch_htj2k_testdata.sh)"
  exit 0
fi

echo "==> building release CLI"
( cd "$ROOT" && cargo build --release --bin openjp2 >/dev/null 2>&1 )
BIN="$ROOT/target/release/openjp2"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT

hash_of() {  # decode <input> -> md5 of pgm, or FAIL/NODATA
  local in="$1" out="$TMP/out.pgm"
  [[ -f "$in" ]] || { echo NODATA; return; }
  if "$BIN" decode "$in" "$out" >/dev/null 2>&1; then
    md5sum "$out" | cut -d' ' -f1
  else
    echo FAIL
  fi
}

# fixtures we track (basename within DIR)
FILES=(
  byte.jph byte_causal.jhc Bretagne1_ht.j2k Bretagne1_ht_lossy.j2k
  grok-ht.jhc oht-ht.jhc ojph-ht.jhc tileoffset-ojph.jhc
  htj2k_cpf_broadcast.jhc kodim23_mono.j2c u04_small.j2c
  ATK_DFS_IRV.j2c ATK_DFS_REV.j2c
)

if [[ $UPDATE == 1 ]]; then
  : > "$BASELINE"
  for f in "${FILES[@]}"; do
    h="$(hash_of "$DIR/$f")"
    [[ "$h" == NODATA ]] && continue
    echo "$h  $f" >> "$BASELINE"
    echo "  baseline $f = $h"
  done
  echo "wrote $BASELINE"
  exit 0
fi

fail=0; checked=0
while read -r want f; do
  [[ -z "${f:-}" ]] && continue
  got="$(hash_of "$DIR/$f")"
  if [[ "$got" == NODATA ]]; then
    echo "  skip    $f (missing)"
  elif [[ "$got" == "$want" ]]; then
    echo "  ok      $f"
    checked=$((checked+1))
  else
    echo "  REGRESS $f: want $want got $got"
    fail=1
  fi
done < "$BASELINE"

if [[ $fail == 1 ]]; then
  echo "PARITY FAILED"; exit 1
fi
echo "PARITY OK ($checked fixtures)"
