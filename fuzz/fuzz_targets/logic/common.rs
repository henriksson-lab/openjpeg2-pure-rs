// Shared helpers for decode-side fuzz targets.
#![allow(dead_code)]
use openjp2::{Decoder, Format};

/// Maximum number of image samples (w*h*numcomps) we are willing to decode.
/// Larger images are legitimate but would only hit the malloc limit, so skip.
pub const MAX_SAMPLES: u64 = 1 << 20;

/// Concrete (non-Auto) format for the stateful `Decoder`.
pub fn concrete(f: Format, data: &[u8]) -> Format {
    match f {
        Format::Auto => Format::detect(data).unwrap_or(Format::J2k),
        f => f,
    }
}

/// Header-only size check: returns (w, h) if the image is small enough.
pub fn header_ok(data: &[u8], f: Format) -> Option<(u32, u32)> {
    let info = Decoder::inspect(data, f).ok()?;
    let samples: u64 = info
        .components
        .iter()
        .map(|c| c.width as u64 * c.height as u64)
        .sum::<u64>()
        .max(info.width as u64 * info.height as u64);
    if samples > MAX_SAMPLES {
        return None;
    }
    Some((info.width, info.height))
}
