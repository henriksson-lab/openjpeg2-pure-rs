//! The crate's public API: [`Decoder`] / [`Encoder`] builders over in-memory
//! byte slices, plus the [`Image`] / [`ImageInfo`] types they produce and
//! consume.
//!
//! The functions in [`openjpeg`](super::openjpeg) mirror the C `opj_*` entry
//! points: the caller has to build an `opj_codec_private`, wire up an event
//! reporter, drive a stream, and sequence `setup → read_header → decode →
//! end_decompress` (or the compress equivalent) by hand. This module hides
//! that plumbing. It calls the exact same `opj_*` functions the parity and
//! round-trip gates cover, so it changes no byte of codec output.

use super::error::{from_codec, Diagnostics, Stage};
use super::{image as image_mod, openjpeg};
use core::num::NonZeroUsize;
use openjpeg::{opj_codec_private, opj_image, opj_image_comp};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

pub use super::error::{Error, Result};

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

/// Maximum number of components allowed by the JPEG 2000 SIZ marker.
const MAX_COMPONENTS: usize = 16384;
/// Highest component precision accepted by the encoder (ITU-T T.800 Table
/// A.11: Ssiz allows 1 to 38 bits).
const MAX_ENCODE_PRECISION: u8 = 38;
/// Maximum number of quality layers (`opj_cparameters::tcp_rates` capacity).
const MAX_LAYERS: usize = 100;
/// Maximum number of worker threads (the codec spawns them all up front).
const MAX_THREADS: usize = 1024;
/// JPEG 2000 allows at most 33 resolution levels (32 decomposition levels).
const MAX_RESOLUTIONS: u32 = 33;

/// Thread count as the codec's `i32`, rejecting values above [`MAX_THREADS`].
fn checked_threads(threads: usize) -> Result<i32> {
    if threads > MAX_THREADS {
        return Err(Error::InvalidParameter(format!(
            "threads = {threads}: at most {MAX_THREADS} worker threads are supported"
        )));
    }
    Ok(threads as i32)
}

/// `width * height * channels` as a byte/sample count.
fn packed_len(width: u32, height: u32, channels: usize) -> Result<usize> {
    (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(channels))
        .ok_or_else(|| {
            Error::ResourceExhausted(format!(
                "{width} x {height} x {channels} does not fit in usize"
            ))
        })
}

/// Image width/height (`x1 - x0`, `y1 - y0`) of a codec image, rejecting an
/// inverted area instead of underflowing.
fn image_dims(image: &opj_image) -> Result<(u32, u32)> {
    match (
        image.x1.checked_sub(image.x0),
        image.y1.checked_sub(image.y0),
    ) {
        (Some(w), Some(h)) => Ok((w, h)),
        _ => Err(Error::InvalidData(format!(
            "inverted image area ({}, {}) - ({}, {})",
            image.x0, image.y0, image.x1, image.y1
        ))),
    }
}

// ---------------------------------------------------------------------------
// Plain value types
// ---------------------------------------------------------------------------

/// JPEG 2000 container format.
///
/// Marked `#[non_exhaustive]`: further containers (e.g. JPX) may be added.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// Detect from the leading bytes (see [`Format::detect`]). Decode only.
    #[default]
    Auto,
    /// Raw JPEG 2000 codestream (`.j2k` / `.j2c` / `.jhc`).
    J2k,
    /// JP2 / JPH box format (`.jp2` / `.jph`).
    Jp2,
}

impl Format {
    /// Detect the format from the leading bytes of the input: the JP2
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

    /// The codec format for `data`, resolving [`Format::Auto`].
    fn codec_format(self, data: &[u8]) -> Result<openjpeg::CodecFormat> {
        match self {
            Format::Auto => Format::detect(data)
                .ok_or(Error::UnknownFormat)?
                .codec_format(data),
            Format::J2k => Ok(openjpeg::CodecFormat::J2k),
            Format::Jp2 => Ok(openjpeg::CodecFormat::Jp2),
        }
    }
}

/// Colour space signalled by the JP2 `colr` box (always
/// [`ColorSpace::Unknown`] for a raw codestream). Reported by the decoder,
/// never used to convert samples; written to the `colr` box by the JP2
/// encoder.
///
/// Marked `#[non_exhaustive]`: more enumerated colour spaces may be mapped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorSpace {
    /// Not signalled, or a colour space this crate does not name (including
    /// files whose colour is described only by an ICC profile).
    #[default]
    Unknown,
    /// sRGB.
    Srgb,
    /// sYCC (YCbCr with sRGB primaries).
    Sycc,
    /// e-sYCC.
    Eycc,
    /// Greyscale.
    Greyscale,
    /// CMYK.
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

impl From<ColorSpace> for openjpeg::opj_color_space {
    fn from(cs: ColorSpace) -> Self {
        use openjpeg::opj_color_space as C;
        match cs {
            ColorSpace::Srgb => C::Srgb,
            ColorSpace::Sycc => C::Sycc,
            ColorSpace::Eycc => C::EycC,
            ColorSpace::Greyscale => C::Gray,
            ColorSpace::Cmyk => C::Cmyk,
            ColorSpace::Unknown => C::Unknown,
        }
    }
}

/// Role of a component, from the JP2 channel-definition (`cdef`) box.
///
/// Components of a raw codestream, or of a JP2 file without a `cdef` box,
/// are [`ChannelType::Color`].
///
/// Marked `#[non_exhaustive]` so that a future channel kind is not a
/// breaking change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChannelType {
    /// A colour channel (`cdef` type 0), or no channel definition.
    #[default]
    Color,
    /// Opacity / alpha (`cdef` type 1).
    Opacity,
    /// Pre-multiplied opacity (`cdef` type 2).
    PremultipliedOpacity,
    /// Unspecified (`cdef` type 65535, or any other value).
    Unspecified,
}

impl ChannelType {
    fn from_cdef(typ: u16) -> Self {
        match typ {
            0 => ChannelType::Color,
            1 => ChannelType::Opacity,
            2 => ChannelType::PremultipliedOpacity,
            _ => ChannelType::Unspecified,
        }
    }

    /// True for [`ChannelType::Opacity`] and
    /// [`ChannelType::PremultipliedOpacity`].
    pub fn is_alpha(self) -> bool {
        matches!(
            self,
            ChannelType::Opacity | ChannelType::PremultipliedOpacity
        )
    }
}

/// Packet progression order of an encoded codestream (JPEG 2000 Part 1
/// defines exactly these five).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Progression {
    /// Layer, resolution, component, position (the default).
    #[default]
    Lrcp,
    /// Resolution, layer, component, position.
    Rlcp,
    /// Resolution, position, component, layer.
    Rpcl,
    /// Position, component, resolution, layer.
    Pcrl,
    /// Component, position, resolution, layer.
    Cprl,
}

impl From<Progression> for openjpeg::opj_prog_order {
    fn from(p: Progression) -> Self {
        use openjpeg::opj_prog_order as P;
        match p {
            Progression::Lrcp => P::Lrcp,
            Progression::Rlcp => P::Rlcp,
            Progression::Rpcl => P::Rpcl,
            Progression::Pcrl => P::Pcrl,
            Progression::Cprl => P::Cprl,
        }
    }
}

// ---------------------------------------------------------------------------
// Header information
// ---------------------------------------------------------------------------

/// Geometry of one codestream component, as read from the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ComponentInfo {
    /// Sub-sampled component width.
    pub width: u32,
    /// Sub-sampled component height.
    pub height: u32,
    /// Horizontal sub-sampling factor.
    pub dx: u32,
    /// Vertical sub-sampling factor.
    pub dy: u32,
    /// Bits per sample.
    pub precision: u8,
    /// Whether samples are signed.
    pub signed: bool,
}

/// The tile grid of a codestream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TileGrid {
    /// Reference-grid x of the first tile's left edge.
    pub x0: u32,
    /// Reference-grid y of the first tile's top edge.
    pub y0: u32,
    /// Nominal tile width (edge tiles may be clipped by the image area).
    pub width: u32,
    /// Nominal tile height (edge tiles may be clipped by the image area).
    pub height: u32,
    /// Number of tile columns.
    pub columns: u32,
    /// Number of tile rows.
    pub rows: u32,
}

/// Image properties from the header alone (no pixel decoding); see
/// [`Decoder::inspect`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImageInfo {
    /// Image width (`x1 - x0` on the reference grid).
    pub width: u32,
    /// Image height (`y1 - y0` on the reference grid).
    pub height: u32,
    /// Reference-grid x of the image area's left edge. Coordinates passed to
    /// [`Decoder::region`] include this offset.
    pub x0: u32,
    /// Reference-grid y of the image area's top edge.
    pub y0: u32,
    /// Signalled colour space.
    pub color_space: ColorSpace,
    /// Components in header order, including reconstructed depths and count
    /// when a Part 2 CBD marker defines them. A JP2 palette replaces these
    /// components with its output channels during decoding.
    pub components: Vec<ComponentInfo>,
    /// Number of resolution levels, the minimum over all components in the
    /// main header. [`Decoder::reduce`] accepts `0..num_resolutions` (tile
    /// headers may still lower it for individual tiles).
    pub num_resolutions: u32,
    /// Number of quality layers (main-header coding style).
    pub num_layers: u32,
    /// The tile grid.
    pub tiles: TileGrid,
    /// ICC profile from the JP2 `colr` box, if the file carries one.
    pub icc_profile: Option<Vec<u8>>,
    /// JPX Reader Requirements box (T.801 M.11.1), if the file has one.
    pub reader_requirements: Option<crate::jp2::ReaderRequirements>,
    /// JPX Opacity box with a chroma key (M.11.7.6, Otyp 2): samples equal
    /// to these values in every channel are transparent. Decoding applies
    /// it as an extra opacity component unless
    /// [`Decoder::apply_chroma_key`] turns that off.
    pub chroma_key: Option<Vec<i64>>,
    /// JPX file structure (T.801 Annex M): codestreams, compositing layers
    /// and composition / animation instructions, for files with more than
    /// a single codestream rendered alone (any Compositing Layer Header,
    /// Composition or Reader Requirements box, or several codestreams).
    pub jpx: Option<Box<crate::jpx::JpxInfo>>,
}

