//! JPEG 2000 Part 2 (ITU-T T.801) encoding: every option is round-tripped
//! through the decoder.

use openjp2::{
    ColorSpace, DecompositionSplit as S, Decoder, Encoder, Image, ImageComponent, Part2,
    WaveletKernel,
};

fn make_image(w: u32, h: u32, ncomp: u32) -> Image {
    let components = (0..ncomp)
        .map(|c| {
            let data = (0..w * h)
                .map(|i| {
                    let (x, y) = (i % w, i / w);
                    ((x * 3 + y * 5 + c * 40 + (x * y) % 17 + (x ^ y) % 7) % 256) as i32
                })
                .collect();
            ImageComponent::new(w, h, 8, false, data).unwrap()
        })
        .collect();
    let cs = if ncomp == 3 { ColorSpace::Srgb } else { ColorSpace::Greyscale };
    Image::new(w, h, cs, components).unwrap()
}

fn peak(a: &Image, b: &Image) -> i32 {
    let mut pk = 0;
    for (x, y) in a.components.iter().zip(&b.components) {
        assert_eq!((x.width, x.height), (y.width, y.height));
        for (p, q) in x.data.iter().zip(&y.data) {
            pk = pk.max((p - q).abs());
        }
    }
    pk
}

fn roundtrip(img: &Image, enc: Encoder) -> (Vec<u8>, Image) {
    let data = enc.encode(img).unwrap();
    let out = Decoder::new().decode(&data).unwrap();
    (data, out)
}

#[test]
fn reversible_kernels_are_lossless() {
    let img = make_image(37, 29, 3);
    for k in [WaveletKernel::Reversible5x3, WaveletKernel::Reversible13x7, WaveletKernel::ReversibleHaar] {
        let (_, out) = roundtrip(&img, Encoder::new().resolutions(4).part2(Some(Part2::new().kernel(k.clone()))));
        assert_eq!(peak(&img, &out), 0, "{k:?}");
    }
}

#[test]
fn irreversible_kernels_are_close() {
    let img = make_image(37, 29, 1);
    for k in [WaveletKernel::Irreversible9x7, WaveletKernel::Irreversible5x3] {
        let (_, out) = roundtrip(&img, Encoder::new().resolutions(4).part2(Some(Part2::new().kernel(k.clone()))));
        assert!(peak(&img, &out) <= 2, "{k:?}: {}", peak(&img, &out));
    }
}

#[test]
fn dfs_decompositions_are_lossless() {
    let img = make_image(41, 23, 3);
    for d in [vec![S::Hor], vec![S::Ver, S::Both], vec![S::Both, S::Hor, S::Ver], vec![S::Hor, S::Hor, S::Ver]] {
        for irr in [false, true] {
            let (_, out) = roundtrip(
                &img,
                Encoder::new().irreversible(irr).resolutions(4).part2(Some(Part2::new().decomposition(&d))),
            );
            let pk = peak(&img, &out);
            assert!(if irr { pk <= 2 } else { pk == 0 }, "{d:?} irr {irr}: {pk}");
        }
    }
}

#[test]
fn single_sample_overlap_round_trips() {
    for (w, h, n) in [(37, 29, 1), (38, 30, 3)] {
        let img = make_image(w, h, n);
        for (xc, yc, irr, k) in [
            (2, 2, false, None),
            (0, 0, false, None),
            (3, 1, false, Some(WaveletKernel::Reversible13x7)),
            (2, 2, true, None),
            (1, 3, true, Some(WaveletKernel::Irreversible5x3)),
            (4, 4, true, None),
        ] {
            let mut p2 = Part2::new().single_sample_overlap(xc, yc);
            if let Some(k) = k.clone() {
                p2 = p2.kernel(k);
            }
            let (data, out) =
                roundtrip(&img, Encoder::new().irreversible(irr).resolutions(4).part2(Some(p2)));
            // Rsiz carries the SSO capability (Table A.2).
            assert_eq!(u16::from_be_bytes([data[6], data[7]]) & 0x8010, 0x8010);
            let pk = peak(&img, &out);
            assert!(if irr { pk <= 2 } else { pk == 0 }, "sso {xc},{yc} irr {irr} {k:?}: {pk}");
        }
    }
}

