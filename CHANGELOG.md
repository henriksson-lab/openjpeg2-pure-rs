# Changelog

## Unreleased

### Breaking: `ImageComponent::data` is `Samples`

Components may now hold samples of up to 38 bits (ITU-T T.800 Table A.11), so the sample buffer is
an enum: `#[non_exhaustive] pub enum Samples { I32(Vec<i32>), I64(Vec<i64>) }`. The decoder returns
`I32` for components of up to 31 bits and `I64` for 32 to 38 bits (and for JP2 palette columns wider
than 31 bits).

| before | now |
| --- | --- |
| `comp.data: Vec<i32>` | `comp.data: Samples` |
| `comp.data[i]` | `comp.data.get(i)` (`Option<i64>`), or `comp.data.as_i32().unwrap()[i]` |
| `&comp.data` as `&[i32]` | `comp.data.as_i32()` (`Option<&[i32]>`; `None` for `I64`) |
| `comp.data.iter()` (`&i32`) | `comp.data.iter()` (`i64` values, either variant) |
| `comp.data.len()` / `is_empty()` | unchanged |
| mutate `comp.data[i] = v` | `comp.data.as_i32_mut().unwrap()[i] = v` / `as_i64_mut()` |
| `ImageComponent::new(w, h, prec, signed, Vec<i32>)` | unchanged; `ImageComponent::new_i64(.., Vec<i64>)` and `from_samples(.., Samples)` for wide data |
| `comp.data == vec![..]` | still works (`Samples` compares by value with `[i32]`, `[i64]`, `Vec`s and arrays) |

Helpers: `len`, `is_empty`, `get`, `iter`, `as_i32`, `as_i64`, `as_i32_mut`, `as_i64_mut`, `to_i64`,
`From<Vec<i32>>`, `From<Vec<i64>>`.

### Added: full reference-grid coordinate range

- Image and tile offsets and sizes up to 2^32 - 1 (T.800 Table A.9: `Xsiz`, `XOsiz`, `XTsiz`,
  `XTOsiz` ... are 32-bit unsigned), decode and encode. Tile geometry, code-block and precinct
  bounds, packet iteration, decode windows and the image update use 64-bit coordinates; upstream
  (and this crate before) rejected coordinates of 2^31 and above. A region of an image declared
  2^32 - 1 samples wide decodes only the tiles it touches, within `Decoder::max_memory`.
- `Encoder::encode` accepts image areas ending anywhere up to 2^32 - 1 (previously 2^31 - 2^15).
- Remaining limit: a single tile-component may be at most 2^31 - 1 samples wide and tall.
- `opj_set_decode_area` (and the J2K / JP2 `set_decode_area`) take `i64` coordinates;
  `opj_cparameters::cp_tx0` / `cp_ty0` are `u32`; the internal tile coder structures use `i64`
  coordinates.

### Added: samples up to 38 bits, deep bit-planes

- Decoding and encoding of 1- to 38-bit components (SIZ `Ssiz` up to 37). Tiles that need more than
  32-bit arithmetic use a separate 64-bit pipeline (tier-1 up to 62 bit-planes, `i64` 5-3 and `f64`
  9-7 DWT, RCT / ICT, DC level shift and clipping); all other tiles are coded exactly as before.
- Decoding of Part 1 code-blocks with 31 or more bit-planes, e.g. reversibly coded 28- to 31-bit
  samples (upstream: "32 bits are not enough").
- Max-shift ROI beyond 30 bit-planes (e.g. shift 14 and more on 16-bit samples): decoded per
  code-block with 64-bit coefficients (top 62 bit-planes); the encoder accepts such shifts.