impl ImageInfo {
    fn from_header(codec: &mut opj_codec_private, image: &opj_image) -> Result<Self> {
        let (width, height) = image_dims(image)?;
        let cstr = openjpeg::opj_get_cstr_info(codec).unwrap_or_default();
        let tile = &cstr.m_default_tile_info;
        Ok(ImageInfo {
            width,
            height,
            x0: image.x0,
            y0: image.y0,
            color_space: image.color_space.into(),
            components: image
                .comps_storage
                .iter()
                .take(image.numcomps as usize)
                .map(|c| ComponentInfo {
                    width: c.w,
                    height: c.h,
                    dx: c.dx,
                    dy: c.dy,
                    precision: c.prec as u8,
                    signed: c.sgnd != 0,
                })
                .collect(),
            num_resolutions: tile
                .tccp_info_storage
                .iter()
                .map(|t| t.numresolutions)
                .min()
                .unwrap_or(0),
            num_layers: tile.numlayers,
            tiles: TileGrid {
                x0: cstr.tx0,
                y0: cstr.ty0,
                width: cstr.tdx,
                height: cstr.tdy,
                columns: cstr.tw,
                rows: cstr.th,
            },
            icc_profile: icc_of(image),
            reader_requirements: openjpeg::opj_jpx_state(codec).and_then(|j| j.rreq.clone()),
            chroma_key: openjpeg::opj_jpx_state(codec).and_then(|j| j.chroma_key.clone()),
            jpx: None,
        })
    }
}

/// The ICC profile carried by a codec image (`None` for none, and for the
/// CIELab colour description, which is stored there with length 0).
fn icc_of(image: &opj_image) -> Option<Vec<u8>> {
    let len = image.icc_profile_len as usize;
    (len > 0)
        .then(|| image.icc_profile_storage.get(..len).map(<[u8]>::to_vec))
        .flatten()
}

// ---------------------------------------------------------------------------
// Component-plane images
// ---------------------------------------------------------------------------

/// The samples of one image component, row-major.
///
/// JPEG 2000 allows up to 38 bits per sample (ITU-T T.800 Table A.11, Ssiz).
/// The decoder returns [`Samples::I32`] whenever the component's precision
/// fits an `i32` (up to 31 bits, signed or unsigned) and [`Samples::I64`] for
/// 32- to 38-bit components (and for JP2 palette columns of more than 31
/// bits). The encoder accepts either variant at any precision.
///
/// Equality compares sample values, whatever the storage width:
/// `Samples::I32(vec![1, 2]) == Samples::I64(vec![1, 2])`, and a `Samples`
/// compares equal to a `Vec<i32>` / `Vec<i64>` / slice of the same values.
///
/// Marked `#[non_exhaustive]`: further storage types may be added.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Samples {
    /// Samples of components of at most 31 bits.
    I32(Vec<i32>),
    /// Samples of 32- to 38-bit components.
    I64(Vec<i64>),
}

impl Samples {
    /// Number of samples.
    pub fn len(&self) -> usize {
        match self {
            Samples::I32(v) => v.len(),
            Samples::I64(v) => v.len(),
        }
    }

    /// Whether there are no samples.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Sample `i` widened to `i64`, or `None` if `i` is out of range.
    pub fn get(&self, i: usize) -> Option<i64> {
        match self {
            Samples::I32(v) => v.get(i).map(|&s| i64::from(s)),
            Samples::I64(v) => v.get(i).copied(),
        }
    }

    /// The samples, if stored as `i32`.
    pub fn as_i32(&self) -> Option<&[i32]> {
        match self {
            Samples::I32(v) => Some(v),
            Samples::I64(_) => None,
        }
    }

    /// The samples, if stored as `i64`.
    pub fn as_i64(&self) -> Option<&[i64]> {
        match self {
            Samples::I32(_) => None,
            Samples::I64(v) => Some(v),
        }
    }

    /// The samples for modification, if stored as `i32`.
    pub fn as_i32_mut(&mut self) -> Option<&mut Vec<i32>> {
        match self {
            Samples::I32(v) => Some(v),
            Samples::I64(_) => None,
        }
    }

    /// The samples for modification, if stored as `i64`.
    pub fn as_i64_mut(&mut self) -> Option<&mut Vec<i64>> {
        match self {
            Samples::I32(_) => None,
            Samples::I64(v) => Some(v),
        }
    }

    /// All samples widened to `i64`.
    pub fn to_i64(&self) -> Vec<i64> {
        self.iter().collect()
    }

    /// Iterate over the samples, widened to `i64`.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = i64> + '_ {
        let (a, b) = match self {
            Samples::I32(v) => (v.as_slice(), &[][..]),
            Samples::I64(v) => (&[][..], v.as_slice()),
        };
        SamplesIter {
            a: a.iter(),
            b: b.iter(),
        }
    }
}

struct SamplesIter<'a> {
    a: core::slice::Iter<'a, i32>,
    b: core::slice::Iter<'a, i64>,
}

impl Iterator for SamplesIter<'_> {
    type Item = i64;
    fn next(&mut self) -> Option<i64> {
        match self.a.next() {
            Some(&v) => Some(i64::from(v)),
            None => self.b.next().copied(),
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.a.len() + self.b.len();
        (n, Some(n))
    }
}

impl ExactSizeIterator for SamplesIter<'_> {}

impl Default for Samples {
    fn default() -> Self {
        Samples::I32(Vec::new())
    }
}

impl From<Vec<i32>> for Samples {
    fn from(v: Vec<i32>) -> Self {
        Samples::I32(v)
    }
}

impl From<Vec<i64>> for Samples {
    fn from(v: Vec<i64>) -> Self {
        Samples::I64(v)
    }
}

impl PartialEq for Samples {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Samples::I32(a), Samples::I32(b)) => a == b,
            (Samples::I64(a), Samples::I64(b)) => a == b,
            _ => self.len() == other.len() && self.iter().eq(other.iter()),
        }
    }
}

impl Eq for Samples {}

impl PartialEq<[i32]> for Samples {
    fn eq(&self, other: &[i32]) -> bool {
        match self {
            Samples::I32(a) => a.as_slice() == other,
            Samples::I64(_) => {
                self.len() == other.len() && self.iter().eq(other.iter().map(|&v| i64::from(v)))
            }
        }
    }
}

impl PartialEq<[i64]> for Samples {
    fn eq(&self, other: &[i64]) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter().copied())
    }
}

impl PartialEq<Vec<i32>> for Samples {
    fn eq(&self, other: &Vec<i32>) -> bool {
        *self == other[..]
    }
}

impl PartialEq<Vec<i64>> for Samples {
    fn eq(&self, other: &Vec<i64>) -> bool {
        *self == other[..]
    }
}

impl PartialEq<&[i32]> for Samples {
    fn eq(&self, other: &&[i32]) -> bool {
        *self == **other
    }
}

impl PartialEq<&[i64]> for Samples {
    fn eq(&self, other: &&[i64]) -> bool {
        *self == **other
    }
}

impl<const N: usize> PartialEq<[i32; N]> for Samples {
    fn eq(&self, other: &[i32; N]) -> bool {
        *self == other[..]
    }
}

impl<const N: usize> PartialEq<[i64; N]> for Samples {
    fn eq(&self, other: &[i64; N]) -> bool {
        *self == other[..]
    }
}

impl<'a> IntoIterator for &'a Samples {
    type Item = i64;
    type IntoIter = Box<dyn ExactSizeIterator<Item = i64> + 'a>;
    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}

/// One image component: a plane of samples ([`Samples`]).
///
/// Fields are public for reading and adjusting; construct with
/// [`ImageComponent::new`] (the struct is `#[non_exhaustive]`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImageComponent {
    /// Sub-sampled component width.
    pub width: u32,
    /// Sub-sampled component height.
    pub height: u32,
    /// Horizontal sub-sampling factor (1 = full resolution).
    pub dx: u32,
    /// Vertical sub-sampling factor (1 = full resolution).
    pub dy: u32,
    /// Bits per sample.
    pub precision: u8,
    /// Whether samples are signed.
    pub signed: bool,
    /// Role of the component (JP2 `cdef`).
    pub channel_type: ChannelType,
    /// Row-major samples, `width * height` of them.
    pub data: Samples,
}

impl ImageComponent {
    /// A full-resolution (`dx = dy = 1`) colour component with `i32`
    /// samples (any precision up to 31 bits; also accepted for wider
    /// precisions when the values fit). Fails with [`Error::InvalidImage`]
    /// unless `data.len() == width * height`.
    pub fn new(
        width: u32,
        height: u32,
        precision: u8,
        signed: bool,
        data: Vec<i32>,
    ) -> Result<Self> {
        Self::from_samples(width, height, precision, signed, Samples::I32(data))
    }

    /// As [`ImageComponent::new`], with `i64` samples: needed for 32- to
    /// 38-bit components.
    pub fn new_i64(
        width: u32,
        height: u32,
        precision: u8,
        signed: bool,
        data: Vec<i64>,
    ) -> Result<Self> {
        Self::from_samples(width, height, precision, signed, Samples::I64(data))
    }

    /// As [`ImageComponent::new`], with samples of either width.
    pub fn from_samples(
        width: u32,
        height: u32,
        precision: u8,
        signed: bool,
        data: Samples,
    ) -> Result<Self> {
        let n = packed_len(width, height, 1)?;
        if data.len() != n {
            return Err(Error::InvalidImage(format!(
                "component data has {} samples, expected {width} x {height} = {n}",
                data.len()
            )));
        }
        Ok(ImageComponent {
            width,
            height,
            dx: 1,
            dy: 1,
            precision,
            signed,
            channel_type: ChannelType::Color,
            data,
        })
    }

    /// Set the sub-sampling factors. `width`/`height` must already be the
    /// sub-sampled extent (checked by [`Encoder::encode`]).
    pub fn with_subsampling(mut self, dx: u32, dy: u32) -> Self {
        self.dx = dx;
        self.dy = dy;
        self
    }

    /// Set the channel type (e.g. [`ChannelType::Opacity`] for alpha).
    pub fn with_channel_type(mut self, channel_type: ChannelType) -> Self {
        self.channel_type = channel_type;
        self
    }
}

/// A component-plane image: the output of [`Decoder::decode`] and the input
/// of [`Encoder::encode`].
///
/// Fields are public for reading and adjusting; construct with
/// [`Image::new`] or [`Image::from_interleaved_u8`] (the struct is
/// `#[non_exhaustive]`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Image {
    /// Image width (on the reduced grid after [`Decoder::reduce`]).
    pub width: u32,
    /// Image height (on the reduced grid after [`Decoder::reduce`]).
    pub height: u32,
    /// Reference-grid x of the image area's left edge (of the decoded
    /// region, on the reduced grid, for a [`Decoder::region`] /
    /// [`Decoder::reduce`] decode).
    pub x0: u32,
    /// Reference-grid y of the image area's top edge (see [`Image::x0`]).
    pub y0: u32,
    /// Signalled colour space.
    pub color_space: ColorSpace,
    /// The component planes.
    pub components: Vec<ImageComponent>,
    /// ICC profile (JP2 `colr` method 2). Decoded from JP2 files; written by
    /// the JP2 encoder, ignored for [`Format::J2k`].
    pub icc_profile: Option<Vec<u8>>,
}

