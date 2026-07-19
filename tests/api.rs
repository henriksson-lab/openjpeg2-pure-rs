// Parallel-array index loops (orig vs decoded) read clearest as range loops here.
#![allow(clippy::needless_range_loop)]
//! Exercises the safe `api::{Decoder, Encoder, Format}` facade (roadmap P5):
//! build an image, encode it through `Encoder`, decode it back through
//! `Decoder`, and confirm the lossless round-trip — all without touching
//! `opj_codec_private`, streams, or event reporters directly.

use openjp2::openjp2::api::{Decoder, Encoder, Format};
use openjp2::openjp2::openjpeg::*;
use openjp2::openjp2::{image as img_mod, openjpeg};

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
        comp.data_storage = (0..w * h)
            .map(|i| pattern(i % w, i / w, c as u32, prec))
            .collect();
        comp.data = comp.data_storage.as_mut_ptr();
    }
    image.comps = image.comps_storage.as_mut_ptr();
    image
}

fn lossless_params(image: &opj_image) -> opj_cparameters {
    let mut params = opj_cparameters::default();
    openjpeg::opj_set_default_encoder_parameters(&mut params);
    params.tcp_numlayers = 1;
    params.tcp_rates[0] = 0.0; // rate 0 => lossless allocation
    params.cp_disto_alloc = true;
    params.irreversible = false;
    let min_dim = image.x1.min(image.y1).max(1);
    params.numresolution = (min_dim.ilog2() as i32 + 1).clamp(1, 6);
    params
}

#[test]
fn facade_lossless_roundtrip_gray() {
    let (w, h, ncomp, prec) = (40u32, 32u32, 1u32, 8u32);
    let mut image = make_image(w, h, ncomp, prec);
    let orig: Vec<i32> = image.comps_storage[0].data_storage.clone();

    let mut params = lossless_params(&image);
    let bytes = Encoder::new_j2k()
        .encode(&mut params, &mut image)
        .expect("encode via facade");
    assert!(!bytes.is_empty());

    // The facade should also detect this as a raw J2K codestream.
    assert_eq!(Format::detect(&bytes), Some(Format::J2k));

    let decoded = Decoder::new(Format::J2k)
        .expect("decoder")
        .decode(bytes)
        .expect("decode via facade");

    assert_eq!(decoded.numcomps, ncomp);
    let got = &decoded.comps_storage[0].data_storage;
    assert_eq!(got.len(), orig.len());
    let diff = orig.iter().zip(got).filter(|(a, b)| a != b).count();
    assert_eq!(diff, 0, "{diff} lossless mismatches through the facade");
}

#[test]
fn facade_lossless_roundtrip_rgb() {
    let (w, h, ncomp, prec) = (24u32, 24u32, 3u32, 8u32);
    let mut image = make_image(w, h, ncomp, prec);
    let orig: Vec<Vec<i32>> = (0..ncomp as usize)
        .map(|c| image.comps_storage[c].data_storage.clone())
        .collect();

    let mut params = lossless_params(&image);
    let bytes = Encoder::new_j2k()
        .encode(&mut params, &mut image)
        .expect("encode via facade");

    let decoded = Decoder::new(Format::J2k)
        .expect("decoder")
        .decode(bytes)
        .expect("decode via facade");

    assert_eq!(decoded.numcomps, ncomp);
    for c in 0..ncomp as usize {
        let got = &decoded.comps_storage[c].data_storage;
        let diff = orig[c].iter().zip(got).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "comp {c}: {diff} mismatches through the facade");
    }
}

#[test]
fn facade_format_detect() {
    assert_eq!(Format::detect(&[0xff, 0x4f, 0x00]), Some(Format::J2k));
    assert_eq!(
        Format::detect(&[0x00, 0x00, 0x00, 0x0c, 0x6a, 0x50, 0x20, 0x20, 0x0d]),
        Some(Format::Jp2)
    );
    assert_eq!(Format::detect(&[0x12, 0x34]), None);
}
