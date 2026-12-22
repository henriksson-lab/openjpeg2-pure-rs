//! Encode an arbitrary small image with arbitrary Encoder settings, then decode
//! the result. For the "plain lossless" subset (reversible, single rate 0,
//! no subsampling, origin 0, in-range samples) the round-trip must be exact.
use arbitrary::Unstructured;
use openjp2::{ColorSpace, Encoder, Format, Image, ImageComponent, Samples};

#[derive(Debug)]
struct Case {
    image: Image,
    encoder: Encoder,
    format: Format,
    plain_lossless: bool,
}

fn gen(u: &mut Unstructured) -> arbitrary::Result<Case> {
    let wild = u.ratio(1, 8)?; // occasionally allow out-of-spec parameters
    let width: u32 = u.int_in_range(1..=48)?;
    let height: u32 = u.int_in_range(1..=48)?;
    let x0: u32 = if u.ratio(1, 4)? { u.int_in_range(0..=40)? } else { 0 };
    let y0: u32 = if u.ratio(1, 4)? { u.int_in_range(0..=40)? } else { 0 };
    let ncomp: usize = if wild { u.int_in_range(1..=8)? } else { u.int_in_range(1..=4)? };
    let color_space = *u.choose(&[
        ColorSpace::Srgb,
        ColorSpace::Greyscale,
        ColorSpace::Sycc,
        ColorSpace::Eycc,
        ColorSpace::Cmyk,
        ColorSpace::Unknown,
    ])?;
    let same_prec = u.arbitrary::<bool>()?;
    let prec0: u8 = if wild { u.int_in_range(0..=40)? } else { u.int_in_range(1..=16)? };
    let sgnd0: bool = u.arbitrary()?;
    let mut comps = Vec::new();
    let mut plain = x0 == 0 && y0 == 0;
    for _ in 0..ncomp {
        let (dx, dy) = if u.ratio(1, 4)? {
            (u.int_in_range(1..=4)?, u.int_in_range(1..=4)?)
        } else {
            (1u32, 1u32)
        };
        if dx != 1 || dy != 1 {
            plain = false;
        }
        let (mut cw, mut ch) = ((x0 + width).div_ceil(dx) - x0.div_ceil(dx), (y0 + height).div_ceil(dy) - y0.div_ceil(dy));
        if wild && u.ratio(1, 4)? {
            cw = u.int_in_range(0..=64)?;
            ch = u.int_in_range(0..=64)?;
            plain = false;
        }
        let (prec, signed) = if same_prec {
            (prec0, sgnd0)
        } else if wild {
            (u.int_in_range(0..=40)?, u.arbitrary()?)
        } else {
            (u.int_in_range(1..=16)?, u.arbitrary()?)
        };
        if !(1..=16).contains(&prec) {
            plain = false;
        }
        let p = prec.clamp(1, 38) as u32;
        let (lo, hi): (i64, i64) = if signed {
            (-(1i64 << (p - 1)), (1i64 << (p - 1)) - 1)
        } else {
            (0, (1i64 << p) - 1)
        };
        let out_of_range = wild && u.ratio(1, 4)?;
        if out_of_range {
            plain = false;
        }
        let n = cw as usize * ch as usize;
        let mut data = Vec::with_capacity(n);
        let pattern: u8 = u.arbitrary()?;
        let seed: u32 = u.arbitrary()?;
        let mut s = seed | 1;
        for i in 0..n {
            let v: i64 = if out_of_range {
                if p > 31 { u.arbitrary::<i64>().unwrap_or(i as i64) } else { u.arbitrary::<i32>().unwrap_or(i as i32) as i64 }
            } else {
                match pattern % 4 {
                    0 => lo + (i as i64 % (hi - lo + 1)),
                    1 => if i % 2 == 0 { lo } else { hi },
                    2 => {
                        s ^= s << 13;
                        s ^= s >> 17;
                        s ^= s << 5;
                        lo + (s as i64).rem_euclid(hi - lo + 1)
                    }
                    _ => match u.arbitrary::<u8>() {
                        Ok(b) => lo + (b as i64 * (hi - lo) / 255),
                        Err(_) => lo,
                    },
                }
            };
            data.push(v);
        }
        let Ok(comp) = ImageComponent::from_samples(
            cw,
            ch,
            prec,
            signed,
            // 32- to 38-bit samples need i64 storage; others use i32.
            if p > 31 { Samples::I64(data) } else { Samples::I32(data.into_iter().map(|v| v as i32).collect()) },
        ) else {
            return Err(arbitrary::Error::IncorrectFormat);
        };
        comps.push(comp.with_subsampling(dx, dy));
    }
    let Ok(image) = Image::new(width, height, color_space, comps) else {
        return Err(arbitrary::Error::IncorrectFormat);
    };
    let image = image.with_origin(x0, y0);

    let format = *u.choose(&[Format::J2k, Format::J2k, Format::Jp2, Format::Auto])?;
    let threads = if u.ratio(1, 4)? { 4 } else { 0 };
    let irreversible = u.ratio(1, 3)?;
    let use_mct = u.arbitrary()?;
    let nrates = if wild { u.int_in_range(0..=6)? } else { u.int_in_range(1..=3)? };
    let mut rates = Vec::new();
    for _ in 0..nrates {
        let r = if wild && u.ratio(1, 3)? {
            f32::from_bits(u.arbitrary()?)
        } else if u.ratio(1, 3)? {
            0.0
        } else {
            u.int_in_range(1u8..=200)? as f32
        };
        rates.push(r);
    }
    if irreversible || rates.len() != 1 || rates[0] != 0.0 {
        plain = false;
    }
    let num_resolutions = if u.arbitrary()? {
        Some(if wild { u.int_in_range(-2..=40)? } else { u.int_in_range(1..=8)? })
    } else {
        None
    };
    let mut encoder = Encoder::new()
        .format(format)
        .threads(threads)
        .irreversible(irreversible)
        .mct(use_mct)
        .quality_layers(&rates);
    if let Some(n) = num_resolutions {
        // Negative values wrap to huge counts, which must be rejected too.
        encoder = encoder.resolutions(n as u32);
    }
    Ok(Case { image, encoder, format, plain_lossless: plain && format != Format::Auto })
}

