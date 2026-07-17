# libopenjp2-pure-rs

Pure Rust translation scaffold for the core `libopenjp2` library from OpenJPEG.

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
