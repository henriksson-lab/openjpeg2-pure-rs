//! Decoder builder API: every setter driven by fuzz bytes, every terminal
//! method, plus consistency checks (see check.rs).
//!
//! Input: CFG config bytes, then the file (J2K/JP2/HTJ2K).
//!   c0: bits0-1 format, bits2-3 threads {0,1,3,0}, bits4-6 terminal, bit7 expect_image
//!   c1: reduce     c2: region mode   c3..c6: region params
//!   c7: layers     c8: components mode   c9..c11: component indices
//!   c12: output format   c13: output params   c14: buffer-size delta
//!   c15: extra checks (bit0 thread determinism, bit1 decode vs packed,
//!        bit2 decode twice with one Decoder, bits4-7 expect fields)
use openjp2::{AlphaMode, Decoder, Error, ExpectedImage, Format, OutputFormat, Upsampling};
use std::num::NonZeroUsize;

#[path = "check.rs"]
mod check;
#[path = "common.rs"]
mod common;

pub const CFG: usize = 16;

fn has(data: &[u8], tag: &[u8]) -> bool {
    data.windows(tag.len()).any(|w| w == tag)
}

fn output_format(c: u8, p: u8) -> OutputFormat {
    match c % 4 {
        0 => OutputFormat::Gray8 { channel: (p % 6) as usize },
        1 | 2 => OutputFormat::Interleaved8 {
            channels: NonZeroUsize::new((p % 6) as usize + 1).unwrap(),
        },
        _ => OutputFormat::Rgba8 {
            alpha: if p & 1 == 0 {
                AlphaMode::Opaque
            } else {
                AlphaMode::FromComponent((p >> 1) as usize % 6)
            },
        },
    }
}

