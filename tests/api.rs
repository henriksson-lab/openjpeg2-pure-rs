// Parallel-array index loops (orig vs decoded) read clearest as range loops here.
#![allow(clippy::needless_range_loop)]
//! Exercises the clean `api::{Decoder, Encoder, Format, Image}` facade.

use openjp2::{
    ColorSpace, DecodeOptions, Decoder, EncodeOptions, Encoder, Format, Image, ImageComponent,
    OutputFormat, Upsampling,
};
use std::num::NonZeroUsize;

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

#[test]
fn facade_lossless_roundtrip_gray() {
    let image = make_image(40, 32, 1, 8);
    let orig = image.components[0].data.clone();

    let bytes = Encoder::encode(&image, &EncodeOptions::default()).expect("encode via facade");
    assert!(!bytes.is_empty());
    assert_eq!(Format::detect(&bytes), Some(Format::J2k));

    let decoded = Decoder::new(Format::J2k)
        .expect("decoder")
        .decode(bytes)
        .expect("decode via facade");

    assert_eq!(decoded.components.len(), 1);
    let got = &decoded.components[0].data;
    assert_eq!(got.len(), orig.len());
    let diff = orig.iter().zip(got).filter(|(a, b)| a != b).count();
    assert_eq!(diff, 0, "{diff} lossless mismatches through the facade");
}

#[test]
fn facade_lossless_roundtrip_rgb() {
    let options = EncodeOptions {
        use_mct: true,
        ..Default::default()
    };
    let image = make_image(24, 24, 3, 8);
    let orig: Vec<Vec<i32>> = image.components.iter().map(|c| c.data.clone()).collect();

    let bytes = Encoder::encode(&image, &options).expect("encode via facade");
    let decoded = Decoder::new(Format::J2k)
        .expect("decoder")
        .decode(bytes)
        .expect("decode via facade");

    assert_eq!(decoded.components.len(), 3);
    for c in 0..3 {
        let got = &decoded.components[c].data;
        let diff = orig[c].iter().zip(got).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "comp {c}: {diff} mismatches through the facade");
    }
}

#[test]
fn facade_packed_decode() {
    let image =
        Image::from_interleaved_u8(2, 1, ColorSpace::Srgb, 3, &[10, 20, 30, 40, 50, 60]).unwrap();
    let bytes = Encoder::encode(&image, &EncodeOptions::default()).unwrap();
    let decoded = Decoder::decode_to_u8(
        &bytes,
        DecodeOptions {
            format: Format::J2k,
            threads: 0,
            output: OutputFormat::Interleaved8 {
                channels: NonZeroUsize::new(3).unwrap(),
            },
            upsampling: Upsampling::Nearest,
            expected: None,
        },
    )
    .unwrap();
    assert_eq!(decoded.pixels, vec![10, 20, 30, 40, 50, 60]);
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