impl Image {
    /// An image at origin (0, 0) without ICC profile. Fails with
    /// [`Error::InvalidImage`] if `components` is empty. Component geometry
    /// is checked by [`Encoder::encode`].
    pub fn new(
        width: u32,
        height: u32,
        color_space: ColorSpace,
        components: Vec<ImageComponent>,
    ) -> Result<Self> {
        if components.is_empty() {
            return Err(Error::InvalidImage("image has no components".into()));
        }
        Ok(Image {
            width,
            height,
            x0: 0,
            y0: 0,
            color_space,
            components,
            icc_profile: None,
        })
    }

    /// Build an 8-bit unsigned image from interleaved pixels
    /// (`channels` bytes per pixel, row-major).
    pub fn from_interleaved_u8(
        width: u32,
        height: u32,
        color_space: ColorSpace,
        channels: usize,
        pixels: &[u8],
    ) -> Result<Self> {
        if channels == 0 || channels > MAX_COMPONENTS {
            return Err(Error::InvalidImage(format!(
                "channels = {channels}: must be 1..={MAX_COMPONENTS}"
            )));
        }
        let n = packed_len(width, height, channels)?;
        if pixels.len() != n {
            return Err(Error::InvalidImage(format!(
                "pixel buffer has {} bytes, expected {width} x {height} x {channels} = {n}",
                pixels.len()
            )));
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

    /// Set the reference-grid origin of the image area.
    pub fn with_origin(mut self, x0: u32, y0: u32) -> Self {
        self.x0 = x0;
        self.y0 = y0;
        self
    }

    /// Attach an ICC profile (written to the JP2 `colr` box on encode).
    pub fn with_icc_profile(mut self, icc_profile: Vec<u8>) -> Self {
        self.icc_profile = Some(icc_profile);
        self
    }

    /// Convert a decoded codec image, checking every component's sample
    /// count so an internal inconsistency surfaces as an error rather than a
    /// panic in user code that indexes `data`.
    fn from_opj(image: opj_image) -> Result<Self> {
        for (i, c) in image
            .comps_storage
            .iter()
            .take(image.numcomps as usize)
            .enumerate()
        {
            let held = if c.is_wide() {
                c.data64_storage.len()
            } else {
                c.data_storage.len()
            };
            if packed_len(c.w, c.h, 1).ok() != Some(held) {
                return Err(Error::InvalidData(format!(
                    "decoded component {i} holds {} samples, expected {}x{}",
                    held,
                    c.w,
                    c.h
                )));
            }
        }
        if image.comps_storage.len() < image.numcomps as usize {
            return Err(Error::InvalidData(
                "decoded image has fewer component planes than components".into(),
            ));
        }
        let width = image.x1.saturating_sub(image.x0);
        let height = image.y1.saturating_sub(image.y0);
        let icc_profile = icc_of(&image);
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
                channel_type: ChannelType::from_cdef(c.alpha),
                data: if c.is_wide() {
                    Samples::I64(c.data64_storage)
                } else {
                    Samples::I32(c.data_storage)
                },
            })
            .collect();
        Ok(Image {
            width,
            height,
            x0: image.x0,
            y0: image.y0,
            color_space: image.color_space.into(),
            components,
            icc_profile,
        })
    }

    /// Check that the image is something the encoder can consume safely:
    /// the tile/codeblock machinery indexes component planes using geometry
    /// derived from the image grid, so every component's `width`/`height`
    /// must be exactly the sub-sampled extent of the image area, and every
    /// sample must fit the declared precision.
    fn validate_for_encode(&self) -> Result<()> {
        let bad = |m: String| Err(Error::InvalidImage(m));
        if self.components.is_empty() || self.components.len() > MAX_COMPONENTS {
            return bad(format!(
                "{} components: must be 1..={MAX_COMPONENTS}",
                self.components.len()
            ));
        }
        if self.width == 0 || self.height == 0 {
            return bad(format!("empty image area {}x{}", self.width, self.height));
        }
        // Reference-grid coordinates are at most 2^32 - 1 (T.800 Table A.9).
        let x1 = self.x0.checked_add(self.width);
        let y1 = self.y0.checked_add(self.height);
        let (Some(x1), Some(y1)) = (x1, y1) else {
            return bad(format!(
                "image area ({}, {}) + {}x{} exceeds the reference grid (2^32 - 1)",
                self.x0, self.y0, self.width, self.height
            ));
        };
        for (i, c) in self.components.iter().enumerate() {
            if c.dx == 0 || c.dx > 255 || c.dy == 0 || c.dy > 255 {
                return bad(format!(
                    "component {i}: sub-sampling {}x{} must be 1..=255",
                    c.dx, c.dy
                ));
            }
            if c.precision == 0 || c.precision > MAX_ENCODE_PRECISION {
                return bad(format!(
                    "component {i}: precision {} must be 1..={MAX_ENCODE_PRECISION}",
                    c.precision
                ));
            }
            let expect_w = x1.div_ceil(c.dx) - self.x0.div_ceil(c.dx);
            let expect_h = y1.div_ceil(c.dy) - self.y0.div_ceil(c.dy);
            if expect_w == 0 || expect_h == 0 {
                // A sub-sampling coarser than the image area (at this origin)
                // leaves the component without samples; such a stream cannot
                // be decoded.
                return bad(format!(
                    "component {i}: sub-sampling {}x{} leaves no samples in the image area",
                    c.dx, c.dy
                ));
            }
            if c.width != expect_w || c.height != expect_h {
                return bad(format!(
                    "component {i}: size {}x{} does not match the sub-sampled image area {expect_w}x{expect_h}",
                    c.width, c.height
                ));
            }
            let n = packed_len(c.width, c.height, 1)?;
            if c.data.len() != n {
                return bad(format!(
                    "component {i}: data has {} samples, expected {n}",
                    c.data.len()
                ));
            }
            let prec = u32::from(c.precision);
            let (lo, hi) = if c.signed {
                (-(1i64 << (prec - 1)), (1i64 << (prec - 1)) - 1)
            } else {
                (0, (1i64 << prec) - 1)
            };
            if let Some(v) = c.data.iter().find(|&v| v < lo || v > hi) {
                return bad(format!(
                    "component {i}: sample {v} outside the {}{prec}-bit range {lo}..={hi}",
                    if c.signed { "signed " } else { "" }
                ));
            }
        }
        Ok(())
    }

    /// Check what the JP2 writer can signal: one ICC profile, and at most
    /// one (non-premultiplied) opacity channel following the colour channels
    /// of an sRGB, sYCC or greyscale image (further components are then
    /// signalled as unspecified). The codec would otherwise drop the channel
    /// definition with only a warning.
    fn validate_jp2_metadata(&self) -> Result<()> {
        if let Some(icc) = &self.icc_profile {
            if icc.is_empty() || icc.len() > (u32::MAX - 11) as usize {
                return Err(Error::InvalidImage(format!(
                    "ICC profile of {} bytes: must be 1..={} bytes",
                    icc.len(),
                    u32::MAX - 11
                )));
            }
        }
        // Without an opacity channel no `cdef` box is written, so every
        // component decodes as a colour channel. With one, the writer marks
        // the colour channels `Color` and every other non-alpha component
        // `Unspecified`. Reject an `Unspecified` the box cannot carry.
        let unspecified_before = |first_allowed: usize| match self
            .components
            .iter()
            .position(|c| c.channel_type == ChannelType::Unspecified)
        {
            Some(i) if i < first_allowed => Err(Error::Unsupported(format!(
                "component {i}: the JP2 writer signals ChannelType::Unspecified only for \
                     components after the colour channels of an image with an opacity channel"
            ))),
            _ => Ok(()),
        };
        let alpha: Vec<usize> = (0..self.components.len())
            .filter(|&i| self.components[i].channel_type.is_alpha())
            .collect();
        let Some(&a) = alpha.first() else {
            return unspecified_before(usize::MAX);
        };
        let unsupported = |m: String| Err(Error::Unsupported(m));
        if alpha.len() > 1 {
            return unsupported(format!(
                "{} opacity channels: the JP2 writer signals at most one",
                alpha.len()
            ));
        }
        if self.components[a].channel_type == ChannelType::PremultipliedOpacity {
            return unsupported("the JP2 writer cannot signal pre-multiplied opacity".into());
        }
        if self.icc_profile.is_some() {
            return unsupported(
                "the JP2 writer cannot signal an opacity channel together with an ICC profile"
                    .into(),
            );
        }
        let colour_channels = match self.color_space {
            ColorSpace::Srgb | ColorSpace::Sycc => 3,
            ColorSpace::Greyscale => 1,
            cs => {
                return unsupported(format!(
                    "the JP2 writer signals an opacity channel only for sRGB, sYCC or greyscale images, not {cs:?}"
                ))
            }
        };
        if a < colour_channels {
            return Err(Error::InvalidImage(format!(
                "component {a} is marked as opacity but is one of the {colour_channels} colour channels of a {:?} image",
                self.color_space
            )));
        }
        unspecified_before(colour_channels)
    }

    /// Convert an image already checked by validate_for_encode.
    fn to_opj(&self, jp2: bool) -> Result<Box<opj_image>> {
        if jp2 {
            self.validate_jp2_metadata()?;
        }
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
        // `opj_image_tile_create` sets up the component headers without
        // allocating sample planes; the caller's planes are copied in below,
        // so allocating zero-filled planes first would only double the peak
        // memory of a large encode.
        let mut image = image_mod::opj_image_tile_create(&parms, self.color_space.into());
        image.x0 = self.x0;
        image.y0 = self.y0;
        // Overflow-checked in `validate_for_encode`.
        image.x1 = self.x0 + self.width;
        image.y1 = self.y0 + self.height;
        for (dst, src) in image.comps_storage.iter_mut().zip(&self.components) {
            // Range-checked in `validate_for_encode`: a component of at most
            // 31 bits fits `i32` storage whatever its `Samples` variant.
            if dst.is_wide() {
                dst.data64_storage = src.data.to_i64();
            } else {
                dst.data_storage = match &src.data {
                    Samples::I32(v) => v.clone(),
                    Samples::I64(v) => v.iter().map(|&x| x as i32).collect(),
                };
            }
            if jp2 && src.channel_type.is_alpha() {
                dst.alpha = 1;
            }
        }
        if jp2 {
            if let Some(icc) = &self.icc_profile {
                // Length checked in `validate_jp2_metadata`.
                image.icc_profile_len = icc.len() as u32;
                image.icc_profile_storage = icc.clone();
            }
        }
        Ok(image)
    }
}

