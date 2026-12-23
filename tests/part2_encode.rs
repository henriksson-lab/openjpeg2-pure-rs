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
        for (p, q) in x.data.as_i32().unwrap().iter().zip(y.data.as_i32().unwrap()) {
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
    let mut invalid = k.clone();
    invalid.steps[0].beta = i64::MIN;
    let p2 = Part2::new().kernel(WaveletKernel::Custom(invalid));
    assert!(Encoder::new().part2(Some(p2)).encode(&img).is_err());
    // Parities must alternate.
    let mut bad = k;
    bad.steps[1].odd = false;
    let p2 = Part2::new().kernel(WaveletKernel::Custom(bad));
    assert!(Encoder::new().part2(Some(p2)).encode(&img).is_err());
}

#[test]
fn regions_of_interest_round_trip() {
    use openjp2::RoiRegion;
    for (w, h, n) in [(37, 29, 1), (40, 32, 3)] {
        let img = make_image(w, h, n);
        for d in [vec![], vec![S::Hor, S::Both]] {
            for sso in [None, Some((3u8, 3u8))] {
                let mut p2 = Part2::new()
                    .decomposition(&d)
                    .region_of_interest(5, RoiRegion::Rectangle { x: 8, y: 4, width: 12, height: 9 })
                    .region_of_interest(3, RoiRegion::Ellipse { cx: 25, cy: 20, rx: 6, ry: 4 });
                if let Some((xc, yc)) = sso {
                    p2 = p2.single_sample_overlap(xc, yc);
                }
                // Lossless: every bit-plane is coded.
                let (data, out) = roundtrip(
                    &img,
                    Encoder::new().resolutions(4).code_block_size(8, 8).part2(Some(p2.clone())),
                );
                assert_eq!(u16::from_be_bytes([data[6], data[7]]) & 0x8400, 0x8400);
                assert_eq!(peak(&img, &out), 0, "{d:?} sso {sso:?}");
                let (_, out) = roundtrip(
                    &img,
                    Encoder::new().irreversible(true).resolutions(4).code_block_size(8, 8).part2(Some(p2)),
                );
                assert!(peak(&img, &out) <= 3, "{d:?} sso {sso:?}: {}", peak(&img, &out));
            }
        }
    }
}

#[test]
fn region_of_interest_is_coded_first() {
    use openjp2::RoiRegion;
    let img = make_image(128, 128, 1);
    let roi = (32usize, 32usize, 48usize, 48usize);
    let p2 = Part2::new().region_of_interest(
        6,
        RoiRegion::Rectangle { x: roi.0 as u32, y: roi.1 as u32, width: roi.2 as u32, height: roi.3 as u32 },
    );
    let enc = |p2: Option<Part2>| {
        let data = Encoder::new()
            .irreversible(true)
            .resolutions(4)
            .code_block_size(16, 16)
            .quality_layers(&[20.0])
            .part2(p2)
            .encode(&img)
            .unwrap();
        Decoder::new().decode(&data).unwrap()
    };
    let err = |out: &Image, inside: bool| {
        let (mut e, mut n) = (0f64, 0f64);
        for y in 0..128 {
            for x in 0..128 {
                let i = (roi.0 + 4..roi.0 + roi.2 - 4).contains(&x) && (roi.1 + 4..roi.1 + roi.3 - 4).contains(&y);
                if i == inside {
                    let d = (out.components[0].data.as_i32().unwrap()[y * 128 + x] - img.components[0].data.as_i32().unwrap()[y * 128 + x]) as f64;
                    e += d * d;
                    n += 1.0;
                }
            }
        }
        e / n
    };
    let with = enc(Some(p2));
    let without = enc(None);
    assert!(err(&with, true) < err(&without, true) / 2.0, "{} {}", err(&with, true), err(&without, true));
    assert!(err(&with, true) < err(&with, false));
}

