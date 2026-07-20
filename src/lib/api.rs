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

use super::{cio, event, j2k, jp2, openjpeg};
use openjpeg::{opj_codec_private, opj_image, CodecPayload, OpenJpegError};

/// JPEG 2000 container format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Raw JPEG 2000 codestream (`.j2k` / `.j2c` / `.jhc` / `.jhc`).
    J2k,
    /// JP2 / JPH box format (`.jp2` / `.jph`).
    Jp2,
}

impl Format {
    /// Detect the format from the leading bytes of a codestream: the JP2
    /// signature box (`\0\0\0\x0cjP  `) or the raw-codestream SOC marker
    /// (`0xFF4F`). Returns `None` if neither prefix matches.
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
}

/// Error returned by the safe facade.
#[derive(Debug)]
pub enum Error {
    /// The underlying codec reported a failure.
    Codec(OpenJpegError),
    /// The codec object could not be constructed.
    CodecCreation,
    /// `read_header` returned no image.
    NoImage,
    /// The output stream could not be finalized into a byte buffer.
    StreamFinalize,
}

impl From<OpenJpegError> for Error {
    fn from(err: OpenJpegError) -> Self {
        Error::Codec(err)
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::Codec(err) => write!(f, "codec error: {err:?}"),
            Error::CodecCreation => write!(f, "failed to create codec"),
            Error::NoImage => write!(f, "decoder returned no image"),
            Error::StreamFinalize => write!(f, "failed to finalize output stream"),
        }
    }
}

impl std::error::Error for Error {}

/// A safe JPEG 2000 decoder.
///
/// ```no_run
/// use openjp2::openjp2::api::{Decoder, Format};
/// let bytes: Vec<u8> = std::fs::read("in.j2k").unwrap();
/// let format = Format::detect(&bytes).unwrap_or(Format::J2k);
/// let image = Decoder::new(format).unwrap().decode(bytes).unwrap();
/// println!("{}x{}, {} comps", image.x1 - image.x0, image.y1 - image.y0, image.numcomps);
/// ```
pub struct Decoder {
    codec: Box<opj_codec_private>,
    num_threads: i32,
}

impl Decoder {
    /// Create a decoder for the given container format.
    pub fn new(format: Format) -> Result<Self, Error> {
        let payload = match format {
            Format::J2k => CodecPayload::J2k(
                j2k::opj_j2k_create_decompress().ok_or(Error::CodecCreation)?,
            ),
            Format::Jp2 => {
                CodecPayload::Jp2(jp2::opj_jp2_create(true).ok_or(Error::CodecCreation)?)
            }
        };
        Ok(Decoder {
            codec: Box::new(opj_codec_private {
                codec: payload,
                m_event_reporter: Box::new(event::NoopEventReporter),
                is_decompressor: true,
            }),
            num_threads: 0,
        })
    }

    /// Request `n` worker threads for decoding (0 = single-threaded, the
    /// default). Applied once decoding starts. Chainable.
    pub fn with_threads(mut self, n: i32) -> Self {
        self.num_threads = n;
        self
    }

    /// Decode a complete in-memory codestream into an image.
    pub fn decode(&mut self, data: Vec<u8>) -> Result<Box<opj_image>, Error> {
        let mut parameters = openjpeg::opj_dparameters::default();
        openjpeg::opj_set_default_decoder_parameters(&mut parameters);
        openjpeg::opj_setup_decoder(&mut self.codec, &parameters)?;
        if self.num_threads != 0 {
            openjpeg::opj_codec_set_threads(&mut self.codec, self.num_threads)?;
        }

        let mut stream = cio::MemoryInputStream::new(data);
        let mut image = openjpeg::opj_read_header(&mut stream, &mut self.codec)?
            .ok_or(Error::NoImage)?;
        openjpeg::opj_decode(&mut self.codec, &mut stream, &mut image)?;
        openjpeg::opj_end_decompress(&mut self.codec, &mut stream)?;
        Ok(image)
    }
}

/// A safe JPEG 2000 (raw codestream) encoder.
///
/// The caller supplies an already-populated [`opj_cparameters`](openjpeg::opj_cparameters)
/// (e.g. via [`opj_set_default_encoder_parameters`](openjpeg::opj_set_default_encoder_parameters)
/// plus overrides) and the source [`opj_image`]; [`encode`](Encoder::encode)
/// drives the full compress sequence and returns the codestream bytes.
pub struct Encoder {
    codec: Box<opj_codec_private>,
}

impl Encoder {
    /// Create a J2K (raw codestream) encoder.
    pub fn new_j2k() -> Self {
        Encoder {
            codec: Box::new(opj_codec_private {
                codec: CodecPayload::J2k(j2k::opj_j2k_create_compress()),
                m_event_reporter: Box::new(event::NoopEventReporter),
                is_decompressor: false,
            }),
        }
    }

    /// Encode `image` with `parameters`, returning the codestream bytes.
    pub fn encode(
        &mut self,
        parameters: &mut openjpeg::opj_cparameters,
        image: &mut opj_image,
    ) -> Result<Vec<u8>, Error> {
        openjpeg::opj_setup_encoder(&mut self.codec, parameters, image)?;

        let mut stream = cio::MemoryOutputStream::new();
        openjpeg::opj_start_compress(&mut self.codec, image, &mut stream)?;
        openjpeg::opj_encode(&mut self.codec, &mut stream)?;
        openjpeg::opj_end_compress(&mut self.codec, &mut stream)?;
        stream
            .into_inner(&mut event::NoopEventReporter)
            .map_err(|_| Error::StreamFinalize)
    }
}