pub fn run(bytes: &[u8]) {
    let mut u = Unstructured::new(bytes);
    let Ok(case) = gen(&mut u) else { return };
    let Ok(encoded) = case.encoder.encode(&case.image) else {
        return;
    };
    let dec = openjp2::Decoder::new().format(case.format).decode(&encoded);
    if !case.plain_lossless {
        return;
    }
    let decoded = match dec {
        Ok(d) => d,
        Err(e) => panic!("decode of freshly encoded lossless stream failed: {e:?}"),
    };
    assert_eq!(decoded.width, case.image.width, "width");
    assert_eq!(decoded.height, case.image.height, "height");
    assert_eq!(decoded.components.len(), case.image.components.len(), "ncomp");
    for (i, (a, b)) in case.image.components.iter().zip(&decoded.components).enumerate() {
        assert_eq!((a.width, a.height), (b.width, b.height), "comp {i} dims");
        assert_eq!(a.precision, b.precision, "comp {i} precision");
        assert_eq!(a.signed, b.signed, "comp {i} signedness");
        if a.data != b.data {
            panic!("lossless mismatch in component {i}");
        }
    }
}

/// Human-readable description of the case an input generates (for triage).
#[allow(dead_code)]
pub fn describe(bytes: &[u8]) -> String {
    match gen(&mut Unstructured::new(bytes)) {
        Ok(c) => {
            let comps: Vec<String> = c
                .image
                .components
                .iter()
                .map(|k| format!("{}x{} d{}x{} prec{} sgnd{} data[..4]={:?}", k.width, k.height, k.dx, k.dy, k.precision, k.signed, k.data.iter().take(4).collect::<Vec<i64>>()))
                .collect();
            format!(
                "image {}x{} @({},{}) {:?}\n  comps: {:#?}\n  opts: {:?}\n  plain_lossless: {}",
                c.image.width, c.image.height, c.image.x0, c.image.y0, c.image.color_space, comps, c.encoder, c.plain_lossless
            )
        }
        Err(e) => format!("gen error {e:?}"),
    }
}
