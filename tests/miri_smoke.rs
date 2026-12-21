//! Tiny end-to-end encode/decode runs, sized to finish under Miri
//! (`cargo +nightly miri test --test miri_smoke`). They exercise the worker
//! pool (threads > 1), both wavelets, region and reduced decoding.

use openjp2::{ColorSpace, Decoder, EncodeOptions, Encoder, Format, Image, ImageComponent};

fn image(w: u32, h: u32) -> Image {
    let comps = (0..3)
        .map(|c| {
            let data = (0..w * h).map(|i| ((i * 7 + c * 31) % 256) as i32).collect();
            ImageComponent::new(w, h, 8, false, data).unwrap()
        })
        .collect();
    Image::new(w, h, ColorSpace::Srgb, comps).unwrap()
}

fn roundtrip(irreversible: bool, threads: usize) {
    let img = image(9, 7);
    let opts = EncodeOptions {
        irreversible,
        use_mct: true,
        threads,
        num_resolutions: Some(2),
        ..Default::default()
    };
    let bytes = Encoder::encode(&img, &opts).unwrap();
    let mut dec = Decoder::new(Format::J2k).unwrap().with_threads(threads as i32);
    let full = dec.decode_slice(&bytes).unwrap();
    assert_eq!(full.components.len(), 3);
    if !irreversible {
        for (a, b) in img.components.iter().zip(&full.components) {
            assert_eq!(a.data, b.data);
        }
    }
    let region = dec.decode_region_slice(&bytes, 2, 1, 4, 3).unwrap();
    assert_eq!((region.components[0].width, region.components[0].height), (4, 3));
    let reduced = dec.decode_reduced_slice(&bytes, 1).unwrap();
    assert_eq!(reduced.components[0].width, 5);
}

#[test]
fn reversible_single_thread() {
    roundtrip(false, 0);
}

#[test]
fn reversible_two_threads() {
    roundtrip(false, 2);
}

#[test]
fn irreversible_two_threads() {
    roundtrip(true, 2);
}
