//! Safe, idiomatic facade over the OpenJPEG-style wrapper API (roadmap **P5**).
//!
//! The functions in [`openjpeg`](super::openjpeg) mirror the C `opj_*` entry
//! points: the caller has to build an `opj_codec_private`, wire up an event
//! reporter, drive a `CodecStream`, and sequence
//! `setup → read_header → decode → end_decompress` (or the compress equivalent)
//! by hand. This module hides that plumbing behind a small [`Decoder`] /
//! [`Encoder`] surface so downstream code (the CLI, tests, external users) can
//! decode/encode without ever touching raw codec state.
//!
//! It is a thin, additive layer — it calls the exact same, already-safe
//! `opj_*` functions the parity/round-trip gates cover, so it changes no
//! byte of codec behaviour.

use super::{image as image_mod, openjpeg};
use core::num::NonZeroUsize;
use openjpeg::{opj_codec_private, opj_image, opj_image_comp, OpenJpegError};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

struct ReadOnlyCursor<'a> {
    inner: Cursor<&'a [u8]>,
}

impl<'a> ReadOnlyCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            inner: Cursor::new(data),
        }
    }
}

impl Read for ReadOnlyCursor<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf)
    }
}

impl Seek for ReadOnlyCursor<'_> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

impl Write for ReadOnlyCursor<'_> {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "read-only JPEG 2000 decode stream",
        ))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// JPEG 2000 container format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Detect from the leading bytes (see [`Format::detect`]).
    Auto,
    /// Raw JPEG 2000 codestream (`.j2k` / `.j2c` / `.jhc`).
    J2k,
    /// JP2 / JPH box format (`.jp2` / `.jph`).
    Jp2,
}

impl Format {
    /// Detect the format from the leading bytes of a codestream: the JP2
    /// signature box (`\0\0\0\x0cjP  `) or the raw-codestream SOC marker
    /// (`0xFF4F`). Returns `None` if neither prefix matches. Never returns
    /// [`Format::Auto`].
    pub fn detect(data: &[u8]) -> Option<Format> {
        const JP2_SIGNATURE: [u8; 8] = [0x00, 0x00, 0x00, 0x0c, 0x6a, 0x50, 0x20, 0x20];
        if data.starts_with(&JP2_SIGNATURE) {
            Some(Format::Jp2)
        } else if data.starts_with(&[0xff, 0x4f]) {
            Some(Format::J2k)
        } else {
            None
        }
    }

    /// Resolve [`Format::Auto`] against `data`; concrete formats pass through.
    fn resolve(self, data: &[u8]) -> Result<Format, Error> {
        match self {
            Format::Auto => Format::detect(data).ok_or(Error::UndetectableFormat),
            other => Ok(other),
        }
    }
}

/// Error returned by the safe facade.
///
/// This is the crate's single error type: the same [`OpenJpegError`] the
/// lower-level `opj_*` functions return, extended with the facade's own cases
/// (`CodecCreation`, `NoImage`, `StreamFinalize`). Re-exported as `Error` for
/// ergonomic use alongside [`Decoder`] / [`Encoder`].
pub use openjpeg::OpenJpegError as Error;

/// Image width/height (`x1 - x0`, `y1 - y0`) of a codec image, rejecting an
/// inverted area instead of underflowing.
fn image_dims(image: &opj_image) -> Result<(u32, u32), Error> {
    match (
        image.x1.checked_sub(image.x0),
        image.y1.checked_sub(image.y0),
    ) {
        (Some(w), Some(h)) => Ok((w, h)),
        _ => Err(Error::DimensionMismatch),
    }
}

/// `width * height * channels` as a byte count, or `SizeOverflow`.
fn packed_len(width: u32, height: u32, channels: usize) -> Result<usize, Error> {
    (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(channels))
        .ok_or(Error::SizeOverflow)
}

/// Maximum number of components allowed by the JPEG 2000 SIZ marker.
const MAX_COMPONENTS: usize = 16384;
/// Highest component precision accepted by the encoder facade. The tier-1
/// coder keeps samples in 32-bit integers with 6 fractional bits plus the
/// wavelet gain, so above 24 bits the encode silently loses data (and can
/// overflow `i32` in the DWT), exactly as in the C reference.
const MAX_ENCODE_PRECISION: u8 = 24;
/// Maximum number of quality layers (`opj_cparameters::tcp_rates` capacity).
const MAX_LAYERS: usize = 100;

// ---------------------------------------------------------------------------
// High-level packed-u8 decode API (see DECODE_API_PLAN.md).
//
// The decode path performs NO color-space conversion: it decodes, upsamples
// sub-sampled components to full resolution by nearest-neighbour, interleaves
// components into channels, and clamps to 8-bit. The channels are the
// codestream's components IN ORDER (for a YCbCr codestream they are Y, Cb, Cr —
// not RGB). Any color transform is the caller's job; a byte-exact helper is
// available in [`convert`] but is never invoked automatically.
// ---------------------------------------------------------------------------

/// Container-signalled colour space. REPORTED by [`Decoder::inspect`]; never
/// used to branch decoding or packing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    Unknown,
    Srgb,
    Sycc,
    Eycc,
    Greyscale,
    Cmyk,
}

impl From<openjpeg::opj_color_space> for ColorSpace {
    fn from(cs: openjpeg::opj_color_space) -> Self {
        use openjpeg::opj_color_space as C;
        match cs {
            C::Unknown => ColorSpace::Unknown,
            C::Srgb => ColorSpace::Srgb,
            C::Gray => ColorSpace::Greyscale,
            C::Sycc => ColorSpace::Sycc,
            C::EycC => ColorSpace::Eycc,
            C::Cmyk => ColorSpace::Cmyk,
        }
    }
}

/// Per-component geometry, as read from the codestream header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentInfo {
    /// Sub-sampled component width.
    pub width: u32,
    /// Sub-sampled component height.
    pub height: u32,
    /// Horizontal sub-sampling factor.
    pub dx: u32,
    /// Vertical sub-sampling factor.
    pub dy: u32,
    pub precision: u8,
    pub signed: bool,
}

/// Image geometry + signalled colour space, from the header alone (no decode).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageInfo {
    /// Image width (`x1 - x0`).
    pub width: u32,
    /// Image height (`y1 - y0`).
    pub height: u32,
    pub x0: u32,
    pub y0: u32,
    pub numcomps: u16,
    pub color_space: ColorSpace,
    pub components: Vec<ComponentInfo>,
}

impl ImageInfo {
    fn from_image(image: &opj_image) -> Result<Self, Error> {
        let (width, height) = image_dims(image)?;
        Ok(ImageInfo {
            width,
            height,
            x0: image.x0,
            y0: image.y0,
            numcomps: image.numcomps as u16,
            color_space: image.color_space.into(),
            components: image
                .comps_storage
                .iter()
                .map(|c| ComponentInfo {
                    width: c.w,
                    height: c.h,
                    dx: c.dx,
                    dy: c.dy,
                    precision: c.prec as u8,
                    signed: c.sgnd != 0,
                })
                .collect(),
        })
    }
}

/// One decoded or source image component plane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageComponent {
    pub width: u32,
    pub height: u32,
    pub dx: u32,
    pub dy: u32,
    pub precision: u8,
    pub signed: bool,
    pub data: Vec<i32>,
}

