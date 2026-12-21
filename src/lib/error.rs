//! The public error type and the capture of codec diagnostics.
//!
//! The translated codec reports failures as a coarse internal
//! [`OpenJpegError`] plus free-text messages sent to an event reporter. The
//! facade installs a [`Diagnostics`] reporter on every codec it creates and
//! folds both into one [`Error`] that names the failure kind and carries the
//! codec's own explanation.

use super::event::{EventKind, EventReporter};
use super::openjpeg::OpenJpegError;
use std::fmt;
use std::sync::{Arc, Mutex};

/// Error returned by every fallible function of this crate.
///
/// Variants that wrap a `String` carry a human-readable explanation; for
/// decode and encode failures that text includes the diagnostics the codec
/// emitted (for example `"failed to read the codestream header: Error reading
/// SPCod SPCoc element"`). The text is meant for people and may change
/// between releases; match on the variant, not on the message.
///
/// Marked `#[non_exhaustive]`: new kinds may be added in minor releases, so
/// a `match` needs a wildcard arm.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// [`Format::Auto`](crate::Format::Auto) was requested but the input
    /// starts with neither the JP2 signature box nor a codestream SOC marker.
    UnknownFormat,
    /// The input is not a valid JPEG 2000 file: corrupt, truncated or
    /// inconsistent codestream or JP2 box content found while reading the
    /// header or decoding.
    InvalidData(String),
    /// The input or request uses a feature this crate does not support (for
    /// example a decoded component whose geometry does not span the image
    /// area, which the packed 8-bit output cannot upsample, or an alpha
    /// layout the JP2 writer cannot signal).
    Unsupported(String),
    /// A builder or argument value is out of range or inconsistent with the
    /// input (for example `reduce` not lower than the codestream's number of
    /// resolutions, a region outside the image, an invalid code-block size).
    /// The message names the offending parameter.
    InvalidParameter(String),
    /// The [`Image`](crate::Image) passed to
    /// [`Encoder::encode`](crate::Encoder::encode) is internally inconsistent
    /// (component geometry that does not match the image grid, unsupported
    /// precision, sample values outside the declared precision, ...).
    InvalidImage(String),
    /// The caller-provided output buffer of
    /// [`Decoder::decode_into_u8`](crate::Decoder::decode_into_u8) does not
    /// have exactly the required length.
    OutputBufferSize {
        /// Required length in bytes (`width * height * channels`).
        expected: usize,
        /// Length of the buffer that was passed.
        actual: usize,
    },
    /// The image does not match the caller's
    /// [`ExpectedImage`](crate::ExpectedImage); checked before decoding.
    UnexpectedImage(String),
    /// A buffer size derived from the image geometry does not fit in memory
    /// (`usize` overflow), or the system refused a resource (memory, worker
    /// threads).
    ResourceExhausted(String),
    /// Encoding failed after the image and parameters were accepted.
    Encode(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownFormat => f.write_str(
                "unknown format: input starts with neither a JP2 signature nor a J2K SOC marker",
            ),
            Error::InvalidData(m) => write!(f, "invalid JPEG 2000 data: {m}"),
            Error::Unsupported(m) => write!(f, "unsupported: {m}"),
            Error::InvalidParameter(m) => write!(f, "invalid parameter: {m}"),
            Error::InvalidImage(m) => write!(f, "invalid image: {m}"),
            Error::OutputBufferSize { expected, actual } => write!(
                f,
                "output buffer has {actual} bytes, but exactly {expected} are required"
            ),
            Error::UnexpectedImage(m) => write!(f, "image does not match expectation: {m}"),
            Error::ResourceExhausted(m) => write!(f, "resource exhausted: {m}"),
            Error::Encode(m) => write!(f, "encode failed: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Convenience alias used throughout the crate's public API.
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Most error messages kept per codec; beyond that only the latest is kept
/// (a corrupt stream can emit one message per code-block).
const MAX_KEPT_ERRORS: usize = 8;
/// Most messages quoted in an [`Error`] (first ones plus the last one).
const MAX_QUOTED: usize = 4;

#[derive(Default)]
struct Captured {
    errors: Vec<String>,
    /// The most recent error once `errors` is full.
    last_error: Option<String>,
    last_warning: Option<String>,
}

/// Event reporter that records the codec's error and warning messages so they
/// can be attached to the returned [`Error`]. Cheap to clone; clones share
/// the record (one clone is installed on the codec, the facade keeps one).
#[derive(Clone, Default)]
pub(crate) struct Diagnostics(Arc<Mutex<Captured>>);

impl EventReporter for Diagnostics {
    fn emit(&mut self, kind: EventKind, msg: &str) {
        // A poisoned lock only means another thread panicked mid-emit; the
        // record is still usable.
        let mut c = match self.0.lock() {
            Ok(c) => c,
            Err(p) => p.into_inner(),
        };
        let msg = msg.trim();
        match kind {
            EventKind::Error => {
                if c.errors.last().map(String::as_str) == Some(msg) {
                    return;
                }
                if c.errors.len() < MAX_KEPT_ERRORS {
                    c.errors.push(msg.to_owned());
                } else {
                    c.last_error = Some(msg.to_owned());
                }
            }
            EventKind::Warning => c.last_warning = Some(msg.to_owned()),
            EventKind::Info => {}
        }
    }
}

impl Diagnostics {
    /// The recorded diagnostics as one line: the error messages in order
    /// (root cause first; at most [`MAX_QUOTED`], always including the last),
    /// or the last warning if no error was reported. `None` if the codec said
    /// nothing.
    pub(crate) fn summary(&self) -> Option<String> {
        let c = match self.0.lock() {
            Ok(c) => c,
            Err(p) => p.into_inner(),
        };
        let mut all: Vec<&str> = c.errors.iter().map(String::as_str).collect();
        if let Some(last) = &c.last_error {
            all.push(last);
        }
        if all.is_empty() {
            return c.last_warning.as_ref().map(|w| format!("warning: {w}"));
        }
        if all.len() > MAX_QUOTED {
            let last = all[all.len() - 1];
            all.truncate(MAX_QUOTED - 1);
            all.push("...");
            all.push(last);
        }
        Some(all.join("; "))
    }

    /// True if any recorded message contains `needle`.
    pub(crate) fn mentions(&self, needle: &str) -> bool {
        let c = match self.0.lock() {
            Ok(c) => c,
            Err(p) => p.into_inner(),
        };
        c.errors
            .iter()
            .chain(&c.last_error)
            .chain(&c.last_warning)
            .any(|m| m.contains(needle))
    }
}

/// Which side of the codec an internal error came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Decode,
    Encode,
}

/// `context` plus the codec's diagnostics, if any.
fn with_diagnostics(context: &str, diag: &Diagnostics) -> String {
    match diag.summary() {
        Some(s) => format!("{context}: {s}"),
        None => context.to_owned(),
    }
}

/// Map an internal codec error to the public [`Error`], attaching the
/// diagnostics captured on that codec.
pub(crate) fn from_codec(e: OpenJpegError, stage: Stage, diag: &Diagnostics) -> Error {
    use OpenJpegError as E;
    let msg = |context: &str| with_diagnostics(context, diag);
    match e {
        // --- decode side: the codestream itself is at fault -----------------
        E::HeaderReadFailed if diag.mentions("reduce is greater") => Error::InvalidParameter(msg(
            "reduce must be lower than the number of resolutions of every component",
        )),
        E::HeaderReadFailed => Error::InvalidData(msg("failed to read the header")),
        E::NoImage => Error::InvalidData(msg("the header describes no image")),
        E::DecodeFailed | E::DecodeTileFailed | E::DecompressionFailed
            if diag.mentions("reduce is greater") =>
        {
            Error::InvalidParameter(msg(
                "reduce must be lower than the number of resolutions of every tile-component",
            ))
        }
        E::DecodeFailed | E::DecodeTileFailed => Error::InvalidData(msg("decoding failed")),
        E::DecompressionFailed => Error::InvalidData(msg("failed to finish decoding")),
        E::TileHeaderReadFailed => Error::InvalidData(msg("failed to read a tile header")),
        // --- decode side: a request the codec rejected -----------------------
        E::DecodeAreaFailed => Error::InvalidParameter(msg("decode region rejected")),
        E::ResolutionFactorFailed => Error::InvalidParameter(msg("reduce factor rejected")),
        E::DecodedComponentsFailed => Error::InvalidParameter(msg("component selection rejected")),
        E::UnsupportedColorTransforms => {
            Error::Unsupported(msg("colour transforms on a component subset"))
        }
        // --- encode side -----------------------------------------------------
        E::EncoderSetupFailed => {
            Error::InvalidParameter(msg("encoder rejected the parameters for this image"))
        }
        // The resolution count is checked against the tile size only when
        // compression starts.
        E::CompressionFailed if diag.mentions("Number of resolutions is too high") => {
            Error::InvalidParameter(msg("resolutions too high for the tile size"))
        }
        E::CompressionFailed | E::EncodeFailed | E::WriteTileFailed | E::StreamFinalize => {
            Error::Encode(msg("encoding failed"))
        }
        E::ExtraOptionsFailed => Error::InvalidParameter(msg("encoder option rejected")),
        E::InvalidMctInput => Error::InvalidParameter(msg("invalid multi-component transform")),
        // --- shared ------------------------------------------------------------
        E::InvalidThreadCount => {
            Error::InvalidParameter("threads must be between 0 and 1024".to_owned())
        }
        E::ThreadSetupFailed => Error::ResourceExhausted(msg("could not start worker threads")),
        E::CodecCreation => Error::ResourceExhausted(msg("could not create the codec")),
        E::SizeOverflow => Error::ResourceExhausted(msg("buffer size overflows usize")),
        E::MemoryLimitExceeded => Error::ResourceExhausted(msg("decoder memory limit exceeded")),
        E::UndetectableFormat => Error::UnknownFormat,
        E::OutputBufferSize => Error::OutputBufferSize {
            expected: 0,
            actual: 0,
        },
        E::InvalidImage | E::DimensionMismatch | E::ComponentCountMismatch
            if stage == Stage::Encode =>
        {
            Error::InvalidImage(msg("image rejected"))
        }
        E::InvalidParameter | E::DimensionMismatch | E::ComponentCountMismatch => {
            Error::InvalidParameter(msg("parameter rejected"))
        }
        E::UnsupportedSubsampling => Error::Unsupported(msg("component sub-sampling")),
        // Internal sequencing errors (wrong codec kind, missing payload): the
        // facade never triggers them; report them against the operation.
        _ => match stage {
            Stage::Decode => Error::InvalidData(msg(&format!("internal codec error ({e:?})"))),
            Stage::Encode => Error::Encode(msg(&format!("internal codec error ({e:?})"))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(msgs: &[(EventKind, &str)]) -> Diagnostics {
        let mut d = Diagnostics::default();
        for &(k, m) in msgs {
            d.emit(k, m);
        }
        d
    }

    #[test]
    fn summary_orders_and_caps_messages() {
        assert_eq!(Diagnostics::default().summary(), None);
        let d = diag(&[(EventKind::Info, "x"), (EventKind::Warning, "w")]);
        assert_eq!(d.summary().as_deref(), Some("warning: w"));
        let d = diag(&[
            (EventKind::Warning, "w"),
            (EventKind::Error, "root"),
            (EventKind::Error, "root"),
            (EventKind::Error, "outer"),
        ]);
        assert_eq!(d.summary().as_deref(), Some("root; outer"));
        let many: Vec<(EventKind, String)> = (0..20)
            .map(|i| (EventKind::Error, format!("e{i}")))
            .collect();
        let mut d = Diagnostics::default();
        for (k, m) in &many {
            d.emit(*k, m);
        }
        assert_eq!(d.summary().as_deref(), Some("e0; e1; e2; ...; e19"));
    }

    #[test]
    fn codec_errors_carry_diagnostics() {
        let d = diag(&[(EventKind::Error, "Error reading SPCod SPCoc element")]);
        let e = from_codec(OpenJpegError::HeaderReadFailed, Stage::Decode, &d);
        assert_eq!(
            e,
            Error::InvalidData(
                "failed to read the header: Error reading SPCod SPCoc element".into()
            )
        );
        let d = diag(&[(
            EventKind::Error,
            "Error decoding component: reduce is greater or equal than component resolutions",
        )]);
        assert!(matches!(
            from_codec(OpenJpegError::HeaderReadFailed, Stage::Decode, &d),
            Error::InvalidParameter(_)
        ));
        assert!(matches!(
            from_codec(OpenJpegError::EncodeFailed, Stage::Encode, &d),
            Error::Encode(_)
        ));
        assert!(!Error::UnknownFormat.to_string().is_empty());
    }
}
