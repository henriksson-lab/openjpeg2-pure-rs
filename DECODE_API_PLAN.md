# High-level packed-u8 decode API — design plan

**Status:** proposal for review (not yet implemented)
**Date:** 2026-07-20
**Crate:** `libopenjp2-pure-rs` (pure-Rust port of OpenJPEG / libopenjp2)
**Primary consumer:** OpenSlide (`openslide-rs`), replacing its C `opj_*` shim.

---

## 1. Motivation

OpenSlide reads whole-slide images; Aperio SVS (`.svs`) stores each tile as an
independent JPEG 2000 codestream. Its current decode path is a C shim,
`openslide-rs/src/decode/openjpeg_decode.c`, that calls C OpenJPEG and then
packs the decoded component planes into a tightly-packed 8-bit buffer the caller
allocated.

We want this crate to provide that high-level path directly, so OpenSlide can:

- decode a codestream into a caller-owned `&mut [u8]` in one call (no
  intermediate `Vec<i32> → Vec<u8>` copies),
- validate tile geometry before allocating/decoding,
- get byte-identical output to the existing shim (OpenSlide has regression
  checksums; a previous pure-Rust attempt was both slower and had checksum
  mismatches, so exact parity is a hard requirement).

The crate's decoder already produces **byte-identical component planes to C
OpenJPEG** (enforced by `tools/parity_check.sh`, 13 fixtures). This plan only
adds the *packing* layer on top.

## 2. Scope decision (IMPORTANT)

**The decode path will NOT perform color-space conversion (e.g. YCbCr→RGB).**
Conversion is available only as a *separate, opt-in* helper (`convert`, §5a) that
operates on an already-packed buffer — never inside `decode_to_u8` /
`decode_into_u8`. So the codec stays general and callers opt in explicitly.

Rationale:

- YCbCr→RGB is vendor-specific in both coefficients *and rounding*. The Aperio
  path in the OpenSlide shim uses its own arithmetic (see Appendix A) that does
  not match, e.g., OpenJPEG's own `color.c`. Baking one vendor's matrix/rounding
  into a general codec library is the wrong layer.
- It is unnecessary for parity: the crate's job is to hand back the decoded
  components, upsampled and interleaved. Downstream applies whatever color
  transform it wants. The parity chain still closes exactly (§7).

**What the crate DOES do in the packed path:**

