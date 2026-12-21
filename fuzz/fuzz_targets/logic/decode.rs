//! Decode arbitrary bytes. Input layout: 4 config bytes, then the codestream.
//!   c0 bits 0-2: mode, bits 3-4: format (Auto/J2k/Jp2), bit 6: 4 threads
//!   c1..c3: mode-specific parameters (reduce factor, region, output format)
use openjp2::{AlphaMode, DecodeOptions, Decoder, Format, OutputFormat};
use std::num::NonZeroUsize;

#[path = "common.rs"]
mod common;

pub fn run(input: &[u8]) {
    if input.len() < 4 {
        return;
    }
    let (cfg, data) = input.split_at(4);
    let mode = cfg[0] & 7;
    let format = match (cfg[0] >> 3) & 3 {
        0 | 3 => Format::Auto,
        1 => Format::J2k,
        _ => Format::Jp2,
    };
    let threads: usize = if cfg[0] & 0x40 != 0 { 4 } else { 0 };
    let cf = common::concrete(format, data);

    // Skip images whose declared size would just blow the malloc limit.
    let Some((w, h)) = common::header_ok(data, cf) else {
        return;
    };

    match mode {
        0 => {
            let Ok(d) = Decoder::new(cf) else { return };
            let _ = d.with_threads(threads as i32).decode_slice(data);
        }
        1 => {
            let Ok(d) = Decoder::new(cf) else { return };
            let _ = d
                .with_threads(threads as i32)
                .decode_reduced_slice(data, (cfg[1] % 12) as u32);
        }
        2 => {
            // Region within the image (in reference grid, offset by image origin).
            let Ok(info) = Decoder::inspect(data, cf) else { return };
            let _ = info;
            let Ok(mut d) = Decoder::new(cf) else { return };
            d = d.with_threads(threads as i32);
            // Pick region as fractions of the image; origin x0/y0 isn't exposed
            // by ImageInfo, so also try raw small coordinates.
            let fx = |b: u8, n: u32| ((b as u64 * n as u64) / 256) as u32;
            let x = fx(cfg[1] & 0xf0, w);
            let y = fx((cfg[1] & 0x0f) << 4, h);
            let rw = fx(cfg[2], w.saturating_sub(x)).max(1);
            let rh = fx(cfg[3], h.saturating_sub(y)).max(1);
            let _ = d.decode_region_slice(data, x, y, rw, rh);
        }
        3..=6 => {
            let output = match mode {
                3 => OutputFormat::Gray8 { channel: (cfg[1] % 5) as usize },
                4 => OutputFormat::Interleaved8 {
                    channels: NonZeroUsize::new((cfg[1] % 5) as usize + 1).unwrap(),
                },
                5 => OutputFormat::Rgba8 {
                    alpha: if cfg[1] & 1 == 0 {
                        AlphaMode::Opaque
                    } else {
                        AlphaMode::FromComponent((cfg[1] >> 1) as usize % 5)
                    },
                },
                _ => OutputFormat::Interleaved8 {
                    channels: NonZeroUsize::new((cfg[1] % 4) as usize + 1).unwrap(),
                },
            };
            let opts = DecodeOptions {
                format,
                threads,
                output,
                ..Default::default()
            };
            if mode == 6 {
                let len = w as usize * h as usize * output.channels();
                let mut out = vec![0u8; len];
                let _ = Decoder::decode_into_u8(data, &opts, &mut out);
            } else {
                let _ = Decoder::decode_to_u8(data, opts);
            }
        }
        _ => {
            // mode 7: decode twice with the same Decoder (state reuse).
            let Ok(mut d) = Decoder::new(cf) else { return };
            d = d.with_threads(threads as i32);
            let _ = d.decode_reduced_slice(data, (cfg[1] % 4) as u32);
            let _ = d.decode_slice(data);
        }
    }
}
