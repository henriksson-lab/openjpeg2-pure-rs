#!/bin/bash
# (Re)generate the gitignored seed corpora: crate-encoded codestreams and
# hand-built JP2 box structures (seedgen), plus testdata/ files.
#   decode, inspect: raw files     decode_api: 16 config bytes + file
#   encode_api / encode: random bytes (Unstructured), a few fixed seeds
# Usage: fuzz/mkcorpus.sh
set -e
cd "$(dirname "$0")"
S=corpus/_seeds
rm -rf $S && mkdir -p $S corpus/decode corpus/inspect corpus/decode_api corpus/encode_api corpus/encode
(cd seedgen && cargo build --release -q) && seedgen/target/release/seedgen $S
find -L ../testdata -type f -size -300k \( -iname '*.j2k' -o -iname '*.j2c' -o -iname '*.jp2' -o -iname '*.jph' -o -iname '*.jhc' -o -iname '*.jpx' \) -exec cp {} $S/ \;
cp $S/* corpus/decode/; cp $S/* corpus/inspect/
python3 -I - "$S" corpus/decode_api corpus/encode_api <<'PY'
import os, sys, random
src, dst, enc = sys.argv[1:4]
r = random.Random(1)
for f in sorted(os.listdir(src)):
    data = open(os.path.join(src, f), 'rb').read()
    for k in range(4):
        cfg = bytes([r.randrange(256) for _ in range(16)])
        if k == 0:
            cfg = bytes(16)                 # plain decode, defaults
        open(os.path.join(dst, f"{f}.{k}"), 'wb').write(cfg + data)
for k in range(64):
    open(os.path.join(enc, f"rand{k}"), 'wb').write(bytes(r.randrange(256) for _ in range(r.choice([64, 256, 1024, 4096]))))
PY
cp corpus/encode_api/* corpus/encode/
rm -rf $S
ls corpus/* | head -0; for d in corpus/*; do echo "$d: $(ls $d | wc -l)"; done