- JP2 palettes with columns of up to 38 bits (PCLR `Bi`), previously rejected above 32.
- The encoder keeps quantization exponents within 5 bits (εb <= 31), moving the excess into guard
  bits (reversible) or the step size (irreversible), and refuses data beyond Mb ("Not enough guard
  bits"). `Decoder::max_memory` accounts 16 bytes per sample of wide components.
- Not supported (clean errors): HT code-blocks beyond 30 bit-planes, HT encoding and custom MCTs of
  wide components, Part 2 extensions on wide tiles, `opj_write_tile` with wide components.

### Fixed

- ROI (RGN) with the selective arithmetic coding bypass: the raw passes start at the fifth bit-plane
  counted from `roishift + numbps` (T.800 D.6); upstream counted from `numbps` and decoded such
  code-blocks wrongly.
- Irreversible encoding of about 21- to 24-bit components (bright, smooth content overflowed the
  32-bit coefficients, upstream too): such components now use the wide pipeline. Output for other
  irreversible encodes is unchanged.
- Encoding of 25- to 31-bit components (previously refused; upstream writes wrong streams).
### Added: ISO/IEC 15444-2 wavelet, ROI and quantization extensions (decoder)

- ADS arbitrary decompositions (A.3.4, Annex F), SSO single sample overlap (Annex I.3), CBAP
  code-block anchor points (Annex I.2), a COD naming a DFS (level count from the precinct sizes or
  the DFS), derived quantization with half-integer exponents (Table F.2).
- Arbitrary-shape regions of interest (RGN Srgn 1/2, Annex L) and precinct-dependent quantization
  (QPD/QPC, A.3.11/A.3.12); they were reported as unsupported.
- JPX: `Decoder::codestream(index)` (several codestreams), `Decoder::data_reference(index, path)`
  (fragments in caller-supplied local files), `ImageInfo::reader_requirements` (rreq box) and
  `ImageInfo::chroma_key`; Opacity and Channel Definition boxes of the first compositing layer.
- TSSO overlapping tiles (I.4). TBDWT is rejected: T.801 (08/2002) signals it but defines no
  procedure.
- Wavelet-based multiple component transforms with ATK kernels (J.3.2).
- JPX: the chroma key (Opacity box Otyp 2) is applied as an extra opacity component
  (`Decoder::apply_chroma_key`); `ImageInfo::jpx` / `JpxInfo` report the compositing layers
  (codestreams, registration, channel definitions, opacity, label) and the Composition box
  (options, instruction sets); `Composition::schedule` assigns layers to instructions (M.5.3.2.2).

### Added: ISO/IEC 15444-2 encoding

- `Encoder::part2(Option<Part2>)` with `Part2` options: ATK kernels (`WaveletKernel`,
  `LiftingKernel`), DFS / ADS decompositions, SSO, CBAP, precincts, derived quantization, arbitrary
  ROI (`RoiRegion`), DCO, NLT (`Nonlinearity`), array-based MCT (`ComponentTransform`), deadzone and
  trellis coded quantization (`Quantization`).
- `Part2::tile_overlap` (TSSO), `visual_masking` (`VisualMasking`, Annex E), `precinct_quantization`
  / `component_precinct_quantization` (QPD/QPC), `component_nonlinearity`, and
  `ComponentTransform::ReversibleDecorrelation` / `ComponentTransform::Wavelet` (with ATK kernels).

### Added: ISO/IEC 15444-2 component and sample extensions (decoder)

- Multiple component transforms (T.801 Annex J): MCT/MCC/MCO/CBD marker segments, array-based
  decorrelation and dependency transforms (reversible and irreversible), wavelet-based transforms
  (5-3, 9-7), multiple collections and stages, tile-part header overrides; the decoded image has the
  CBD's reconstructed components. `COD` MCT values 2/4/6 are accepted with the Part 2 MCT capability.
- Variable DC offset (Annex B), non-linear gamma and LUT transforms (Annex K).
- Variable deadzone (Annex C) and trellis coded (Annex D) dequantization: extended Sqcd/Sqcc styles
  3, 4, 5, 9, 10.
- Visual masking compensation (Annex E).
- JPX: codestreams split into fragments by a Fragment Table box; `colr` method 3 (any ICC).
- Arbitrary ROI (RGN Srgn 1/2) and QPD/QPC were reported as unsupported (now decoded, see above).

### Changed

- The upstream-derived decoder handling of MCO/CBD (zeroing the DC level shift, overwriting the SIZ
  precisions with the CBD depths) is replaced by the above; MCT/MCC/MCO segments are validated in
  every codestream but applied only when Rsiz signals Part 2.

## 0.2.0

This release redesigns the public API (breaking) and hardens the codec against
malformed input. Output for valid input is unchanged: decoding stays byte-exact
with OpenJPEG on the parity fixtures, and the encoder produces the same bytes
as 0.1 for the same settings.

### Breaking changes / migration

The decoder and encoder are now builders. Settings are chained on
`Decoder::new()` / `Encoder::new()` and validated when the terminal method
runs; all input is a borrowed `&[u8]`.

| 0.1 | 0.2 |
| --- | --- |
| `Decoder::new(format)?` | `Decoder::new()` (infallible; format is auto-detected) or `Decoder::new().format(format)` |
| `.with_threads(n: i32)` | `.threads(n: usize)` (0 = calling thread, at most 1024) |
| `decoder.decode(vec)` / `decoder.decode_slice(&bytes)` | `decoder.decode(&bytes)` |
| `decoder.decode_region(vec, x, y, w, h)` / `decode_region_slice(&bytes, x, y, w, h)` | `Decoder::new().region(x, y, w, h).decode(&bytes)` (combinable with `.reduce(r)`) |
| `Decoder::inspect(&bytes, format)` | `Decoder::new().format(format).inspect(&bytes)` |
| `Decoder::decode_to_u8(&bytes, DecodeOptions { format, threads, output, upsampling, expected })` | `Decoder::new().format(format).threads(t).upsampling(u).expect_image(e).decode_to_u8(&bytes, output)` |
| `Decoder::decode_into_u8(&bytes, &options, &mut out)` | `Decoder::new()...decode_into_u8(&bytes, output, &mut out)` |
| `ExpectedImage { width, height, components }` literal | `ExpectedImage::new().with_width(w).with_height(h).with_components(n)` (fields stay public for reading) |
| `DecodeOptions` | removed; its fields are builder setters, `output` is an argument |
| `Encoder::encode(&image, &EncodeOptions { .. })` | `Encoder::new()...encode(&image)` |
| `EncodeOptions::format` | `.format(Format::J2k / Format::Jp2)` (default `J2k`) |
| `EncodeOptions::threads` | `.threads(n)` |
| `EncodeOptions::irreversible` | `.irreversible(bool)` |
| `EncodeOptions::use_mct` | `.mct(bool)` |
| `EncodeOptions::rates: Vec<f32>` | `.quality_layers(&[f32])` |
| `EncodeOptions::num_resolutions: Option<i32>` | `.resolutions(u32)` (omit for the size-based default) |
| `ImageInfo::numcomps` | `info.components.len()` |
| `Image { .. }` / `ImageComponent { .. }` struct literals | `Image::new(..)` / `ImageComponent::new(..)` plus `with_origin`, `with_icc_profile`, `with_subsampling`, `with_channel_type`; the fields stay public for reading and mutation |
| `Error` (= internal `OpenJpegError`, ~30 unit variants) | new `Error` enum, see below |

Error kinds (`#[non_exhaustive]`, `Display` + `std::error::Error`):

| `Error` variant | Replaces / meaning |
| --- | --- |
| `UnknownFormat` | `UndetectableFormat` on decode (`Format::Auto` and no recognised signature) |
| `InvalidData(String)` | `HeaderReadFailed`, `DecodeFailed`, `DecompressionFailed`, `NoImage`, ...: corrupt, truncated or inconsistent input |
| `Unsupported(String)` | `UnsupportedSubsampling`; alpha layouts the JP2 writer cannot signal |
| `InvalidParameter(String)` | `InvalidParameter`, `InvalidThreadCount`, `ComponentCountMismatch` (packed output reading a missing component), out-of-range regions (was `DimensionMismatch`), `Format::Auto` on encode (was `UndetectableFormat`), encoder setup rejections |
| `InvalidImage(String)` | `InvalidImage`, and `DimensionMismatch` / `ComponentCountMismatch` from `Image` construction and encode validation |
| `OutputBufferSize { expected, actual }` | `OutputBufferSize` |
| `UnexpectedImage(String)` | `DimensionMismatch` from an `ExpectedImage` check |
| `ResourceExhausted(String)` | `SizeOverflow`, thread start-up failures |
| `Encode(String)` | `EncodeFailed`, `CompressionFailed`, ... |

Decode and encode errors include the codec's own diagnostic messages, e.g.
`invalid JPEG 2000 data: failed to read the header: Stream too short`.

Other behaviour changes:

- `ExpectedImage` is now checked by every decode method (not only the packed
  ones), against the output size after `reduce` / `region`.
- `#[non_exhaustive]` was added to `Error`, `Format`, `ColorSpace`,
  `ChannelType`, `OutputFormat`, `AlphaMode`, `Upsampling`, `Image`,
  `ImageComponent`, `ImageInfo`, `ComponentInfo`, `TileGrid`,
  `ExpectedImage`, `DecodedImage`, `DecodedImageInfo` and
  `convert::YCbCrTransform`.
- A region (or `reduce` on a tiny image) that rounds to no samples of some
  decoded component on the reduced grid is rejected up front with
  `InvalidParameter` (it previously failed during decoding as invalid data).
- `Decoder::decode_to_u8` reserves its output buffer fallibly before
  decoding (`ResourceExhausted` instead of an allocation abort when
  upsampling would produce an enormous buffer).
- `Decoder::inspect` validates but no longer applies the thread count (it
  used to spawn the whole worker pool just to read the header).
- The `OPJ_NUM_THREADS` environment variable is no longer honoured (OpenJPEG
  reads it on every codec creation and spawns threads accordingly): the
  thread count given to the builder is authoritative, and 0 means the calling
  thread.

### Added

- `Decoder::layers(n)`: decode at most `n` quality layers.
- `Decoder::components(&[u16])`: decode a subset of the codestream components
  (no colour post-processing, as in OpenJPEG's `opj_set_decoded_components`).
- `Decoder::region` and `Decoder::reduce` can be combined, also for the packed
  8-bit output (previously packed decoding was full-image, full-resolution only).
- `ImageInfo` reports `num_resolutions` (the maximum `reduce` is
  `num_resolutions - 1`), `num_layers`, the tile grid (`TileGrid`), the image
  origin and the ICC profile.
- ICC profiles: `Image::icc_profile` / `ImageInfo::icc_profile` are read from
  the JP2 `colr` box; the JP2 encoder writes them.
- Channel definitions: `ImageComponent::channel_type` (`ChannelType::Color`,
  `Opacity`, `PremultipliedOpacity`, `Unspecified`) from the JP2 `cdef` box;
  the JP2 encoder writes one opacity channel (sRGB, sYCC or greyscale images)
  (further components are signalled `Unspecified`) and rejects layouts it
  cannot signal (`PremultipliedOpacity`, several opacity channels,
  `Unspecified` without an opacity channel or in a colour position) with
  `Unsupported` instead of silently dropping them.
- `Encoder` settings `code_block_size(w, h)`, `progression(Progression)` and
  `tile_size(w, h)`, all validated with descriptive `InvalidParameter` errors.
- `Decoder::max_memory(bytes)`: bound the decoder's working memory. Checked
  against conservative estimates (output planes and per-tile parameters after
  the header; each tile's code-block structures and buffers before it is
  built), failing with `ResourceExhausted` before allocating. Off by default;
  recommended for untrusted input, since a header of a few hundred bytes can
  declare a multi-gigapixel image.
- HTJ2K placeholder passes and multiple HT sets per code-block (ISO/IEC
  15444-15 Annex B): packet headers group the placeholder passes with the
  first cleanup pass, across quality layers; the decoder uses the last
  non-empty HT set with S_blk = P + P0 + S_skip. Kakadu-transcoded,
  quality-layered conformance streams (`ds0_ht_02/04/05/07/08/10/16`,
  `ds1_ht_01/02/03`) now decode; upstream rejects them ("more than 3 coding
  passes", misparsed headers).
- HTJ2K MIXED code-block style (HT and Part 1 code-blocks in one
  tile-component, ISO/IEC 15444-15 A.4: a code-block is HT if its first
  non-zero codeword segment length has Lblock > 3 and a leading 0 bit) and
  ROI (RGN maxshift) with HT code-blocks. The conformance streams
  `ds0_hm_06/15` and `ds0_ht_03/06/13/15` now decode (bit-exact with the
  Part 1 originals where Kakadu reports so, and with Grok on the reversible
  ones); upstream rejects them. A zero-length HT refinement segment
  (Z_blk = 1, legitimate per 15444-15 B.3) no longer warns.
- ITU-T T.803 | ISO/IEC 15444-4 conformance: `tools/conformance.sh` (crate
  `tools/conformance`) decodes the Part 1 compliance codestreams in classes 0
  and 1 and the JP2 compliance files and checks peak error / MSE per
  component against Annex C / G; all 58 T.803 tests (and 25 further Kakadu /
  Richter files from openjpeg-data) pass.
- More than 31 progression order changes per tile (ISO/IEC 15444-1 A.6.6
  bounds them only by the marker length; tile-part headers may add more), up
  to 65,535; upstream rejects them ("Too many POCs").
- `Decoder::reduce(32)` for streams with 33 resolution levels (NL = 32).
- HTJ2K encoding, `Encoder::high_throughput(bool)` (ITU-T T.814 | ISO/IEC
  15444-15): HT cleanup, SigProp and MagRef passes (clause 7, Annex F),
  HT segment lengths in packet headers (B.2/B.3; A.4 rule for HT|MIXED),
  Rsiz bit 14 and the CAP marker (A.2/A.3), JPH brand for JP2 output (D.3).
  Lossless and lossy (rate targets, quality layers via further HT sets).
  Upstream's code-block style 0x40 wrote Part 1 data flagged as HT.
- JPEG 2000 Part 2 (ITU-T T.801) wavelet extensions, decoding:
  arbitrary transformation kernels (ATK marker, Annexes G/H: reversible and
  irreversible, whole-sample symmetric and arbitrary kernels, any number of
  lifting steps, main- and tile-header ATKs) and downsampling factor styles
  (DFS marker, Annex F: decomposition levels split both ways, horizontally
  only or vertically only, with the HX/XH sub-bands, per-axis resolution and
  precinct geometry, gains and derived quantization). Reduce and region
  decoding work with both. COD/COC Part 2 fields (Table A.9 DFS reference,
  Table A.10 ATK index, the SSO field) and the CAP marker are parsed. The
  conformance streams `ATK_DFS_IRV`/`ATK_DFS_REV` (HTJ2K, 4:2:2 3840x2160)
  and Kakadu's `atk_irv_k`, `atk_rev_53_rounding`, `atk_rev_haar` match their
  reference images (peak error 1, 2, 1, 0, 0). ADS, SSO/TSSO and CBAP are
  rejected with explicit messages; see the README.
- `openjp2::Result<T>` alias.
- This changelog.

### Robustness

The whole codec was hardened against malformed and hostile input. Every public
entry point now returns an `Error` instead of panicking, reading or writing out
of bounds, looping forever or attempting header-driven multi-gigabyte
allocations. In detail:

- JP2 box parsing (box lengths, `ihdr`, `bpcc`, `colr`, `pclr`, `cmap`,
  `cdef`) is fully validated; palette and channel-definition application is
  bounds-checked.
- Codestream marker parsing (SIZ, COD/COC, QCD/QCC, POC, PPM/PPT, TLM, MCT/MCC,
  SOT/SOD) validates lengths and values; tile, image and code-block buffers are
  allocated fallibly and sized from validated geometry.
- Packet decoding (t2), packet iterators (pi), tag trees, tier-1 (MQ and HTJ2K
  block decoders), the DWT and the multi-component transforms were rewritten
  or audited for safe indexing, overflow-free arithmetic and consistent
  geometry; packets with zero passes or absurd segment counts are rejected.
- Encoder parameters and images are validated up front (precision 1..=24, at
  most 100 layers, resolution counts, POCs, precinct sizes, tile grids,
  custom MCT data, fixed-quality layer matrices); encoder API misuse is
  rejected instead of corrupting state.
- Threading: worker panics are contained, mutex poisoning is tolerated, thread
  counts are capped at 1024, and a data race / aliasing violation in the
  tier-1 job hand-off was removed. Several Stacked Borrows violations found by
  Miri were fixed; small encode/decode smoke tests run under Miri.
- cargo-fuzz targets (`decode`, `inspect`, `encode`, `decode_api`,
  `encode_api`) and a stable-Rust regression harness (`fuzz/regress`)
  replaying every reproducer were added, plus `tools/diff_c.sh`, a randomized
  differential tester against the OpenJPEG C binaries.
- Per-tile decoder state is created only for tiles present in the stream: a
  270-byte header declaring 65,535 tiles × 64 components no longer costs
  5.5 GB (`inspect` now takes 9 MB / 10 ms on it).
- `Encoder::encode` rejects image areas ending past 2^31 − 2^15 (the reach of
  the precinct grid) with `InvalidImage` instead of failing mid-encode.
- Region decoding works on 32-bit targets (it failed with an overflow error on
  i686/wasm32/armv7); the wavelet transforms no longer deep-copy the tile
  structure (lower peak memory).
- Undefined behaviour removed: an out-of-bounds pointer formed for empty
  code-blocks in tier-1 (found with Miri).

### Fixed

- An RGN marker with a reserved ROI style (Srgn != 0) is an error; it was
  decoded as max-shift (as upstream does).
- Progression-order changes (POC): every iterator of a tile now shares the
  include table (codestreams with a POC, and Cinema 4K encoding, panicked), and
  loops start at the POC origin (RPCL tiles with `ty0 > 0` failed to decode;
  POCs with non-zero origins iterated the wrong packets).
- Tile-part encoding split on a non-leading progression letter produced
  duplicated parts and failed (tile-part position initialised as in C).
- HTJ2K region (partial) decoding returned all-zero (or flat) code-blocks; it
  now returns the decoded samples (also broken in OpenJPEG).
- MQ encoder: small code-blocks with many terminated passes (e.g. 1x1 with
  `TERMALL`) overflowed the code-block buffer (OpenJPEG issue #1283); the
  buffer now grows and the block is re-encoded.
- Packed 8-bit decode of JP2 files with a palette checked the codestream
  components instead of the palette channels; huge channel counts no longer
  overflow while validating.
- Lossless encodes with `mct(true)` are rejected unless the first three
  components share size, sub-sampling and precision (C silently produced
  lossy output).
- Encoding an image with a large reference-grid origin no longer sizes buffers
  from the empty area before it (gigabyte allocations); the tile grid starts
  at the image origin.
- Custom MCT matrix inversion treats a zero or NaN final pivot as singular.
- Region + reduce decoding could fail with `InvalidData` on valid files when the
  decoder chose whole-tile decoding (extra rows from the tile buffer leaked into
  the component).
- Tiled encoding with an image origin that is not a multiple of a component's
  sub-sampling failed ("Size mismatch…"); the component row width is now
  computed on the component grid (OpenJPEG reads out of bounds here).
- Tile-part encoding with LRCP/RLCP and per-resolution precinct counts failed or
  wrote undecodable tiles (inherited from OpenJPEG).
- JP2 encoding of images mixing signed and unsigned components now writes a
  `bpcc` box (previously all components were labelled unsigned); signed palette
  entries are sign-extended on decode; palette expansion allocates fallibly.
- Irreversible (9/7/ICT) encode and decode arithmetic now matches OpenJPEG's
  `-ffast-math` Release build bit for bit (colour transform, distortion,
  quantisation, fixed-quality targets), making lossy encoder output
  byte-identical to `opj_compress` on the tested configurations.
- The packet encoder no longer uses raw pointers.
- `Encoder::encode` rejects images where a component's sub-sampling leaves it
  without samples (such streams could not be decoded).
- Packed 8-bit output (`decode_to_u8` / `decode_into_u8`) upsamples
  sub-sampled components using their sub-sampling factors and the image
  origin, as `opj_decompress -upsample` does: odd-sized images and non-aligned
  origins (e.g. a 5x5 4:2:0 image) now pack instead of failing with
  `Unsupported`, and factors that didn't divide the size evenly no longer
  stretch wrongly.
- The encoder no longer fails with "insufficient output buffer" on tiles larger
  than the image (a regression in this release) or on low-precision noisy
  images (inherited from OpenJPEG); the tile is re-written into a larger
  buffer when needed, leaving output unchanged wherever OpenJPEG succeeds.
- Decoding fixes for valid streams that OpenJPEG also gets wrong: layered
  HTJ2K refinement passes, PPM headers with several tiles or region decodes,
  `Psot = 0` and `TNsot = 0` tile-parts in region decodes, COC/QCC before
  COD/QCD, tile-header POCs, tile-components without samples, MCO referencing
  any MCC record. See README "Known differences from OpenJPEG".
- JP2: `cmap` entries beyond the palette columns (direct-mapped channels) are
  kept with their own precision and sign; palette entries wider than 32 bits
  are parsed; a codestream of 4 GiB or more is an encode error instead of a
  corrupt file.
- Encoding fixes (OpenJPEG bugs, mostly on the internal API): tile-parts with
  spatial progressions and per-resolution precincts, POCs (missing,
  duplicated or misassigned packets), cinema 4K with more than 3 components,
  precinct sizes halving to 1, ROI shift, guard-bit and precision limits.
- `openjp2 info` reads only the header; PNM output above 16 bits is refused.
