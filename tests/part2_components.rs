//! JPEG 2000 Part 2 (ITU-T T.801) component, sample and quantization
//! options of the encoder (DCO, NLT, MCT / MCC / MCO / CBD, deadzone and
//! trellis coded quantization), round-tripped through the decoder.

use openjp2::{
    ColorSpace, ComponentTransform as Ct, Decoder, Encoder, Format, Image, ImageComponent, Nonlinearity, Part2,
    Quantization, VisualMasking, WaveletKernel,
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
    Image::new(w, h, ColorSpace::Unknown, components).unwrap()
}

fn peak(a: &Image, b: &Image) -> i32 {
    assert_eq!(a.components.len(), b.components.len());
    let mut pk = 0;
    for (x, y) in a.components.iter().zip(&b.components) {
        assert_eq!((x.width, x.height, x.precision, x.signed), (y.width, y.height, y.precision, y.signed));
        for (p, q) in x.data.as_i32().unwrap().iter().zip(y.data.as_i32().unwrap()) {
            pk = pk.max((p - q).abs());
        }
    }
    pk
}

fn mse(a: &Image, b: &Image) -> f64 {
    let mut s = 0.0;
    let mut n = 0.0;
    for (x, y) in a.components.iter().zip(&b.components) {
        for (p, q) in x.data.as_i32().unwrap().iter().zip(y.data.as_i32().unwrap()) {
            s += f64::from(p - q).powi(2);
            n += 1.0;
        }
    }
    s / n
}

fn enc() -> Encoder {
    Encoder::new().format(Format::J2k).resolutions(3)
}

fn roundtrip(img: &Image, enc: Encoder) -> (Vec<u8>, Image) {
    let data = enc.encode(img).unwrap();
    let out = Decoder::new().decode(&data).unwrap();
    (data, out)
}

fn has_marker(cs: &[u8], m: u16) -> bool {
    cs.windows(2).any(|w| w == m.to_be_bytes())
}

#[test]
fn dc_offsets_round_trip() {
    let img = make_image(23, 17, 3);
    let p2 = Part2::new().dc_offsets(&[100, 128, -20]);
    let (cs, out) = roundtrip(&img, enc().part2(Some(p2.clone())));
    assert!(has_marker(&cs, 0xFF70));
    assert_eq!(u16::from_be_bytes([cs[6], cs[7]]) & 0x8001, 0x8001);
    assert_eq!(peak(&img, &out), 0);
    // With the irreversible 9-7 kernel and RCT / ICT (3 components).
    let (_, out) = roundtrip(&img, enc().irreversible(true).part2(Some(p2)));
    assert!(peak(&img, &out) <= 2);
    assert!(enc().part2(Some(Part2::new().dc_offsets(&[1]))).encode(&img).is_err());
}

#[test]
fn nonlinearity_round_trip() {
    let img = make_image(23, 17, 1);
    let gamma = Nonlinearity::Gamma { e: 0.4545, s: 4.5, t: 0.081, a: 1.099, b: 0.099 };
    let (cs, out) = roundtrip(&img, enc().part2(Some(Part2::new().nonlinearity(gamma))));
    assert!(has_marker(&cs, 0xFF76));
    // The inverse is searched over the decoder's mapping: the steepest
    // parts of the curve cannot hit every output value.
    assert!(peak(&img, &out) <= 2, "{}", peak(&img, &out));
    let lut = Nonlinearity::Lookup { dmin: 0.0, dmax: 1.0, bits: 8, values: (0..=255).map(|v| 255 - (255 - v) * (255 - v) / 255).collect() };
    let (_, out) = roundtrip(&img, enc().part2(Some(Part2::new().nonlinearity(lut))));
    assert!(peak(&img, &out) <= 2, "{}", peak(&img, &out));
    // An identity table is exact.
    let id = Nonlinearity::Lookup { dmin: 0.0, dmax: 1.0, bits: 8, values: (0..=255).collect() };
    let (_, out) = roundtrip(&img, enc().part2(Some(Part2::new().nonlinearity(id))));
    assert_eq!(peak(&img, &out), 0);
    let bad = Nonlinearity::Lookup { dmin: 0.0, dmax: 1.0, bits: 8, values: vec![255, 0] };
    assert!(enc().part2(Some(Part2::new().nonlinearity(bad))).encode(&img).is_err());
}

