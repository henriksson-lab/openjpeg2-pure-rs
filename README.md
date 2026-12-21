# openjpeg2-pure-rs

Pure Rust translation of OpenJPEG `libopenjp2` for JPEG 2000 / HTJ2K.

* 2026-08-15: Faster API added
* 2026-08-01: CI added
* 2026-07-29: after many iterations, consider this crate ready for early adoption.

## Status

- Decodes and encodes J2K codestreams and JP2/JPH files.
- Supports reversible 5/3 and irreversible 9/7 DWT, RCT/ICT color transforms, MQ tier-1/tier-2 coding, and HTJ2K block decoding.
- Provides one clean public API in `openjp2`; translated OpenJPEG internals are not part of the supported public surface.
- Uses a pure-`std` worker pool for multi-threaded decode/encode.
- Uses runtime-dispatched SIMD on x86/x86_64 where available, with scalar fallbacks for other targets.

## Build

```sh
cargo build --release
cargo test
```

The `openjp2` CLI is built with the crate:

```sh
target/release/openjp2 info input.j2k
target/release/openjp2 decode input.j2k output.pgm
target/release/openjp2 decode input.jp2 output.ppm --threads 4
```

An internal DWT benchmark binary is excluded from default builds:

```sh
cargo run --release --features internal-benches --bin bench_dwt_rs -- -decode -check
```

## Library API

The public API is a `Decoder` and an `Encoder` builder working on in-memory byte slices ([`src/lib/api.rs`](src/lib/api.rs)); everything else is internal. See [CHANGELOG.md](CHANGELOG.md) for migrating from 0.1.

```rust
use openjp2::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent, Progression};

fn example(bytes: &[u8]) -> Result<(), openjp2::Error> {
    // Header only: geometry, resolution levels, layers, tile grid, ICC profile.
    let info = Decoder::new().inspect(bytes)?;
    println!("{}x{}, {} resolution levels", info.width, info.height, info.num_resolutions);

    // Full decode to i32 component planes (format auto-detected).
    let image = Decoder::new().threads(4).decode(bytes)?;
    let first_component: &[i32] = &image.components[0].data;

    // Half resolution of a region (region in full-resolution reference-grid coordinates).
    let part = Decoder::new()
        .reduce(1)
        .region(info.x0 + 256, info.y0 + 256, 512, 512)
        .layers(2) // decode at most two quality layers
        .decode(bytes)?;

    // Encode: lossless J2K by default; every setting is optional.
    let source = Image::new(
        1,
        1,
        ColorSpace::Greyscale,
        vec![ImageComponent::new(1, 1, 8, false, vec![128])?],
    )?;
    let codestream: Vec<u8> = Encoder::new().encode(&source)?;
    let lossy_jp2: Vec<u8> = Encoder::new()
        .format(Format::Jp2)
        .irreversible(true)
        .quality_layers(&[40.0, 20.0, 10.0])
        .progression(Progression::Rpcl)
        .tile_size(512, 512)
        .encode(&image)?;
    Ok(())
}
```

Decoded images carry the JP2 ICC profile (`Image::icc_profile`) and per-component channel types from the `cdef` box (`ImageComponent::channel_type`, e.g. `ChannelType::Opacity` for alpha); the JP2 encoder writes both back (ICC profile, or one opacity channel after the colour channels of an sRGB/sYCC/greyscale image; layouts it cannot signal are rejected with `Error::Unsupported`). All errors are `openjp2::Error`, whose message includes the codec's diagnostics.

Runnable examples:

```sh
cargo run --release --example encode -- out.j2k
cargo run --release --example decode -- out.j2k out.ppm
```

## Packed 8-bit Decode

For callers that need packed bytes instead of component planes, use `Decoder::decode_to_u8` (allocating) or `Decoder::decode_into_u8` (caller-owned buffer):

```rust
use openjp2::{Decoder, ExpectedImage, OutputFormat};
use std::num::NonZeroUsize;

fn packed(bytes: &[u8]) -> Result<(), openjp2::Error> {
    let rgb = OutputFormat::Interleaved8 {
        channels: NonZeroUsize::new(3).unwrap(),
    };
    let decoded = Decoder::new()
        // Optional: fail before decoding if the geometry is not what you expect.
        .expect_image(ExpectedImage::new().with_width(1024).with_height(768).with_components(3))
        .decode_to_u8(bytes, rgb)?;
    println!("{}x{} packed bytes", decoded.width, decoded.height);

    let mut buf = vec![0u8; decoded.pixels.len()];
    Decoder::new().decode_into_u8(bytes, rgb, &mut buf)?;
    Ok(())
}
```

`reduce`, `region`, `layers` and `components` apply to the packed calls as well.

Packed decode does not apply color conversion automatically. For example, YCbCr codestream components are emitted as Y, Cb, Cr unless the caller explicitly converts them (see `openjp2::convert`).

Samples are clamped to 0..=255 without precision scaling or signed offset, so components deeper than 8 bits (or signed ones) saturate; use the component-plane `Decoder::decode` API for those. For JP2 files with a palette the output channels are the palette channels.

## Validation

The test suite includes unit tests, lossless encode/decode round trips, and a decode parity gate against fixture baselines captured from the OpenJPEG C reference:

