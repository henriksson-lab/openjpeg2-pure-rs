//! Decode arbitrary bytes. Input layout: 4 config bytes, then the codestream.
//!   c0 bits 0-2: mode, bits 3-4: format (Auto/J2k/Jp2), bit 5: layer limit,
//!      bit 6: 4 threads, bit 7: reduce (mode 2) / component selection (others)
//!   c1..c3: mode-specific parameters (reduce factor, region, output format)
use openjp2::{AlphaMode, Decoder, Format, OutputFormat};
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
    let extra = cfg[0] & 0x80 != 0;

    // Skip images whose declared size would just blow the malloc limit.
    let Some(info) = common::header_ok(data, format) else {
        return;
    };
    let (w, h) = (info.width, info.height);

    let mut d = Decoder::new().format(format).threads(threads);
    if cfg[0] & 0x20 != 0 {
        d = d.layers((cfg[3] % 4) as u32);
    }
    if extra && mode != 2 {
        d = d.components(&[(cfg[2] % 4) as u16]);
    }

    match mode {
        0 => {
            let _ = d.decode(data);
        }
        1 => {
            let _ = d.reduce((cfg[1] % 12) as u32).decode(data);
        }
        2 => {
            // Region within the image (reference grid, offset by the origin).
            let fx = |b: u8, n: u32| ((b as u64 * n as u64) / 256) as u32;
            let x = fx(cfg[1] & 0xf0, w);
            let y = fx((cfg[1] & 0x0f) << 4, h);
            let rw = fx(cfg[2], w.saturating_sub(x)).max(1);
            let rh = fx(cfg[3], h.saturating_sub(y)).max(1);
            if extra {
                d = d.reduce((cfg[3] % 3) as u32);
            }
            let _ = d
                .region(info.x0.saturating_add(x), info.y0.saturating_add(y), rw, rh)
                .decode(data);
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
            if mode == 6 {
                let len = w as usize * h as usize * output.channels();
                let mut out = vec![0u8; len];
                let _ = d.decode_into_u8(data, output, &mut out);
            } else {
                let _ = d.decode_to_u8(data, output);
            }
        }
        _ => {
            // mode 7: decode twice with the same Decoder settings.
            let _ = d.clone().reduce((cfg[1] % 4) as u32).decode(data);
            let _ = d.decode(data);
        }
    }
}