#[test]
fn component_transforms_round_trip() {
    let img = make_image(19, 13, 4);
    // Reversible dependency: lossless with a reversible kernel.
    let rev = Ct::ReversibleDependency(vec![1, 1, 1, 1, 2, 1, -1, 2, 4]);
    let (cs, out) = roundtrip(&img, enc().part2(Some(Part2::new().component_transform(rev))));
    for m in [0xFF74, 0xFF75, 0xFF77, 0xFF78] {
        assert!(has_marker(&cs, m), "{m:x}");
    }
    assert_eq!(peak(&img, &out), 0);
    // CBD defines the reconstructed components for inspection and selection.
    let decoder = Decoder::new().components(&[3, 0]);
    let header = decoder.inspect(&cs).unwrap();
    assert_eq!(header.components.len(), 4);
    assert!(header.components.iter().all(|c| c.precision == 8 && !c.signed));
    let selected = decoder.decode(&cs).unwrap();
    assert_eq!(selected.components, [img.components[3].clone(), img.components[0].clone()]);
    // Irreversible decorrelation (a Haar-like matrix) and dependency.
    let f = vec![
        0.5, 0.5, 0.0, 0.0, //
        1.0, -1.0, 0.0, 0.0, //
        0.0, 0.0, 0.5, 0.5, //
        0.0, 0.0, 1.0, -1.0,
    ];
    let (_, out) = roundtrip(&img, enc().irreversible(true).part2(Some(Part2::new().component_transform(Ct::Decorrelation(f)))));
    assert!(peak(&img, &out) <= 3, "{}", peak(&img, &out));
    let dep = Ct::Dependency(vec![1.0, 0.5, 0.5, 0.0, 0.0, 1.0]);
    let (_, out) = roundtrip(&img, enc().irreversible(true).part2(Some(Part2::new().component_transform(dep))));
    assert!(peak(&img, &out) <= 3, "{}", peak(&img, &out));
    // Lossless decorrelation with integer results.
    let (_, out) = roundtrip(
        &img,
        enc().part2(Some(Part2::new().kernel(WaveletKernel::Reversible5x3).component_transform(Ct::Decorrelation(vec![
            1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0, 1.0,
        ])))),
    );
    assert_eq!(peak(&img, &out), 0);
    // Errors: singular matrix, wrong counts, JP2 output, DCO with a transform.
    for t in [Ct::Decorrelation(vec![1.0; 16]), Ct::Dependency(vec![1.0]), Ct::ReversibleDependency(vec![1, 3, 1, 1, 2, 1, 1, 1, 4])] {
        assert!(enc().part2(Some(Part2::new().component_transform(t.clone()))).encode(&img).is_err(), "{t:?}");
    }
    let rev = Ct::ReversibleDependency(vec![1, 1, 1, 1, 2, 1, -1, 2, 4]);
    assert!(Encoder::new().format(Format::Jp2).part2(Some(Part2::new().component_transform(rev.clone()))).encode(&img).is_err());
    let p2 = Part2::new().component_transform(rev).dc_offsets(&[0; 4]);
    assert!(enc().part2(Some(p2)).encode(&img).is_err());
}

