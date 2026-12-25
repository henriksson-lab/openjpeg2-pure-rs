# openjpeg2-pure-rs

Pure Rust translation of OpenJPEG `libopenjp2` for JPEG 2000 / HTJ2K.

* 2026-12-23 — **Breaking API changes since 0.1**. Encoder and decoder builders replace options structs. `ImageComponent::data` now uses `Samples` for up to 38 bits per sample. See the [migration guide](CHANGELOG.md).
* 2026-08-15: Faster API added
* 2026-08-01: CI added
* 2026-07-29: after many iterations, consider this crate ready for early adoption.

## This is an LLM-mediated faithful translation, not the original code

* You can [see how we approach translations here](https://github.com/henriksson-lab/rustification)
* In short, we mostly agree with [this manifesto](https://rewrites.bio/)
* **Check the original GitHub pages for information about the package**. This README is kept sparse on purpose. It is not meant to be the primary source of information.
* Translations are not endorsed by the original authors unless otherwise noted. **Do not send bug
  reports to the original developers**. Use the Rust translation GitHub issues page instead.
* If this is scientific code and you use it for your research:
  * Please cite the original authors
  * Behavior is not guaranteed to be the same as the original version. Be sure to specify the git commit hash of the Rust translation
  * If you like our translations, feel free to also cite [our preprint](https://doi.org/10.48550/arXiv.2608.13029)

## Status

- Decodes and encodes J2K codestreams and JP2/JPH files.
- Supports reversible 5/3 and irreversible 9/7 DWT, RCT/ICT color transforms, MQ tier-1/tier-2 coding, and HTJ2K (ITU-T T.814 | ISO/IEC 15444-15) block decoding and encoding (`Encoder::high_throughput`).
- Decodes the JPEG 2000 Part 2 (ITU-T T.801) wavelet extensions ATK (arbitrary kernels), DFS and
  ADS (arbitrary decompositions), SSO and TSSO (single sample and tile overlap), CBAP (code-block
  anchor points), arbitrary-shape regions of interest and precinct-dependent quantization (QPD/QPC); see "Part 2
  wavelet extensions" below.
- Decodes the ISO/IEC 15444-2 (T.801) component and sample extensions: multiple component
  transforms (MCT/MCC/MCO/CBD), variable DC offset, non-linear point transforms, variable deadzone
  and trellis coded quantization, visual masking; reads JPX files (several codestreams, fragment
  tables, reader requirements, opacity and chroma keys, compositing layers and composition
  instructions). See "Part 2 component and sample extensions" below.
- Encodes Part 2 codestreams through `Encoder::part2(Some(Part2::new()...))`: ATK kernels, DFS/ADS
  decompositions, SSO, TSSO, CBAP, arbitrary ROI, QPD/QPC, DCO, NLT, array-based and wavelet-based
  MCT, deadzone and TCQ, visual masking; see "Part 2 encoding" below.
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

    // Full decode to component planes (format auto-detected). Samples are
    // `Samples::I32` up to 31 bits per sample, `Samples::I64` for 32 to 38.
    let image = Decoder::new().threads(4).decode(bytes)?;
    let first_sample: Option<i64> = image.components[0].data.get(0);
    if let Some(samples) = image.components[0].data.as_i32() {
        println!("{} i32 samples, first {first_sample:?}", samples.len());
    }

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
    // HTJ2K (Part 15) block coding: lossless here; rates and layers work too.
    let htj2k: Vec<u8> = Encoder::new().high_throughput(true).encode(&image)?;
    Ok(())
}
```

Quality layers accumulate. Supply compression ratios in decreasing or equal order, for example
`[40.0, 10.0, 0.0]`. Ratios from 0 through 1 all request an unrestricted byte budget.
The encoder rejects a later layer that requests a smaller cumulative budget.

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

The decoder is byte-exact against the C reference on the checked fixture set. Beyond the fixtures,
randomized differential runs against OpenJPEG 2.5.4 (`tools/diff_c.sh`; about 230,000 decodes with
random reduce/region/layer/component settings, and 88,000 encoder configurations) found no
differences on valid input other than those listed below.

ITU-T T.803 | ISO/IEC 15444-4 conformance (the Part 1 codestreams `p0_*`/`p1_*` in classes 0 and 1, the
JP2 files `file1..9.jp2`, and openjpeg-data's Kakadu/Richter files; all pass, the peak error and MSE are
printed per component) runs against a local copy of the test data:

```sh
tools/conformance.sh /path/to/openjpeg-data      # uses input/conformance and baseline/conformance
```

### ISO/IEC 15444-1 features not supported

- **HT code-blocks beyond 30 bit-planes**: an HTJ2K code-block whose sub-band has M_b + ROI shift
  > 30 bit-planes is a decode error (as upstream), and HT encoding of components the 32-bit pipeline
  cannot hold (see "Wide samples" below) is refused. Part 1 (EBCOT) code-blocks have no such limit.
- **Part 2 extensions with samples beyond 31 bits** (or deep coefficients needing the wide pipeline),
  custom multiple component transforms of such components, and tile-by-tile encoding
  (`opj_write_tile`) of them are clean errors.
- **Tile-components wider or taller than 2^31 - 1 samples** are rejected (decode and encode).
  Reference-grid coordinates (image and tile offsets and sizes) may use the full SIZ range up to
  2^32 - 1 (T.800 Table A.9; upstream rejects coordinates of 2^31 and above); only the extent of a
  single tile-component is limited, which for tiled images (at most 65,535 tiles) is no practical
  restriction.
- **More than 2^22 tiles x components** (e.g. 16,384 components in more than 256 tiles) are rejected
  to bound header-driven allocations.

### Wide samples (precision up to 38 bits)

SIZ precisions of 1 to 38 bits (T.800 Table A.11) are decoded and encoded. Components of up to 31
bits are returned as `Samples::I32`, wider ones (and JP2 palette columns wider than 31 bits, up to
the 38 bits a PCLR box allows) as `Samples::I64`. Tiles that need more than 32-bit arithmetic go
through a separate 64-bit pipeline (tier-1 on `i64` coefficients with up to 62 bit-planes, Annex D;
dequantization, Annex E; 5-3 DWT on `i64` and 9-7 on `f64`, Annex F; RCT / ICT and DC level shift,
Annex G); every other tile is decoded and encoded exactly as before. Decoding selects it for
components wider than 31 bits and for code-blocks with 31 or more bit-planes (e.g. reversibly coded
28- to 31-bit samples). Reversible Part 1 encoding with a wavelet transform uses the wide pipeline
from 24 bits, or 23 bits with the reversible colour transform. Without a wavelet transform it switches
above 25 bits. HT and Part 2 encoding reject reversible coefficients that would overflow the 32-bit
tier-1 input. Irreversible encoding uses the wide pipeline when `prec - 1 + log2(N_LL) + 6 >= 31`
(above 20 bits at the default 5 decomposition levels). The wide pipeline decodes a whole
tile-component before cropping the requested region and runs single-threaded.

- **Representable range**: Mb = G + εb − 1 is at most 7 + 31 − 1 = 37 bit-planes (Table A.30, the 5-bit
  exponent and 3-bit guard-bit fields). The encoder clamps exponents to 31 and moves the excess into
  guard bits (reversible) or a larger step size (irreversible); reversible data whose coefficients
  still need more bit-planes (e.g. the most negative 38-bit value, magnitude 2^37, or full-range 38-bit
  data through a wavelet transform) is refused ("Not enough guard bits"). Irreversible coding of such
  components quantizes with step sizes of up to about 2^(prec − 31).
- **Max-shift ROI** with more than 30 bit-planes (e.g. shift 14 or more on 16-bit samples) is decoded
  per code-block with 64-bit coefficients. Beyond 62 bit-planes (RGN shift + code-block bit-planes)
  the top 62 are decoded: ROI coefficients exactly, background coefficients without their lowest
  bit-planes. The encoder accepts any RGN shift up to 62 bit-planes.

## Known differences from OpenJPEG

Output on valid, conformant input is byte-exact with OpenJPEG wherever OpenJPEG's output is correct
(the reference is OpenJPEG's Release build, see "Floating-point reference" below). Upstream bugs are
not reproduced. Deliberate differences:

### General

- **Malformed or hostile input** returns an error instead of reproducing upstream crashes, heap
  overflows, out-of-bounds reads, infinite loops or header-driven multi-gigabyte allocations. Where
  upstream merely warns and continues (e.g. a corrupt code-block is zeroed), that tolerance is kept.
- **Floating-point reference**: irreversible (9/7, ICT) arithmetic follows OpenJPEG's Release build,
  which is compiled with `-ffast-math` and evaluates some expressions in a different order than the C
  source. A C build without `-ffast-math` can differ from both in the last bit, and hence in rate
  allocation choices.
- **Per-tile decoder state is created lazily**, for the tiles present in the stream; upstream
  allocates parameters for every declared tile when reading SIZ (a 270-byte header declaring 65,535
  tiles × 64 components costs upstream 5 GB). A SIZ marker with more than 2^22 tiles × components is
  rejected.
- **`Decoder::max_memory`** bounds the decoder's working memory (not in upstream). It is off by
  default; set it when decoding untrusted files, whose headers can declare enormous images.
- **`Decoder::region`** must lie inside the image; `opj_decompress` clamps an oversized region with a
  warning.

### Decoding

- **ROI with selective arithmetic coding bypass**: the raw passes start with the fifth bit-plane
  coded in the code-block, counted from `roishift + numbps` (T.800 D.6); upstream counts from
  `numbps` and decodes such code-blocks (RGN shift with code-block style bit 0) to wrong samples.
- **Samples beyond 31 bits and deep code-blocks** are decoded (see "Wide samples"); upstream rejects
  precisions above 31 bits and code-blocks with M_b + ROI shift > 30.
- **HTJ2K region decoding** returns the decoded samples; upstream returns a flat (all mid-grey) region
  for HT code-blocks.
- **Layered HTJ2K**: refinement (SigProp/MagRef) passes that arrive in a later quality layer than the
  cleanup pass start their own codeword segment, as ISO 15444-15 requires; upstream appends them to the
  cleanup segment and misparses the packet header.
- **HTJ2K placeholder passes and multiple HT sets** (ISO 15444-15 Annex B, e.g. quality-layered
  streams transcoded by Kakadu) are decoded, using the last non-empty HT set; upstream fails ("more
  than 3 coding passes") or misparses the packet headers.
- **HTJ2K MIXED code-blocks** (code-block style HT|MIXED: HT and Part 1 code-blocks in one
  tile-component, told apart per code-block as ISO 15444-15 A.4 specifies) and **ROI (RGN) with HT
  code-blocks** are decoded; upstream rejects both. HT code-blocks whose magnitude bits would exceed
  the sub-band's M_b bit-planes are an error (S_blk >= M_b) or lose the refinement passes below the
  LSB, as upstream does; OpenJPH decodes them into fractional bit-planes. A zero-length HT
  refinement segment (Z_blk = 1) is accepted silently; upstream warns that it is malformed.
- **HT MEL stuffing check** always covers the first 4 MEL bytes; upstream checks 1–4 bytes depending on
  the buffer's memory alignment, so it accepts or rejects some malformed HT code-blocks unpredictably.
- **PPM packet headers** are assigned to tiles by tile-part, so region decodes of multi-tile images,
  interleaved tile-parts and tiles out of codestream order decode correctly; upstream reads them
  through one running cursor and misdecodes or fails.
- **A last tile-part with `Psot = 0`** outside the decode region is skipped; upstream decodes it as an
  out-of-area tile and fails.
- **Tile-parts with `TNsot = 0` plus TLM**: region decodes decode every intersecting tile; upstream
  fails or leaves tiles undecoded.
- **COC/QCC** take precedence over a COD/QCD read later in the same header, as the standard says;
  upstream lets the later marker win.
- **A POC in a tile-part header** replaces the main-header POC for that tile; upstream appends to it
  and decodes the tile in the wrong packet order.
- **More than 31 progression order changes** per tile (up to 65,535; the standard bounds them only by
  the POC marker length) are decoded; upstream rejects them.
- **`reduce` 32** (all 32 decomposition levels discarded) is accepted for 33-resolution streams.
- **An RGN marker with a reserved style** (Srgn != 0) is an error; upstream decodes it as max-shift.
- **Tile-components without samples** (e.g. a 2-pixel-wide edge tile of a component with `dx = 3`) are
  skipped; upstream fails the whole decode.
- **A 9/7 tile-component that is empty at the requested reduce level** is skipped; upstream fails the
  whole decode.
- **Matrix inversion** for custom MCT treats a zero or NaN final pivot as singular instead of producing
  an inf/NaN matrix.
- **Precinct indices** outside the precinct grid in RPCL/PCRL/CPRL progressions are skipped instead of
  being accessed out of bounds.
- **Packet headers** with a zero pass count, or more than 8192 segments in one code-block, are rejected
  (upstream loops forever allocating segments).

### Part 2 wavelet extensions (ITU-T T.801)

Upstream rejects these codestreams. Implemented from T.801 (08/2002), the only edition that was
available; the later editions were not consulted.

- **ATK** (Annexes G/H): reversible (integer, `>> ε` rounding with `β`) and irreversible (f64) lifting
  kernels, whole-sample symmetric (WS) and arbitrary (ARB) ones, symmetric or constant extension,
  ATK markers in the main or a tile-part header. Lifting steps are applied **in marker order, the
  first one updating the parity given by `m_init` and the parities alternating**: this is what the
  Kakadu and KHW-encoder conformance streams use (`atk_rev_53_rounding` is only bit-exact this way),
  whereas the 2002 text indexes the steps the other way round. The irreversible high-pass band is
  scaled by half the kernel's analysis high-pass gain at Nyquist (Kakadu's convention, required by
  `atk_irv_k`, whose `K` does not normalise the kernel); for a normalised kernel this equals the
  standard's `1/K`. Part 2 tile-components use the sub-band gains of T.800 Table E-1 and decode the
  irreversible transform in f64, so a Part 1 9/7 stream re-signalled through an ATK can differ by ±1
  from the Part 1 decode (which follows OpenJPEG's f32 arithmetic).
- **DFS** (Annex F): per-level splits (both, horizontal only, vertical only) with per-axis resolution
  sizes (F-1), HX/XH sub-bands (HL/LH contexts, Table F.1), unhalved precinct and code-block
  partitions in an unsplit direction (Table F.2) and derived quantization with `n_b` of Table F.2.
  Levels past the end of the DFS list repeat its last entry (Figure F.11); a level that splits neither
  way is rejected. Table A.9 does not say where the level count NL comes from when the COD/COC
  levels byte names a DFS: chosen here, the number of precinct sizes minus one when they are
  signalled; otherwise a COC takes the COD's NL and a COD the element count of its DFS marker.
  Reduced images have per-axis sizes. Derived quantization (E-5) of a sub-band with an odd number of
  single-direction levels uses the half-integer exponent `n_b = n + 1/2` of Table F.2.
- **ADS** (A.3.4, Annex F, Table F.2, Figure F.13): further splits of the high-pass sub-bands, sub-band
  trees from the DFS and ADS markers (named by tile-part COD/COC only, Table A.9), band coordinates,
  gains and step sizes per leaf.
- **SSO** (Annex I.3; COD/COC SPcod bit 15, cells 2^XC x 2^YC): odd samples are always lifted (I-18 and
  I-19 carry no cell condition; a cell size 1 is treated as 2); the samples on the cell grid keep
  their values for reversible kernels, and for irreversible ones are scaled by `B_t / B_(t-2)` in the
  even-parity steps only. A whole-sample symmetric kernel is required.
- **TSSO** (I.4, SPcod bit 14 with Hovlp/Vovlp bits 12/13; one value per codestream, a differing
  COD/COC is an error): each tile-component is extended by one sample on the overlapping side
  (I-46 to I-49) and transformed with the SSO lifting over the extended rectangle; the image samples
  of a tile are those of its Part 1 rectangle (I.4.3), the extra row/column is decoded and dropped.
- **TBDWT** (SPcod bit 11) is rejected with a clean error: T.801 (08/2002) defines the bit (Table
  A.11) but no procedure for it. Later editions could not be obtained.
- **CBAP** (Annex I.2, Scod bits 3/4): the precinct grid of each resolution is anchored at the
  anchor point; a band's precinct starts at `(p - z)/2 + z` (low-pass) or `(p - z)/2` (high-pass) in a
  split direction (I-3 read with `p` relative to the anchor), code-blocks at the band precinct anchor.
  Only LRCP/RLCP progressions are allowed with CBAP (position-driven ones, also in POC, are errors,
  as is CBAP with ADS).
- **Arbitrary ROI** (Annex L; RGN `Srgn` 1 rectangle, 2 ellipse, needs Rsiz ROI): the mask is mapped
  to the reference grid through the component sub-sampling, carried through the transform by
  max-dilation of `max_i(s_i M_i)` (L.3), and each code-block is decoded with `s_Max - s_Min` extra
  bit-planes, coefficients shifted down by their `map - s_Min`. The ellipse follows L-10 literally
  (`XB`, `YB` are the semi-axes); `Crgn` is 8- or 16-bit by segment length; the Part 1 max-shift and
  Annex L in one component are an error (L.4.1).
- **QPD/QPC** (A.3.11/A.3.12, Rsiz PPQ, else ignored with a warning): per-precinct step sizes (8-bit
  `PLqpd`, `lev` = resolution number), precedence tile QPC > tile QPD > (tile QCD/QCC of the
  component) > main QPC > main QPD; derived style uses one `(epsilon0, mu0)` with E-5.
- Part 2 tile-components are always reconstructed whole (a region decode cuts the window from the
  full tile), so region decoding does not save work on tiles that use them.
- **Grok divergences** (Grok 'grk_decompress' was the cross-check decoder; it decodes neither ADS,
  SSO, CBAP nor arbitrary ROI): its constant extension (CON) ignores the step parity, which H.2.4.3
  specifies per parity, so Haar kernels at odd sizes differ; its QCD step-count check rejects some
  valid DFS streams (horizontal-only levels); its derived step sizes for DFS bands differ.

### Part 2 component and sample extensions (ITU-T T.801)

Upstream (and Grok) reject `COD` multiple component transform values other than 0 and 1, so they
decode none of these codestreams (including what `opj_compress -m` writes); upstream's MCO/CBD
handling only zeroed the DC level shift and overwrote the SIZ precisions. Implemented from T.801
(08/2002); later editions (2021, 2023) could not be obtained, so features they added (e.g. further
NLT types) are not supported (unknown `Tnlt` values are ignored). The encoder side is described in
"Part 2 encoding".

- **Multiple component transforms** (Annex J, Rsiz MCT bit, `COD` SGcod 2/4/6): MCT, MCC and MCO
  marker segments in the main and tile-part headers (tile values override), series segments
  (`Zmct`/`Zmcc`), several collections per stage and several stages, array-based decorrelation and
  dependency transforms (reversible and irreversible, all element types, offsets) and wavelet-based
  transforms (J.3.2, Table A.39) with the 5-3 and 9-7 kernels or any ATK kernel (`Tmcc` kernel
  index > 1, tile-part ATK before main header ATK; symmetric extension), decomposed `NL` levels
  along the component axis. A CBD marker
  segment defines the decoded image: its component count and depths, sample grid of the codestream
  component each derives from; `Decoder::components` selects reconstructed components. The
  transform inputs are not clipped to the SIZ depths. The reversible decorrelation follows J-4/J-5
  literally (row l carries its scale at column N-1-l); the informative forward equations print
  `oi = 1` for the default offsets, 0 is used.
- **Variable DC offset** (Annex B, DCO) of all four types replaces the Part 1 level shift, after the
  Part 1 RCT/ICT.
- **Non-linear point transforms** (Annex K, NLT): gamma (Equation K-2 on normalised values; the
  scaled form K-3 to K-5 is not used, it disagrees for exponents other than 1) and LUT styles;
  component values take precedence over the default (65535) value, tile over main header. The decoded
  image reports the NLT output depths.
- **Variable deadzone quantization** (Annex C, Sqcd/Sqcc styles 3, 4, 5): reconstruction moves
  towards zero by nz·Δ for both signs (the 2002 text prints `- nz` for negative indices, which is
  not symmetric).
- **Trellis coded quantization** (Annex D, styles 9, 10): full trellis dequantization (D.4.1, r = 0.125
  for |q| <= 2) when every coding pass of a code-block is decoded, approximate dequantization (D.4.2)
  otherwise.
- **Visual masking** (Annex E, VMS): applied before the inverse DWT; such tiles are decoded whole (a
  region decode crops the result).
- The deadzone and TCQ step-size index of a sub-band follows the DFS band layout. Grok ignores DCO
  and NLT (it decodes them with the Part 1 level shift and no NLT) and rejects `COD` MCT 2 and the
  deadzone / TCQ quantization styles.

### Part 2 encoding (ITU-T T.801)

`Encoder::part2(Some(Part2::new()...))` writes Part 2 codestreams (Rsiz bit 15 plus the capability
bits used); every option round-trips through this crate's decoder, and only that decoder reads them
all. Options apply to every tile and component.

- `kernel(WaveletKernel)`: ATK marker (built-in 5-3, 13-7, Haar, irreversible 5-3 / 9-7, or a custom
  `LiftingKernel`; its reversibility replaces `Encoder::irreversible`). `decomposition(&[Split])`:
  DFS; `sub_levels(..)`: ADS (written in each tile-part header). Step sizes are computed from the
  synthesis basis norms of each leaf band (f64); `derived_quantization(true)` signals only the first.
- `single_sample_overlap(xc, yc)`: SSO (needs a whole-sample symmetric kernel);
  `tile_overlap(h, v)`: TSSO, which needs the tile size to be a multiple of `R·2^NL` and the tile
  origin to be `1 - overlap` modulo that (I-50/I-51);
  `code_block_anchor(zx, zy)`: CBAP (LRCP/RLCP only); `precincts(..)`.
- `region_of_interest(shift, RoiRegion)`: Annex L rectangle / ellipse (RGN Srgn 1/2, all components).
  Coefficients are shifted up by `map - s_Min` per code-block and the rate allocation weighs ROI
  coefficients by `4^map`, so they are coded first. Not with HTJ2K code-blocks.
- `dc_offsets(&[i16])`: DCO (16-bit), subtracted in place of the DC level shift.
- `nonlinearity(Nonlinearity)`: NLT gamma or LUT for all components, `component_nonlinearity(c,
  ..)` for one (written as a component NLT, which takes precedence); at most 16 bits, and the
  components covered by the default must share a depth. The encoder applies the inverse of the
  decoder's (non-decreasing) mapping by search, so steep parts of a curve cannot reach every output
  value.
- `component_transform(ComponentTransform)`: array-based MCT (one MCO stage, one collection over all
  components, CBD with the input depths): irreversible decorrelation (the forward matrix is given,
  its inverse signalled), irreversible dependency, reversible dependency, reversible decorrelation
  (`ReversibleDecorrelation`, the J-4 to J-6 lifting matrix; the forward pass is its exact inverse),
  and wavelet-based (`Wavelet { kernel, levels, offset }`: 5-3, 9-7 or any `WaveletKernel`, written
  as an ATK marker with index 3). The offsets re-add the DC
  level shift; codestream components are signed with the smallest depth that holds them. Raw
  codestreams only (a JP2 header would describe the codestream components).
- `quantization(Quantization::Deadzone(nz))`: Annex C, styles 3/4; `Quantization::Trellis`: Annex D,
  styles 9/10, the Viterbi search of Table D.2 with the decoder's reconstruction levels. Irreversible
  kernels only, not with HTJ2K code-blocks.
- `visual_masking(VisualMasking)`: Annex E (VMS for all components, irreversible, not with
  deadzone / TCQ). After the forward DWT the encoder applies E-1/E-2 with the neighbourhood mask the
  decoder rebuilds from the coded indices (same window, retained bits, minimum level and block
  boundary rule), coefficients in causal raster order. α < 1 widens the bins of large coefficients
  (E.2, Figure E.2): smaller streams with larger errors, as intended; α = 1 is close to lossless at
  full rate.
- `precinct_quantization(resolution, precinct, scale)` / `component_precinct_quantization(c, ..)`:
  QPD / QPC (A.3.11/A.3.12, expounded) with the sub-band step sizes of that precinct times `scale`;
  the encoder quantizes, codes (`M_b`) and rate-allocates those code-blocks with the precinct step
  sizes. Irreversible, not with deadzone / TCQ.
- None of the encoder options has an external oracle: Grok, the only other Part 2 decoder at hand,
  ignores DCO/NLT, rejects MCT 2 and styles 3/4/9/10, and does not decode ADS, SSO or CBAP.

### JP2 files

- **JPX** (T.801 Annex M): `Decoder::codestream(index)` selects a codestream, numbered over the
  Contiguous Codestream and Fragment Table boxes in file order (M.11.3); it is decoded with the JP2
  header's colour information (Codestream Header boxes are not read). Fragment Table boxes may place
  fragments in the file (any order) or in other files: those are read only from local files the
  caller maps with `Decoder::data_reference(index, path)` (URLs in the Data Reference box are never
  opened; an unmapped reference is an error naming its URL). The Reader Requirements box (M.11.1) is
  reported in `ImageInfo::reader_requirements` (malformed: ignored with a warning). In the first
  Compositing Layer Header box, channel roles apply when the selected codestream alone makes up
  the layer (codestream 0 by default, or the stream specified by `creg`). An Opacity box or Channel
  Definition box replaces the JP2 header's channel definitions. Otyp 0/1 marks the last channel as
  (premultiplied) opacity.
  Otyp 2 (chroma key) is reported as `ImageInfo::chroma_key` and applied: the decoded image gets an
  extra `ChannelType::Opacity` component (precision of the first channel; 0 where every channel
  equals the key, the maximum elsewhere), which the packed outputs see like any component (e.g.
  `OutputFormat::Rgba8 { alpha: AlphaMode::FromComponent(3) }`). `Decoder::apply_chroma_key(false)`
  turns this off; it is also skipped with `Decoder::components` or channels of different sizes.
  `colr` method 3 (any ICC) exposes its profile like method 2.
- **Compositing and animation**: `Decoder::inspect` fills `ImageInfo::jpx` (`JpxInfo`, also
  `JpxInfo::parse(&bytes)`) for files with several codestreams or any Compositing Layer Header,
  Composition or Reader Requirements box: each compositing layer (M.11.7) with its codestreams and
  registration (creg, M.11.7.7; without one, codestream i for layer i per M.5.1.1), channel
  definitions, opacity and label; the Composition box (M.11.10) with the render area, loop count
  and every Instruction Set (Ityp, REPT, TICK, each instruction's offset, size, crop, LIFE,
  PERSIST, NEXT-USE with the defaults of absent fields). `Composition::schedule(num_layers)` lists
  the instructions in execution order with the layer each renders (the assignment rule of
  M.5.3.2.2). Each layer's codestreams decode with `Decoder::codestream`. The library does not
  render the composition itself: M.5.3 leaves the scaling (resampling) of instructions, colour
  conversion between layers in different colour spaces and the display timing to the reader, so
  there is no single specified result to produce. Callers blend with M-1/M-2. Codestream Header
  boxes, cross-references and Association / Label boxes outside layers are not interpreted. Table
  M.38 puts the LIFE/PERSIST/NEXT-USE flag at Ityp bit 2 and Table M.40 at bit 3; bit 2 is used.

- **Component mapping (`cmap`)**: every entry is an output channel, so direct-mapped channels (e.g. an
  alpha channel, or a component mapped more than once) can appear anywhere in the output.
  Palette columns follow the order specified by `cmap`. Upstream reads only as many entries as
  there are palette columns and drops the rest. More than 16384 output
  channels is an error.
- **Direct-mapped channels in palette images** keep their component's precision and sign; upstream
  labels them with the bit depth and sign of the palette column with the same index.
- **Palette (`pclr`) entries** support 1 to 38 bits. Columns wider than 31 bits decode to
  `Samples::I64`. Upstream reads at most 4 bytes per entry and misreads the rest of the
  palette when entries exceed 32 bits.
- **Signed palette entries** are sign-extended; upstream copies the raw bits (`0xFF` decodes as 255
  instead of -1).
- **An empty ICC profile** in a `colr` box decodes as "no profile"; upstream rejects the file.
- **Mixed signed/unsigned components**: a `bpcc` box is written whenever signedness differs; upstream
  only checks the bit depth and labels every component unsigned.
- **A contiguous codestream box of 4 GiB or more** is an encode error; upstream writes a truncated box
  length and so a corrupt file.

### Encoding

- **Tile output buffer**: where upstream fails with "insufficient output buffer" (low-precision noisy
  images, `TERMALL`, ROI, tiles larger than the image), the tile is re-written into a larger buffer;
  output is identical wherever upstream succeeds.
- **MQ encoder code-block buffer**: tiny code-blocks with many terminated passes (e.g. `TERMALL`) no
  longer overflow the code-block buffer (upstream issue #1283); the buffer grows instead.
- **1- and 2-pixel-wide edge tiles, and sub-sampled components with empty resolutions**, are encoded
  correctly; upstream's output there is not lossless.
- **Tiled encoding with an image origin that is not a multiple of a component's sub-sampling** works;
  upstream computes the component row width one too small and reads out of bounds.
- **Tile-parts**: LRCP/RLCP iterate only the precincts each resolution has, and RPCL/PCRL/CPRL with
  per-resolution precincts write every packet; CPRL/position tile-parts on tiles whose origin is off
  the precinct grid start at the tile origin; spare tile-parts are empty; later progressions honour
  tile-part splitting. Upstream fails the encode or writes missing, duplicated or stray packets in
  these cases.
- **Progression order changes (POC)**: a later progression that raises the end layer writes its new
  layers, overlapping progressions don't repeat packets, per-tile POCs are taken from the tile's own
  entries, and a progression that runs out before its last tile-part leaves the rest empty. Upstream
  writes missing or duplicated packets that desynchronize decoders. A tile whose packets would still be
  written twice is an encode error.
- **Cinema 4K progression changes** cover all components; upstream drops packets of components after
  the third.
- **Precinct sizes that halve to 1** above resolution 0 are signalled with exponent 1; upstream writes
  0, which no decoder accepts.
- **ROI shifts** that put a code-block's bit-planes above 62 are an encode error; upstream writes
  streams it cannot read beyond 30 (this decoder reads them up to 62, see "Wide samples").
- **Precision**: 25- to 38-bit components are encoded (upstream silently writes wrong streams above
  24 bits); irreversible components between about 21 and 24 bits whose 9-7 coefficients overflow the
  32-bit coefficients (bright, smooth content: upstream and earlier versions wrote streams decoding to
  garbage) go through the wide pipeline. Lossless 25- to 31-bit output decodes identically with
  OpenJPEG 2.5's `opj_decompress`.
- **Too few guard bits** (e.g. `GUARD_BITS=0` on noisy data), where a code-block needs more
  bit-planes than its band signals, is an encode error; upstream writes a negative zero-bit-plane
  count, which decodes to wrong samples.
- **Colour transform with mixed precision**: `Encoder::mct(true)` requires the first three components
  to share geometry and precision (upstream silently produces a lossy "lossless" stream).
- **Encoder parameter validation**: invalid images and options (e.g. precision outside 1..=38, more
  than 100 rates, out-of-range resolution counts, components whose sub-sampling leaves no samples)
  return an error up front.
- **Codestream limits**: more than 255 (or zero) tile-parts per tile is an encode error (upstream
  writes wrapped `TPsot`/`TNsot`).
- **User-supplied fixed-quality layer matrices** (`cp_matrice`) that decrease from one layer to the next
  are clamped instead of reading out of bounds.
- **Internal encoder call order** is enforced (start → encode → end); upstream's behaviour on misuse
  is undefined. Not reachable through the public API.
- **HTJ2K encoding** (`Encoder::high_throughput`, code-block style bit 6): upstream has no HT block
  encoder and writes Part 1 MQ data flagged as HT (undecodable). Here the code-blocks are HT-coded
  (ISO 15444-15: cleanup, SigProp and MagRef passes), the codestream gets Rsiz bit 14 and a CAP
  marker (Ccap15 with the HTONLY/MIXED, SINGLEHT/MULTIHT, RGN, HTIRV bits and the magnitude bound),
  and JP2 output becomes a JPH file (brand `jph `). Lossless and single-layer lossy output decodes
  identically with OpenJPEG 2.5.4, OpenJPH and Grok (Grok: samples up to 16 bits; ±1 differences
  from its own 9/7). Lossless output is within a few bytes of OpenJPH's. Rate targets (`-r`) truncate
  HT code-blocks at an HT cleanup pass or after a whole HT set; quality layers carry a further,
  more precise HT set of a code-block (MULTIHT, Annex B), which costs bytes (each set is complete)
  and which OpenJPEG, OpenJPH (one layer only) and Grok (first HT set) do not decode fully.
  Code-block style bit 3 (vertically causal) is honoured, HT|MIXED (bits 6 and 7) codes every
  code-block as HT with the A.4 first-length rule, and the other style bits, reserved for HT
  code-blocks, are ignored. A sub-band with more than 30 bit-planes (9/7 at 23+ bits) is an encode
  error, since HT decoders (OpenJPEG's, ours) cannot read it.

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
