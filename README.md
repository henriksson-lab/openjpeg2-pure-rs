# openjpeg2-pure-rs

Pure Rust translation of the core `libopenjp2` library from OpenJPEG (JPEG 2000 /
HTJ2K). Started as a mechanical c2rust translation; being progressively refactored
into safe, idiomatic Rust **without regressing byte-exact parity** with the C
reference.

## Status

- **Decode and encode work** for J2K codestreams and JP2/JPH files, covering the
  5/3 reversible and 9/7 irreversible DWT, RCT/ICT multi-component transforms, the
  MQ arithmetic coder, tier-1/tier-2 coding, and HTJ2K (Part 15) block decoding.
- **Byte-exact against OpenJPEG C:** the decoder reproduces the C reference output
  bit-for-bit on the fixture set (the one known deviation is a ±1 rounding
  difference on some 9/7 lossy images — the same cross-platform float-association
  difference OpenJPEG's own CI documents).
- **Near-zero `unsafe fn`:** the crate-wide `unsafe fn` count is down from 435
  (c2rust baseline) to a handful of `#[target_feature]` SIMD kernels (which *must*
  be `unsafe fn` on stable Rust) — every other entry point is a safe `pub fn`,
  with only localized, `# Safety`-documented `unsafe` blocks over codec-owned raw
  buffers. `#![deny(unsafe_op_in_unsafe_fn)]` is enforced. See `REFACTOR_ROADMAP.md`.
- **SIMD** for MCT, DWT, and T1 — SSE2/SSE kernels plus AVX2/AVX-512 variants
  (horizontal 5/3 DWT, T1 integer paths), runtime-dispatched (`avx512f → avx2 →
  sse2 → scalar`) and proven bit-exact by per-kernel equivalence tests.
- **Multi-threaded decode/encode** via a portable pure-`std` thread pool
  (`--threads N` or `OPJ_NUM_THREADS`); byte-exact regardless of thread count.

## Codestream compatibility

The decoder is strict by default, but includes a narrow compatibility recovery
for malformed COD marker lengths seen in the wild. If a COD marker's declared
payload length consumes a trailing `0xff` that is immediately followed by a byte
forming a known JPEG 2000 marker, the reader treats that `0xff` as the next
marker prefix, rewinds one byte, and continues. This keeps otherwise decodable
codestreams interoperable without changing normal marker parsing or applying
any application-specific policy.

## Building and testing

```sh
cargo build --release              # library + `openjp2` CLI
cargo test                         # unit + integration tests, incl. both gates below
bash tools/parity_check.sh         # 13-fixture byte-exact md5 gate vs the C reference
```

Two safety nets run under `cargo test` and must stay green after every change:

- **Decode parity** (`tests/parity.rs` + `tools/parity_check.sh`): decodes each
  fixture with the CLI and compares the md5 of the output PGM to a baseline
  captured while byte-exact with C.
- **Encode round-trip** (`tests/roundtrip.rs`, 10 configs): lossless
  encode→decode must be bit-exact; covers grayscale/RGB, 8/12/16-bit, ±MCT, and
  irreversible paths.

## Benchmarks

Decode speed, peak memory (RSS), and parity vs. the OpenJPEG **C reference**
(`opj_decompress`), at 1 and 8 threads. Reproduce with:

```sh
# build the C reference for this CPU, WITHOUT FMA contraction (see fairness note)
cmake -S openjpeg -B scratchpad/opj_c_native_nofma -DCMAKE_BUILD_TYPE=Release \
      -DBUILD_CODEC=ON -DBUILD_THIRDPARTY=ON \
      -DCMAKE_C_FLAGS_RELEASE="-O3 -DNDEBUG -march=native -ffp-contract=off"
cmake --build scratchpad/opj_c_native_nofma -j --target opj_decompress
# native Rust + run the benchmark (verifies parity, then times with hyperfine)
RUSTFLAGS="-C target-cpu=native" cargo build --release --bin openjp2
CBIN=scratchpad/opj_c_native_nofma/bin/opj_decompress tools/benchmark.sh
```

The internal DWT micro-benchmark is excluded from default builds and is
feature-gated so translated internals stay out of the public API:

```sh
cargo run --release --features internal-benches --bin bench_dwt_rs -- -decode -check
```

**Fairness controls** (enforced by `tools/benchmark.sh`):

- **Both built for this CPU.** This port ships hand-ported SSE2 + AVX2 + AVX-512
  kernels (runtime-dispatched via `is_x86_feature_detected!`), so the C reference
  is also built `-march=native`. `objdump` reports the width each side actually
  uses: C = AVX2; Rust = AVX2 **and** AVX-512 (its kernels pick the 512-bit path
  on this machine, where gcc stays at 256-bit).
- **No FMA, for byte-exact parity.** This port's float math is strict-IEEE (no
  FMA — its SIMD kernels match the scalar op order). `-march=native` + OpenJPEG's
  stock `-ffast-math` would let C's float 9/7 DWT contract to FMA and diverge, so
  the C reference is built `-ffp-contract=off`; the script hard-checks the C
  binary has **0 `vfmadd`** instructions. (The earlier SSE2 build matched for free
  — SSE2 has no FMA.)