```sh
cargo test
bash tools/parity_check.sh
```

The decoder is byte-exact against the C reference on the checked fixture set, except for a known +/-1 rounding difference on some 9/7 lossy images caused by floating-point operation ordering.

## Known differences from OpenJPEG

Output on valid, conformant codestreams is intended to be byte-exact with OpenJPEG (see Validation).
Deliberate differences:

- **Malformed or hostile input** returns an error instead of reproducing upstream crashes, heap
  overflows, out-of-bounds reads, infinite loops or header-driven multi-gigabyte allocations. Where
  upstream merely warns and continues (e.g. a corrupt code-block is zeroed), that tolerance is kept.
- **HTJ2K region decoding** (`Decoder::region`) returns the decoded samples; upstream returns
  a flat (all mid-grey) region for HT code-blocks.
- **MQ encoder output buffer**: tiny code-blocks with many terminated passes (e.g. `TERMALL`) no longer
  overflow the code-block buffer (upstream issue #1283); the buffer grows instead.
- **Custom multi-component transforms** (MCT/MCC markers) require every affected component to hold
  enough samples; upstream checks only the first three and can overflow the heap.
- **Matrix inversion** for custom MCT treats a zero or NaN final pivot as singular instead of producing
  an inf/NaN matrix.
- **Precinct indices** outside the precinct grid in RPCL/PCRL/CPRL progressions are skipped instead of
  being accessed out of bounds.
- **Packet headers** with a zero pass count, or more than 8192 segments in one code-block, are rejected
  (upstream loops forever allocating segments).
- **User-supplied fixed-quality layer matrices** (`cp_matrice`) that decrease from one layer to the next
  are clamped instead of reading out of bounds.
- **Encoder parameter validation**: invalid images and options (e.g. precision outside 1..=24, more than
  100 rates, out-of-range resolution counts) return an error up front.
- **Colour transform with mixed precision**: `Encoder::mct(true)` requires the first three components to
  share geometry and precision (upstream silently produces a lossy "lossless" stream).
- **JP2 headers for mixed signed/unsigned components**: a per-component bit-depth (`bpcc`) box is
  written whenever signedness differs; upstream only checks the bit depth and labels every component
  unsigned.
- **Signed palette entries** (`pclr`) are sign-extended; upstream copies the raw bits (e.g. `0xFF`
  decodes as 255 instead of -1).
- **Tiled encoding with an image origin that is not a multiple of a component's sub-sampling** works;
  upstream computes the component row width one too small and reads out of bounds.
- **Tile-parts with LRCP/RLCP progression** iterate only the precincts each resolution has; upstream
  either fails the encode or writes stray packets that make the tile undecodable, so output differs
  in those cases.
- **1-pixel-wide tiles at odd positions** are encoded correctly; upstream's encoder gets them wrong, so
  output differs there.
- **Codestream limits**: more than 255 (or zero) tile-parts per tile is an encode error (upstream writes
  wrapped `TPsot`/`TNsot`), and a SIZ marker with more than 2^22 tiles × components is rejected
  (upstream would allocate gigabytes of tile parameters).
- **Internal encoder call order** is enforced (start → encode → end); upstream's behaviour on misuse is
  undefined. Not reachable through the public API.
- **Floating-point reference**: irreversible (9/7, ICT) arithmetic follows OpenJPEG's Release build,
  which is compiled with `-ffast-math` and evaluates some expressions in a different order than the C
  source. A C build without `-ffast-math` can differ from both in the last bit, and hence in rate
  allocation choices.

## Benchmarks

The repository includes `tools/benchmark.sh` for comparing the Rust CLI with OpenJPEG `opj_decompress`. Current local results show:

- Rust single-threaded decode is usually somewhat slower than optimized C on large HTJ2K fixtures.
- Rust multi-threaded decode scales better on the tested HTJ2K fixtures and is faster than C at 8 threads there.
- Peak RSS is comparable to the C reference on the tested fixtures.

Benchmark results are hardware-sensitive. Re-run the script on the target machine before making performance claims.

## Translation Source

- Upstream project: OpenJPEG, `openjpeg/src/lib/openjp2`
- Upstream git hash: `402ef5862195b177ea0a7788f2a6ef2804e62285`
- Initial scope: core `OPENJPEG_SRCS` from OpenJPEG's `src/lib/openjp2/CMakeLists.txt`

## Citation

This project translates OpenJPEG. You can cite the upstream project as:

> OpenJPEG Project. OpenJPEG: an open-source JPEG 2000 codec. https://www.openjpeg.org/

If you use our translation, we recommend that you also cite the precise version you use. If you link to [crates.io](http://crates.io), you can cite the version number;
but if you link to our Git repository, for reproducibility, it is better that you provide the URL to the repository and git hash (Github lists it high up on the page as 7 letters, under Code button, e.g. '21751cd')

In addition, we appreciate if you cite the paper below describing the translation approach. If for some reason you struggle with journal citation limits, please prioritizing citing the original software over our translation paper.

> Johan Henriksson. Static analysis-guided agentic AI translation enables Rust as a full stack bioinformatics language. arXiv:2608.13029, 2026. https://doi.org/10.48550/arXiv.2608.13029


## License

2-clause BSD. See `LICENSE`