#[test]
fn deadzone_and_trellis_quantization() {
    let img = make_image(64, 48, 1);
    let base = enc().irreversible(true);
    let (_, plain) = roundtrip(&img, base.clone());
    let e0 = mse(&img, &plain);
    for q in [Quantization::Deadzone(0.25), Quantization::Deadzone(-0.25), Quantization::Trellis] {
        let (cs, out) = roundtrip(&img, base.clone().part2(Some(Part2::new().quantization(q))));
        let sqcd = cs.windows(2).position(|w| w == [0xFF, 0x5C]).unwrap() + 4;
        let style = cs[sqcd] & 0x1f;
        assert_eq!(style, if q == Quantization::Trellis { 10 } else { 4 });
        let e = mse(&img, &out);
        assert!(e < 1.0 && peak(&img, &out) <= 3, "{q:?}: mse {e} (plain {e0}) peak {}", peak(&img, &out));
        // Lossy: a rate target still decodes to a close image.
        let (_, lossy) = roundtrip(&img, base.clone().quality_layers(&[8.0]).part2(Some(Part2::new().quantization(q))));
        let (_, lossy0) = roundtrip(&img, base.clone().quality_layers(&[8.0]));
        assert!(mse(&img, &lossy) < 4.0 * mse(&img, &lossy0) + 4.0, "{q:?}");
    }
    // Derived step sizes: styles 3 and 9.
    let (cs, out) = roundtrip(&img, base.clone().part2(Some(Part2::new().derived_quantization(true).quantization(Quantization::Trellis))));
    let sqcd = cs.windows(2).position(|w| w == [0xFF, 0x5C]).unwrap() + 4;
    assert_eq!(cs[sqcd] & 0x1f, 9);
    assert!(mse(&img, &out) < 2.0);
    // Reversible kernels have no step sizes.
    assert!(enc().part2(Some(Part2::new().quantization(Quantization::Trellis))).encode(&img).is_err());
    assert!(base.part2(Some(Part2::new().quantization(Quantization::Deadzone(1.0)))).encode(&img).is_err());
}

#[test]
fn wavelet_and_reversible_decorrelation_transforms() {
    let img = make_image(15, 11, 5);
    // Reversible kernels across the components: lossless.
    for (kernel, levels, offset) in [
        (WaveletKernel::Reversible5x3, 2, 1),
        (WaveletKernel::ReversibleHaar, 2, 0),
        (WaveletKernel::Reversible13x7, 1, 3),
    ] {
        let t = Ct::Wavelet { kernel: kernel.clone(), levels, offset };
        let (cs, out) = roundtrip(&img, enc().part2(Some(Part2::new().component_transform(t))));
        assert_eq!(has_marker(&cs, 0xFF79), kernel != WaveletKernel::Reversible5x3, "{kernel:?}");
        assert_eq!(peak(&img, &out), 0, "{kernel:?}");
    }
    for kernel in [WaveletKernel::Irreversible9x7, WaveletKernel::Irreversible5x3] {
        let t = Ct::Wavelet { kernel: kernel.clone(), levels: 2, offset: 0 };
        let (_, out) = roundtrip(&img, enc().irreversible(true).part2(Some(Part2::new().component_transform(t))));
        assert!(peak(&img, &out) <= 3, "{kernel:?}: {}", peak(&img, &out));
    }
    // Reversible decorrelation (3 components).
    let img3 = make_image(15, 11, 3);
    let t = Ct::ReversibleDecorrelation(vec![1, 1, 2, 1, 2, 1, 4, 1, 1, 1, -1, -2]);
    let (_, out) = roundtrip(&img3, enc().part2(Some(Part2::new().component_transform(t))));
    assert_eq!(peak(&img3, &out), 0);
    let bad = Ct::ReversibleDecorrelation(vec![1, 1, 3, 1, 2, 1, 4, 1, 1, 1, -1, -2]);
    assert!(enc().part2(Some(Part2::new().component_transform(bad))).encode(&img3).is_err());
    let bad = Ct::Wavelet { kernel: WaveletKernel::Reversible5x3, levels: 33, offset: 0 };
    assert!(enc().part2(Some(Part2::new().component_transform(bad))).encode(&img3).is_err());
}