- Identical input; output to a tmpfs so file I/O is equal and not the bottleneck.
- Wall time via `hyperfine` (warmup + ≥12 runs, mean ± σ); peak RSS via
  `/usr/bin/time` (min of 3); same thread counts (`-threads N` for C, `--threads N`
  for Rust).
- **Timing only runs after the decoded raster is verified byte-identical between
  C, Rust-1-thread, and Rust-N-thread** — so every row compares the same work.

Machine: Intel Xeon Gold 6138 (40 cores) @ 2.0 GHz, rustc 1.92, gcc 13 `-O3
-march=native`.

| Fixture (decoded size) | C 1-thr | C 8-thr | Rust 1-thr | Rust 8-thr | Peak RSS (C / Rust-8) |
|---|---:|---:|---:|---:|---:|
| `ojph-ht.jhc` (2717×3701, HTJ2K) | 385 ± 11 ms | 408 ± 10 ms | 450 ± 6 ms | **316 ± 8 ms** | 122 / 123 MB |
| `oht-ht.jhc` (~10 MP, HTJ2K)      | 373 ± 9 ms  | 407 ± 17 ms | 429 ± 8 ms | **308 ± 17 ms** | 122 / 124 MB |
| `Bretagne1_ht.j2k` (640×480)      | 31 ± 6 ms   | 38 ± 3 ms   | 44 ± 3 ms  | **27 ± 1 ms**  | 6.9 / 5.6 MB |

**Parity:** byte-exact — the decoded raster is identical to the C reference for
all fixtures at every thread count, with SSE2/AVX2/AVX-512 or scalar (only the
PGM header differs: the C tool emits an `#OpenJPEG` comment line, this CLI does
not).

**SIMD:** the MCT (RCT/ICT), the 5/3 vertical + horizontal inverse DWT, the 9/7
lifting steps, and the T1 dequantization / integer paths use hand-ported
**SSE2 + AVX2 + AVX-512 kernels**, runtime-dispatched (`avx512f → avx2 → sse2 →
scalar`), with the scalar path as fallback on other CPUs/architectures. They are
**bit-exact** with the scalar path (OpenJPEG's own SIMD has no FMA and the same
operation order), locked in by per-kernel SIMD-vs-scalar equivalence tests.

**Reading the numbers (honest summary):**

- **Single-threaded, Rust is ~1.15–1.17× slower than C** on the 10 MP images
  (~1.4× on the tiny one, startup-dominated) — down from ~1.28× at SSE2, thanks
  to the AVX2/AVX-512 kernels (Rust's 512-bit DWT/T1 paths do more than gcc's
  256-bit auto-vectorization here). The remaining gap is mostly the HT block
  coder (no SIMD in either codebase) and untuned scalar hot loops.
- **Rust's threading scales ~1.4×**, so **Rust at 8 threads is the fastest
  configuration on every fixture** — 316 ms vs C's best 385 ms on `ojph-ht` — and
  beats C at any thread count.
- **C's `-threads` barely helps these HTJ2K decodes** (flat to slightly slower):
  user-time roughly doubles but wall time doesn't drop — poor parallel efficiency
  on this workload, whereas the Rust pool converts the extra cores into speedup.
- **Peak RSS is on par** (within ~1%); on the small image the Rust decoder uses
  noticeably less (5.6 vs 6.9 MB).

## Usage

CLI (`openjp2`) exposes the decode side:

```sh
target/release/openjp2 info   input.j2k                 # codestream / image info
target/release/openjp2 decode input.j2k  output.pgm     # .pgm (gray) or .ppm (RGB)
target/release/openjp2 decode input.jp2  output.ppm  --threads 4
```

### Library API

The safe facade in [`openjp2::openjp2::api`](src/lib/api.rs) wraps the codec in a
small `Decoder` / `Encoder` / `Format` surface:

```rust
use openjp2::openjp2::api::{Decoder, Encoder, Format};

// decode
let bytes = std::fs::read("in.jp2")?;
let format = Format::detect(&bytes).unwrap_or(Format::J2k);
let image = Decoder::new(format)?.with_threads(4).decode(bytes)?;
println!("{}x{}, {} comps", image.x1 - image.x0, image.y1 - image.y0, image.numcomps);
// pixels: image.comps_storage[c].data_storage  (Vec<i32>, one per component)

// encode (see examples/encode.rs for building `image` + `params`)
let codestream: Vec<u8> = Encoder::new_j2k().encode(&mut params, &mut image)?;
```

