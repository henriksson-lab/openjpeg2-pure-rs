#!/usr/bin/env bash
#
# Fetch real HTJ2K (High Throughput JPEG 2000, ISO/IEC 15444-15 / ITU-T T.814)
# test codestreams used to exercise the HT block decoder (ht_dec.rs).
#
# These are NOT vendored into the repo (licensing/provenance varies); this
# script downloads them on demand into a local, git-ignored directory.
#
# Usage:  tools/fetch_htj2k_testdata.sh [DEST_DIR]
#   DEST_DIR defaults to ./testdata/htj2k
#
# All raw HT codestreams start with FF 4F FF 51; JPH containers start with
# 00 00 00 0C 6A 50 20 20.  Files carrying the CAP marker (FF 50) advertise
# Part-15 (HT) capability.
set -euo pipefail

DEST="${1:-testdata/htj2k}"
mkdir -p "$DEST"

fetch() {
  # fetch <url> <output-basename>
  local url="$1" out="$DEST/$2"
  if [[ -s "$out" ]]; then
    echo "  have  $2"
    return
  fi
  echo "  get   $2"
  curl -fsSL "$url" -o "$out"
}

echo "==> uclouvain/openjpeg-data (canonical OpenJPEG non-regression HTJ2K set)"
OJ="https://raw.githubusercontent.com/uclouvain/openjpeg-data/master/input/nonregression/htj2k"
fetch "$OJ/byte.jph"                byte.jph
fetch "$OJ/byte_causal.jhc"         byte_causal.jhc
fetch "$OJ/Bretagne1_ht.j2k"        Bretagne1_ht.j2k
fetch "$OJ/Bretagne1_ht_lossy.j2k"  Bretagne1_ht_lossy.j2k

echo "==> openpreserve/jpylyzer-test-files (format-variety HTJ2K samples)"
JP="https://raw.githubusercontent.com/openpreserve/jpylyzer-test-files/master/files"
fetch "$JP/grok-ht.jhc"             grok-ht.jhc
fetch "$JP/htj2k_cpf_broadcast.jhc" htj2k_cpf_broadcast.jhc
fetch "$JP/oht-ht.jhc"              oht-ht.jhc
fetch "$JP/oht-ht.jph"              oht-ht.jph
fetch "$JP/ojph-ht.jhc"            ojph-ht.jhc
fetch "$JP/tileoffset-ojph.jhc"     tileoffset-ojph.jhc

echo "==> osamu620/OpenHTJ2K (Part-15 conformance vectors)"
OH="https://raw.githubusercontent.com/osamu620/OpenHTJ2K/main/conformance_data"
fetch "$OH/kodim23_mono.j2c"        kodim23_mono.j2c
fetch "$OH/u04_small.j2c"           u04_small.j2c
fetch "$OH/ATK_DFS_IRV.j2c"         ATK_DFS_IRV.j2c
fetch "$OH/ATK_DFS_REV.j2c"         ATK_DFS_REV.j2c

echo
echo "Done. Files in: $DEST"
ls -l "$DEST"
