#!/bin/bash
# Replay every artifact in fuzz/artifacts/<target>/ through the regress harness
# (debug-assertions on, no sanitizer) and print "location | message" per input.
# Usage: fuzz/triage.sh [target...]   (run after building fuzz/regress tests)
cd "$(dirname "$0")"
BIN=$(ls -t regress/target/debug/deps/repro-* | grep -v '\.d$' | head -1)
ST=$(mktemp -d)
for t in ${@:-decode inspect encode decode_api encode_api}; do
  for f in artifacts/$t/*; do
    [ -f "$f" ] || continue
    cp "$f" "$ST/$t-$(basename $f).bin"
    out=$(REPRO_ONE="$ST/$t-$(basename $f).bin" timeout 60 "$BIN" replay_one --exact --nocapture 2>&1)
    rc=$?
    loc=$(echo "$out" | grep -m1 -A1 "panicked at" | tr '\n' ' ' | sed -E 's/.*panicked at [^ ]*\/(src\/[^ ]*|tests\/[^ ]*|library\/[^ ]*)/\1/' )
    [ $rc -eq 124 ] && loc="TIMEOUT"
    [ -z "$loc" ] && loc="rc=$rc (no panic)"
    echo "$t $(basename $f) | $loc"
  done
done
rm -rf "$ST"