impl ImageComponent {
    pub fn new(
        width: u32,
        height: u32,
        precision: u8,
        signed: bool,
        data: Vec<i32>,
    ) -> Result<Self, Error> {
        if data.len() != packed_len(width, height, 1)? {
            return Err(Error::DimensionMismatch);
        }
        Ok(ImageComponent {
            width,
            height,
            dx: 1,
            dy: 1,
            precision,
            signed,
            data,
        })
    }
}

/// Component-plane image used by the clean public API.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub x0: u32,
    pub y0: u32,
    pub color_space: ColorSpace,
    pub components: Vec<ImageComponent>,
}

impl Image {
    pub fn new(
        width: u32,
        height: u32,
        color_space: ColorSpace,
        components: Vec<ImageComponent>,
    ) -> Result<Self, Error> {
        if components.is_empty() {
            return Err(Error::ComponentCountMismatch);
        }
        Ok(Image {
            width,
            height,
            x0: 0,
            y0: 0,
            color_space,
            components,
        })
    }

    pub fn from_interleaved_u8(
        width: u32,
        height: u32,
        color_space: ColorSpace,
        channels: usize,
        pixels: &[u8],
    ) -> Result<Self, Error> {
        if channels == 0 || channels > MAX_COMPONENTS {
            return Err(Error::ComponentCountMismatch);
        }
        if pixels.len() != packed_len(width, height, channels)? {
            return Err(Error::DimensionMismatch);
        }
        let mut components = Vec::with_capacity(channels);
        for c in 0..channels {
            let data = pixels
                .chunks_exact(channels)
                .map(|pixel| i32::from(pixel[c]))
                .collect();
            components.push(ImageComponent::new(width, height, 8, false, data)?);
        }
        Image::new(width, height, color_space, components)
    }

    fn from_opj(image: opj_image) -> Self {
        let width = image.x1.saturating_sub(image.x0);
        let height = image.y1.saturating_sub(image.y0);
        let components = image
            .comps_storage
            .into_iter()
            .take(image.numcomps as usize)
            .map(|c| ImageComponent {
                width: c.w,
                height: c.h,
                dx: c.dx,
                dy: c.dy,
                precision: c.prec as u8,
                signed: c.sgnd != 0,
                data: c.data_storage,
            })
            .collect();
        Image {
            width,
            height,
            x0: image.x0,
            y0: image.y0,
            color_space: image.color_space.into(),
            components,
        }
    }

    /// Check that the image is something the encoder can consume safely:
    /// the tile/codeblock machinery indexes component planes using geometry
    /// derived from the image grid, so every component's `width`/`height`
    /// must be exactly the sub-sampled extent of the image area, and every
    /// sample must fit the declared precision.
    fn validate_for_encode(&self) -> Result<(), Error> {
        if self.components.is_empty() || self.components.len() > MAX_COMPONENTS {
            return Err(Error::ComponentCountMismatch);
        }
        if self.width == 0 || self.height == 0 {
            return Err(Error::InvalidImage);
        }
        let x1 = self.x0.checked_add(self.width).ok_or(Error::InvalidImage)?;
        let y1 = self
            .y0
            .checked_add(self.height)
            .ok_or(Error::InvalidImage)?;
        // The tile coder works on `i32` reference-grid coordinates (as in C,
        // `opj_tcd_init_tile` rejects anything larger), so such an image can
        // never be encoded; fail before any encoder state is built.
        if x1 > i32::MAX as u32 || y1 > i32::MAX as u32 {
            return Err(Error::InvalidImage);
        }
        for c in &self.components {
            if c.dx == 0 || c.dx > 255 || c.dy == 0 || c.dy > 255 {
                return Err(Error::InvalidImage);
            }
            if c.precision == 0 || c.precision > MAX_ENCODE_PRECISION {
                return Err(Error::InvalidImage);
            }
            let expect_w = x1.div_ceil(c.dx) - self.x0.div_ceil(c.dx);
            let expect_h = y1.div_ceil(c.dy) - self.y0.div_ceil(c.dy);
            if c.width != expect_w || c.height != expect_h {
                return Err(Error::InvalidImage);
            }
            if c.data.len() != packed_len(c.width, c.height, 1)? {
                return Err(Error::DimensionMismatch);
            }
            let prec = u32::from(c.precision);
            let (lo, hi) = if c.signed {
                (-(1i64 << (prec - 1)), (1i64 << (prec - 1)) - 1)
            } else {
                (0, (1i64 << prec) - 1)
            };
            if c.data
                .iter()
                .any(|&v| i64::from(v) < lo || i64::from(v) > hi)
            {
                return Err(Error::InvalidImage);
            }
        }
        Ok(())
    }

    fn to_opj(&self) -> Result<Box<opj_image>, Error> {
        self.validate_for_encode()?;
        let parms: Vec<openjpeg::opj_image_comptparm> = self
            .components
            .iter()
            .map(|c| openjpeg::opj_image_comptparm {
                dx: c.dx,
                dy: c.dy,
                w: c.width,
                h: c.height,
                x0: 0,
                y0: 0,
                prec: u32::from(c.precision),
                bpp: u32::from(c.precision),
                sgnd: u32::from(c.signed),
            })
            .collect();
        let clrspc = match self.color_space {
            ColorSpace::Srgb => openjpeg::opj_color_space::Srgb,
            ColorSpace::Sycc => openjpeg::opj_color_space::Sycc,
            ColorSpace::Eycc => openjpeg::opj_color_space::EycC,
            ColorSpace::Greyscale => openjpeg::opj_color_space::Gray,
            ColorSpace::Cmyk => openjpeg::opj_color_space::Cmyk,
            ColorSpace::Unknown => openjpeg::opj_color_space::Unknown,
        };
        // `opj_image_tile_create` sets up the component headers without
        // allocating sample planes; the caller's planes are copied in below,
        // so allocating zero-filled planes first would only double the peak
        // memory of a large encode.
        let mut image = image_mod::opj_image_tile_create(&parms, clrspc);
        image.x0 = self.x0;
        image.y0 = self.y0;
        // Overflow-checked in `validate_for_encode`.
        image.x1 = self.x0 + self.width;
        image.y1 = self.y0 + self.height;
        for (dst, src) in image.comps_storage.iter_mut().zip(&self.components) {
            dst.data_storage = src.data.clone();
        }
        Ok(image)
    }
}

/// How the 4th channel of [`OutputFormat::Rgba8`] is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaMode {
    /// Constant `0xFF` (the OpenSlide case).
    Opaque,
    /// Take alpha from component `n` (clamped to 8-bit, nearest-upsampled).
    FromComponent(usize),
}

/// Packed 8-bit output layout. NO colour conversion is applied.
///
/// For [`OutputFormat::Interleaved8`] each output channel is a codestream
/// component IN ORDER, so for a YCbCr codestream the bytes are Y, Cb, Cr
/// (upsampled), NOT RGB. [`OutputFormat::Rgba8`] is the only variant that
/// assumes RGB semantics — use it only when the components genuinely are R, G, B
/// in order; it appends an alpha channel (still no conversion).
///
/// Samples are clamped to `0..=255` as-is: there is no precision scaling and
/// no signed offset, so components with more than 8 bits or signed samples
/// saturate. For a JP2 file with a palette, "components" are the palette
/// output channels (the decode expands the index component).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    /// One component → 1 byte/pixel.
    Gray8 { channel: usize },
    /// `channels` components in order → `channels` bytes/pixel.
    Interleaved8 { channels: NonZeroUsize },
    /// Components 0,1,2 → R,G,B (assumed already RGB) + alpha → 4 bytes/pixel.
    Rgba8 { alpha: AlphaMode },
}