#[test]
fn per_component_nonlinearity() {
    let img = make_image(23, 17, 3);
    let gamma = Nonlinearity::Gamma { e: 0.4545, s: 4.5, t: 0.081, a: 1.099, b: 0.099 };
    let id = Nonlinearity::Lookup { dmin: 0.0, dmax: 1.0, bits: 8, values: (0..=255).collect() };
    let p2 = Part2::new().nonlinearity(gamma.clone()).component_nonlinearity(1, id);
    let (cs, out) = roundtrip(&img, enc().part2(Some(p2)));
    assert_eq!(cs.windows(2).filter(|w| *w == [0xFF, 0x76]).count(), 2);
    // Component 1 has the identity table: exact.
    assert_eq!(out.components[1].data, img.components[1].data);
    assert!(peak(&img, &out) <= 2);
    // Only one component transformed.
    let (_, out) = roundtrip(&img, enc().part2(Some(Part2::new().component_nonlinearity(2, gamma.clone()))));
    assert_eq!(out.components[0].data, img.components[0].data);
    assert!(peak(&img, &out) <= 2);
    assert!(enc().part2(Some(Part2::new().component_nonlinearity(3, gamma))).encode(&img).is_err());
}

#[test]
fn visual_masking_round_trip() {
    let img = make_image(64, 48, 1);
    let base = enc().irreversible(true);
    // alpha = 1: only the neighbourhood mask, which the decoder recomputes
    // exactly from the coded indices.
    let mut v = VisualMasking::new(1.0, 0.5);
    v.respect_block_boundaries = true;
    v.window = 1;
    let (cs, out) = roundtrip(&img, base.clone().part2(Some(Part2::new().visual_masking(v))));
    assert!(has_marker(&cs, 0xFF71));
    assert!(peak(&img, &out) <= 3, "{}", peak(&img, &out));
    // alpha < 1: quantization bins grow with the amplitude (E.2, Figure
    // E.2), so fewer bytes and a larger but bounded error.
    let plain = base.clone().encode(&img).unwrap();
    let (cs, out) = roundtrip(&img, base.clone().part2(Some(Part2::new().visual_masking(VisualMasking::new(0.7, 0.5)))));
    assert!(cs.len() < plain.len());
    assert!(mse(&img, &out) < 150.0, "{}", mse(&img, &out));
    // Truncated code-blocks: the decoder's mask follows from the retained
    // most significant index bits; quality close to the unmasked stream.
    let (_, lossy) = roundtrip(&img, base.clone().quality_layers(&[4.0]).part2(Some(Part2::new().visual_masking(v))));
    let (_, lossy0) = roundtrip(&img, base.clone().quality_layers(&[4.0]));
    assert!(mse(&img, &lossy) < 1.5 * mse(&img, &lossy0) + 5.0);
    assert!(enc().part2(Some(Part2::new().visual_masking(VisualMasking::new(0.7, 0.5)))).encode(&img).is_err());
    assert!(base.part2(Some(Part2::new().visual_masking(VisualMasking::new(2.5, 0.5)))).encode(&img).is_err());
}

#[test]
fn precinct_quantization_round_trip() {
    let img = make_image(64, 64, 2);
    let base = enc().irreversible(true).part2(Some(Part2::new().precincts(&[(5, 5)])));
    let (_, plain) = roundtrip(&img, base.clone());
    let p2 = Part2::new().precincts(&[(5, 5)]).precinct_quantization(2, 0, 8.0).component_precinct_quantization(1, 2, 3, 6.0);
    let (cs, out) = roundtrip(&img, enc().irreversible(true).part2(Some(p2)));
    assert!(has_marker(&cs, 0xFF5A) && has_marker(&cs, 0xFF5B));
    assert_eq!(u16::from_be_bytes([cs[6], cs[7]]) & 0x0800, 0x0800);
    // Coarser steps in precinct 0 (top left 32 x 32 of the full resolution):
    // larger error there, unchanged elsewhere in component 0.
    let err = |a: &Image, x0: usize, y0: usize| -> f64 {
        let mut s = 0.0;
        for y in y0..y0 + 32 {
            for x in x0..x0 + 32 {
                s += f64::from(a.components[0].data.as_i32().unwrap()[y * 64 + x] - img.components[0].data.as_i32().unwrap()[y * 64 + x]).powi(2);
            }
        }
        s
    };
    assert!(err(&out, 0, 0) > 2.0 * err(&plain, 0, 0) + 1.0, "{} {}", err(&out, 0, 0), err(&plain, 0, 0));
    assert!(peak(&img, &out) <= 40);
    assert!(enc().part2(Some(Part2::new().precinct_quantization(1, 0, 2.0))).encode(&img).is_err());
    assert!(enc().irreversible(true).part2(Some(Part2::new().precinct_quantization(9, 0, 2.0))).encode(&img).is_err());
}

