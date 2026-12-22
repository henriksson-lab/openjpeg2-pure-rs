#!/usr/bin/env bash
#
# ITU-T T.803 | ISO/IEC 15444-4 decoder conformance run (Part 1 codestreams
# p0_*/p1_* in classes 0 and 1, JP2 files file1..9, plus openjpeg-data's
# Kakadu/Richter files). Builds tools/conformance and runs it; every argument
# is passed through. No test data is read from the repository.
#
# Usage:
#   tools/conformance.sh DATA_DIR [extra args]
#       DATA_DIR = an openjpeg-data checkout (uses input/conformance and
#       baseline/conformance), e.g.
#         git clone --depth 1 --filter=blob:none --sparse \
#             https://github.com/uclouvain/openjpeg-data.git
#         (cd openjpeg-data && git sparse-checkout set input/conformance baseline/conformance)
#   tools/conformance.sh --input DIR --baseline DIR [--set c0,c1,jp2,extra]
#                        [--only SUBSTR] [--threads N] [--fail-fast]
#
# Exit status 0 when every selected test passes.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
if [[ $# -ge 1 && "$1" != --* ]]; then
  DATA="$1"; shift
  set -- --input "$DATA/input/conformance" --baseline "$DATA/baseline/conformance" "$@"
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
cargo build --release --quiet --manifest-path "$ROOT/tools/conformance/Cargo.toml"
exec "$CARGO_TARGET_DIR/release/conformance" "$@"