impl OutputFormat {
    /// Bytes per output pixel.
    pub fn channels(&self) -> usize {
        match self {
            OutputFormat::Gray8 { .. } => 1,
            OutputFormat::Interleaved8 { channels } => channels.get(),
            OutputFormat::Rgba8 { .. } => 4,
        }
    }
}

/// Component upsampling for sub-sampled inputs. v1 ships `Nearest` only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Upsampling {
    #[default]
    Nearest,
}

/// Optional pre-decode geometry validation (mirrors the OpenSlide shim's
/// guards). Any field left `None` is not checked. `components` is the number
/// of components the decode produces: the codestream component count, or for
/// a JP2 file with a palette the number of palette channels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpectedImage {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub components: Option<u16>,
}

/// Options for the packed-u8 decode entry points.
#[derive(Clone, Copy, Debug)]
pub struct DecodeOptions {
    /// Container format (`Auto` detects from the codestream).
    pub format: Format,
    /// Worker threads (0 = single-threaded).
    pub threads: usize,
    /// Output pixel layout.
    pub output: OutputFormat,
    /// Component upsampling method.
    pub upsampling: Upsampling,
    /// Optional geometry validation, checked before the (expensive) decode.
    pub expected: Option<ExpectedImage>,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        DecodeOptions {
            format: Format::Auto,
            threads: 0,
            output: OutputFormat::Interleaved8 {
                channels: NonZeroUsize::new(3).unwrap(),
            },
            upsampling: Upsampling::Nearest,
            expected: None,
        }
    }
}

/// Result of [`Decoder::decode_to_u8`] — geometry plus the packed buffer.
#[derive(Clone, Debug)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub output: OutputFormat,
    /// Tightly packed, row-major, stride `width * output.channels()`.
    pub pixels: Vec<u8>,
}

/// Result of [`Decoder::decode_into_u8`] — geometry and bytes written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedImageInfo {
    pub width: u32,
    pub height: u32,
    pub bytes_written: usize,
}

/// A safe JPEG 2000 decoder.
///
/// ```no_run
/// use openjp2::{Decoder, Format};
/// let bytes: Vec<u8> = std::fs::read("in.j2k").unwrap();
/// let format = Format::detect(&bytes).unwrap_or(Format::J2k);
/// let image = Decoder::new(format).unwrap().decode(bytes).unwrap();
/// println!("{}x{}, {} comps", image.width, image.height, image.components.len());
/// ```
pub struct Decoder {
    format: openjpeg::CodecFormat,
    num_threads: i32,
}

impl Decoder {
    /// Create a decoder for the given container format. [`Format::Auto`] is not
    /// valid here (there are no bytes to detect from) — use the stateless
    /// [`Decoder::decode_to_u8`] / [`Decoder::inspect`] entry points, which
    /// resolve `Auto` against the codestream.
    pub fn new(format: Format) -> Result<Self, Error> {
        let codec_format = match format {
            Format::Auto => return Err(Error::UndetectableFormat),
            Format::J2k => openjpeg::CodecFormat::J2k,
            Format::Jp2 => openjpeg::CodecFormat::Jp2,
        };
        // Fail early if the codec cannot be built at all.
        openjpeg::opj_create_decompress(codec_format)?;
        Ok(Decoder {
            format: codec_format,
            num_threads: 0,
        })
    }

    /// A fresh codec for one decode call. The underlying OpenJPEG codec state
    /// machine is single-use (JP2 box state, tile bookkeeping, decode area,
    /// reduce factor all persist), so reusing it across calls could mix state
    /// from a previous, possibly malformed, codestream into the next decode.
    fn fresh_codec(&self) -> Result<Box<opj_codec_private>, Error> {
        openjpeg::opj_create_decompress(self.format)
    }

    /// Request `n` worker threads for decoding (0 = single-threaded, the
    /// default). Applied once decoding starts; a negative count makes the
    /// decode fail with [`Error::InvalidThreadCount`]. Chainable.
    pub fn with_threads(mut self, n: i32) -> Self {
        self.num_threads = n;
        self
    }

    /// Decode a complete in-memory codestream into component planes.
    pub fn decode(&mut self, data: Vec<u8>) -> Result<Image, Error> {
        self.decode_slice(&data)
    }

    /// Decode a complete in-memory codestream borrowed from the caller into
    /// component planes.
    pub fn decode_slice(&mut self, data: &[u8]) -> Result<Image, Error> {
        self.decode_reduced_slice(data, 0)
    }

    /// Decode after discarding the highest `reduce` wavelet levels.
    /// Image bounds and origin are expressed on the reduced reference grid.
    /// The codestream must contain at least `reduce + 1` resolutions.
    pub fn decode_reduced_slice(&mut self, data: &[u8], reduce: u32) -> Result<Image, Error> {
        // JPEG 2000 allows at most 33 resolution levels (reduce <= 32).
        if reduce > 32 {
            return Err(Error::InvalidParameter);
        }
        let scale = 1u64 << reduce;
        let mut codec = self.fresh_codec()?;
        let mut parameters = openjpeg::opj_dparameters::default();
        openjpeg::opj_set_default_decoder_parameters(&mut parameters);
        parameters.cp_reduce = reduce;
        openjpeg::opj_setup_decoder(&mut codec, &parameters)?;
        if self.num_threads != 0 {
            openjpeg::opj_codec_set_threads(&mut codec, self.num_threads)?;
        }

        let mut stream = ReadOnlyCursor::new(data);
        let mut image =
            openjpeg::opj_read_header(&mut stream, &mut codec)?.ok_or(Error::NoImage)?;
        if reduce != 0 {
            // Recompute component bounds from both endpoints. Rounding just
            // the span adds a spurious row or column for shifted origins.
            openjpeg::opj_set_decode_area(&mut codec, &mut image, 0, 0, 0, 0)?;
        }
        openjpeg::opj_decode(&mut codec, &mut stream, &mut image)?;
        openjpeg::opj_end_decompress(&mut codec, &mut stream)?;
        let reduce_coord = |v: u32| u64::from(v).div_ceil(scale) as u32;
        image.x0 = reduce_coord(image.x0);
        image.y0 = reduce_coord(image.y0);
        image.x1 = reduce_coord(image.x1);
        image.y1 = reduce_coord(image.y1);
        Ok(Image::from_opj(*image))
    }

    /// Decode a rectangular area of an in-memory codestream into component
    /// planes. The rectangle is in full-resolution image coordinates and uses
    /// an exclusive right/bottom edge, matching OpenJPEG's decode-area API.
    /// The rectangle must lie within `[image.x0, image.x1) x [image.y0, image.y1)`
    /// on the reference grid (the image origin may be non-zero); unlike
    /// `opj_decompress -d`, out-of-range areas are rejected with
    /// [`Error::DimensionMismatch`] rather than clamped.
    pub fn decode_region(
        &mut self,
        data: Vec<u8>,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    ) -> Result<Image, Error> {
        self.decode_region_slice(&data, x, y, width, height)
    }

