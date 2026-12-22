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

fn grey(w: u32, h: u32) -> Image {
    let data = (0..w * h).map(|i| ((i * 13 + i / w * 5) % 256) as i32).collect();
    let comp = ImageComponent::new(w, h, 8, false, data).unwrap();
    Image::new(w, h, ColorSpace::Greyscale, vec![comp]).unwrap()
}

/// 16x16 with 2 resolutions is the smallest image whose top level takes every
/// threaded DWT path (`dwt.rs`): forward vertical needs `rw >= 16`, inverse
/// 9/7 needs `rh >= 16` / `rw >= 16`, the 5/3 inverse and forward horizontal
/// need `> 1`. Whole-tile decode only (region decode is single-threaded).
fn threaded_dwt(irreversible: bool) {
    let img = grey(16, 16);
    let bytes = Encoder::new()
        .irreversible(irreversible)
        .threads(4)
        .resolutions(2)
        .encode(&img)
        .unwrap();
    // The threaded transform must match the single-threaded one exactly.
    let single = Encoder::new()
        .irreversible(irreversible)
        .threads(1)
        .resolutions(2)
        .encode(&img)
        .unwrap();
    assert_eq!(bytes, single);
    let dec = Decoder::new().format(Format::J2k);
    let out = dec.clone().threads(4).decode(&bytes).unwrap();
    let out1 = dec.threads(1).decode(&bytes).unwrap();
    assert_eq!(out.components[0].data, out1.components[0].data);
    if !irreversible {
        assert_eq!(out.components[0].data, img.components[0].data);
    }
}

#[test]
fn threaded_dwt_reversible() {
    threaded_dwt(false);
}

#[test]
fn threaded_dwt_irreversible() {
    threaded_dwt(true);
}

/// Several tiles (11x9 in 6x5 tiles: 2x2 grid with partial edge tiles), a
/// region crossing all four tiles, reduced decoding and a component subset.
#[test]
fn multi_tile_region_reduce() {
    let img = image(11, 9);
    let bytes = Encoder::new()
        .tile_size(6, 5)
        .resolutions(2)
        // No MCT: a component selection skips the inverse transform.
        .mct(false)
        .threads(2)
        .encode(&img)
        .unwrap();
    let dec = Decoder::new().format(Format::J2k).threads(2);
    let full = dec.decode(&bytes).unwrap();
    for (a, b) in img.components.iter().zip(&full.components) {
        assert_eq!(a.data, b.data);
    }
    let region = dec.clone().region(4, 3, 5, 4).decode(&bytes).unwrap();
    let c = &region.components[1];
    assert_eq!((c.width, c.height), (5, 4));
    for y in 0..4 {
        for x in 0..5 {
            let src = &img.components[1];
            assert_eq!(c.data.as_i32().unwrap()[y * 5 + x], src.data.as_i32().unwrap()[(y + 3) * 11 + x + 4]);
        }
    }
    let reduced = dec.clone().reduce(1).decode(&bytes).unwrap();
    assert_eq!((reduced.width, reduced.height), (6, 5));
    let both = dec.clone().reduce(1).region(4, 3, 5, 4).decode(&bytes).unwrap();
    // [ceil(4/2), ceil(9/2)) x [ceil(3/2), ceil(7/2)) on the reduced grid.
    assert_eq!((both.width, both.height), (3, 2));
    let subset = dec.components(&[2, 0]).decode(&bytes).unwrap();
    assert_eq!(subset.components.len(), 2);
    assert_eq!(subset.components[0].data, img.components[2].data);
    assert_eq!(subset.components[1].data, img.components[0].data);
}

/// Part 2 encode and decode through the unsafe tier-1 paths: trellis coded
/// quantization and an Annex L region of interest, two threads.
#[test]
fn part2_tcq_and_roi() {
    use openjp2::{Part2, Quantization, RoiRegion};
    let img = grey(12, 10);
    let p2 = Part2::new()
        .quantization(Quantization::Trellis)
        .region_of_interest(3, RoiRegion::Rectangle { x: 2, y: 2, width: 5, height: 4 });
    let bytes = Encoder::new().resolutions(2).irreversible(true).threads(2).part2(Some(p2)).encode(&img).unwrap();
    let out = Decoder::new().threads(2).decode(&bytes).unwrap();
    for (a, b) in img.components[0].data.iter().zip(&out.components[0].data) {
        assert!((a - b).abs() <= 3);
    }
}

/// Wide (64-bit) pipeline: 34-bit samples, tiled, region decode.
#[test]
fn wide_samples_roundtrip() {
    let (w, h) = (12u32, 9u32);
    let data: Vec<i64> = (0..w * h).map(|i| (i64::from(i) * 0x1_2345_6789) % (1i64 << 34)).collect();
    let comp = ImageComponent::new_i64(w, h, 34, false, data).unwrap();
    let img = Image::new(w, h, ColorSpace::Greyscale, vec![comp]).unwrap();
    let bytes = Encoder::new().resolutions(2).tile_size(8, 8).encode(&img).unwrap();
    let out = Decoder::new().decode(&bytes).unwrap();
    assert_eq!(out.components[0].data, img.components[0].data);
    let reg = Decoder::new().region(2, 3, 7, 4).decode(&bytes).unwrap();
    assert_eq!(reg.components[0].data.get(0), img.components[0].data.get((3 * w + 2) as usize));
}
