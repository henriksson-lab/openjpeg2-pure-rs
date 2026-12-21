#!/bin/bash
# Run ONE fuzz target in a single libFuzzer process for SECS seconds, restarting
# after hard crashes (aborts/OOM/timeouts). Never runs more than one process.
# Usage: fuzz/run_seq.sh <decode_api|encode_api|inspect|decode|encode> [secs] [max_len]
# Seed corpora: fuzz/mkcorpus.sh. Minimize a panic: fuzz/minimize.py.
t=$1; T=${2:-1200}; ML=${3:-65536}
cd "$(dirname "$0")/.."
# Rust's debug UB precondition checks abort (non-unwinding) on the first hit and
# would stall the run on known findings (dwt.rs/tcd.rs from_raw_parts_mut);
# disable them here. ASan still reports real memory errors. Known UB-check
# findings are kept as reproducers and replayed by fuzz/regress with checks on.
export RUSTFLAGS="${RUSTFLAGS:--Zub-checks=no}"
mkdir -p fuzz/logs
end=$(( $(date +%s) + T ))
n=0
while [ $(date +%s) -lt $end ]; do
  left=$(( end - $(date +%s) ))
  n=$((n+1))
  # Drop corpus entries that are known hard crashers, so restarts make progress.
  if ls fuzz/artifacts/$t/crash-* fuzz/artifacts/$t/oom-* fuzz/artifacts/$t/timeout-* >/dev/null 2>&1; then
    bad=$(sha1sum fuzz/artifacts/$t/{crash,oom,timeout}-* 2>/dev/null | cut -d' ' -f1)
    sha1sum fuzz/corpus/$t/* | grep -F "$bad" | awk '{print $2}' | xargs -r rm -f
  fi
  echo "=== restart $n, ${left}s left" >> fuzz/logs/$t.log
  cargo +nightly fuzz run $t fuzz/corpus/$t -- -rss_limit_mb=2048 -malloc_limit_mb=1024 \
     -timeout=10 -max_len=$ML -max_total_time=$left -print_final_stats=1 >> fuzz/logs/$t.log 2>&1
done