    /// Decode a rectangular area of a borrowed in-memory codestream into
    /// component planes. Same bounds rules as [`Decoder::decode_region`].
    pub fn decode_region_slice(
        &mut self,
        data: &[u8],
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    ) -> Result<Image, Error> {
        let end_x = x.checked_add(width).ok_or(Error::DimensionMismatch)?;
        let end_y = y.checked_add(height).ok_or(Error::DimensionMismatch)?;
        if width == 0 || height == 0 {
            return Err(Error::DimensionMismatch);
        }

        let mut codec = self.fresh_codec()?;
        let mut parameters = openjpeg::opj_dparameters::default();
        openjpeg::opj_set_default_decoder_parameters(&mut parameters);
        openjpeg::opj_setup_decoder(&mut codec, &parameters)?;
        if self.num_threads != 0 {
            openjpeg::opj_codec_set_threads(&mut codec, self.num_threads)?;
        }

        let mut stream = ReadOnlyCursor::new(data);
        let mut image =
            openjpeg::opj_read_header(&mut stream, &mut codec)?.ok_or(Error::NoImage)?;
        let image_end_x = image.x1;
        let image_end_y = image.y1;
        if x < image.x0 || y < image.y0 || end_x > image_end_x || end_y > image_end_y {
            return Err(Error::DimensionMismatch);
        }
        openjpeg::opj_set_decode_area(
            &mut codec,
            &mut image,
            x.try_into().map_err(|_| Error::DimensionMismatch)?,
            y.try_into().map_err(|_| Error::DimensionMismatch)?,
            end_x.try_into().map_err(|_| Error::DimensionMismatch)?,
            end_y.try_into().map_err(|_| Error::DimensionMismatch)?,
        )?;
        openjpeg::opj_decode(&mut codec, &mut stream, &mut image)?;
        openjpeg::opj_end_decompress(&mut codec, &mut stream)?;
        Ok(Image::from_opj(*image))
    }

    // --- High-level packed-u8 entry points (stateless; see DECODE_API_PLAN.md) ---

    /// Read the header only and report geometry + signalled colour space,
    /// without decoding pixel data.
    pub fn inspect(data: &[u8], format: Format) -> Result<ImageInfo, Error> {
        let (_codec, _stream, image) = Self::open(data, format, 0)?;
        ImageInfo::from_image(&image)
    }

    /// Decode, upsample, and pack into a freshly-allocated buffer.
    pub fn decode_to_u8(data: &[u8], options: DecodeOptions) -> Result<DecodedImage, Error> {
        let (mut codec, mut stream, mut image) = Self::open(data, options.format, options.threads)?;
        let (width, height, len) = validate_packed_decode(&codec, &image, &options)?;

        openjpeg::opj_decode(&mut codec, &mut stream, &mut image)?;
        openjpeg::opj_end_decompress(&mut codec, &mut stream)?;

        let mut pixels = vec![0u8; len];
        pack(&image, &options.output, &mut pixels)?;
        Ok(DecodedImage {
            width,
            height,
            output: options.output,
            pixels,
        })
    }

    /// Decode, upsample, and pack into a caller-owned buffer (no intermediate
    /// allocation). v1 is tight-output only: `out.len()` must equal exactly
    /// `width * height * output.channels()`. Geometry and buffer length are
    /// validated *before* the decode runs.
    pub fn decode_into_u8(
        data: &[u8],
        options: &DecodeOptions,
        out: &mut [u8],
    ) -> Result<DecodedImageInfo, Error> {
        let (mut codec, mut stream, mut image) = Self::open(data, options.format, options.threads)?;
        let (width, height, len) = validate_packed_decode(&codec, &image, options)?;
        if out.len() != len {
            return Err(Error::OutputBufferSize);
        }

        openjpeg::opj_decode(&mut codec, &mut stream, &mut image)?;
        openjpeg::opj_end_decompress(&mut codec, &mut stream)?;

        pack(&image, &options.output, out)?;
        Ok(DecodedImageInfo {
            width,
            height,
            bytes_written: len,
        })
    }

    /// Resolve the format, build a decompressor, set threads, and read the
    /// header. Shared by the stateless entry points.
    fn open(
        data: &[u8],
        format: Format,
        threads: usize,
    ) -> Result<(Box<opj_codec_private>, ReadOnlyCursor<'_>, Box<opj_image>), Error> {
        let codec_format = match format.resolve(data)? {
            Format::J2k => openjpeg::CodecFormat::J2k,
            Format::Jp2 => openjpeg::CodecFormat::Jp2,
            Format::Auto => unreachable!("resolve() never returns Auto"),
        };
        let mut codec = openjpeg::opj_create_decompress(codec_format)?;

        let mut parameters = openjpeg::opj_dparameters::default();
        openjpeg::opj_set_default_decoder_parameters(&mut parameters);
        openjpeg::opj_setup_decoder(&mut codec, &parameters)?;
        if threads > 0 {
            let threads = i32::try_from(threads).map_err(|_| Error::InvalidThreadCount)?;
            openjpeg::opj_codec_set_threads(&mut codec, threads)?;
        }

        // Borrow the caller's bytes instead of copying the whole codestream.
        let mut stream = ReadOnlyCursor::new(data);
        let image = openjpeg::opj_read_header(&mut stream, &mut codec)?.ok_or(Error::NoImage)?;
        Ok((codec, stream, image))
    }
}

/// Sub-sampled `(w, h)` of every component the decode will produce, as far as
/// the header tells. For a JP2 file with a palette (PCLR + CMAP) the decode
/// replaces the codestream components by one component per palette channel,
/// each with the geometry of the codestream component it maps from, so the
/// pre-decode checks must look at those rather than at the header components.
/// Anything the header cannot predict (CDEF channel swaps, an invalid
/// mapping that makes the decode fail) is re-checked by [`pack`] afterwards.
fn output_geometry(codec: &opj_codec_private, image: &opj_image) -> Vec<(u32, u32)> {
    let header: Vec<(u32, u32)> = image
        .comps_storage
        .iter()
        .take(image.numcomps as usize)
        .map(|c| (c.w, c.h))
        .collect();
    match openjpeg::opj_palette_component_map(codec) {
        Some(map) if map.iter().all(|&cmp| usize::from(cmp) < header.len()) => {
            map.iter().map(|&cmp| header[usize::from(cmp)]).collect()
        }
        _ => header,
    }
}

/// Check decoded geometry against the caller's expectations (if any).
/// `ncomps` is the number of components the decode produces.
fn validate_expected(
    width: u32,
    height: u32,
    ncomps: usize,
    expected: Option<&ExpectedImage>,
) -> Result<(), Error> {
    let Some(e) = expected else { return Ok(()) };
    if e.width.is_some_and(|ew| ew != width)
        || e.height.is_some_and(|eh| eh != height)
        || e.components.is_some_and(|ec| usize::from(ec) != ncomps)
    {
        return Err(Error::DimensionMismatch);
    }
    Ok(())
}

