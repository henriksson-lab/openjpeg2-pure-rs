//! Pure Rust JPEG 2000 / HTJ2K decoder and encoder, translated from OpenJPEG.
//!
//! The public API is small: a [`Decoder`] and an [`Encoder`] builder working
//! on in-memory byte slices, the component-plane [`Image`] they exchange, the
//! header summary [`ImageInfo`], packed 8-bit output via
//! [`Decoder::decode_to_u8`], and one [`Error`] type. Every function returns
//! an error instead of panicking on malformed input.
//!
//! ```
//! use openjp2::{ColorSpace, Decoder, Encoder, Image};
//!
//! # fn main() -> Result<(), openjp2::Error> {
//! let pixels = vec![128u8; 16 * 16];
//! let image = Image::from_interleaved_u8(16, 16, ColorSpace::Greyscale, 1, &pixels)?;
//! let codestream = Encoder::new().encode(&image)?;
//! let decoded = Decoder::new().threads(2).decode(&codestream)?;
//! assert_eq!(decoded.components, image.components);
//! # Ok(())
//! # }
//! ```
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unused_imports,
    unused_variables
)]
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]
// Clippy lints that are inherent to this being a faithful, byte-exact translation
// of the OpenJPEG C reference. Each was reviewed; "fixing" them would either break
// the `dd__off` bit-buffer macro (auto-fix drops its loop index) or diverge from the
// C control flow / arithmetic the parity gate pins.
#![allow(
    // `>= y + 1` / range-loop index patterns live inside the dd__off macro loops;
    // clippy's rewrites move the index out of the macro's scope and fail to compile.
    clippy::int_plus_one,
    clippy::needless_range_loop,
    // Faithful C branch structure: identical arms in gain/quant lookup cascades, and
    // one-sided `thresh - x < EPSILON` rate-allocation tests (NOT approx-equality).
    clippy::if_same_then_else,
    clippy::float_equality_without_abs,
    // Faithful C boolean expressions / copy loops that clippy cannot mechanically
    // simplify without changing the translated form.
    clippy::nonminimal_bool,
    clippy::manual_memcpy,
    // Translated fns mirror C's `int` success convention as `Result<_, ()>`, and the
    // c2rust-generated signatures carry inherently complex types.
    clippy::result_unit_err,
    clippy::type_complexity
)]

#[path = "lib/api.rs"]
mod api;
#[path = "lib/error.rs"]
mod error;

// Compile the README's code blocks as doc tests so they cannot rot.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

pub use api::convert;
pub use api::{
    AlphaMode, ChannelType, ColorSpace, ComponentInfo, DecodedImage, DecodedImageInfo, Decoder,
    Encoder, Error, ExpectedImage, Format, Image, ImageComponent, ImageInfo, OutputFormat,
    Progression, Result, Samples, TileGrid, Upsampling,
};
pub use jp2::ReaderRequirements;
pub use jpx::{Composition, CompositingLayer, Instruction, InstructionSet, JpxInfo, LayerCodestream, LayerOpacity};
pub use p2enc::{
    ComponentTransform, DecompositionSplit, LiftingKernel, LiftingStep, Nonlinearity, Part2, Quantization, RoiRegion, VisualMasking,
    WaveletKernel,
};

#[cfg(feature = "internal-benches")]
#[path = "lib/bench_dwt.rs"]
pub mod bench_dwt;
#[path = "lib/bio.rs"]
pub(crate) mod bio;
#[path = "lib/cio.rs"]
pub(crate) mod cio;
#[path = "lib/dwt.rs"]
pub(crate) mod dwt;
#[path = "lib/dwt_wide.rs"]
pub(crate) mod dwt_wide;
#[path = "lib/event.rs"]
pub(crate) mod event;
#[path = "lib/function_list.rs"]
pub(crate) mod function_list;
#[path = "lib/ht_dec.rs"]
pub(crate) mod ht_dec;
#[path = "lib/ht_enc.rs"]
pub(crate) mod ht_enc;
#[path = "lib/image.rs"]
pub(crate) mod image;
#[path = "lib/invert.rs"]
pub(crate) mod invert;
#[path = "lib/j2k.rs"]
pub(crate) mod j2k;
#[path = "lib/jp2.rs"]
pub(crate) mod jp2;
#[path = "lib/mct.rs"]
pub(crate) mod mct;
#[path = "lib/mqc.rs"]
pub(crate) mod mqc;
#[path = "lib/openjpeg.rs"]
pub(crate) mod openjpeg;
#[path = "lib/opj_includes.rs"]
pub(crate) mod opj_includes;
#[path = "lib/jpx.rs"]
mod jpx;
#[path = "lib/p2wave.rs"]
pub(crate) mod p2wave;
#[path = "lib/p2enc.rs"]
pub(crate) mod p2enc;
#[path = "lib/part2.rs"]
pub(crate) mod part2;
#[path = "lib/pi.rs"]
pub(crate) mod pi;
#[path = "lib/sparse_array.rs"]
pub(crate) mod sparse_array;
#[path = "lib/t1.rs"]
pub(crate) mod t1;
#[path = "lib/t1_wide.rs"]
pub(crate) mod t1_wide;
#[path = "lib/t2.rs"]
pub(crate) mod t2;
#[path = "lib/tcd.rs"]
pub(crate) mod tcd;
#[path = "lib/tcd_wide.rs"]
pub(crate) mod tcd_wide;
#[path = "lib/tgt.rs"]
pub(crate) mod tgt;
#[path = "lib/thread.rs"]
pub(crate) mod thread;
