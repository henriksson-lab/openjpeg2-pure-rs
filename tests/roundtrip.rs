//! Encode -> decode round-trip tests.
// Parallel-array index loops (orig vs decoded) read clearest as range loops here.
#![allow(clippy::needless_range_loop)]

use openjp2::{ColorSpace, Decoder, EncodeOptions, Encoder, Format, Image, ImageComponent};

fn pattern(x: u32, y: u32, c: u32, prec: u32) -> i32 {
    let m = 1u32 << prec;
    ((x.wrapping_mul(7) ^ y.wrapping_mul(13)).wrapping_add(c.wrapping_mul(101)) % m) as i32
}

fn make_image(w: u32, h: u32, ncomp: u32, prec: u32) -> Image {
    let components = (0..ncomp)
        .map(|c| {
            let data = (0..w * h).map(|i| pattern(i % w, i / w, c, prec)).collect();
            ImageComponent::new(w, h, prec as u8, false, data).unwrap()
        })
        .collect();
    Image::new(
        w,
        h,
        if ncomp >= 3 {
            ColorSpace::Srgb
        } else {
            ColorSpace::Greyscale
        },
        components,
    )
    .unwrap()
}

fn originals(image: &Image) -> Vec<Vec<i32>> {
    image.components.iter().map(|c| c.data.clone()).collect()
}

fn encode(image: &Image, irreversible: bool, use_mct: bool) -> Vec<u8> {
    let options = EncodeOptions {
        irreversible,
        use_mct,
        ..EncodeOptions::default()
    };
    Encoder::encode(image, &options).expect("encode")
}

fn encode_rate(image: &Image, rates: &[f32]) -> Vec<u8> {
    let options = EncodeOptions {
        irreversible: true,
        rates: rates.to_vec(),
        ..EncodeOptions::default()
    };
    Encoder::encode(image, &options).expect("encode")
}

fn decode(bytes: Vec<u8>) -> Image {
    Decoder::new(Format::J2k).unwrap().decode(bytes).unwrap()
}

fn roundtrip_lossless(w: u32, h: u32, ncomp: u32, prec: u32, use_mct: bool) {
    let image = make_image(w, h, ncomp, prec);
    let orig = originals(&image);
    let bytes = encode(&image, false, use_mct);
    assert!(!bytes.is_empty(), "empty codestream");
    let decoded = decode(bytes);
    assert_eq!(decoded.components.len(), ncomp as usize);
    for c in 0..ncomp as usize {
        let got = &decoded.components[c].data;
        assert_eq!(got.len(), orig[c].len());
        let diff = orig[c].iter().zip(got).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "comp {c}: {diff} lossless mismatches");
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
    roundtrip_lossless(200, 8, 1, 8, false);
    roundtrip_lossless(8, 200, 1, 8, false);
}

#[test]
fn lossless_rgb_16bit() {
    roundtrip_lossless(48, 48, 3, 16, false);
}

fn roundtrip_irreversible(w: u32, h: u32, ncomp: u32, prec: u32, max_abs_err: i32) {
    let image = make_image(w, h, ncomp, prec);
    let orig = originals(&image);
    let bytes = encode(&image, true, ncomp >= 3);
    assert!(!bytes.is_empty());
    let decoded = decode(bytes);
    assert_eq!(decoded.components.len(), ncomp as usize);
    for c in 0..ncomp as usize {
        let got = &decoded.components[c].data;
        let worst = orig[c]
            .iter()
            .zip(got)
            .map(|(a, b)| (a - b).abs())
            .max()
            .unwrap_or(0);
        assert!(
            worst <= max_abs_err,
            "comp {c}: max abs error {worst} > {max_abs_err}"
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

#[test]
fn rate_allocation_pass_selection() {
    let image = make_image(64, 64, 3, 8);
    let bytes = encode_rate(&image, &[20.0, 10.0, 5.0]);
    assert!(bytes.len() < 64 * 64 * 3);
    let decoded = decode(bytes);
    assert_eq!(decoded.width, 64);
    assert_eq!(decoded.height, 64);
    assert_eq!(decoded.components.len(), 3);
}