/// Which component indices an output format reads: a contiguous range plus
/// at most one extra index. Iterated lazily, so a huge
/// `Interleaved8 { channels }` cannot drive an allocation (validation stops at
/// the first index past the last component).
fn source_components(output: &OutputFormat) -> impl Iterator<Item = usize> {
    let (range, extra) = match output {
        OutputFormat::Gray8 { channel } => (0..0, Some(*channel)),
        OutputFormat::Interleaved8 { channels } => (0..channels.get(), None),
        OutputFormat::Rgba8 { alpha } => match alpha {
            AlphaMode::Opaque => (0..3, None),
            AlphaMode::FromComponent(a) => (0..3, Some(*a)),
        },
    };
    range.chain(extra)
}

/// Validate that every component an output format reads exists and has geometry
/// that evenly divides the image (so nearest-neighbour packing is in-bounds and
/// well-defined). `comps` holds the `(w, h)` of each component. Runs before
/// the decode so failures are cheap.
fn validate_packing(
    width: u32,
    height: u32,
    comps: &[(u32, u32)],
    output: &OutputFormat,
) -> Result<(), Error> {
    for idx in source_components(output) {
        let &(cw, ch) = comps.get(idx).ok_or(Error::ComponentCountMismatch)?;
        if cw == 0 || ch == 0 || !width.is_multiple_of(cw) || !height.is_multiple_of(ch) {
            return Err(Error::UnsupportedSubsampling);
        }
    }
    Ok(())
}

/// Pre-decode checks shared by the packed-u8 entry points: geometry
/// expectations, component availability/sub-sampling for `output`, and the
/// packed buffer length (`width * height * channels`, overflow-checked).
fn validate_packed_decode(
    codec: &opj_codec_private,
    image: &opj_image,
    options: &DecodeOptions,
) -> Result<(u32, u32, usize), Error> {
    let (width, height) = image_dims(image)?;
    let comps = output_geometry(codec, image);
    validate_expected(width, height, comps.len(), options.expected.as_ref())?;
    validate_packing(width, height, &comps, &options.output)?;
    let len = packed_len(width, height, options.output.channels())?;
    Ok((width, height, len))
}

#[inline]
fn clamp_u8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

/// Pack `comp` into output channel `chan` (byte stride `stride`), upsampling to
/// `width`x`height` by nearest-neighbour. Preconditions from `validate_packing`:
/// `comp.w`/`comp.h` divide `width`/`height` exactly, so all indices are in
/// bounds. Byte-exact with the OpenSlide shim's `osr_unpack_rgb` inner loop.
fn pack_channel(
    comp: &opj_image_comp,
    width: usize,
    height: usize,
    out: &mut [u8],
    chan: usize,
    stride: usize,
) -> Result<(), Error> {
    let cw = comp.w as usize;
    let ch = comp.h as usize;
    if cw == 0 || ch == 0 || !width.is_multiple_of(cw) || !height.is_multiple_of(ch) {
        return Err(Error::UnsupportedSubsampling);
    }
    let sub_x = width / cw;
    let sub_y = height / ch;
    let data = &comp.data_storage;
    if data.len() < cw * ch {
        return Err(Error::UnsupportedSubsampling);
    }
    for y in 0..height {
        let row = (y / sub_y) * cw;
        let mut o = y * width * stride + chan;
        for x in 0..width {
            out[o] = clamp_u8(data[row + x / sub_x]);
            o += stride;
        }
    }
    Ok(())
}

/// Pack a decoded image into `out` per `output`. No colour conversion.
fn pack(image: &opj_image, output: &OutputFormat, out: &mut [u8]) -> Result<(), Error> {
    let (width, height) = image_dims(image)?;
    if out.len() != packed_len(width, height, output.channels())? {
        return Err(Error::OutputBufferSize);
    }
    let (width, height) = (width as usize, height as usize);
    let comps = &image.comps_storage;
    match output {
        OutputFormat::Gray8 { channel } => {
            let comp = comps.get(*channel).ok_or(Error::ComponentCountMismatch)?;
            pack_channel(comp, width, height, out, 0, 1)?;
        }
        OutputFormat::Interleaved8 { channels } => {
            let n = channels.get();
            if comps.len() < n {
                return Err(Error::ComponentCountMismatch);
            }
            for c in 0..n {
                pack_channel(&comps[c], width, height, out, c, n)?;
            }
        }
        OutputFormat::Rgba8 { alpha } => {
            if comps.len() < 3 {
                return Err(Error::ComponentCountMismatch);
            }
            for c in 0..3 {
                pack_channel(&comps[c], width, height, out, c, 4)?;
            }
            match alpha {
                AlphaMode::Opaque => {
                    let mut o = 3;
                    while o < out.len() {
                        out[o] = 0xFF;
                        o += 4;
                    }
                }
                AlphaMode::FromComponent(a) => {
                    let comp = comps.get(*a).ok_or(Error::ComponentCountMismatch)?;
                    pack_channel(comp, width, height, out, 3, 4)?;
                }
            }
        }
    }
    Ok(())
}

/// JPEG 2000 encode options for the clean public API.
#[derive(Clone, Debug)]
pub struct EncodeOptions {
    /// Output container (`Auto` is rejected).
    pub format: Format,
    /// Worker threads (0 = single-threaded; must fit in `i32`).
    pub threads: usize,
    pub irreversible: bool,
    pub use_mct: bool,
    /// One compression ratio per quality layer (at most 100 layers; each
    /// finite and `>= 0`, 0 = lossless). Empty means a single lossless layer.
    pub rates: Vec<f32>,
    /// Number of resolution levels, `1..=33`; must also satisfy
    /// `2^(n-1) <= min(width, height)` or encoding fails. `None` picks a
    /// default from the image size.
    pub num_resolutions: Option<i32>,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        EncodeOptions {
            format: Format::J2k,
            threads: 0,
            irreversible: false,
            use_mct: false,
            rates: vec![0.0],
            num_resolutions: None,
        }
    }
}

/// A safe JPEG 2000 encoder.
///
/// The image area `x0..x0+width`, `y0..y0+height` must lie within
/// `0..=i32::MAX` on the reference grid ([`Error::InvalidImage`] otherwise).
/// The codestream's single tile starts at the image origin.
pub struct Encoder;