Runnable end-to-end examples live in [`examples/`](examples/):

```sh
cargo run --release --example encode -- out.j2k   # synthesize -> encode -> verify round-trip
cargo run --release --example decode -- out.j2k out.ppm   # decode -> info + write PNM
```

The lower-level `opj_*` entry points (mirroring the upstream C API shape) remain
available in `src/lib/openjpeg.rs` (`opj_setup_decoder`, `opj_read_header`,
`opj_decode`, `opj_setup_encoder`, `opj_encode`, …) for finer control.
Construct codec handles with `openjpeg::opj_create_decompress(CodecFormat::J2k)`
or `openjpeg::opj_create_compress(CodecFormat::J2k)` (or `CodecFormat::Jp2` for
JP2/JPH containers) rather than assembling `opj_codec_private` directly; the
codec payload and implementation modules are kept crate-private so the public
API does not expose translated internals.

## Architecture

One Rust module per upstream `.c`/`.h` basename under `src/lib/`: `j2k`
(codestream), `jp2` (file format), `dwt` (wavelet), `mct` (color transform), `mqc`
(arithmetic coder), `t1`/`t2` (tier-1/tier-2), `ht_dec` (HTJ2K), `tcd` (tile
coder/decoder), `pi` (packet iterator), `tgt` (tag tree), `cio`/`bio` (I/O),
`thread` (worker pool). Most translated implementation modules are crate-private;
the supported public surfaces are the safe `api` facade and the OpenJPEG-style
wrappers in `openjpeg`. The `openjp2` module is re-exported from `src/lib.rs`.

## Translation Source

- Upstream source directory: `openjpeg/src/lib/openjp2`
- Upstream git hash: `402ef5862195b177ea0a7788f2a6ef2804e62285`
- Initial scope: default core `OPENJPEG_SRCS` from `openjpeg/src/lib/openjp2/CMakeLists.txt`
- Excluded from initial scope: JPIP index-box files, bench/test/LUT generator files, CLI tools, wrappers, OpenJPIP, tests, and vendored third-party libraries.

## Translation Rules

- Preserve the original code organization under `src/lib`.
- Merge each original `.c`/`.h` basename into one Rust module, for example `bio.c` and `bio.h` become `src/lib/bio.rs`.
- Keep one Rust function stub for each input C function discovered in core scope.
- Map names systematically to Rust snake case. Duplicate C symbols from preprocessor alternatives receive a `_line_N` suffix and are pinned in `ccc_mapping.toml`.
- Treat new helper functions as bugs unless a later audit explicitly justifies them.
- Translate bottom up using `openjp2_core_order.csv` and CCC reports.
- Prefer real-world JPEG 2000 data for conformance tests.

## CCC Workflow

The repository includes `ccc_mapping.toml` for function and struct matching. The comparator is expected at:

```sh
/data/henriksson/github/claude/code-complexity-comparator/target/release/ccc-rs
```

Typical commands:

```sh
/data/henriksson/github/claude/code-complexity-comparator/target/release/ccc-rs analyze openjpeg/src/lib/openjp2 -l c --recurse -o c.full.json
python3 tools/filter_ccc_core.py c.full.json c.json
/data/henriksson/github/claude/code-complexity-comparator/target/release/ccc-rs analyze src/lib -l rust --recurse -o rust.json
/data/henriksson/github/claude/code-complexity-comparator/target/release/ccc-rs missing rust.json c.json --mapping ccc_mapping.toml
/data/henriksson/github/claude/code-complexity-comparator/target/release/ccc-rs order openjpeg/src/lib/openjp2 -l c --recurse -o openjp2_core_order.csv
```

Note: CCC directory analysis sees optional/test files in `openjpeg/src/lib/openjp2`; filter C reports with `tools/filter_ccc_core.py`, then use the checked-in `openjp2_core_order.csv` and path-pinned mapping for the current core scope.

## Real-World Conformance Plan

Use real JPEG 2000 codestreams and JP2 files before trusting translated codec logic:

- Start from upstream OpenJPEG non-regression inputs when available.
- Add public-domain or permissively licensed JP2/J2K fixtures that cover grayscale, RGB, multi-component, tiled, precincts, progression orders, reversible 5-3 DWT, irreversible 9-7 DWT, PLT/PPM/PPT markers, and high-throughput block coding.
- Compare Rust output byte-for-byte against the upstream C library for encode paths.
- Compare decoded sample buffers, image metadata, and error behavior against upstream C for decode paths.
- Keep fixture provenance and license notes beside each fixture.

## Citation

This project translates OpenJPEG. Cite the upstream project as:

> OpenJPEG Project. OpenJPEG: an open-source JPEG 2000 codec. https://www.openjpeg.org/

Also cite the exact upstream commit listed above when reporting translation results.

## License

The original OpenJPEG license has been copied to `LICENSE`.