// ---------------------------------------------------------------------------
// Packed 8-bit output
//
// The packed path performs NO colour-space conversion: it decodes, upsamples
// sub-sampled components to full resolution by nearest-neighbour, interleaves
// components into channels, and clamps to 8 bits. The channels are the
// decoded components IN ORDER (for a YCbCr codestream they are Y, Cb, Cr —
// not RGB). A byte-exact YCbCr helper is available in [`convert`] but is
// never invoked automatically.
// ---------------------------------------------------------------------------

/// How the 4th channel of [`OutputFormat::Rgba8`] is filled.
///
/// Marked `#[non_exhaustive]`: more alpha sources may be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AlphaMode {
    /// Constant `0xFF`.
    Opaque,
    /// Take alpha from component `n` (clamped to 8-bit, nearest-upsampled).
    FromComponent(usize),
}

/// Packed 8-bit output layout. NO colour conversion is applied.
///
/// For [`OutputFormat::Interleaved8`] each output channel is a decoded
/// component IN ORDER, so for a YCbCr codestream the bytes are Y, Cb, Cr
/// (upsampled), NOT RGB. [`OutputFormat::Rgba8`] is the only variant that
/// assumes RGB semantics — use it only when the components genuinely are R,
/// G, B in order; it appends an alpha channel (still no conversion).
///
/// Samples are clamped to `0..=255` as-is: there is no precision scaling and
/// no signed offset, so components with more than 8 bits or signed samples
/// saturate. For a JP2 file with a palette, "components" are the palette
/// output channels; with [`Decoder::components`] they are the selected
/// components in the order given.
///
/// Marked `#[non_exhaustive]`: more layouts may be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OutputFormat {
    /// One component → 1 byte/pixel.
    Gray8 {
        /// Index of the component to output.
        channel: usize,
    },
    /// The first `channels` components in order → `channels` bytes/pixel.
    Interleaved8 {
        /// Number of leading components to interleave.
        channels: NonZeroUsize,
    },
    /// Components 0, 1, 2 → R, G, B (assumed already RGB) + alpha → 4
    /// bytes/pixel.
    Rgba8 {
        /// Source of the alpha byte.
        alpha: AlphaMode,
    },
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

/// Component upsampling for sub-sampled inputs in the packed 8-bit output.
///
/// Marked `#[non_exhaustive]`: only `Nearest` exists today.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Upsampling {
    /// Nearest-neighbour (sample replication), as OpenJPEG's
    /// `opj_decompress -upsample`: the output pixel at reference-grid
    /// position `x` (on the reduced grid after [`Decoder::reduce`]) takes the
    /// component sample at `floor(x / dx)`, i.e. each sample is repeated
    /// `dx` times from its grid position `k * dx`, and pixels before the
    /// first sample position (an image origin that is not a multiple of
    /// `dx`) take the first sample. Likewise vertically with `dy`. Odd
    /// image sizes and origins are supported.
    #[default]
    Nearest,
}

/// Optional pre-decode validation of the decoded geometry (see
/// [`Decoder::expect_image`]). Any field left `None` is not checked.
///
/// Marked `#[non_exhaustive]` so that more checks can be added; build it
/// with [`ExpectedImage::new`] and the `with_*` setters:
///
/// ```
/// let e = openjp2::ExpectedImage::new().with_width(1024).with_components(3);
/// assert_eq!((e.width, e.height, e.components), (Some(1024), None, Some(3)));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExpectedImage {
    /// Expected output width (after [`Decoder::reduce`] / [`Decoder::region`]).
    pub width: Option<u32>,
    /// Expected output height (after [`Decoder::reduce`] / [`Decoder::region`]).
    pub height: Option<u32>,
    /// Expected number of decoded components: the codestream component count,
    /// the number of palette channels for a JP2 file with a palette, or the
    /// number of components selected with [`Decoder::components`].
    pub components: Option<u16>,
}

impl ExpectedImage {
    /// No expectations (every check disabled).
    pub fn new() -> Self {
        Self::default()
    }

    /// Expect this output width.
    pub fn with_width(mut self, width: u32) -> Self {
        self.width = Some(width);
        self
    }

    /// Expect this output height.
    pub fn with_height(mut self, height: u32) -> Self {
        self.height = Some(height);
        self
    }

    /// Expect this number of decoded components.
    pub fn with_components(mut self, components: u16) -> Self {
        self.components = Some(components);
        self
    }
}

/// Result of [`Decoder::decode_to_u8`]: geometry plus the packed buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodedImage {
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// The layout of `pixels`.
    pub output: OutputFormat,
    /// Tightly packed, row-major, stride `width * output.channels()`.
    pub pixels: Vec<u8>,
}

/// Result of [`Decoder::decode_into_u8`]: geometry and bytes written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodedImageInfo {
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Bytes written (always the whole buffer).
    pub bytes_written: usize,
}

// ---------------------------------------------------------------------------
// Decoder
// ---------------------------------------------------------------------------

/// A JPEG 2000 decoder for in-memory data, configured with chainable
/// setters. Settings are validated when a terminal method runs; one
/// `Decoder` can decode any number of inputs (each call uses a fresh codec).
///
/// ```
/// use openjp2::{ColorSpace, Decoder, Encoder, Image, ImageComponent, OutputFormat};
///
/// # fn main() -> Result<(), openjp2::Error> {
/// // Make a small codestream to decode.
/// let samples = (0..64 * 48).map(|i| (i % 256) as i32).collect();
/// let plane = ImageComponent::new(64, 48, 8, false, samples)?;
/// let image = Image::new(64, 48, ColorSpace::Greyscale, vec![plane])?;
/// let bytes = Encoder::new().resolutions(3).encode(&image)?;
///
/// // Header only.
/// let info = Decoder::new().inspect(&bytes)?;
/// assert_eq!((info.width, info.height, info.num_resolutions), (64, 48, 3));
///
/// // Full decode to component planes.
/// let full = Decoder::new().decode(&bytes)?;
/// assert_eq!(full.components, image.components);
///
/// // Half resolution, 32x16 region (full-resolution coordinates).
/// let part = Decoder::new().reduce(1).region(16, 16, 32, 16).decode(&bytes)?;
/// assert_eq!((part.width, part.height), (16, 8));
///
/// // Packed 8-bit grey output.
/// let gray = Decoder::new().decode_to_u8(&bytes, OutputFormat::Gray8 { channel: 0 })?;
/// assert_eq!(gray.pixels.len(), 64 * 48);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decoder {
    format: Format,
    threads: usize,
    reduce: u32,
    region: Option<(u32, u32, u32, u32)>,
    layers: u32,
    components: Option<Vec<u16>>,
    upsampling: Upsampling,
    expected: Option<ExpectedImage>,
    max_memory: Option<u64>,
    codestream: u32,
    data_refs: Vec<(u16, std::path::PathBuf)>,
    ignore_chroma_key: bool,
}

/// One decode in progress: codec with the header read and every request
/// applied, ready for `opj_decode`.
struct Session<'a> {
    depths: (u32, u32),
    codec: Box<opj_codec_private>,
    stream: ReadOnlyCursor<'a>,
    image: Box<opj_image>,
    diag: Diagnostics,
}

impl Decoder {
    /// A decoder with default settings: auto-detected format,
    /// single-threaded, full resolution, whole image, all layers and
    /// components.
    pub fn new() -> Self {
        Self::default()
    }