impl Encoder {
    pub fn encode(image: &Image, options: &EncodeOptions) -> Result<Vec<u8>, Error> {
        let codec_format = match options.format {
            Format::Auto => return Err(Error::UndetectableFormat),
            Format::J2k => openjpeg::CodecFormat::J2k,
            Format::Jp2 => openjpeg::CodecFormat::Jp2,
        };
        // Layer rates: one entry per quality layer (at most 100, the
        // capacity of `tcp_rates`), each a finite, non-negative compression
        // ratio (0 = lossless for that layer). An empty list means one
        // lossless layer.
        if options.rates.len() > MAX_LAYERS
            || options.rates.iter().any(|r| !r.is_finite() || *r < 0.0)
        {
            return Err(Error::InvalidParameter);
        }
        if let Some(n) = options.num_resolutions {
            // 1..=33 resolutions (32 decomposition levels) per the standard.
            if !(1..=33).contains(&n) {
                return Err(Error::InvalidParameter);
            }
        }
        let threads = i32::try_from(options.threads).map_err(|_| Error::InvalidThreadCount)?;
        // The colour transform needs three components with identical geometry
        // and precision. C silently disables MCT for differing sizes and does
        // not check precision at all, which makes a "lossless" encode lossy
        // (the transformed luma no longer fits component 0's bit budget).
        if options.use_mct {
            let c = &image.components;
            if c.len() < 3
                || c[1..3].iter().any(|k| {
                    (k.dx, k.dy, k.width, k.height, k.precision)
                        != (c[0].dx, c[0].dy, c[0].width, c[0].height, c[0].precision)
                })
            {
                return Err(Error::InvalidParameter);
            }
        }

        let mut opj_image = image.to_opj()?;

        let mut codec = openjpeg::opj_create_compress(codec_format)?;
        if threads != 0 {
            openjpeg::opj_codec_set_threads(&mut codec, threads)?;
        }

        let mut params = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut params);
        if params.tcp_rates.len() < options.rates.len() {
            return Err(Error::InvalidParameter);
        }
        params.tcp_numlayers = options.rates.len() as i32;
        params.tcp_rates[..options.rates.len()].copy_from_slice(&options.rates);
        params.cp_disto_alloc = true;
        // Start the (single) tile at the image origin. With the default tile
        // origin (0, 0) the tile spans `0..x1`, and the encoder sizes its
        // output buffer from that full span: a 16x16 image at x0 = 2^30
        // would allocate gigabytes. Identical output for x0 == y0 == 0.
        // Both fit `i32` (checked in `validate_for_encode`).
        params.cp_tx0 = image.x0 as i32;
        params.cp_ty0 = image.y0 as i32;
        params.irreversible = options.irreversible;
        params.tcp_mct = i8::from(options.use_mct);
        params.numresolution = options.num_resolutions.unwrap_or_else(|| {
            let min_dim = image.width.min(image.height).max(1);
            (min_dim.ilog2() as i32 + 1).clamp(1, 6)
        });

        openjpeg::opj_setup_encoder(&mut codec, &mut params, &opj_image)?;

        let mut stream = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut opj_image, &mut stream)?;
        openjpeg::opj_encode(&mut codec, &mut stream)?;
        openjpeg::opj_end_compress(&mut codec, &mut stream)?;
        Ok(stream.into_inner())
    }
}

/// Opt-in colour conversion helpers, operating on already-packed 8-bit buffers.
///
/// These are deliberately **separate** from the decode path (see
/// DECODE_API_PLAN.md §2/§5a): the decoder never converts colour. A caller that
/// decoded a YCbCr codestream with [`OutputFormat::Interleaved8`]`{ channels: 3 }`
/// gets `[Y, Cb, Cr]` per pixel (chroma already nearest-upsampled) and may run
/// one of these to obtain RGB.
pub mod convert {
    /// Selects the exact matrix + rounding. Named by behaviour, not vendor, so
    /// it stays general.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum YCbCrTransform {
        /// BT.601 full-range coefficients with the OpenSlide shim's exact
        /// rounding: `round()` on the R/B terms, and a fixed-point `>>16` green
        /// term (with a `+0.5` bias). Byte-exact with `osr_write_ycbcr`.
        Bt601OpenSlideRounding,
    }

    #[inline]
    fn clamp_u8(v: i32) -> u8 {
        v.clamp(0, 255) as u8
    }

    /// In-place YCbCr → RGB on a tight 3-channel 8-bit buffer. Assumes chroma is
    /// already nearest-upsampled to full resolution (each pixel carries its own
    /// Y, Cb, Cr byte — as produced by `Interleaved8 { channels: 3 }`). 8-bit
    /// only (offset 128, clamp `[0,255]`). Processes
    /// `min(width*height*3, pixels.len())` bytes.
    pub fn ycbcr_to_rgb8_in_place(
        pixels: &mut [u8],
        width: u32,
        height: u32,
        transform: YCbCrTransform,
    ) {
        let n = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(3)
            .min(pixels.len());
        match transform {
            YCbCrTransform::Bt601OpenSlideRounding => {
                for p in pixels[..n].chunks_exact_mut(3) {
                    let y = p[0] as i32;
                    let cb = p[1] as i32;
                    let cr = p[2] as i32;
                    let r_chroma = (1.402_f64 * f64::from(cr - 128)).round() as i32;
                    let g_cb = (65536.0_f64 * (0.5 - 0.34414 * f64::from(cb - 128))).round() as i32;
                    let g_cr = (65536.0_f64 * (-0.71414 * f64::from(cr - 128))).round() as i32;
                    let g_chroma = (g_cb + g_cr) >> 16;
                    let b_chroma = (1.772_f64 * f64::from(cb - 128)).round() as i32;
                    p[0] = clamp_u8(y + r_chroma);
                    p[1] = clamp_u8(y + g_chroma);
                    p[2] = clamp_u8(y + b_chroma);
                }
            }
        }
    }
}

#[cfg(test)]
mod packed_api_tests {
    use super::*;
    use core::num::NonZeroUsize;

    fn nz(n: usize) -> NonZeroUsize {
        NonZeroUsize::new(n).unwrap()
    }

    /// `validate_packing` against the header components of `img`.
    fn vp(img: &opj_image, out: &OutputFormat) -> Result<(), Error> {
        let (w, h) = image_dims(img)?;
        let comps: Vec<(u32, u32)> = img.comps_storage.iter().map(|c| (c.w, c.h)).collect();
        validate_packing(w, h, &comps, out)
    }

    /// Build a synthetic decoded image. `comps` = (comp_w, comp_h, data).
    fn mk_image(w: u32, h: u32, comps: Vec<(u32, u32, Vec<i32>)>) -> opj_image {
        let mut img = opj_image {
            x1: w,
            y1: h,
            numcomps: comps.len() as u32,
            ..Default::default()
        };
        img.comps_storage = comps
            .into_iter()
            .map(|(cw, ch, data)| opj_image_comp {
                w: cw,
                h: ch,
                dx: w / cw,
                dy: h / ch,
                prec: 8,
                data_storage: data,
                ..Default::default()
            })
            .collect();
        img
    }

    #[test]
    fn interleaved8_4x4x4_direct() {
        // 2x2 image, three full-res components -> direct interleave.
        let img = mk_image(
            2,
            2,
            vec![
                (2, 2, vec![10, 20, 30, 40]),
                (2, 2, vec![11, 21, 31, 41]),
                (2, 2, vec![12, 22, 32, 42]),
            ],
        );
        let out_fmt = OutputFormat::Interleaved8 { channels: nz(3) };
        let mut out = vec![0u8; 2 * 2 * 3];
        pack(&img, &out_fmt, &mut out).unwrap();
        assert_eq!(out, vec![10, 11, 12, 20, 21, 22, 30, 31, 32, 40, 41, 42]);
    }

