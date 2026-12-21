// Shared helpers for decode-side fuzz targets.
#![allow(dead_code)]
use openjp2::{Decoder, Format, ImageInfo};

/// Maximum number of image samples (w*h*numcomps) we are willing to decode.
/// Larger images are legitimate but would only hit the malloc limit, so skip.
pub const MAX_SAMPLES: u64 = 1 << 20;

/// Header-only size check: returns the header info if the image is small enough.
pub fn header_ok(data: &[u8], f: Format) -> Option<ImageInfo> {
    let info = Decoder::new().format(f).inspect(data).ok()?;
    let samples: u64 = info
        .components
        .iter()
        .map(|c| c.width as u64 * c.height as u64)
        .sum::<u64>()
        .max(info.width as u64 * info.height as u64);
    if samples > MAX_SAMPLES {
        return None;
    }
    Some(info)
}