pub fn run(input: &[u8]) {
    if input.len() < CFG {
        return;
    }
    let (c, data) = input.split_at(CFG);
    let format = match c[0] & 3 {
        0 | 3 => Format::Auto,
        1 => Format::J2k,
        _ => Format::Jp2,
    };
    let threads = [0usize, 1, 3, 0][((c[0] >> 2) & 3) as usize];
    let terminal = (c[0] >> 4) & 7;

    let base = Decoder::new().format(format).threads(threads);
    let info = match base.inspect(data) {
        Ok(i) => i,
        Err(_) => {
            // Same header path: a full decode must fail too.
            assert!(base.decode(data).is_err(), "inspect failed but decode succeeded");
            return;
        }
    };
    check::info_consistent(&info);
    let Some(_) = common::header_ok(data, format) else { return };
    let ncomp = info.components.len();
    let (w, h) = (info.width, info.height);
    let (ix0, iy0) = (info.x0, info.y0);
    let (ix1, iy1) = (ix0 + w, iy0 + h);

    // --- setters -----------------------------------------------------------
    let mut d = base.clone();
    let reduce = if c[1] < 224 { (c[1] % 4) as u32 } else { (c[1] % 40) as u32 };
    if reduce != 0 || c[1] & 0x10 != 0 {
        d = d.reduce(reduce);
    }
    let fx = |b: u8, n: u32| ((b as u64 * n as u64) / 256) as u32;
    let region: Option<(u32, u32, u32, u32)> = match c[2] % 8 {
        0..=2 => None,
        3..=5 => {
            let x = fx(c[3], w);
            let y = fx(c[4], h);
            let rw = fx(c[5], w - x).max(1);
            let rh = fx(c[6], h - y).max(1);
            Some((ix0 + x, iy0 + y, rw, rh))
        }
        6 => {
            // Possibly out of range: may exceed the image, start before x0,
            // be empty, or overflow u32.
            let x = (ix0 as u64 + (c[3] as u64 * w as u64) / 128).saturating_sub(c[4] as u64 % 3) as u32;
            let y = iy0 + fx(c[4], h);
            let rw = (c[5] as u64 * w as u64 / 128) as u32;
            let rh = (c[6] as u64 * h as u64 / 128) as u32;
            Some((x, y, rw, rh))
        }
        _ => Some(match c[3] % 4 {
            0 => (u32::MAX - c[4] as u32, iy0, c[5] as u32 + 1, 1),
            1 => (ix0, iy0, u32::MAX, u32::MAX),
            2 => (ix0, iy0, 0, h),
            _ => (ix1, iy1, 1, 1),
        }),
    };
    if let Some((x, y, rw, rh)) = region {
        d = d.region(x, y, rw, rh);
    }
    if c[7] & 0x80 != 0 {
        let l = if c[7] & 0x40 != 0 { u32::MAX - (c[7] & 3) as u32 } else { (c[7] & 0x3f) as u32 };
        d = d.layers(l);
    }
    let comps: Option<Vec<u16>> = match c[8] % 8 {
        0..=3 => None,
        4 => Some(vec![]),
        5 => Some(vec![(c[9] as usize % (ncomp + 1)) as u16]),
        6 => Some(c[9..12].iter().map(|&b| (b % 5) as u16).collect()),
        _ => Some((0..ncomp.min(4) as u16).rev().collect()),
    };
    if let Some(sel) = &comps {
        d = d.components(sel);
    }
    if c[8] & 0x80 != 0 {
        d = d.upsampling(Upsampling::Nearest);
    }
    let sel = comps.clone().filter(|s| !s.is_empty());
    let sel_valid = sel.as_ref().map_or(true, |s| {
        s.iter().all(|&k| (k as usize) < ncomp)
            && s.iter().enumerate().all(|(i, k)| !s[..i].contains(k))
    });

    // Predicted output geometry (only meaningful if the request is valid).
    let area = match region {
        Some((x, y, rw, rh)) => (x, y, x.wrapping_add(rw), y.wrapping_add(rh)),
        None => (ix0, iy0, ix1, iy1),
    };
    let region_valid = region.map_or(true, |(x, y, rw, rh)| {
        rw > 0
            && rh > 0
            && x >= ix0
            && y >= iy0
            && (x as u64 + rw as u64) <= ix1 as u64
            && (y as u64 + rh as u64) <= iy1 as u64
    });
    let pw = check::red(area.2, reduce).wrapping_sub(check::red(area.0, reduce));
    let ph = check::red(area.3, reduce).wrapping_sub(check::red(area.1, reduce));
    let raw = Format::detect(data) == Some(Format::J2k) && format != Format::Jp2;
    let palette = !raw && has(data, b"pclr");
    let pncomp = match &sel {
        Some(s) => Some(s.len()),
        None if !palette => Some(ncomp),
        None => None,
    };
    let mut expected = None;
    if c[0] & 0x80 != 0 {
        let pick = |bits: u8, v: Option<u32>| match (bits & 3, v) {
            (0, _) | (_, None) => None,
            (1, Some(v)) | (2, Some(v)) => Some(v),
            (_, Some(v)) => Some(v.wrapping_add(1)),
        };
        let mut e = ExpectedImage::new();
        if let Some(v) = pick(c[15] >> 4, Some(pw)) {
            e = e.with_width(v);
        }
        if let Some(v) = pick(c[15] >> 6, Some(ph)) {
            e = e.with_height(v);
        }
        if let Some(v) = pick(c[15] >> 2, pncomp.map(|n| n as u32)) {
            e = e.with_components(v as u16);
        }
        d = d.expect_image(e);
        expected = Some(e);
    }

    let out = output_format(c[12], c[13]);

    // --- terminal ------------------------------------------------------------
    match terminal {
        0..=2 => {
            let res = d.decode(data);
            let img = match res {
                Ok(img) => img,
                Err(Error::UnexpectedImage(m)) => {
                    // Must be a real mismatch: decode without the expectation.
                    let e = expected.expect("UnexpectedImage without expect_image");
                    let mut d2 = base.clone().reduce(reduce).layers(0);
                    if let Some((x, y, rw, rh)) = region {
                        d2 = d2.region(x, y, rw, rh);
                    }
                    if let Some(s) = &comps {
                        d2 = d2.components(s);
                    }
                    if let Ok(img) = d2.decode(data) {
                        let ok = e.width.map_or(true, |v| v == img.width)
                            && e.height.map_or(true, |v| v == img.height)
                            && e.components.map_or(true, |v| v as usize == img.components.len());
                        assert!(!ok, "UnexpectedImage ({m}) but the image matches {e:?}");
                    }
                    return;
                }
                Err(_) => return,
            };
            assert!(region_valid, "decode accepted out-of-range region {region:?} (image {ix0},{iy0}..{ix1},{iy1})");
            assert!(sel_valid, "decode accepted invalid component selection {sel:?} (ncomp {ncomp})");
            assert!(reduce == 0 || reduce < info.num_resolutions, "decode accepted reduce {reduce} >= num_resolutions {}", info.num_resolutions);
            check::image_geometry(&img, area, reduce);
            if let Some(e) = expected {
                assert!(e.width.map_or(true, |v| v == img.width), "expect_image width {e:?} accepted for {}", img.width);
                assert!(e.height.map_or(true, |v| v == img.height), "expect_image height {e:?} accepted for {}", img.height);
                assert!(e.components.map_or(true, |v| v as usize == img.components.len()), "expect_image comps {e:?} accepted");
            }
            match &sel {
                Some(s) => {
                    assert_eq!(img.components.len(), s.len(), "components(): count");
                    for (i, &k) in s.iter().enumerate() {
                        let ic = &info.components[k as usize];
                        let dc = &img.components[i];
                        assert_eq!(
                            (dc.dx, dc.dy, dc.precision, dc.signed),
                            (ic.dx, ic.dy, ic.precision, ic.signed),
                            "components(): decoded comp {i} (codestream {k}) header differs from inspect"
                        );
                    }
                }
                None if !palette => {
                    assert_eq!(img.components.len(), ncomp, "decoded component count differs from inspect");
                    if raw || !has(data, b"cdef") {
                        for (i, (dc, ic)) in img.components.iter().zip(&info.components).enumerate() {
                            assert_eq!(
                                (dc.dx, dc.dy, dc.precision, dc.signed),
                                (ic.dx, ic.dy, ic.precision, ic.signed),
                                "decoded comp {i} header differs from inspect"
                            );
                        }
                    }
                }
                None => {}
            }
            if raw {
                assert!(img.icc_profile.is_none(), "raw codestream decoded with an ICC profile");
            } else if sel.is_none() {
                assert_eq!(img.icc_profile, info.icc_profile, "ICC profile: decode vs inspect");
            }
            if c[15] & 1 != 0 {
                let other = if threads == 0 { 3 } else { 0 };
                if let Ok(img2) = d.clone().threads(other).decode(data) {
                    check::same_image(&img, &img2, "thread count");
                } else {
                    panic!("decode succeeded with {threads} threads but failed with {other}");
                }
            }
            if c[15] & 2 != 0 {
                let want = check::ref_pack(&img, &out);
                match (d.decode_to_u8(data, out), want) {
                    (Ok(p), Some(want)) => {
                        assert_eq!((p.width, p.height), (img.width, img.height), "decode_to_u8 size vs decode");
                        if p.pixels != want {
                            panic!("decode_to_u8 pixels differ from packed decode() planes");
                        }
                    }
                    (Ok(_), None) => panic!("decode_to_u8 accepted {out:?} that the planes cannot satisfy"),
                    (Err(_), Some(_)) if !palette && !has(data, b"cdef") => {
                        panic!("decode_to_u8 rejected {out:?} although decode() planes support it")
                    }
                    _ => {}
                }
            }
            if c[15] & 4 != 0 {
                let again = d.decode(data).expect("second decode with the same Decoder failed");
                check::same_image(&img, &again, "repeat decode");
            }
        }
        3 | 4 => {
            if let Ok(p) = d.decode_to_u8(data, out) {
                assert!(region_valid && sel_valid, "decode_to_u8 accepted invalid request");
                assert_eq!((p.width, p.height), (pw, ph), "decode_to_u8 size vs request");
                assert_eq!(p.output, out, "decode_to_u8 output echo");
                assert_eq!(p.pixels.len(), pw as usize * ph as usize * out.channels(), "decode_to_u8 length");
            }
        }
        5 | 6 => {
            let exact = (pw as usize).saturating_mul(ph as usize).saturating_mul(out.channels());
            let len = match c[14] % 6 {
                0..=2 => exact,
                3 => exact.saturating_add(1),
                4 => exact.saturating_sub(1),
                _ => 0,
            };
            let len = len.min(1 << 24);
            let mut buf = vec![0xa5u8; len];
            match d.decode_into_u8(data, out, &mut buf) {
                Ok(r) => {
                    assert_eq!(len, exact, "decode_into_u8 accepted wrong buffer size");
                    assert_eq!((r.width, r.height, r.bytes_written), (pw, ph, exact), "decode_into_u8 result");
                    if c[15] & 2 != 0 {
                        let p = d.decode_to_u8(data, out).expect("decode_to_u8 failed where decode_into_u8 worked");
                        assert!(p.pixels == buf, "decode_into_u8 vs decode_to_u8 bytes differ");
                    }
                }
                Err(Error::OutputBufferSize { expected, actual }) => {
                    assert_eq!(actual, len, "OutputBufferSize.actual");
                    assert_ne!(expected, actual, "OutputBufferSize with matching sizes");
                    if region_valid && sel_valid {
                        assert_eq!(expected, exact, "OutputBufferSize.expected vs predicted size");
                    }
                }
                Err(_) => {}
            }
        }
        _ => {
            // inspect ignores everything but format/threads.
            let i2 = d.inspect(data).expect("inspect with full builder failed where plain inspect worked");
            assert_eq!(i2, info, "inspect depends on non-format/threads settings");
        }
    }
}
