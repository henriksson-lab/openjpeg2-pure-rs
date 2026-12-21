#!/usr/bin/env bash
#
# Randomized differential test against the OpenJPEG C library (libopenjp2):
# encode random images with random coding parameters through both encoders
# (C: tools/diff_c/cenc.c, Rust: the internal opj_* API via tools/diff_c/diffhook.rs),
# compare the bytes, then decode the codestreams with both decoders under
# random reduce / region / layers / component selections and compare samples.
# Not libFuzzer: one process, bounded time, low memory.
#
# Usage:
#   tools/diff_c.sh run [OUT_DIR] [SEED] [SECONDS]   # campaign; findings in OUT_DIR/finding_*
#   tools/diff_c.sh conf FILE...                     # decode existing files only (HTJ2K region
#                                                    # decodes differ by design: C returns flat grey)
#   tools/diff_c.sh build                            # just build the helpers
#   tools/diff_c.sh mini SPEC SAMPLES KIND           # minimize (KIND: encfail|cfail|encbytes|rselfdec)
#
# Environment:
#   OPJ_C_SRC    OpenJPEG source tree (default: ./openjpeg, or ../../openjpeg from a worktree)
#   OPJ_C_BUILD  CMake build dir with bin/libopenjp2.a and src/lib/openjp2/opj_config.h
#                (the reference is the Release build, which uses -ffast-math)
#   DIFF_WORK    build/work dir (default: target/diff_c)
#
# The Rust side needs crate-internal functions without editing src/: a wrapper
# crate in $DIFF_WORK symlinks src/lib and appends `pub mod diffhook`.
# Spec format (one key per line) is documented at the top of cenc.c.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HERE="$ROOT/tools/diff_c"
WORK="${DIFF_WORK:-$ROOT/target/diff_c}"
SRC="${OPJ_C_SRC:-$ROOT/openjpeg}"
[[ -d "$SRC" ]] || SRC="$ROOT/../../openjpeg"
BUILD="${OPJ_C_BUILD:-$ROOT/scratchpad/opj_c_build}"

build() {
  mkdir -p "$WORK/crate/src" "$WORK/rdump/src"
  local inc="-I$SRC/src/lib/openjp2 -I$BUILD/src/lib/openjp2"
  for t in cenc cdump; do
    if [[ ! -x "$WORK/$t" || "$HERE/$t.c" -nt "$WORK/$t" ]]; then
      cc -O2 -o "$WORK/$t" "$HERE/$t.c" $inc "$BUILD/bin/libopenjp2.a" -lm -lpthread
    fi
  done
  ln -sfn "$ROOT/src/lib" "$WORK/crate/src/lib"
  { cat "$ROOT/src/lib.rs"; echo '#[path = "diffhook.rs"] pub mod diffhook;'; } > "$WORK/crate/src/lib.rs.new"
  cmp -s "$WORK/crate/src/lib.rs.new" "$WORK/crate/src/lib.rs" 2>/dev/null || mv "$WORK/crate/src/lib.rs.new" "$WORK/crate/src/lib.rs"
  rm -f "$WORK/crate/src/lib.rs.new"
  cp -p "$HERE/diffhook.rs" "$WORK/crate/src/diffhook.rs"
  cp -p "$HERE/rdump.rs" "$WORK/rdump/src/main.rs"
  cat > "$WORK/crate/Cargo.toml" <<TOML
[package]
name = "openjpeg2-pure-rs"
version = "0.0.0"
edition = "2021"
[lib]
name = "openjp2"
path = "src/lib.rs"
[features]
internal-benches = []
TOML
  cat > "$WORK/rdump/Cargo.toml" <<TOML
[package]
name = "rdump"
version = "0.0.0"
edition = "2021"
[dependencies]
openjpeg2-pure-rs = { path = "../crate" }
[workspace]
[profile.release]
debug-assertions = true
overflow-checks = true
TOML
  ( cd "$WORK/rdump" && CARGO_TARGET_DIR="$WORK/target" cargo build --release -q )
  cmp -s "$WORK/target/release/rdump" "$WORK/rdump.bin" || cp "$WORK/target/release/rdump" "$WORK/rdump.bin"
}

cmd="${1:-run}"; shift || true
case "$cmd" in
  build) build ;;
  run)  build; DIFF_BIN="$WORK" python3 -I "$HERE/diffrun.py" run "${1:-$WORK/runs/$(date +%s)}" "${2:-$RANDOM}" "${3:-600}" ;;
  conf) build; DIFF_BIN="$WORK" python3 -I "$HERE/diffrun.py" conf "$@" ;;
  mini) build; DIFF_BIN="$WORK" python3 -I "$HERE/mini.py" "$@" ;;
  *) sed -n '2,25p' "$0"; exit 2 ;;
esac