1. Decode (already byte-exact vs C).
2. Upsample sub-sampled components to full resolution by **nearest-neighbour**
   (integer geometry, matching the shim's RGB path — Appendix B).
3. Interleave components into channels and clamp to 8-bit.
4. Validate geometry against caller expectations.

Color interpretation (RGB vs YCbCr vs …) is **reported** in `ImageInfo`
(from container signaling) but never **applied**.

## 3. Current API (baseline)

`src/lib/api.rs` today:

```rust
pub enum Format { J2k, Jp2 }
impl Format { pub fn detect(data: &[u8]) -> Option<Format>; }

pub struct Decoder { /* … */ }
impl Decoder {
    pub fn new(format: Format) -> Result<Self, Error>;
    pub fn with_threads(mut self, n: i32) -> Self;
    pub fn decode(&mut self, data: Vec<u8>) -> Result<Box<opj_image>, Error>; // raw i32 planes
}
```

`decode` returns the raw `opj_image` (per-component `Vec<i32>` + geometry). This
is retained unchanged as the low-level escape hatch. The new API is **additive**.

## 4. Reference behaviour (the shim we must match)

`openslide-rs/src/decode/openjpeg_decode.c`, `osr_openjpeg_decode_rgb(...)`:

1. Decode J2K codestream (whole thing, no region).
2. Validate: `image->x1 == width && image->y1 == height`, `numcomps == 3`,
   else error.
3. Compute per-component integer subsampling `sub_x = width / comp.w`,
   `sub_y = height / comp.h`.
4. Branch:
   - If caller passed `ycbcr` **and** geometry is exactly 4:2:2
     (`c0_sub_x==1, c1_sub_x==2, c2_sub_x==2, c0_sub_y==c1_sub_y==c2_sub_y==1`):
     `osr_unpack_aperio_ycbcr` — YCbCr→RGB with nearest chroma. **OUT OF SCOPE
     for this crate** (Appendix A, for downstream reference).
   - Else: `osr_unpack_rgb` — direct component→channel packing with
     nearest-neighbour upsampling and clamp-to-`[0,255]`. **This is the model
     for our general packer** (Appendix B).

Output is tightly-packed RGB8, row-major, stride `width*3`, written into the
caller buffer.

## 5. Proposed API

All additive, in `src/lib/api.rs`. Packed operations are associated functions
taking `data` + options (stateless from the caller's view), matching the shape
OpenSlide asked for.

```rust
pub enum Format { Auto, J2k, Jp2 }   // `Auto` = detect() from the leading bytes

/// Container-signalled color space (REPORTED, never applied).
pub enum ColorSpace { Unknown, Srgb, Sycc, Eycc, Greyscale, Cmyk }

pub struct ComponentInfo {
    pub width: u32,       // sub-sampled component width
    pub height: u32,      // sub-sampled component height
    pub dx: u32,          // horizontal sub-sampling factor
    pub dy: u32,          // vertical sub-sampling factor
    pub precision: u8,
    pub signed: bool,
}

pub struct ImageInfo {
    pub width: u32,       // x1 - x0
    pub height: u32,      // y1 - y0
    pub x0: u32,
    pub y0: u32,
    pub numcomps: u16,
    pub color_space: ColorSpace,
    pub components: Vec<ComponentInfo>,
}

/// Packed 8-bit output. NO color conversion is applied.
///
/// The name deliberately avoids "rgb": for `Interleaved8`, each output channel
/// is a codestream component IN ORDER, so for a YCbCr codestream the bytes are
/// Y, Cb, Cr (upsampled), NOT RGB. `Interleaved8 { channels: 3 }` is the
/// OpenSlide-shaped 3-channel path.
///
/// `Rgba8` is the ONLY variant that asserts RGB semantics — use it only when
/// the components genuinely are R, G, B in order; it appends an alpha channel
/// (still no color conversion). YCbCr callers use `Interleaved8 { channels: 3 }`
/// and convert + add alpha downstream (see the `convert` helper, §5a).
pub enum OutputFormat {
    Gray8 { channel: usize },                // one component -> 1 byte/px
    Interleaved8 { channels: NonZeroUsize }, // N components in order -> N bytes/px
    Rgba8 { alpha: AlphaMode },              // 3 comps ASSERTED RGB + alpha -> 4 bytes/px
}

pub enum AlphaMode {
    Opaque,                // 0xFF (the OpenSlide case)
    FromComponent(usize),  // future: take alpha from a component
}

/// Component upsampling for sub-sampled inputs. v1 ships Nearest only (matches
/// the shim). Linear is a documented future option.
pub enum Upsampling { Nearest /*, Linear (future) */ }

/// Optional pre-decode geometry validation (mirrors the shim's guards).
pub struct ExpectedImage {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub components: Option<u16>,
}

// NOTE: no `region` in v1 — see §9. Region decode is deferred to v2 (wired to
// opj_set_decode_area) rather than shipped as a None-only field.
pub struct DecodeOptions {
    pub format: Format,
    pub threads: usize,
    pub output: OutputFormat,
    pub upsampling: Upsampling,          // default Nearest
    pub expected: Option<ExpectedImage>,
}
impl Default for DecodeOptions {
    /* Auto, threads 0, Interleaved8 { channels: 3 }, Nearest, expected: none */
}

pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub output: OutputFormat,
    pub pixels: Vec<u8>,   // tightly packed, row-major, stride = width * channels()
}

pub struct DecodedImageInfo {   // returned by decode_into_u8
    pub width: u32,
    pub height: u32,
    pub bytes_written: usize,
}

impl OutputFormat {
    pub fn channels(&self) -> usize;  // Gray8 => 1, Interleaved8{n} => n, Rgba8 => 4
}

impl Decoder {
    /// Read header only; report geometry + signalled color space.
    pub fn inspect(data: &[u8], format: Format) -> Result<ImageInfo, Error>;

    /// Decode + upsample + pack into a freshly-allocated buffer.
    pub fn decode_to_u8(data: &[u8], options: DecodeOptions) -> Result<DecodedImage, Error>;

    /// Decode + upsample + pack into a caller-owned buffer.
    ///
    /// v1 is **tight output only**: `out.len()` must equal exactly
    /// `width * height * output.channels()` (no row padding, no over-sized
    /// buffer). This keeps the write path unambiguous for v1; a strided /
    /// larger-buffer variant is deferred (see below). Errors on any length
    /// mismatch.
    pub fn decode_into_u8(
        data: &[u8],
        options: &DecodeOptions,
        out: &mut [u8],
    ) -> Result<DecodedImageInfo, Error>;

    // Future (v2), for OpenSlide writing into larger / strided destinations:
    // pub fn decode_into_u8_with_stride(
    //     data: &[u8], options: &DecodeOptions, out: &mut [u8], row_stride_bytes: usize,
    // ) -> Result<DecodedImageInfo, Error>;

    // existing low-level raw-plane path retained unchanged:
    // pub fn decode(&mut self, data: Vec<u8>) -> Result<Box<opj_image>, Error>;
}
```

Note vs. earlier drafts: the `ComponentInterpretation` / `YCbCrMatrix` /
`ChromaSiting` enums are **dropped** per §2 — no color transform is performed in
the decode path, so there is nothing to configure. Color space is reported in
`ImageInfo` only. (Color conversion is available as a separate opt-in helper —
§5a.)

## 5a. Color-conversion helper (separate, opt-in, NOT in the decode path)

Rather than leaving YCbCr→RGB as prose, the crate ships a small, generic,
independently-tested helper in a `convert` module. It operates on an already-
packed 8-bit buffer (as produced by `Interleaved8 { channels: 3 }`) and is named
by transform + rounding, never by vendor:

```rust
pub mod convert {
    /// Selects the exact matrix + rounding. Named by behaviour so it stays
    /// general; `Bt601OpenSlideRounding` is byte-exact with OpenSlide's shim
    /// (BT.601 full-range coefficients, round() on R/B, fixed-point >>16 green;
    /// Appendix A). More transforms can be added without touching the decoder.
    pub enum YCbCrTransform {
        Bt601OpenSlideRounding,
    }

    /// In-place YCbCr -> RGB on a tight 3-channel 8-bit buffer. Assumes the
    /// chroma was already nearest-upsampled to full resolution (which
    /// `Interleaved8 { channels: 3 }` does), i.e. each pixel already carries its
    /// own Y, Cb, Cr byte. 8-bit only (offset 128, clamp [0,255]).
    pub fn ycbcr_to_rgb8_in_place(
        pixels: &mut [u8],   // len == width*height*3
        width: u32,
        height: u32,
        transform: YCbCrTransform,
    );
}
```

This keeps the decoder general while giving OpenSlide (and others) a tested,
reusable conversion they can call *after* decode instead of reimplementing the
rounding. OpenSlide may still choose to keep the transform in its own tree — the
helper is a convenience, not a dependency of the decode path.

## 6. Packing semantics (exact)

For output channel `c` sourced from component `comp` (component index chosen by
the format: `Interleaved8`/`Rgba8` → channel `k` ← comp `k`; `Gray8{channel}` →
the single comp), for each output pixel `(x, y)`:

```
sub_x = width  / comp.w      // integer division
sub_y = height / comp.h
value = comp.data[(y / sub_y) * comp.w + (x / sub_x)]   // nearest-neighbour
byte  = clamp(value, 0, 255) as u8                       // == osr_clamp_i32
```

This is exactly `osr_unpack_rgb` generalised to N channels.

- **Subsampling guard (required).** `sub_x = width / comp.w` is integer division
  (matching the shim, and necessary for byte-exact parity), so it is **0** when
  `comp.w > width` (which would divide-by-zero in `x / sub_x`) and it silently
  truncates for non-divisible geometry. v1 therefore **validates before
  packing** and errors unless, for every component used:
  `comp.w <= width && comp.h <= height` (⇒ `sub_x >= 1 && sub_y >= 1`). Whether
  to additionally require exact divisibility (`width % comp.w == 0`) or keep the
  shim's truncating integer division is an open question (§9) — v1 keeps the
  truncation to match the shim and documents it.
- **8-bit output:** the byte is `clamp(value, 0, 255)` — no scaling. Values from
  higher-precision components are clamped (lossy), matching the shim; negative
  (signed) samples clamp to 0. Higher-precision correctness is out of scope for
  v1 and should be a documented limitation.
- **`Rgba8`:** color channels 0,1,2 = comps 0,1,2; channel 3 = alpha
  (`AlphaMode::Opaque` ⇒ `0xFF`). The color channels are still un-converted.
- **Layout:** row-major, tightly packed, no row padding, stride `width*channels`.
- **Validation (`expected`, mirrors the shim):** after header read, if
  `expected.width/height/components` are set and disagree with the image, return
  an error before decoding. `decode_into_u8` additionally checks `out.len()`.
- **`format: Auto`** uses `Format::detect`. **`ColorSpace` is never used to
  branch packing** — packing is purely geometric.

## 7. Parity chain (why this is byte-exact for OpenSlide)

1. Our decoded component planes == C OpenJPEG's planes (existing parity gate).
2. Our `Interleaved8 { channels: 3 }` packing == `osr_unpack_rgb` (Appendix B),
   byte-for-byte (same integer subsampling, same nearest index, same clamp).
3. Therefore:
   - **Genuinely-RGB tiles:** our 3-channel output == the shim's final output.
   - **Aperio YCbCr 4:2:2 tiles:** our 3-channel output == the *inputs* the
     shim's `osr_write_ycbcr` consumes, i.e. `[Y[x], Cb[x/2], Cr[x/2]]` per pixel
     (nearest chroma, `x/2` indexing — identical to the shim). Running
     `convert::ycbcr_to_rgb8_in_place(.., Bt601OpenSlideRounding)` (§5a, math in
     Appendix A) then yields the shim's exact RGB bytes.

So the integration becomes: `decode_to_u8(Interleaved8 { channels: 3 })` → if the
tile is 33003 YCbCr, call the `convert` helper (or OpenSlide's own transform) in
place; else use bytes directly. The decode path stays general; parity is
preserved on both branches.

## 8. Testing strategy

- **Decoder planes:** already covered by `tools/parity_check.sh`.
- **Packer (`osr_unpack_rgb` equivalence):** golden test — build the C shim
  (it is in the OpenSlide tree), decode a spread of real fixtures (including at
  least one 3-component tile with sub-sampled chroma and odd width/height), and
  assert our `Interleaved8 { channels: 3 }` / `Gray8` bytes match the shim's
  `osr_unpack_rgb` output exactly. Include odd dimensions to exercise the
  integer-division / trailing-sample behaviour. `Rgba8` is checked as the
  3-channel bytes with `0xFF` interleaved as every 4th byte.
- **`convert` helper (Appendix A equivalence):** golden test vs the shim's
  `osr_write_ycbcr` over a dense sweep of `(y, cb, cr)` triples (all 0..256 for
  cb/cr at several y, plus edges), asserting byte-exact RGB.
- **`decode_into_u8`:** length validation (rejects both too-small and non-tight
  over-sized `out`), `expected` mismatch errors, and identical bytes to
  `decode_to_u8`.
- **Subsampling guard:** unit tests that `comp.w > width` / `comp.h > height`
  error rather than divide-by-zero or misbehave.
- **Unit tests** for the packing index math on synthetic 4:2:2 / 4:2:0 / 4:4:4
  geometries with known component values.

## 9. Open questions for the reviewer

1. **`Rgba8` — keep it, or drop in favour of `Interleaved8` + the `convert`
   helper?** `Rgba8` is the one variant asserting RGB semantics; it's a
   convenience for genuinely-RGB inputs. If callers always convert+alpha
   downstream, it could be dropped to leave a single un-ambiguous packed format.
   (Recommendation: keep it, clearly documented as RGB-asserting.)
2. **Component→channel mapping when `numcomps` differs from `channels()`.**
   e.g. 1-component grayscale into `Interleaved8 { channels: 3 }` (replicate to
   3?), or 4-component (CMYK / RGBA)? v1 could require `numcomps >= channels()`
   and map channel `k ← comp k`, erroring otherwise (simplest; matches the
   shim's `numcomps == 3` guard for the 3-channel case).
3. **Non-divisible subsampling geometry.** v1 keeps the shim's truncating
   integer division (`x / sub_x`) for byte-exact parity, with the `sub >= 1`
   guard. Should it additionally *reject* non-exact geometry
   (`width % comp.w != 0`), or is matching the shim's truncation the contract?
4. **>8-bit precision.** Clamp (shim behaviour, lossy) vs. proper down-scale vs.
   error? (Recommendation: clamp for v1 to stay byte-exact with the shim;
   document; add a scaled path later if needed.)
5. **Region decode (deferred).** Confirmed removed from v1 `DecodeOptions`
   (no `None`-only field). Ship v1 without it and add
   `region` + `opj_set_decode_area` in v2? (Recommendation: yes.)
6. **`convert` helper placement.** Ship `convert::ycbcr_to_rgb8_in_place`
   (§5a) in this crate, or leave the transform entirely in OpenSlide's tree with
   only Appendix A as the spec? (Recommendation: ship the tested helper — it's
   generic and named by transform, not vendor.)

## 10. Implementation phases

- **P1:** `inspect` + `ImageInfo`/`ComponentInfo`/`ColorSpace` (header-only).
- **P2:** `decode_to_u8` / `decode_into_u8` with `Gray8` /
  `Interleaved8 { channels }` / `Rgba8` (`AlphaMode::Opaque`), nearest
  upsampling, clamp-8-bit packing, the subsampling guard, `expected` +
  tight-buffer-length validation.
- **P3:** `convert::ycbcr_to_rgb8_in_place` (`Bt601OpenSlideRounding`) as a
  standalone tested helper.
- **P4:** golden parity tests vs the C shim (`osr_unpack_rgb` for packing,
  `osr_write_ycbcr` for the convert helper); edge-case + subsampling-guard unit
  tests.
- **P5 (future):** region decode (`opj_set_decode_area`),
  `decode_into_u8_with_stride`, `Upsampling::Linear`,
  `AlphaMode::FromComponent`, scaled >8-bit output.

---

## Appendix A — YCbCr→RGB math (contract for `convert`, §5a)

Transcribed from `osr_write_ycbcr` / helpers in the shim. This is the exact
contract of `convert::YCbCrTransform::Bt601OpenSlideRounding` — NOT run in the
decode path, but shipped as the opt-in helper (and reproducible by any
downstream that prefers to keep it in its own tree). All ops are IEEE-f64 +
`round()` + arithmetic shift, which Rust reproduces exactly. Assumes 8-bit
(offset 128, clamp `[0,255]`).

```
r_chroma = round(1.402  * (cr - 128))                          // f64::round
g_cb     = round(65536 * (0.5 - 0.34414 * (cb - 128)))         // 0.5 = round bias
g_cr     = round(65536 * (-0.71414 * (cr - 128)))
g_chroma = (g_cb + g_cr) >> 16                                 // arithmetic (i32)
b_chroma = round(1.772  * (cb - 128))

R = clamp(y + r_chroma, 0, 255)
G = clamp(y + g_chroma, 0, 255)
B = clamp(y + b_chroma, 0, 255)
```

Upsampling (`osr_unpack_aperio_ycbcr`): for each row, luma pairs `(x, x+1)` share
`cb = comps[1][y*w1 + x/2]`, `cr = comps[2][y*w2 + x/2]` (nearest / replication);
a trailing odd luma reuses the same `x/2` chroma. No `x0&1` siting handling.

**This is exactly what the caller gets by running the Appendix-A transform (i.e.
the `convert` helper) over the crate's `Interleaved8 { channels: 3 }` output
(Y, Cb-nearest, Cr-nearest per pixel).**

## Appendix B — RGB passthrough (the general packer we replicate)

From `osr_unpack_rgb`:

```c
sub_x[c] = width  / comps[c].w;    // integer division, per component
sub_y[c] = height / comps[c].h;
for y in 0..height:
  for x in 0..width:
    for c in 0..3:
      v = comps[c].data[(y / sub_y[c]) * comps[c].w + (x / sub_x[c])];
      out[(y*width + x)*3 + c] = clamp(v, 0, 255);   // osr_clamp_i32
```

Nearest-neighbour, per-component independent subsampling, clamp to 8-bit, no
color conversion. Our `OutputFormat` packing generalises this to 1/3/4 channels.
