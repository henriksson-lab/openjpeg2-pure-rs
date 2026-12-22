//! JPEG 2000 Part 2 (ITU-T T.801) component, sample and quantization
//! options of the encoder (DCO, NLT, MCT / MCC / MCO / CBD, deadzone and
//! trellis coded quantization), round-tripped through the decoder.

use openjp2::{
    ColorSpace, ComponentTransform as Ct, Decoder, Encoder, Format, Image, ImageComponent, Nonlinearity, Part2,
    Quantization, WaveletKernel,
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
        for (p, q) in x.data.iter().zip(&y.data) {
            pk = pk.max((p - q).abs());
        }
    }
    pk
}

fn mse(a: &Image, b: &Image) -> f64 {
    let mut s = 0.0;
    let mut n = 0.0;
    for (x, y) in a.components.iter().zip(&b.components) {
        for (p, q) in x.data.iter().zip(&y.data) {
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
