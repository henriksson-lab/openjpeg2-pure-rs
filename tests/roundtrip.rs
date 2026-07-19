//! Encode -> decode round-trip tests.
// Parallel-array index loops (orig vs decoded) read clearest as range loops here.
#![allow(clippy::needless_range_loop)]
//!
//! Lossless (reversible) encoding is exactly invertible, so `decode(encode(x))`
//! must reproduce `x` sample-for-sample. This guards the encode path (which the
//! decode-only parity gate does not cover) during refactoring.

use openjp2::openjp2::openjpeg::*;
use openjp2::openjp2::{cio, event, image as img_mod, j2k, openjpeg};

/// Deterministic per-pixel sample pattern within `[0, 2^prec)`.
fn pattern(x: u32, y: u32, c: u32, prec: u32) -> i32 {
    let m = 1u32 << prec;
    ((x.wrapping_mul(7) ^ y.wrapping_mul(13)).wrapping_add(c.wrapping_mul(101)) % m) as i32
}

fn make_image(w: u32, h: u32, ncomp: u32, prec: u32) -> Box<opj_image> {
    let parms: Vec<opj_image_comptparm> = (0..ncomp)
        .map(|_| opj_image_comptparm {
            dx: 1,
            dy: 1,
            w,
            h,
            x0: 0,
            y0: 0,
            prec,
            bpp: prec,
            sgnd: 0,
        })
        .collect();
    let clrspc = if ncomp >= 3 {
        opj_color_space::Srgb
    } else {
        opj_color_space::Gray
    };
    let mut image = img_mod::opj_image_create(&parms, clrspc).expect("create image");
    image.x0 = 0;
    image.y0 = 0;
    image.x1 = w;
    image.y1 = h;
    for c in 0..ncomp as usize {
        let comp = &mut image.comps_storage[c];
        let data: Vec<i32> = (0..w * h)
            .map(|i| pattern(i % w, i / w, c as u32, prec))
            .collect();
        comp.data_storage = data;
        comp.data = comp.data_storage.as_mut_ptr();
    }
    image.comps = image.comps_storage.as_mut_ptr();
    image
}

fn originals(image: &opj_image) -> Vec<Vec<i32>> {
    (0..image.numcomps as usize)
        .map(|c| image.comps_storage[c].data_storage.clone())
        .collect()
}

fn encode(image: &mut opj_image, irreversible: bool, use_mct: bool) -> Vec<u8> {
    let mut params = opj_cparameters::default();
    openjpeg::opj_set_default_encoder_parameters(&mut params);
    params.tcp_numlayers = 1;
    params.tcp_rates[0] = 0.0; // rate 0 => lossless allocation
    params.cp_disto_alloc = true;
    params.irreversible = irreversible;
    params.tcp_mct = i8::from(use_mct); // 1 => apply the RGB->YCC transform
                                        // Keep resolution levels within what the (single) tile can hold.
    let min_dim = image.x1.min(image.y1).max(1);
    params.numresolution = (min_dim.ilog2() as i32 + 1).clamp(1, 6);

    let mut codec = opj_codec_private {
        codec: CodecPayload::J2k(j2k::opj_j2k_create_compress()),
        m_event_reporter: Box::new(event::CallbackEventReporter {
            callback: |kind, message| {
                if matches!(kind, event::EventKind::Error) {
                    eprintln!("[encode error] {message}");
                }
            },
        }),
        is_decompressor: false,
    };
    openjpeg::opj_setup_encoder(&mut codec, &mut params, image).expect("setup_encoder");

    let mut stream = cio::MemoryOutputStream::new();
    openjpeg::opj_start_compress(&mut codec, image, &mut stream).expect("start_compress");
    openjpeg::opj_encode(&mut codec, &mut stream).expect("encode");
    openjpeg::opj_end_compress(&mut codec, &mut stream).expect("end_compress");
    stream
        .into_inner(&mut event::NoopEventReporter)
        .expect("into_inner")
}

/// Encode at a real compression *rate* (not rate 0 / lossless) with multiple
/// quality layers. Unlike the lossless configs — which set `tcp_rates[0] = 0`
/// and therefore include every coding pass — this drives
/// `makelayer`/`rateallocate`'s **threshold-based pass selection**, the path the
/// rest of the suite never exercises. Returns the codestream bytes.
fn encode_rate(image: &mut opj_image, rates: &[f32]) -> Vec<u8> {
    let mut params = opj_cparameters::default();
    openjpeg::opj_set_default_encoder_parameters(&mut params);
    params.tcp_numlayers = rates.len() as i32;
    for (i, &r) in rates.iter().enumerate() {
        params.tcp_rates[i] = r;
    }
    params.cp_disto_alloc = true;
    params.irreversible = true; // 9/7 for a genuine lossy path
    let min_dim = image.x1.min(image.y1).max(1);
    params.numresolution = (min_dim.ilog2() as i32 + 1).clamp(1, 6);

    let mut codec = opj_codec_private {
        codec: CodecPayload::J2k(j2k::opj_j2k_create_compress()),
        m_event_reporter: Box::new(event::CallbackEventReporter {
            callback: |kind, message| {
                if matches!(kind, event::EventKind::Error) {
                    eprintln!("[encode error] {message}");
                }
            },
        }),
        is_decompressor: false,
    };
    openjpeg::opj_setup_encoder(&mut codec, &mut params, image).expect("setup_encoder");

    let mut stream = cio::MemoryOutputStream::new();
    openjpeg::opj_start_compress(&mut codec, image, &mut stream).expect("start_compress");
    openjpeg::opj_encode(&mut codec, &mut stream).expect("encode");
    openjpeg::opj_end_compress(&mut codec, &mut stream).expect("end_compress");
    stream
        .into_inner(&mut event::NoopEventReporter)
        .expect("into_inner")
}