#[test]
fn part2_component_transform_replaces_rgb_transform() {
    let img = make_image(16, 16, 2);
    let p2 = Part2::new().component_transform(Ct::ReversibleDependency(vec![1, 1]));
    let encoder = enc().part2(Some(p2));
    let plain = encoder.encode(&img).unwrap();
    assert_eq!(encoder.mct(true).encode(&img).unwrap(), plain);
}

#[test]
fn visual_masking_uses_signalled_exponents() {
    let mut img = make_image(64, 48, 1);
    for sample in img.components[0].data.as_i32_mut().unwrap() {
        *sample = 120 + *sample % 16;
    }
    let encode = |a, b| {
        let p2 = Part2::new().visual_masking(VisualMasking::new(a, b));
        enc().irreversible(true).part2(Some(p2)).encode(&img).unwrap()
    };
    let max = 255.0 / 128.0;
    assert!(encode(1.999, 1.999) == encode(max, max));
}

#[test]
fn precinct_quantization_last_setting_wins_in_each_scope() {
    let img = make_image(32, 32, 2);
    let encode = |opts| enc().irreversible(true).part2(Some(opts)).encode(&img).unwrap();
    let defaults = Part2::new().precinct_quantization(2, 0, 8.0);
    let replaced = defaults.clone().precinct_quantization(2, 0, 2.0);
    assert!(encode(replaced) == encode(Part2::new().precinct_quantization(2, 0, 2.0)));

    let specific = defaults.clone().component_precinct_quantization(1, 2, 0, 4.0);
    let replaced = specific.component_precinct_quantization(1, 2, 0, 2.0);
    let expected = defaults.component_precinct_quantization(1, 2, 0, 2.0);
    assert!(encode(replaced) == encode(expected));
}

#[test]
fn precinct_quantization_rejects_missing_component() {
    let img = make_image(32, 32, 2);
    let opts = Part2::new().component_precinct_quantization(2, 2, 0, 2.0);
    assert!(enc().irreversible(true).part2(Some(opts)).encode(&img).is_err());
}

#[test]
fn signed_one_bit_identity_gamma_roundtrips() {
    let c = ImageComponent::new(2, 1, 1, true, vec![-1, 0]).unwrap();
    let img = Image::new(2, 1, ColorSpace::Greyscale, vec![c]).unwrap();
    let gamma = Nonlinearity::Gamma { e: 1.0, s: 1.0, t: 1.0, a: 1.0, b: 0.0 };
    let (_, out) = roundtrip(&img, Encoder::new().part2(Some(Part2::new().nonlinearity(gamma))));
    assert_eq!(img.components, out.components);
}

#[test]
fn nonlinearity_checks_table_and_coded_parameters() {
    let c = ImageComponent::new(2, 1, 1, false, vec![0, 1]).unwrap();
    let img = Image::new(2, 1, ColorSpace::Greyscale, vec![c]).unwrap();
    let gamma = |e, s, a| Nonlinearity::Gamma { e, s, t: 0.5, a, b: 0.0 };
    for nl in [
        // Only the two endpoints are sampled at one bit.
        Nonlinearity::Lookup { dmin: 0.0, dmax: 1.0, bits: 8, values: vec![0, 255, 0, 255] },
        Nonlinearity::Lookup { dmin: 0.0, dmax: 1e-12, bits: 8, values: vec![0, 255] },
        gamma(1e-10, 1.0, 1.0),
        gamma(1.0, 1e-10, 1.0),
        gamma(1.0, 1.0, 1e-10),
    ] {
        for p2 in [Part2::new().nonlinearity(nl.clone()), Part2::new().component_nonlinearity(0, nl.clone())] {
            let result = Encoder::new().part2(Some(p2)).encode(&img);
            assert!(matches!(result, Err(openjp2::Error::InvalidParameter(_))), "{nl:?}");
        }
    }
}