    /// Container format of the input ([`Format::Auto`] by default: detect
    /// from the leading bytes).
    pub fn format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }

    /// Worker threads: 0 (the default) decodes on the calling thread, `n >= 1`
    /// uses a pool of `n` worker threads; at most 1024. This setting is
    /// authoritative: the `OPJ_NUM_THREADS` environment variable honoured by
    /// the C library is ignored.
    pub fn threads(mut self, threads: usize) -> Self {
        self.threads = threads;
        self
    }

    /// Discard the `reduce` highest resolution levels. Must be lower than the
    /// codestream's [`ImageInfo::num_resolutions`]. Output coordinates are on
    /// the reduced grid: `ceil(c / 2^reduce)` for every reference-grid
    /// coordinate `c`. For a shared Part 2 directional decomposition, each
    /// axis uses its own number of splits in the discarded levels.
    pub fn reduce(mut self, reduce: u32) -> Self {
        self.reduce = reduce;
        self
    }

    /// Decode only the area `[x, x + width) x [y, y + height)`, in
    /// full-resolution reference-grid coordinates (the image origin
    /// [`ImageInfo::x0`] / [`ImageInfo::y0`] may be non-zero). The area must
    /// lie within the image; out-of-range areas are rejected with
    /// [`Error::InvalidParameter`] rather than clamped. Combines with
    /// [`Decoder::reduce`]: the result covers
    /// `[ceil(x / 2^r), ceil((x + width) / 2^r))` on the reduced grid.
    pub fn region(mut self, x: u32, y: u32, width: u32, height: u32) -> Self {
        self.region = Some((x, y, width, height));
        self
    }

    /// Decode at most `layers` quality layers (0 = all, the default; values
    /// above the codestream's layer count decode all layers).
    pub fn layers(mut self, layers: u32) -> Self {
        self.layers = layers;
        self
    }

    /// Select components from [`ImageInfo::components`] in the given order
    /// (an empty list restores the default: all components). Indices must be
    /// distinct and in range.
    ///
    /// A selection skips JP2 palette and channel definitions, JPX chroma
    /// keys and the inverse Part 1 multi-component transform. For a Part 1
    /// MCT-coded RGB image the samples are the transformed (YCbCr-like)
    /// components. When a Part 2 CBD marker defines reconstructed components,
    /// the decoder processes all transform inputs before selecting outputs.
    pub fn components(mut self, components: &[u16]) -> Self {
        self.components = (!components.is_empty()).then(|| components.to_vec());
        self
    }

    /// Upsampling used by the packed 8-bit output for sub-sampled components.
    pub fn upsampling(mut self, upsampling: Upsampling) -> Self {
        self.upsampling = upsampling;
        self
    }

    /// Check the decoded geometry against `expected` after reading the
    /// header and before the (expensive) decode; a mismatch fails with
    /// [`Error::UnexpectedImage`]. Applies to every decode method.
    pub fn expect_image(mut self, expected: ExpectedImage) -> Self {
        self.expected = Some(expected);
        self
    }

    /// Set an approximate working memory limit in bytes. This includes any
    /// assembled JPX fragment stream, output planes, tile parameters, code-block
    /// structures and tile sample buffers. The decoder also checks the limit
    /// before palette expansion and chroma-key opacity allocation.
    /// A request exceeding the estimate fails with [`Error::ResourceExhausted`].
    ///
    /// The estimate excludes caller-owned input bytes, packed output from
    /// [`Decoder::decode_to_u8`], thread stacks and small per-thread scratch
    /// buffers.
    ///
    /// No bound is set by default, so every valid file decodes. A JPEG 2000
    /// header can declare an image far larger than the file (gigapixels from a
    /// few hundred bytes), so **set a bound when decoding untrusted input**.
    /// Output planes use 4 bytes per sample through 31 bits of precision and
    /// 8 bytes above that. Tile buffers, compressed tile data and code-block
    /// bookkeeping require additional memory.
    pub fn max_memory(mut self, bytes: u64) -> Self {
        self.max_memory = Some(bytes);
        self
    }

    /// JPX files (ITU-T T.801 Annex M): decode codestream `index` (0, the
    /// default, is the first), numbered over the Contiguous Codestream and
    /// Fragment Table boxes in file order (M.11.3). The JP2 Header box
    /// describes it; Codestream Header boxes are not read. A raw codestream
    /// has only codestream 0.
    pub fn codestream(mut self, index: u32) -> Self {
        self.codestream = index;
        self
    }

    /// JPX files whose Fragment Table box places codestream fragments in
    /// other files: read the fragments of data reference `index` (1-based,
    /// as in the Data Reference box, M.11.2) from the local file `path`.
    /// URLs in the file are never opened; a fragment in another file
    /// without a path given here fails with an error naming its URL.
    pub fn data_reference(mut self, index: u16, path: impl Into<std::path::PathBuf>) -> Self {
        self.data_refs.retain(|(i, _)| *i != index);
        self.data_refs.push((index, path.into()));
        self
    }

    /// JPX chroma key (T.801 M.11.7.6, Opacity box with Otyp 2): by
    /// default (`true`) the decoded image gets one more component, an
    /// [`ChannelType::Opacity`] plane with the precision of the first
    /// channel, 0 where every channel equals the key and the maximum value
    /// elsewhere (also seen by the packed outputs, e.g. as the alpha of
    /// [`OutputFormat::Rgba8`] with [`AlphaMode::FromComponent`]). Not applied with [`Decoder::components`]
    /// or when the channels differ in size. `false` leaves the channels as
    /// they are; [`ImageInfo::chroma_key`] reports the key either way.
    pub fn apply_chroma_key(mut self, apply: bool) -> Self {
        self.ignore_chroma_key = !apply;
        self
    }

    /// The chroma key to apply to this decode's output, if any.
    fn chroma_key(&self, codec: &opj_codec_private) -> Option<Vec<i64>> {
        if self.ignore_chroma_key || self.components.is_some() {
            return None;
        }
        openjpeg::opj_jpx_state(codec).and_then(|j| j.chroma_key.clone())
    }

    /// Read the header only and report the image properties, without
    /// decoding pixel data. Honors [`Decoder::format`], validates [`Decoder::threads`]
    /// and uses [`Decoder::codestream`] to select the header. JPX fragments use
    /// [`Decoder::data_reference`] and [`Decoder::max_memory`]. Pixel decode
    /// settings such as reduction and region selection are ignored.
    pub fn inspect(&self, data: &[u8]) -> Result<ImageInfo> {
        let mut s = self.open(data, false)?;
        let mut info = ImageInfo::from_header(&mut s.codec, &s.image)?;
        // The codestream decoder tolerates some malformed trailing boxes;
        // so does this report (no `jpx` then).
        if let Some(j) = crate::jpx::JpxInfo::parse(data).ok().filter(|_| data.get(4..8) == Some(b"jP  ")) {
            if j.codestreams > 1 || j.explicit_layers || j.composition.is_some() || j.reader_requirements.is_some() {
                info.jpx = Some(Box::new(j));
            }
        }
        Ok(info)
    }

    /// Decode into component planes.
    pub fn decode(&self, data: &[u8]) -> Result<Image> {
        let s = self.open(data, true)?;
        let (width, height) = Self::output_dims(&s)?;
        let ncomps = self.output_geometry(&s).len();
        self.check_expected(width, height, ncomps)?;
        Image::from_opj(*self.finish(s)?)
    }

    /// Decode, upsample and pack into a freshly allocated 8-bit buffer.
    /// Component availability and sub-sampling are validated before the
    /// decode runs.
    pub fn decode_to_u8(&self, data: &[u8], output: OutputFormat) -> Result<DecodedImage> {
        let s = self.open(data, true)?;
        let (width, height, len) = self.validate_packed(&s, &output)?;
        // Up to 255 x 255 output pixels per decoded sample (sub-sampled
        // components are upsampled), so the header can announce far more
        // than the decode itself allocates: reserve fallibly, before decoding.
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(len).map_err(|_| {
            Error::ResourceExhausted(format!(
                "cannot allocate {len} bytes for the {width}x{height} packed output"
            ))
        })?;
        let image = self.finish(s)?;
        pixels.resize(len, 0);
        pack(&image, &output, &mut pixels)?;
        Ok(DecodedImage {
            width,
            height,
            output,
            pixels,
        })
    }

    /// Decode, upsample and pack into a caller-owned buffer, without an
    /// intermediate pixel allocation. `out.len()` must equal exactly
    /// `width * height * output.channels()` for the output geometry
    /// ([`Error::OutputBufferSize`] otherwise); geometry and buffer length
    /// are validated before the decode runs.
    pub fn decode_into_u8(
        &self,
        data: &[u8],
        output: OutputFormat,
        out: &mut [u8],
    ) -> Result<DecodedImageInfo> {
        let s = self.open(data, true)?;
        let (width, height, len) = self.validate_packed(&s, &output)?;
        if out.len() != len {
            return Err(Error::OutputBufferSize {
                expected: len,
                actual: out.len(),
            });
        }
        let image = self.finish(s)?;
        pack(&image, &output, out)?;
        Ok(DecodedImageInfo {
            width,
            height,
            bytes_written: len,
        })
    }

    /// Resolve the format, build a decompressor with a diagnostics reporter,
    /// set threads, read the header and (if `apply`) apply reduce, layers,
    /// component selection and region.
    fn open<'a>(&self, data: &'a [u8], apply: bool) -> Result<Session<'a>> {
        let threads = checked_threads(self.threads)?;
        if apply {
            self.validate_request()?;
        }
        let codec_format = self.format.codec_format(data)?;
        let diag = Diagnostics::default();
        let err = |e| from_codec(e, Stage::Decode, &diag);
        let mut codec = openjpeg::opj_create_decompress(codec_format).map_err(err)?;
        openjpeg::opj_set_event_reporter(&mut codec, diag.clone());

        let mut parameters = openjpeg::opj_dparameters::default();
        openjpeg::opj_set_default_decoder_parameters(&mut parameters);
        if apply {
            parameters.cp_reduce = self.reduce;
            parameters.cp_layer = self.layers;
        }
        openjpeg::opj_setup_decoder(&mut codec, &parameters).map_err(err)?;
        if self.codestream != 0 && codec_format == openjpeg::CodecFormat::J2k {
            return Err(Error::InvalidParameter(format!(
                "codestream {}: a raw codestream has only codestream 0",
                self.codestream
            )));
        }
        openjpeg::opj_set_jpx_options(&mut codec, self.codestream, &self.data_refs, self.max_memory)
            .map_err(err)?;
        // Always set for a decode: the requested count is authoritative. The
        // pool spawns its workers immediately, so a header-only `inspect`
        // (which never uses them) skips it; the count is still validated.
        if apply {
            openjpeg::opj_codec_set_threads(&mut codec, threads).map_err(err)?;
        }

        // Borrow the caller's bytes instead of copying the whole codestream.
        let mut stream = ReadOnlyCursor::new(data);
        let mut image = openjpeg::opj_read_header(&mut stream, &mut codec)
            .map_err(err)?
            .ok_or_else(|| err(openjpeg::OpenJpegError::NoImage))?;

        if apply {
            if let Some(comps) = &self.components {
                let n = image.numcomps;
                if let Some(&bad) = comps.iter().find(|&&c| u32::from(c) >= n) {
                    return Err(Error::InvalidParameter(format!(
                        "components: index {bad} out of range, the codestream has {n} component(s)"
                    )));
                }
                let indices: Vec<u32> = comps.iter().map(|&c| u32::from(c)).collect();
                openjpeg::opj_set_decoded_components(&mut codec, &indices, false).map_err(err)?;
            }
            if let Some((x, y, w, h)) = self.region {
                // Checked in `validate_request`.
                let (x1, y1) = (x + w, y + h);
                if x < image.x0 || y < image.y0 || x1 > image.x1 || y1 > image.y1 {
                    return Err(Error::InvalidParameter(format!(
                        "region [{x}, {x1}) x [{y}, {y1}) is not within the image area [{}, {}) x [{}, {})",
                        image.x0, image.x1, image.y0, image.y1
                    )));
                }
                let c = i64::from;
                openjpeg::opj_set_decode_area(&mut codec, &mut image, c(x), c(y), c(x1), c(y1))
                    .map_err(err)?;
            } else if self.reduce != 0 {
                // Recompute component bounds from both endpoints. Rounding
                // just the span adds a spurious row or column for shifted
                // origins.
                openjpeg::opj_set_decode_area(&mut codec, &mut image, 0, 0, 0, 0).map_err(err)?;
            }
            if self.region.is_some() || self.reduce != 0 {
                self.check_nonempty_components(&image)?;
            }
            if let Some(limit) = self.max_memory {
                self.check_memory(&mut codec, &image, limit, &diag)?;
            }
        }
        Ok(Session {
            depths: openjpeg::reduction_depths(&codec, parameters.cp_reduce),
            codec,
            stream,
            image,
            diag,
        })
    }

    /// Up-front part of [`Decoder::max_memory`]: the output planes and the
    /// per-tile parameter array must fit; then hand the bound to the codec,
    /// which checks each tile before building it.
    fn check_memory(
        &self,
        codec: &mut opj_codec_private,
        image: &opj_image,
        limit: u64,
        diag: &Diagnostics,
    ) -> Result<()> {
        let n = (image.numcomps as usize).min(image.comps_storage.len());
        let planes = openjpeg::codestream(codec).map_or_else(
            || crate::j2k::opj_image_sample_bytes(image),
            |j2k| j2k.output_sample_bytes(image),
        );
        let tiles = openjpeg::opj_tile_count(codec).unwrap_or(1);
        let per_tile = core::mem::size_of::<crate::j2k::opj_tcp>() as u64
            + n as u64 * core::mem::size_of::<crate::j2k::opj_tccp>() as u64;
        let fragments = openjpeg::fragment_bytes(codec);
        let need = fragments.saturating_add(planes).saturating_add(tiles.saturating_mul(per_tile));
        if need > limit {
            return Err(Error::ResourceExhausted(format!(
                "decoding needs at least about {need} bytes, over the memory limit of {limit} bytes"
            )));
        }
        openjpeg::opj_set_decoder_memory_limit(codec, (limit - fragments).max(1))
            .map_err(|e| from_codec(e, Stage::Decode, diag))
    }

    /// After a region / reduce has been applied: every component the decode
    /// produces must keep at least one sample. A small region (or a small
    /// image) can round to nothing on the reduced, sub-sampled component
    /// grid; the codec would then fail with a misleading data error.
    fn check_nonempty_components(&self, image: &opj_image) -> Result<()> {
        let n = (image.numcomps as usize).min(image.comps_storage.len());
        let all: Vec<u16>;
        let selected: &[u16] = match &self.components {
            Some(c) => c,
            None => {
                all = (0..n).map(|i| i as u16).collect();
                &all
            }
        };
        for &i in selected {
            let Some(c) = image.comps_storage.get(usize::from(i)) else {
                continue;
            };
            if c.w == 0 || c.h == 0 {
                let area = match self.region {
                    Some((x, y, w, h)) => format!("region ({x}, {y}) + {w}x{h}"),
                    None => "the image".to_owned(),
                };
                return Err(Error::InvalidParameter(format!(
                    "{area} leaves component {i} empty ({}x{}) at reduce = {}",
                    c.w, c.h, self.reduce
                )));
            }
        }
        Ok(())
    }

    /// Checks on the request that need no header.
    fn validate_request(&self) -> Result<()> {
        if self.reduce >= MAX_RESOLUTIONS {
            return Err(Error::InvalidParameter(format!(
                "reduce = {}: must be below {MAX_RESOLUTIONS} (and below the codestream's resolution count)",
                self.reduce
            )));
        }
        if let Some((x, y, w, h)) = self.region {
            if w == 0 || h == 0 {
                return Err(Error::InvalidParameter(format!(
                    "region size {w}x{h} must be non-zero"
                )));
            }
            if x.checked_add(w).is_none() || y.checked_add(h).is_none() {
                return Err(Error::InvalidParameter(format!(
                    "region ({x}, {y}) + {w}x{h} overflows u32"
                )));
            }
        }
        Ok(())
    }

    /// Run the decode and put the image bounds on the reduced grid.
    fn finish(&self, mut s: Session<'_>) -> Result<Box<opj_image>> {
        let err = |e| from_codec(e, Stage::Decode, &s.diag);
        openjpeg::opj_decode(&mut s.codec, &mut s.stream, &mut s.image).map_err(err)?;
        openjpeg::opj_end_decompress(&mut s.codec, &mut s.stream).map_err(err)?;
        let key = self.chroma_key(&s.codec);
        // Release tile workspace and assembled JPX fragments before allocating alpha.
        drop(s.codec);
        let mut image = s.image;
        if let Some(key) = key {
            apply_chroma_key(&mut image, &key, self.max_memory)?;
        }
        let (rx, ry) = s.depths;
        image.x0 = reduce_coord(image.x0, rx);
        image.y0 = reduce_coord(image.y0, ry);
        image.x1 = reduce_coord(image.x1, rx);
        image.y1 = reduce_coord(image.y1, ry);
        Ok(image)
    }

    /// Output width/height (reduced grid) as known after the header.
    fn output_dims(s: &Session<'_>) -> Result<(u32, u32)> {
        let (rx, ry) = s.depths;
        let reduced = opj_image {
            x0: reduce_coord(s.image.x0, rx),
            y0: reduce_coord(s.image.y0, ry),
            x1: reduce_coord(s.image.x1, rx),
            y1: reduce_coord(s.image.y1, ry),
            ..Default::default()
        };
        image_dims(&reduced)
    }

    /// Sub-sampled geometry of every component the decode will produce, as
    /// far as the header tells: the selected components, or for a JP2 file
    /// with a palette (PCLR + CMAP) one component per palette channel with
    /// the geometry of the codestream component it maps from. Anything the
    /// header cannot predict (CDEF channel swaps, an invalid mapping that
    /// makes the decode fail) is re-checked by [`pack`] afterwards.
    fn output_geometry(&self, s: &Session<'_>) -> Vec<CompGeom> {
        let image = &s.image;
        let header: Vec<CompGeom> = image
            .comps_storage
            .iter()
            .take(image.numcomps as usize)
            .map(CompGeom::of)
            .collect();
        let map: Option<Vec<u16>> = self
            .components
            .clone()
            .or_else(|| openjpeg::opj_palette_component_map(&s.codec));
        let mut out: Vec<CompGeom> = match map {
            Some(map) if map.iter().all(|&cmp| usize::from(cmp) < header.len()) => {
                map.iter().map(|&cmp| header[usize::from(cmp)]).collect()
            }
            _ => header,
        };
        // The chroma key's opacity plane (when the channels share a grid).
        if self.chroma_key(&s.codec).is_some_and(|k| k.len() == out.len()) && out.windows(2).all(|w| w[0] == w[1]) {
            if let Some(&g) = out.first() {
                out.push(g);
            }
        }
        out
    }

    fn check_expected(&self, width: u32, height: u32, ncomps: usize) -> Result<()> {
        let Some(e) = &self.expected else {
            return Ok(());
        };
        validate_expected(width, height, ncomps, e)
    }

    /// Pre-decode checks shared by the packed entry points: expectations,
    /// component availability/sub-sampling for `output`, and the packed
    /// buffer length.
    fn validate_packed(&self, s: &Session<'_>, output: &OutputFormat) -> Result<(u32, u32, usize)> {
        let (width, height) = Self::output_dims(s)?;
        let comps = self.output_geometry(s);
        self.check_expected(width, height, comps.len())?;
        let area = Area {
            x0: reduce_coord(s.image.x0, s.depths.0),
            y0: reduce_coord(s.image.y0, s.depths.1),
            width,
            height,
        };
        match self.upsampling {
            Upsampling::Nearest => validate_packing(area, &comps, output)?,
        }
        let len = packed_len(width, height, output.channels())?;
        Ok((width, height, len))
    }
}