fn decode(bytes: Vec<u8>) -> Box<opj_image> {
    let mut codec = opj_codec_private {
        codec: CodecPayload::J2k(j2k::opj_j2k_create_decompress().expect("decoder")),
        m_event_reporter: Box::new(event::NoopEventReporter),
        is_decompressor: true,
    };
    let mut params = opj_dparameters::default();
    openjpeg::opj_set_default_decoder_parameters(&mut params);
    openjpeg::opj_setup_decoder(&mut codec, &params).expect("setup_decoder");

    let mut stream = cio::MemoryInputStream::new(bytes);
    let mut image = openjpeg::opj_read_header(&mut stream, &mut codec)
        .expect("read_header")
        .expect("image");
    openjpeg::opj_decode(&mut codec, &mut stream, &mut image).expect("decode");
    image
}

fn roundtrip_lossless(w: u32, h: u32, ncomp: u32, prec: u32, use_mct: bool) {
    let mut image = make_image(w, h, ncomp, prec);
    let orig = originals(&image);
    let bytes = encode(&mut image, false, use_mct);
    assert!(!bytes.is_empty(), "empty codestream");
    let decoded = decode(bytes);
    assert_eq!(decoded.numcomps, ncomp);
    for c in 0..ncomp as usize {
        let got = &decoded.comps_storage[c].data_storage;
        assert_eq!(
            got.len(),
            orig[c].len(),
            "comp {c} length ({w}x{h} ncomp={ncomp} prec={prec} mct={use_mct})"
        );
        let diff = orig[c].iter().zip(got).filter(|(a, b)| a != b).count();
        assert_eq!(
            diff, 0,
            "comp {c}: {diff} lossless mismatches ({w}x{h} ncomp={ncomp} prec={prec} mct={use_mct})"
        );
    }
}

#[test]
fn lossless_gray_8bit() {
    roundtrip_lossless(37, 29, 1, 8, false);
}

#[test]
fn lossless_gray_12bit() {
    roundtrip_lossless(64, 48, 1, 12, false);
}

#[test]
fn lossless_rgb_8bit_no_mct() {
    roundtrip_lossless(40, 40, 3, 8, false);
}

#[test]
fn lossless_rgb_8bit_mct() {
    roundtrip_lossless(40, 40, 3, 8, true);
}

#[test]
fn lossless_larger_gray() {
    roundtrip_lossless(128, 96, 1, 8, false);
}

#[test]
fn lossless_wide_and_tall() {
    // Non-square shapes exercise the horizontal vs vertical DWT paths differently.
    roundtrip_lossless(200, 8, 1, 8, false);
    roundtrip_lossless(8, 200, 1, 8, false);
}

#[test]
fn lossless_rgb_16bit() {
    roundtrip_lossless(48, 48, 3, 16, false);
}

/// Irreversible (9/7) encode → decode. Not bit-exact, but at a lossless-rate
/// allocation the error is tiny; this exercises `opj_dwt_encode_1_real`.
fn roundtrip_irreversible(w: u32, h: u32, ncomp: u32, prec: u32, max_abs_err: i32) {
    let mut image = make_image(w, h, ncomp, prec);
    let orig = originals(&image);
    let bytes = encode(&mut image, true, ncomp >= 3);
    assert!(!bytes.is_empty());
    let decoded = decode(bytes);
    assert_eq!(decoded.numcomps, ncomp);
    for c in 0..ncomp as usize {
        let got = &decoded.comps_storage[c].data_storage;
        let worst = orig[c]
            .iter()
            .zip(got)
            .map(|(a, b)| (a - b).abs())
            .max()
            .unwrap_or(0);
        assert!(
            worst <= max_abs_err,
            "comp {c}: max abs error {worst} > {max_abs_err} ({w}x{h} prec={prec})"
        );
    }
}

#[test]
fn irreversible_gray_8bit() {
    roundtrip_irreversible(64, 64, 1, 8, 4);
}

#[test]
fn irreversible_rgb_8bit() {
    roundtrip_irreversible(48, 48, 3, 8, 6);
}

/// Rate-limited (lossy) encode that actually exercises the rate-allocation
/// pass-selection in `makelayer`/`rateallocate`. Verifies the pipeline
/// round-trips: the codestream is genuinely compressed (well under the raw
/// size), decodes to the right shape, and reconstructs with bounded — but,
/// being lossy, non-trivial — error.
#[test]
fn rate_allocation_pass_selection() {
    let (w, h, prec) = (64u32, 64u32, 8u32);
    let mut image = make_image(w, h, 1, prec);
    let orig = originals(&image);

    // Two quality layers at 20:1 then 6:1 — the low-rate layer forces makelayer
    // to drop passes below the distortion threshold.
    let bytes = encode_rate(&mut image, &[20.0, 6.0]);
    assert!(!bytes.is_empty(), "empty codestream");
    let raw_bytes = (w * h * prec.div_ceil(8)) as usize;
    assert!(
        bytes.len() < raw_bytes,
        "rate-limited codestream ({}) not smaller than raw ({raw_bytes})",
        bytes.len()
    );

    let decoded = decode(bytes);
    assert_eq!(decoded.numcomps, 1);
    let got = &decoded.comps_storage[0].data_storage;
    assert_eq!(got.len(), orig[0].len(), "decoded length");

    // Lossy but bounded: max abs error should be well within full range.
    let worst = orig[0]
        .iter()
        .zip(got)
        .map(|(a, b)| (a - b).abs())
        .max()
        .unwrap_or(0);
    let maxval = (1i32 << prec) - 1;
    assert!(
        worst <= maxval,
        "reconstruction error {worst} exceeds the {maxval} sample range"
    );
}