    #[test]
    fn interleaved8_422_nearest_upsampling() {
        // 4x2 image: full-res luma, 2x2 chroma (dx=2) -> horizontal replication.
        let y = vec![0, 1, 2, 3, 4, 5, 6, 7]; // 4x2
        let cb = vec![100, 101, 110, 111]; // 2x2
        let cr = vec![200, 201, 210, 211]; // 2x2
        let img = mk_image(4, 2, vec![(4, 2, y), (2, 2, cb), (2, 2, cr)]);
        let mut out = vec![0u8; 4 * 2 * 3];
        pack(
            &img,
            &OutputFormat::Interleaved8 { channels: nz(3) },
            &mut out,
        )
        .unwrap();
        // row 0: x=0,1 share cb/cr[0]=100/200; x=2,3 share cb/cr[1]=101/201
        assert_eq!(&out[0..3], &[0, 100, 200]);
        assert_eq!(&out[3..6], &[1, 100, 200]);
        assert_eq!(&out[6..9], &[2, 101, 201]);
        assert_eq!(&out[9..12], &[3, 101, 201]);
        // row 1: cb/cr[2]=110/210, cb/cr[3]=111/211
        assert_eq!(&out[12..15], &[4, 110, 210]);
        assert_eq!(&out[15..18], &[5, 110, 210]);
        assert_eq!(&out[18..21], &[6, 111, 211]);
        assert_eq!(&out[21..24], &[7, 111, 211]);
    }

    #[test]
    fn gray8_selects_channel_and_upsamples() {
        // Gray8{channel:1} on a subsampled chroma component.
        let img = mk_image(4, 1, vec![(4, 1, vec![0, 1, 2, 3]), (2, 1, vec![50, 60])]);
        let mut out = vec![0u8; 4];
        pack(&img, &OutputFormat::Gray8 { channel: 1 }, &mut out).unwrap();
        assert_eq!(out, vec![50, 50, 60, 60]);
    }

    #[test]
    fn rgba8_opaque_and_from_component() {
        let img = mk_image(
            1,
            2,
            vec![
                (1, 2, vec![10, 40]),
                (1, 2, vec![11, 41]),
                (1, 2, vec![12, 42]),
                (1, 2, vec![13, 43]),
            ],
        );
        let mut out = vec![0u8; 8];
        pack(
            &img,
            &OutputFormat::Rgba8 {
                alpha: AlphaMode::Opaque,
            },
            &mut out,
        )
        .unwrap();
        assert_eq!(out, vec![10, 11, 12, 0xFF, 40, 41, 42, 0xFF]);

        let mut out2 = vec![0u8; 8];
        pack(
            &img,
            &OutputFormat::Rgba8 {
                alpha: AlphaMode::FromComponent(3),
            },
            &mut out2,
        )
        .unwrap();
        assert_eq!(out2, vec![10, 11, 12, 13, 40, 41, 42, 43]);
    }

    #[test]
    fn clamp_to_u8() {
        let img = mk_image(3, 1, vec![(3, 1, vec![-5, 300, 128])]);
        let mut out = vec![0u8; 3];
        pack(&img, &OutputFormat::Gray8 { channel: 0 }, &mut out).unwrap();
        assert_eq!(out, vec![0, 255, 128]);
    }

    #[test]
    fn subsampling_guard_rejects_non_divisible_and_oversize() {
        // comp wider than the image -> rejected (would divide-by-zero).
        let img = mk_image(4, 1, vec![(5, 1, vec![0; 5])]);
        assert_eq!(
            vp(&img, &OutputFormat::Gray8 { channel: 0 }),
            Err(Error::UnsupportedSubsampling)
        );
        // non-divisible width (3 does not divide into comp.w=2 evenly: 3 % 2 != 0)
        let img2 = mk_image(3, 1, vec![(2, 1, vec![0, 1])]);
        assert_eq!(
            vp(&img2, &OutputFormat::Gray8 { channel: 0 }),
            Err(Error::UnsupportedSubsampling)
        );
    }

    #[test]
    fn component_count_guard() {
        let img = mk_image(2, 2, vec![(2, 2, vec![0; 4])]);
        assert_eq!(
            vp(&img, &OutputFormat::Interleaved8 { channels: nz(3) }),
            Err(Error::ComponentCountMismatch)
        );
        assert_eq!(
            vp(
                &img,
                &OutputFormat::Rgba8 {
                    alpha: AlphaMode::Opaque
                }
            ),
            Err(Error::ComponentCountMismatch)
        );
        // Huge channel counts / indices are rejected without allocating.
        assert_eq!(
            vp(
                &img,
                &OutputFormat::Interleaved8 {
                    channels: nz(usize::MAX)
                }
            ),
            Err(Error::ComponentCountMismatch)
        );
        let img3 = mk_image(1, 1, vec![(1, 1, vec![0]); 3]);
        assert_eq!(
            vp(
                &img3,
                &OutputFormat::Rgba8 {
                    alpha: AlphaMode::FromComponent(usize::MAX)
                }
            ),
            Err(Error::ComponentCountMismatch)
        );
    }

    #[test]
    fn expected_validation() {
        assert!(validate_expected(4, 3, 1, None).is_ok());
        assert!(validate_expected(
            4,
            3,
            1,
            Some(&ExpectedImage {
                width: Some(4),
                height: Some(3),
                components: Some(1),
            })
        )
        .is_ok());
        assert_eq!(
            validate_expected(
                4,
                3,
                1,
                Some(&ExpectedImage {
                    width: Some(5),
                    ..Default::default()
                })
            ),
            Err(Error::DimensionMismatch)
        );
    }

    #[test]
    fn output_channels() {
        assert_eq!(OutputFormat::Gray8 { channel: 0 }.channels(), 1);
        assert_eq!(OutputFormat::Interleaved8 { channels: nz(3) }.channels(), 3);
        assert_eq!(
            OutputFormat::Rgba8 {
                alpha: AlphaMode::Opaque
            }
            .channels(),
            4
        );
    }

    #[test]
    fn inspect_tolerates_cod_length_that_consumes_next_marker_prefix() {
        // Produced by dicom-toolkit-jpeg2000 0.5 for a 1x1 RGB lossless
        // codestream. Its COD marker declares one byte more than its actual
        // payload, so strict marker reading consumes the following QCD marker's
        // 0xff prefix and fails with HeaderReadFailed.
        let data = [
            0xff, 0x4f, 0xff, 0x51, 0x00, 0x2f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
            0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
            0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03,
            0x07, 0x01, 0x01, 0x07, 0x01, 0x01, 0x07, 0x01, 0x01, 0xff, 0x52, 0x00, 0x0d, 0x00,
            0x00, 0x00, 0x01, 0x01, 0x00, 0x04, 0x04, 0x00, 0x01, 0xff, 0x5c, 0x00, 0x04, 0x20,
            0x40, 0xff, 0x90, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1f, 0x00, 0x01, 0xff,
            0x93, 0xdf, 0x68, 0x18, 0x08, 0x1f, 0xff, 0xc3, 0xe4, 0x04, 0x02, 0xff, 0xc3, 0xe4,
            0x06, 0x05, 0x7f, 0x00, 0xff, 0xd9,
        ];

        let info = Decoder::inspect(&data, Format::J2k).unwrap();
        assert_eq!(info.width, 1);
        assert_eq!(info.height, 1);
        assert_eq!(info.numcomps, 3);
    }

    #[test]
    fn decode_region_slice_matches_full_decode_crop() {
        for levels in [1, 2, 3, 4] {
            for irreversible in [false, true] {
                check_region(levels, irreversible);
            }
        }
    }

