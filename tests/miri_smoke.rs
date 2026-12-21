//! Tiny end-to-end encode/decode runs, sized to finish under Miri
//! (`cargo +nightly miri test --test miri_smoke`). They exercise the worker
//! pool (threads > 1), both wavelets, region and reduced decoding.

use openjp2::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent};

fn image(w: u32, h: u32) -> Image {
    let comps = (0..3)
        .map(|c| {
            let data = (0..w * h)
                .map(|i| ((i * 7 + c * 31) % 256) as i32)
                .collect();
            ImageComponent::new(w, h, 8, false, data).unwrap()
        })
        .collect();
    Image::new(w, h, ColorSpace::Srgb, comps).unwrap()
}

fn roundtrip(irreversible: bool, threads: usize) {
    let img = image(9, 7);
    let bytes = Encoder::new()
        .irreversible(irreversible)
        .mct(true)
        .threads(threads)
        .resolutions(2)
        .encode(&img)
        .unwrap();
    let dec = Decoder::new().format(Format::J2k).threads(threads);
    let full = dec.decode(&bytes).unwrap();
    assert_eq!(full.components.len(), 3);
    if !irreversible {
        for (a, b) in img.components.iter().zip(&full.components) {
            assert_eq!(a.data, b.data);
        }
    }
    let region = dec.clone().region(2, 1, 4, 3).decode(&bytes).unwrap();
    assert_eq!(
        (region.components[0].width, region.components[0].height),
        (4, 3)
    );
    let reduced = dec.clone().reduce(1).decode(&bytes).unwrap();
    assert_eq!(reduced.components[0].width, 5);
    let both = dec.reduce(1).region(2, 1, 4, 3).decode(&bytes).unwrap();
    // [ceil(2/2), ceil(6/2)) x [ceil(1/2), ceil(4/2)) on the reduced grid.
    assert_eq!((both.width, both.height), (2, 1));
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