#[test]
fn component_transform_validates_the_original_planes() {
    use openjp2::{ComponentTransform, Error};
    let p2 = Part2::new().component_transform(ComponentTransform::Dependency(vec![0.0]));
    let enc = Encoder::new().part2(Some(p2));
    let mut img = make_image(8, 8, 2);
    img.components[1].data.as_i32_mut().unwrap().pop();
    assert!(matches!(enc.encode(&img), Err(Error::InvalidImage(_))));
    img.components.clear();
    assert!(matches!(enc.encode(&img), Err(Error::InvalidImage(_))));

    let mut img = make_image(8, 8, 2);
    img.components[0].data.as_i32_mut().unwrap()[0] = 256;
    assert!(matches!(enc.encode(&img), Err(Error::InvalidImage(_))));
}

#[test]
fn component_transform_uses_declared_precision() {
    use openjp2::{ComponentTransform, Error};
    let p2 = Part2::new().component_transform(ComponentTransform::ReversibleDependency(vec![1, 1]));
    let enc = Encoder::new().part2(Some(p2));
    let mut img = make_image(8, 8, 2);
    img.components[0].data = img.components[0].data.to_i64().into();
    let (_, out) = roundtrip(&img, enc.clone());
    assert_eq!(img.components, out.components);
    img.components[1].precision = 38;
    assert!(matches!(enc.encode(&img), Err(Error::InvalidParameter(_))));
}

#[test]
fn component_transform_rejects_unrepresentable_samples() {
    use openjp2::{ComponentTransform, Error};
    let mut img = make_image(1, 1, 4);
    for c in &mut img.components {
        c.precision = 31;
        c.data.as_i32_mut().unwrap()[0] = i32::MAX;
    }
    // The last predictor sums three products whose total exceeds i64.
    let m = i32::MAX;
    for transform in [
        ComponentTransform::ReversibleDependency(vec![0, 1, 0, 0, 1, m, m, m, 1]),
        ComponentTransform::Dependency(vec![0., 0., 0., 2., 0., 0.]),
    ] {
        let p2 = Part2::new().component_transform(transform);
        let result = Encoder::new().part2(Some(p2)).encode(&img);
        assert!(matches!(result, Err(Error::InvalidParameter(m)) if m.contains("exceed 31 bits")));
    }
}

#[test]
fn directional_reduction_preserves_the_unsplit_axis() {
    use openjp2::{ExpectedImage, OutputFormat};
    let img = make_image(41, 23, 1);
    for (split, w, h) in [(S::Hor, 21, 23), (S::Ver, 41, 12)] {
        let options = Part2::new().decomposition(&[split]);
        let bytes = Encoder::new().resolutions(3).part2(Some(options)).encode(&img).unwrap();
        let decoder = Decoder::new().reduce(1)
            .expect_image(ExpectedImage::new().with_width(w).with_height(h));
        let out = decoder.decode(&bytes).unwrap();
        assert_eq!((out.width, out.height), (w, h));
        let plane = &out.components[0];
        assert_eq!((plane.width, plane.height), (w, h));
        let fmt = OutputFormat::Gray8 { channel: 0 };
        let packed = decoder.decode_to_u8(&bytes, fmt).unwrap();
        assert_eq!((packed.width, packed.height), (w, h));
        assert!(plane.data.iter().eq(packed.pixels.iter().copied().map(i64::from)));
        let mut buf = vec![0; (w * h) as usize];
        decoder.decode_into_u8(&bytes, fmt, &mut buf).unwrap();
        assert_eq!(packed.pixels, buf);

        let crop = Decoder::new().reduce(1).region(3, 5, 20, 12);
        let region = crop.decode(&bytes).unwrap();
        let bounds = if split == S::Hor { (2, 5, 10, 12) } else { (3, 3, 20, 6) };
        assert_eq!((region.x0, region.y0, region.width, region.height), bounds);
        let packed = crop.decode_to_u8(&bytes, fmt).unwrap();
        assert_eq!((packed.width, packed.height), (bounds.2, bounds.3));
    }
}