    #[test]
    fn native_resolution_uses_wavelet_samples_and_rounded_bounds() {
        let pixels = (0..17 * 13).map(|i| (i % 2) * 200).collect();
        let image = Image::new(
            17,
            13,
            ColorSpace::Greyscale,
            vec![ImageComponent::new(17, 13, 8, false, pixels).unwrap()],
        )
        .unwrap();
        let data = Encoder::encode(
            &image,
            &EncodeOptions {
                format: Format::J2k,
                num_resolutions: Some(3),
                irreversible: false,
                ..Default::default()
            },
        )
        .unwrap();
        for (reduce, w, h) in [(1, 9, 7), (2, 5, 4)] {
            let im = Decoder::new(Format::J2k)
                .unwrap()
                .decode_reduced_slice(&data, reduce)
                .unwrap();
            assert_eq!((im.width, im.height), (w, h));
            let c = &im.components[0];
            assert_eq!((c.width, c.height), (w, h));
            assert_eq!(c.data, vec![100; (w * h) as usize]);
        }
        assert!(Decoder::new(Format::J2k)
            .unwrap()
            .decode_reduced_slice(&data, 32)
            .is_err());
    }

    fn check_region(levels: i32, irreversible: bool) {
        let width = 65;
        let height = 49;
        let pixels: Vec<i32> = (0..(width * height)).map(|i| (i % 251) as i32).collect();
        let image = Image::new(
            width,
            height,
            ColorSpace::Greyscale,
            vec![ImageComponent::new(width, height, 8, false, pixels).unwrap()],
        )
        .unwrap();
        let encoded = Encoder::encode(
            &image,
            &EncodeOptions {
                format: Format::J2k,
                num_resolutions: Some(levels),
                irreversible,
                ..Default::default()
            },
        )
        .unwrap();

        let full = Decoder::new(Format::J2k)
            .unwrap()
            .decode_slice(&encoded)
            .unwrap();
        for (x, y, w, h) in [
            (0, 0, 1, 1),
            (3, 2, 7, 5),
            (24, 21, 17, 15),
            (63, 45, 2, 4),
            (64, 48, 1, 1),
        ] {
            let region = Decoder::new(Format::J2k)
                .unwrap()
                .decode_region_slice(&encoded, x, y, w, h)
                .unwrap();
            assert_eq!((region.width, region.height), (w, h));
            for row in 0..h {
                let start = ((y + row) * width + x) as usize;
                assert_eq!(
                    &region.components[0].data[(row * w) as usize..((row + 1) * w) as usize],
                    &full.components[0].data[start..start + w as usize],
                    "levels={levels}, irreversible={irreversible}, rect={x},{y},{w},{h}, row={row}"
                );
            }
        }
    }

    // --- convert::ycbcr_to_rgb8_in_place ---

    /// Independent transcription of the OpenSlide shim's `osr_write_ycbcr`,
    /// used as the reference oracle for the convert helper.
    fn shim_ycbcr(y: i32, cb: i32, cr: i32) -> [u8; 3] {
        let r = (1.402_f64 * f64::from(cr - 128)).round() as i32;
        let g_cb = (65536.0_f64 * (0.5 - 0.34414 * f64::from(cb - 128))).round() as i32;
        let g_cr = (65536.0_f64 * (-0.71414 * f64::from(cr - 128))).round() as i32;
        let g = (g_cb + g_cr) >> 16;
        let b = (1.772_f64 * f64::from(cb - 128)).round() as i32;
        let c = |v: i32| v.clamp(0, 255) as u8;
        [c(y + r), c(y + g), c(y + b)]
    }

    #[test]
    fn convert_neutral_chroma_is_grayscale() {
        // cb == cr == 128 -> zero chroma -> R == G == B == clamp(y).
        for y in 0..256i32 {
            let mut px = [y as u8, 128, 128];
            convert::ycbcr_to_rgb8_in_place(
                &mut px,
                1,
                1,
                convert::YCbCrTransform::Bt601OpenSlideRounding,
            );
            let g = y.clamp(0, 255) as u8;
            assert_eq!(px, [g, g, g], "y={y}");
        }
    }

    #[test]
    fn convert_known_anchors() {
        // Hand-computed against the shim formula.
        let cases = [
            (0i32, 128i32, 128i32, [0u8, 0, 0]),
            (255, 128, 128, [255, 255, 255]),
            (128, 128, 160, [173, 105, 128]),
        ];
        for (y, cb, cr, want) in cases {
            let mut px = [y as u8, cb as u8, cr as u8];
            convert::ycbcr_to_rgb8_in_place(
                &mut px,
                1,
                1,
                convert::YCbCrTransform::Bt601OpenSlideRounding,
            );
            assert_eq!(px, want, "y={y} cb={cb} cr={cr}");
        }
    }

    #[test]
    fn convert_matches_shim_over_sweep() {
        // Dense sweep over cb/cr at several luma, vs the transcribed reference.
        let mut px = Vec::new();
        let mut refs = Vec::new();
        for &y in &[0i32, 40, 128, 200, 255] {
            for cb in 0..256i32 {
                for cr in 0..256i32 {
                    px.extend_from_slice(&[y as u8, cb as u8, cr as u8]);
                    refs.push(shim_ycbcr(y, cb, cr));
                }
            }
        }
        let px_len = px.len();
        convert::ycbcr_to_rgb8_in_place(
            &mut px,
            (px_len / 3) as u32,
            1,
            convert::YCbCrTransform::Bt601OpenSlideRounding,
        );
        for (i, want) in refs.iter().enumerate() {
            assert_eq!(&px[i * 3..i * 3 + 3], &want[..], "triple {i}");
        }
    }

    // --- end-to-end on a real fixture (skipped if testdata is absent) ---

    #[test]
    fn end_to_end_gray8_matches_raw_decode() {
        let path = "testdata/htj2k/kodim23_mono.j2c";
        let Ok(bytes) = std::fs::read(path) else {
            eprintln!("skip: {path} not present");
            return;
        };
        let info = Decoder::inspect(&bytes, Format::Auto).unwrap();
        let raw = Decoder::new(Format::J2k)
            .unwrap()
            .decode(bytes.clone())
            .unwrap();
        // Only meaningful when component 0 is full-resolution.
        if raw.components[0].width != info.width || raw.components[0].height != info.height {
            eprintln!("skip: component 0 is sub-sampled");
            return;
        }
        let decoded = Decoder::decode_to_u8(
            &bytes,
            DecodeOptions {
                format: Format::Auto,
                output: OutputFormat::Gray8 { channel: 0 },
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(decoded.width, info.width);
        assert_eq!(decoded.height, info.height);
        let want: Vec<u8> = raw.components[0]
            .data
            .iter()
            .map(|&v| v.clamp(0, 255) as u8)
            .collect();
        assert_eq!(decoded.pixels, want);

        // decode_into_u8 must produce identical bytes and reject a wrong length.
        let mut buf = vec![0u8; decoded.pixels.len()];
        let opts = DecodeOptions {
            format: Format::Auto,
            output: OutputFormat::Gray8 { channel: 0 },
            ..Default::default()
        };
        Decoder::decode_into_u8(&bytes, &opts, &mut buf).unwrap();
        assert_eq!(buf, decoded.pixels);
        let mut short = vec![0u8; decoded.pixels.len() - 1];
        assert_eq!(
            Decoder::decode_into_u8(&bytes, &opts, &mut short),
            Err(Error::OutputBufferSize)
        );
    }
}