#[test]
fn sso_needs_a_whole_sample_symmetric_kernel() {
    let img = make_image(16, 16, 1);
    let p2 = Part2::new().kernel(WaveletKernel::ReversibleHaar).single_sample_overlap(2, 2);
    assert!(Encoder::new().part2(Some(p2)).encode(&img).is_err());
}

#[test]
fn code_block_anchor_points_round_trip() {
    for (w, h, n) in [(37, 29, 1), (38, 30, 3)] {
        let img = make_image(w, h, n);
        for (zx, zy) in [(true, true), (true, false), (false, true)] {
            for irr in [false, true] {
                for d in [vec![], vec![S::Hor, S::Ver, S::Both]] {
                    let p2 = Part2::new()
                        .code_block_anchor(zx, zy)
                        .precincts(&[(2, 2), (3, 3)])
                        .decomposition(&d);
                    let (_, out) = roundtrip(
                        &img,
                        Encoder::new().irreversible(irr).resolutions(4).code_block_size(4, 4).part2(Some(p2)),
                    );
                    let pk = peak(&img, &out);
                    assert!(if irr { pk <= 2 } else { pk == 0 }, "cbap {zx},{zy} irr {irr}: {pk}");
                }
            }
        }
    }
    // Position-driven progressions are not supported with anchor points.
    let img = make_image(16, 16, 1);
    let p2 = Part2::new().code_block_anchor(true, true);
    assert!(Encoder::new()
        .progression(openjp2::Progression::Rpcl)
        .part2(Some(p2))
        .encode(&img)
        .is_err());
}

#[test]
fn arbitrary_decompositions_round_trip() {
    let img = make_image(37, 29, 3);
    for (theta, splits, d) in [
        (vec![2u8], vec![Some(S::Both); 3], vec![]),
        (vec![2], vec![Some(S::Hor), Some(S::Ver), None], vec![]),
        (vec![2], vec![Some(S::Both); 3], vec![S::Both, S::Both]),
    ] {
        for irr in [false, true] {
            let p2 = Part2::new().decomposition(&d).sub_levels(&theta, &splits);
            let (_, out) = roundtrip(&img, Encoder::new().irreversible(irr).resolutions(4).part2(Some(p2)));
            let pk = peak(&img, &out);
            assert!(if irr { pk <= 2 } else { pk == 0 }, "ads {theta:?} {splits:?} irr {irr}: {pk}");
        }
    }
    // A sub-level element list that does not fit is a clean error.
    let p2 = Part2::new().sub_levels(&[3], &[Some(S::Both)]);
    assert!(Encoder::new().part2(Some(p2)).encode(&img).is_err());
}

#[test]
fn derived_quantization_round_trips() {
    let img = make_image(37, 29, 1);
    for d in [vec![], vec![S::Hor, S::Ver], vec![S::Ver, S::Both]] {
        let p2 = Part2::new().decomposition(&d).derived_quantization(true);
        let (_, out) = roundtrip(&img, Encoder::new().irreversible(true).resolutions(4).part2(Some(p2)));
        assert!(peak(&img, &out) <= 4, "{d:?}: {}", peak(&img, &out));
    }
}

#[test]
fn custom_kernels_round_trip() {
    use openjp2::{LiftingKernel, LiftingStep};
    // The 5-3 kernel written out as an arbitrary (non-WS) lifting kernel.
    let k = LiftingKernel {
        reversible: true,
        symmetric_extension: true,
        k: 1.0,
        steps: vec![
            LiftingStep { odd: false, offset: -1, coefficients: vec![1.0, 1.0], epsilon: 2, beta: 2 },
            LiftingStep { odd: true, offset: 0, coefficients: vec![-1.0, -1.0], epsilon: 1, beta: 1 },
        ],
    };
    let img = make_image(33, 21, 1);
    let p2 = Part2::new().kernel(WaveletKernel::Custom(k.clone()));
    let (_, out) = roundtrip(&img, Encoder::new().resolutions(3).part2(Some(p2)));
    assert_eq!(peak(&img, &out), 0);
    // Parities must alternate.
    let mut bad = k;
    bad.steps[1].odd = false;
    let p2 = Part2::new().kernel(WaveletKernel::Custom(bad));
    assert!(Encoder::new().part2(Some(p2)).encode(&img).is_err());
}
