//! Encode -> decode round-trip tests.
// Parallel-array index loops (orig vs decoded) read clearest as range loops here.
#![allow(clippy::needless_range_loop)]

use openjp2::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent};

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
    image.components.iter().map(|c| c.data.as_i32().unwrap().to_vec()).collect()
}

fn encode(image: &Image, irreversible: bool, use_mct: bool) -> Vec<u8> {
    Encoder::new()
        .irreversible(irreversible)
        .mct(use_mct)
        .encode(image)
        .expect("encode")
}

fn encode_rate(image: &Image, rates: &[f32]) -> Vec<u8> {
    Encoder::new()
        .irreversible(true)
        .quality_layers(rates)
        .encode(image)
        .expect("encode")
}

fn decode(bytes: Vec<u8>) -> Image {
    Decoder::new().format(Format::J2k).decode(&bytes).unwrap()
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
        let diff = orig[c].iter().zip(got).filter(|(a, b)| i64::from(**a) != *b).count();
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
            .map(|(a, b)| (i64::from(*a) - b).abs())
            .max()
            .unwrap_or(0);
        assert!(
            worst <= i64::from(max_abs_err),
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

#[test]
fn rate_extreme_finite_ratio_uses_minimum_budget() {
    let image = make_image(128, 128, 1, 8);
    let tiny = encode_rate(&image, &[1e20]);
    assert!(tiny.len() < 512);
    assert_eq!(encode_rate(&image, &[f32::MAX]).len(), tiny.len());
}

#[test]
fn rate_counts_each_component_at_its_own_sampling_and_precision() {
    let mut image = make_image(256, 256, 1, 8);
    let other = make_image(128, 128, 1, 12).components.remove(0);
    image.components.push(other.with_subsampling(2, 2));
    let target = (256 * 256 + 128 * 128 * 12 / 8) / 8;
    for _ in 0..2 {
        let bytes = encode_rate(&image, &[8.0]);
        assert!((target * 8 / 10..=target + 64).contains(&bytes.len()), "{}", bytes.len());
        image.components.reverse();
    }
}

#[test]
fn quality_layers_require_nonincreasing_effective_ratios() {
    let image = make_image(32, 32, 1, 8);
    for ratios in [[5.0, 20.0], [0.0, 10.0], [1.0, 2.0]] {
        let result = Encoder::new().quality_layers(&ratios).encode(&image);
        assert!(matches!(result, Err(openjp2::Error::InvalidParameter(_))), "{ratios:?}");
    }
    // Values through 1 all select the same unrestricted byte budget.
    let bytes = Encoder::new()
        .quality_layers(&[8.0, 8.0, 0.0, 0.5, 1.0])
        .encode(&image)
        .unwrap();
    let decoder = Decoder::new();
    assert_eq!(decoder.inspect(&bytes).unwrap().num_layers, 5);
    assert_eq!(decoder.decode(&bytes).unwrap().components, image.components);
}