/// T.801 M.11.7.6: append an opacity plane, transparent (0) where every
/// channel equals the chroma key. Skipped unless the key has one value
/// per channel and the channels share their size.
fn apply_chroma_key(image: &mut opj_image, key: &[i64], limit: Option<u64>) -> Result<()> {
    let n = (image.numcomps as usize).min(image.comps_storage.len());
    let comps = &image.comps_storage[..n];
    let Some(c0) = comps.first() else {
        return Ok(());
    };
    if key.len() != n || comps.iter().any(|c| (c.w, c.h, c.dx, c.dy) != (c0.w, c0.h, c0.dx, c0.dy)) {
        return Ok(());
    }
    let sample_count = |c: &opj_image_comp| {
        if c.is_wide() { c.data64_storage.len() } else { c.data_storage.len() }
    };
    let len = sample_count(c0);
    if comps.iter().any(|c| sample_count(c) != len) {
        return Err(Error::InvalidData("inconsistent chroma-key sample counts".into()));
    }
    if let Some(limit) = limit {
        let need = crate::j2k::opj_image_sample_bytes(image).saturating_add(c0.sample_bytes());
        if need > limit {
            return Err(Error::ResourceExhausted(format!(
                "chroma-key output needs {need} bytes, over the memory limit of {limit} bytes"
            )));
        }
    }
    let opaque = (1i64 << c0.prec) - 1;
    let opacity = (0..len).map(|i| {
        let keyed = comps.iter().zip(key).all(|(c, &k)| {
            let value = if c.is_wide() { c.data64_storage[i] } else { i64::from(c.data_storage[i]) };
            value == k
        });
        if keyed { 0 } else { opaque }
    });
    let mut alpha = opj_image_comp {
        dx: c0.dx,
        dy: c0.dy,
        w: c0.w,
        h: c0.h,
        x0: c0.x0,
        y0: c0.y0,
        prec: c0.prec,
        bpp: c0.prec,
        resno_decoded: c0.resno_decoded,
        factor: c0.factor,
        alpha: 1,
        ..Default::default()
    };
    let alloc_error = |_| Error::ResourceExhausted("cannot allocate the chroma-key opacity plane".into());
    if alpha.is_wide() {
        alpha.data64_storage.try_reserve_exact(len).map_err(alloc_error)?;
        alpha.data64_storage.extend(opacity);
    } else {
        alpha.data_storage.try_reserve_exact(len).map_err(alloc_error)?;
        alpha.data_storage.extend(opacity.map(|v| v as i32));
    }
    image.comps_storage.truncate(n);
    image.comps_storage.push(alpha);
    image.numcomps = n as u32 + 1;
    Ok(())
}

/// `ceil(v / 2^reduce)` (`reduce <= 32`).
fn reduce_coord(v: u32, reduce: u32) -> u32 {
    u64::from(v).div_ceil(1u64 << reduce.min(32)) as u32
}

