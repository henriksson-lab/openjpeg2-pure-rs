# libopenjp2-pure-rs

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
- **Refactor in progress:** crate-wide `unsafe fn` count reduced ~34% from the
  c2rust baseline; `#![deny(unsafe_op_in_unsafe_fn)]` is enforced. See
  `REFACTOR_ROADMAP.md` for the phased plan and current state.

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
- **Encode round-trip** (`tests/roundtrip.rs`, 9 configs): lossless
  encode→decode must be bit-exact; covers grayscale/RGB, 8/12/16-bit, ±MCT, and
  irreversible paths.

## Usage

CLI (`openjp2`) exposes the decode side:

```sh
target/release/openjp2 info   input.j2k                 # codestream / image info
target/release/openjp2 decode input.j2k  output.pgm     # .pgm (gray) or .ppm (RGB)
target/release/openjp2 decode input.jp2  output.ppm  --threads 4
```

The encode path is driven through the library API (and exercised by
`tests/roundtrip.rs`). Library entry points live in
`src/lib/openjp2/openjpeg.rs` (`opj_setup_decoder`, `opj_read_header`,
`opj_decode`, `opj_setup_encoder`, `opj_encode`, …), retaining the upstream C API
shape during the translation.

## Architecture

One Rust module per upstream `.c`/`.h` basename under `src/lib/openjp2/`: `j2k`
(codestream), `jp2` (file format), `dwt` (wavelet), `mct` (color transform), `mqc`
(arithmetic coder), `t1`/`t2` (tier-1/tier-2), `ht_dec` (HTJ2K), `tcd` (tile
coder/decoder), `pi` (packet iterator), `tgt` (tag tree), `cio`/`bio` (I/O),
`thread` (worker pool). The `openjp2` module is re-exported from `src/lib.rs`.

## Translation Source

- Upstream source directory: `openjpeg/src/lib/openjp2`
- Upstream git hash: `402ef5862195b177ea0a7788f2a6ef2804e62285`
- Initial scope: default core `OPENJPEG_SRCS` from `openjpeg/src/lib/openjp2/CMakeLists.txt`
- Excluded from initial scope: JPIP index-box files, bench/test/LUT generator files, CLI tools, wrappers, OpenJPIP, tests, and vendored third-party libraries.

## Translation Rules

- Preserve the original code organization under `src/lib/openjp2`.
- Merge each original `.c`/`.h` basename into one Rust module, for example `bio.c` and `bio.h` become `src/lib/openjp2/bio.rs`.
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
/data/henriksson/github/claude/code-complexity-comparator/target/release/ccc-rs analyze src/lib/openjp2 -l rust --recurse -o rust.json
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