/// Check decoded geometry against the caller's expectations. `ncomps` is the
/// number of components the decode produces.
fn validate_expected(width: u32, height: u32, ncomps: usize, e: &ExpectedImage) -> Result<()> {
    let mismatch = |what: &str, want: String, got: String| {
        Err(Error::UnexpectedImage(format!(
            "expected {what} {want}, found {got}"
        )))
    };
    if let Some(w) = e.width.filter(|&w| w != width) {
        return mismatch("width", w.to_string(), width.to_string());
    }
    if let Some(h) = e.height.filter(|&h| h != height) {
        return mismatch("height", h.to_string(), height.to_string());
    }
    if let Some(c) = e.components.filter(|&c| usize::from(c) != ncomps) {
        return mismatch("component count", c.to_string(), ncomps.to_string());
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

fn missing_component(idx: usize, n: usize) -> Error {
    Error::InvalidParameter(format!(
        "output format reads component {idx}, but the decoded image has {n} component(s)"
    ))
}

/// Sub-sampled geometry of one decoded component, as the packer needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CompGeom {
    w: u32,
    h: u32,
    dx: u32,
    dy: u32,
}

impl CompGeom {
    fn of(c: &opj_image_comp) -> Self {
        CompGeom {
            w: c.w,
            h: c.h,
            dx: c.dx,
            dy: c.dy,
        }
    }
}

/// Output area of a packed decode on the (reduced) reference grid.
#[derive(Clone, Copy, Debug)]
struct Area {
    x0: u32,
    y0: u32,
    width: u32,
    height: u32,
}

/// Number of samples a component with sub-sampling `d` has over the
/// reference-grid span `[origin, origin + len)`: `ceil(x1 / d) - ceil(x0 / d)`.
/// This also holds on the reduced grid, because
/// `ceil(ceil(x / 2^r) / d) == ceil(ceil(x / d) / 2^r)`.
fn subsampled_len(origin: u32, len: u32, d: u32) -> u64 {
    let x0 = u64::from(origin);
    (x0 + u64::from(len)).div_ceil(u64::from(d)) - x0.div_ceil(u64::from(d))
}

/// Check that component `idx` covers the output area exactly with its
/// sub-sampling factors, so nearest-neighbour upsampling is well defined
/// and in bounds.
fn check_component_geometry(idx: usize, c: CompGeom, area: Area) -> Result<()> {
    let ok = c.dx != 0
        && c.dy != 0
        && c.w != 0
        && c.h != 0
        && u64::from(c.w) == subsampled_len(area.x0, area.width, c.dx)
        && u64::from(c.h) == subsampled_len(area.y0, area.height, c.dy);
    if ok {
        return Ok(());
    }
    Err(Error::Unsupported(format!(
        "component {idx} is {}x{} with sub-sampling {}x{}, which does not cover the {}x{} output \
         area at ({}, {}); packed output needs every component to span the image area",
        c.w, c.h, c.dx, c.dy, area.width, area.height, area.x0, area.y0
    )))
}

/// Validate that every component an output format reads exists and spans
/// the image area with its sub-sampling factors (so nearest-neighbour
/// packing is in-bounds and well-defined). Runs before the decode so
/// failures are cheap.
fn validate_packing(area: Area, comps: &[CompGeom], output: &OutputFormat) -> Result<()> {
    for idx in source_components(output) {
        let &c = comps
            .get(idx)
            .ok_or_else(|| missing_component(idx, comps.len()))?;
        check_component_geometry(idx, c, area)?;
    }
    Ok(())
}

#[inline]
fn clamp_u8(v: impl Into<i64>) -> u8 {
    v.into().clamp(0, 255) as u8
}

/// Pack component `idx` into output channel `chan` (byte stride `stride`),
/// upsampling to the output area by nearest-neighbour sample replication.
/// Geometry is re-checked here because the decode can change it (CDEF swaps).
///
/// The output pixel at reference-grid position `X` (on the reduced grid
/// after `reduce`) takes component sample `floor(X / dx) - ceil(x0 / dx)`,
/// i.e. the sample whose grid position `k * dx` is the closest one at or
/// before `X`; pixels before the first sample position (a non-aligned
/// origin) take the first sample. This is the upsampling of OpenJPEG's
/// `opj_decompress -upsample`.
fn pack_channel(
    comps: &[opj_image_comp],
    idx: usize,
    area: Area,
    out: &mut [u8],
    chan: usize,
    stride: usize,
) -> Result<()> {
    let comp = comps
        .get(idx)
        .ok_or_else(|| missing_component(idx, comps.len()))?;
    let g = CompGeom::of(comp);
    check_component_geometry(idx, g, area)?;
    if comp.is_wide() {
        pack_plane(&comp.data64_storage, idx, g, area, out, chan, stride)
    } else {
        pack_plane(&comp.data_storage, idx, g, area, out, chan, stride)
    }
}

// Read either sample width directly, without allocating a narrowed plane.
fn pack_plane<T: Copy + Into<i64>>(
    data: &[T],
    idx: usize,
    g: CompGeom,
    area: Area,
    out: &mut [u8],
    chan: usize,
    stride: usize,
) -> Result<()> {
    let (cw, ch) = (g.w as usize, g.h as usize);
    if data.len() < packed_len(g.w, g.h, 1)? {
        return Err(Error::InvalidData(format!(
            "component {idx} holds {} samples, expected {cw}x{ch}",
            data.len()
        )));
    }
    let width = area.width as usize;
    // Index of the first sample column / row; the leading output pixels of
    // a non-aligned origin map one step before it and are clamped onto it.
    let cx0 = area.x0.div_ceil(g.dx);
    let cy0 = area.y0.div_ceil(g.dy);
    let first_col = i64::from(area.x0 / g.dx) - i64::from(cx0);
    let first_phase = area.x0 % g.dx;
    for y in 0..area.height {
        // `area.y0 + y < y1 <= u32::MAX`.
        let row = (((area.y0 + y) / g.dy).saturating_sub(cy0) as usize).min(ch - 1) * cw;
        let src = &data[row..row + cw];
        let dst = &mut out[y as usize * width * stride..][..width * stride];
        if g.dx == 1 {
            for (o, &v) in dst.iter_mut().skip(chan).step_by(stride).zip(src) {
                *o = clamp_u8(v);
            }
            continue;
        }
        let (mut col, mut phase) = (first_col, first_phase);
        for o in dst.iter_mut().skip(chan).step_by(stride) {
            *o = clamp_u8(src[(col.max(0) as usize).min(cw - 1)]);
            phase += 1;
            if phase == g.dx {
                phase = 0;
                col += 1;
            }
        }
    }
    Ok(())
}

/// Pack a decoded image into `out` per `output`. No colour conversion.
fn pack(image: &opj_image, output: &OutputFormat, out: &mut [u8]) -> Result<()> {
    let (width, height) = image_dims(image)?;
    let area = Area {
        x0: image.x0,
        y0: image.y0,
        width,
        height,
    };
    let len = packed_len(width, height, output.channels())?;
    if out.len() != len {
        return Err(Error::InvalidData(format!(
            "decoded image is {width}x{height}, which differs from the size the header announced"
        )));
    }
    let comps = &image.comps_storage[..(image.numcomps as usize).min(image.comps_storage.len())];
    match output {
        OutputFormat::Gray8 { channel } => {
            pack_channel(comps, *channel, area, out, 0, 1)?;
        }
        OutputFormat::Interleaved8 { channels } => {
            let n = channels.get();
            if comps.len() < n {
                return Err(missing_component(n - 1, comps.len()));
            }
            for c in 0..n {
                pack_channel(comps, c, area, out, c, n)?;
            }
        }
        OutputFormat::Rgba8 { alpha } => {
            for c in 0..3 {
                pack_channel(comps, c, area, out, c, 4)?;
            }
            match alpha {
                AlphaMode::Opaque => {
                    for alpha in out.iter_mut().skip(3).step_by(4) {
                        *alpha = 0xFF;
                    }
                }
                AlphaMode::FromComponent(a) => {
                    pack_channel(comps, *a, area, out, 3, 4)?;
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Encoder
// ---------------------------------------------------------------------------

/// A JPEG 2000 encoder, configured with chainable setters. Settings are
/// validated by [`Encoder::encode`] ([`Error::InvalidParameter`] names the
/// offending one).
///
/// The defaults produce a single-tile, single-layer, lossless (reversible
/// 5/3) raw codestream with 64x64 code-blocks and LRCP progression.
///
/// ```
/// use openjp2::{ColorSpace, Decoder, Encoder, Format, Image, Progression};
///
/// # fn main() -> Result<(), openjp2::Error> {
/// let rgb: Vec<u8> = (0..32 * 32 * 3).map(|i| (i * 7 % 256) as u8).collect();
/// let image = Image::from_interleaved_u8(32, 32, ColorSpace::Srgb, 3, &rgb)?;
///
/// // Lossless JP2 with the reversible colour transform.
/// let jp2 = Encoder::new().format(Format::Jp2).mct(true).encode(&image)?;
/// assert_eq!(Decoder::new().decode(&jp2)?, image);
///
/// // Lossy, three quality layers (compression ratios 40:1, 20:1, 10:1),
/// // 16x16 tiles, resolution-major progression.
/// let lossy = Encoder::new()
///     .irreversible(true)
///     .mct(true)
///     .quality_layers(&[40.0, 20.0, 10.0])
///     .tile_size(16, 16)
///     .progression(Progression::Rpcl)
///     .encode(&image)?;
/// assert_eq!(Decoder::new().inspect(&lossy)?.num_layers, 3);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Encoder {
    format: Format,
    threads: usize,
    irreversible: bool,
    mct: bool,
    resolutions: Option<u32>,
    quality_layers: Vec<f32>,
    code_block: (u32, u32),
    progression: Progression,
    tile_size: Option<(u32, u32)>,
    high_throughput: bool,
    /// JPEG 2000 Part 2 options.
    part2: Option<crate::p2enc::Part2>,
    /// Extra code-block style bits (crate-internal tests).
    mode_bits: i32,
}

impl Default for Encoder {
    fn default() -> Self {
        Encoder {
            format: Format::J2k,
            threads: 0,
            irreversible: false,
            mct: false,
            resolutions: None,
            quality_layers: vec![0.0],
            code_block: (64, 64),
            progression: Progression::Lrcp,
            tile_size: None,
            high_throughput: false,
            part2: None,
            mode_bits: 0,
        }
    }
}

impl Encoder {
    /// An encoder with default settings (see the type documentation).
    pub fn new() -> Self {
        Self::default()
    }

    /// Output container: [`Format::J2k`] (the default) or [`Format::Jp2`].
    /// [`Format::Auto`] is rejected by [`Encoder::encode`].
    pub fn format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }

    /// Worker threads: 0 (the default) encodes on the calling thread, `n >= 1`
    /// uses a pool of `n` worker threads; at most 1024. The output does not
    /// depend on the thread count. The `OPJ_NUM_THREADS` environment variable
    /// honoured by the C library is ignored.
    pub fn threads(mut self, threads: usize) -> Self {
        self.threads = threads;
        self
    }

    /// Use the irreversible 9/7 wavelet (lossy) instead of the reversible
    /// 5/3 one (default `false`).
    pub fn irreversible(mut self, irreversible: bool) -> Self {
        self.irreversible = irreversible;
        self
    }

    /// Apply the multi-component (RGB → YCbCr) transform to components 0, 1
    /// and 2 (default `false`). Requires at least three components, the
    /// first three with identical size, sub-sampling and precision.
    /// [`crate::Part2::component_transform`] overrides this setting.
    pub fn mct(mut self, mct: bool) -> Self {
        self.mct = mct;
        self
    }

    /// Number of resolution levels, `1..=33` (the number of wavelet
    /// decomposition levels plus one). As in OpenJPEG, the nominal tile size
    /// ([`Encoder::tile_size`], or the image size when untiled) must be at
    /// least `2^(n-1)` samples wide and high; a tile clipped by the image edge
    /// may be smaller, in which case its lowest resolutions are empty and
    /// [`Decoder::reduce`] to those levels is rejected. By default the count
    /// is derived from the image (and tile) size, at most 6.
    pub fn resolutions(mut self, resolutions: u32) -> Self {
        self.resolutions = Some(resolutions);
        self
    }

    /// One finite, nonnegative compression ratio per quality layer, up to 100
    /// layers. Each layer includes the preceding layers, so effective ratios
    /// must be nonincreasing. For example, `[40.0, 20.0, 10.0]` requests
    /// progressively larger byte budgets relative to the uncompressed size.
    ///
    /// Ratios from 0 through 1 all request an unrestricted layer. An empty
    /// list is equivalent to the default `[0.0]`. Lossless output also
    /// requires reversible transforms.
    pub fn quality_layers(mut self, ratios: &[f32]) -> Self {
        self.quality_layers = ratios.to_vec();
        self
    }

    /// Nominal code-block size in samples (default 64x64): powers of two in
    /// `4..=1024` with `width * height <= 4096`.
    pub fn code_block_size(mut self, width: u32, height: u32) -> Self {
        self.code_block = (width, height);
        self
    }

    /// Packet progression order (default [`Progression::Lrcp`]).
    pub fn progression(mut self, progression: Progression) -> Self {
        self.progression = progression;
        self
    }

    /// Split the image into tiles of `width` x `height` reference-grid
    /// samples, starting at the image origin (default: one tile).
    pub fn tile_size(mut self, width: u32, height: u32) -> Self {
        self.tile_size = Some((width, height));
        self
    }

    /// Use the HTJ2K block coder (JPEG 2000 Part 15, ITU-T T.814 |
    /// ISO/IEC 15444-15) instead of the Part 1 one (default `false`): much
    /// faster block coding at a slightly larger size. The codestream gets
    /// Rsiz bit 14 and a CAP marker; every code-block is an HT code-block.
    /// [`Format::Jp2`] then writes a JPH file (File Type brand `jph `).
    /// Lossless and lossy encoding, quality layers and rate targets all
    /// work; each quality layer of an HT code-block carries a complete
    /// (more precise) HT set, so several layers cost more bytes than one.
    /// Decoders without Part 15 support (OpenJPEG before 2.5) cannot read
    /// the result.
    pub fn high_throughput(mut self, high_throughput: bool) -> Self {
        self.high_throughput = high_throughput;
        self
    }

    /// JPEG 2000 Part 2 (ITU-T T.801 | ISO/IEC 15444-2) coding options
    /// (default: none, a Part 1 codestream). See [`crate::Part2`]: wavelet
    /// kernels (ATK), decompositions (DFS, ADS), single sample overlap,
    /// code-block anchor points and quantization extensions. The output
    /// needs a Part 2 decoder (such as this crate's). `None` resets.
    pub fn part2(mut self, part2: Option<crate::p2enc::Part2>) -> Self {
        self.part2 = part2;
        self
    }

    /// Extra code-block style bits (SPcod), e.g. 0x08 (vertically causal
    /// context) or 0x80 (HT|MIXED); crate-internal.
    #[cfg(test)]
    pub(crate) fn mode_bits(mut self, bits: i32) -> Self {
        self.mode_bits = bits;
        self
    }

    /// Encode `image` into a codestream (or JP2 file).
    ///
    /// The image area `x0..x0+width`, `y0..y0+height` must end at most at
    /// `2^32 - 1` on the reference grid, and a tile-component (the image
    /// without tiles) at most `2^31 - 1` samples wide and tall; otherwise
    /// [`Error::InvalidImage`]. For [`Format::Jp2`] the image's
    /// [`ICC profile`](Image::icc_profile) is written to the `colr` box and a
    /// single [`ChannelType::Opacity`] component to a `cdef` box (sRGB, sYCC
    /// or greyscale images without ICC profile; the alpha component must
    /// follow the colour components; any further components are signalled
    /// as [`ChannelType::Unspecified`]). Other layouts, pre-multiplied
    /// opacity and `Unspecified` components the `cdef` box cannot carry fail
    /// with [`Error::Unsupported`] rather than being dropped. For [`Format::J2k`] the ICC profile and
    /// channel types are ignored: a raw codestream cannot carry them.
    pub fn encode(&self, image: &Image) -> Result<Vec<u8>> {
        let (codec_format, jp2) = match self.format {
            Format::J2k => (openjpeg::CodecFormat::J2k, false),
            Format::Jp2 => (openjpeg::CodecFormat::Jp2, true),
            Format::Auto => {
                return Err(Error::InvalidParameter(
                    "format: Format::Auto cannot be encoded; choose Format::J2k or Format::Jp2"
                        .into(),
                ))
            }
        };
        let threads = checked_threads(self.threads)?;
        self.validate()?;
        // The colour transform needs three components with identical geometry
        // and precision. C silently disables MCT for differing sizes and does
        // not check precision at all, which makes a "lossless" encode lossy
        // (the transformed luma no longer fits component 0's bit budget).
        let use_mct = self.mct && !self.part2.as_ref().is_some_and(|p| p.mct.is_some());
        if use_mct {
            let c = &image.components;
            if c.len() < 3
                || c[1..3].iter().any(|k| {
                    (k.dx, k.dy, k.width, k.height, k.precision)
                        != (c[0].dx, c[0].dy, c[0].width, c[0].height, c[0].precision)
                })
            {
                return Err(Error::InvalidParameter(
                    "mct requires at least three components, the first three with identical size, sub-sampling and precision".into(),
                ));
            }
        }

        // Part 2 transforms index the original planes and use their declared depths.
        image.validate_for_encode()?;
        // T.801 component / sample options: the codestream components.
        let mut part2 = self.part2.clone();
        let transformed = match part2.as_mut() {
            Some(p) => crate::p2enc::forward_image(p, image, jp2)?,
            None => None,
        };
        if let Some(coded) = &transformed {
            coded.validate_for_encode()?;
        }
        let image = transformed.as_ref().unwrap_or(image);
        let mut opj_image = image.to_opj(jp2)?;

        let diag = Diagnostics::default();
        let err = |e| from_codec(e, Stage::Encode, &diag);
        let mut codec = openjpeg::opj_create_compress(codec_format).map_err(err)?;
        openjpeg::opj_set_event_reporter(&mut codec, diag.clone());
        // Always set: the requested count is authoritative.
        openjpeg::opj_codec_set_threads(&mut codec, threads).map_err(err)?;

        let mut params = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut params);
        let rates = &self.quality_layers;
        // Length checked in `validate` (<= MAX_LAYERS == tcp_rates.len()).
        params.tcp_numlayers = rates.len() as i32;
        params.tcp_rates[..rates.len()].copy_from_slice(rates);
        params.cp_disto_alloc = true;
        // Start the tile grid at the image origin. With the default tile
        // origin (0, 0) the (single) tile spans `0..x1`, and the encoder
        // sizes its output buffer from that full span: a 16x16 image at
        // x0 = 2^30 would allocate gigabytes. Identical output for
        // x0 == y0 == 0. Both fit `i32` (checked in `validate_for_encode`).
        params.cp_tx0 = image.x0;
        params.cp_ty0 = image.y0;
        // Validated in `validate` (fit i32).
        if let Some((tw, th)) = self.tile_size {
            params.tile_size_on = true;
            params.cp_tdx = tw as i32;
            params.cp_tdy = th as i32;
        }
        params.cblockw_init = self.code_block.0 as i32;
        params.cblockh_init = self.code_block.1 as i32;
        params.prog_order = self.progression.into();
        if self.high_throughput {
            params.mode = 0x40;
        }
        params.mode |= self.mode_bits;
        params.part2 = part2.map(Box::new);
        params.irreversible = self.irreversible;
        params.tcp_mct = i8::from(use_mct);
        params.numresolution = match self.resolutions {
            Some(n) => n as i32,
            None => {
                let (tw, th) = self.tile_size.unwrap_or((u32::MAX, u32::MAX));
                let min_dim = image.width.min(image.height).min(tw).min(th).max(1);
                (min_dim.ilog2() as i32 + 1).clamp(1, 6)
            }
        };

        openjpeg::opj_setup_encoder(&mut codec, &mut params, &opj_image).map_err(err)?;

        let mut stream = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut opj_image, &mut stream).map_err(err)?;
        openjpeg::opj_encode(&mut codec, &mut stream).map_err(err)?;
        openjpeg::opj_end_compress(&mut codec, &mut stream).map_err(err)?;
        Ok(stream.into_inner())
    }

    /// Range checks on the settings alone.
    fn validate(&self) -> Result<()> {
        let bad = |m: String| Err(Error::InvalidParameter(m));
        let rates = &self.quality_layers;
        if rates.len() > MAX_LAYERS {
            return bad(format!(
                "quality_layers: {} layers given, at most {MAX_LAYERS} are supported",
                rates.len()
            ));
        }
        if let Some(r) = rates.iter().find(|r| !r.is_finite() || **r < 0.0) {
            return bad(format!("quality_layers: ratio {r} must be finite and >= 0"));
        }
        if let Some(pair) = rates.windows(2).find(|r| r[1].max(1.0) > r[0].max(1.0)) {
            return bad(format!(
                "quality_layers: ratio {} requests a smaller byte budget than the preceding ratio {}",
                pair[1], pair[0]
            ));
        }
        if let Some(n) = self.resolutions {
            if !(1..=MAX_RESOLUTIONS).contains(&n) {
                return bad(format!("resolutions = {n}: must be 1..={MAX_RESOLUTIONS}"));
            }
        }
        let (w, h) = self.code_block;
        for (name, v) in [("width", w), ("height", h)] {
            if !v.is_power_of_two() || !(4..=1024).contains(&v) {
                return bad(format!(
                    "code_block_size: {name} {v} must be a power of two in 4..=1024"
                ));
            }
        }
        if w * h > 4096 {
            return bad(format!(
                "code_block_size: {w}x{h} exceeds 4096 samples per code-block"
            ));
        }
        if let Some((tw, th)) = self.tile_size {
            if tw == 0 || th == 0 || tw > i32::MAX as u32 || th > i32::MAX as u32 {
                return bad(format!(
                    "tile_size: {tw}x{th} must be 1..={} in each dimension",
                    i32::MAX
                ));
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Colour conversion helpers
// ---------------------------------------------------------------------------

/// Opt-in colour conversion helpers, operating on already-packed 8-bit buffers.
///
/// These are deliberately **separate** from the decode path: the decoder
/// never converts colour. A caller that decoded a YCbCr codestream with
/// [`OutputFormat::Interleaved8`]`{ channels: 3 }` gets `[Y, Cb, Cr]` per pixel
/// (chroma already nearest-upsampled) and may run one of these to obtain RGB.
pub mod convert {
    /// Selects the exact matrix + rounding. Named by behaviour, not vendor, so
    /// it stays general.
    ///
    /// Marked `#[non_exhaustive]`: further matrices / rounding rules may be
    /// added.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[non_exhaustive]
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
                for p in pixels[..n].as_chunks_mut::<3>().0 {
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
#[path = "api_tests.rs"]
mod api_tests;
