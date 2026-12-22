//! Encoder builder API: every setter driven by fuzz bytes (resolutions,
//! quality_layers, code_block_size, progression, tile_size, irreversible,
//! mct, threads, format incl. JP2 with ICC profile and channel types),
//! sub-sampled components and image origins. Then decode and check:
//!   * any successful reversible encode with a lossless (0) layer must
//!     round-trip exactly (samples, geometry, origin; JP2: ICC, channel types);
//!   * inspect of the output agrees with the request and the decoded image;
//!   * encoded bytes do not depend on the thread count;
//!   * (reversible) region/reduce decodes equal the crop of the full decode,
//!     component selection equals the full decode's component (no MCT),
//!     decode_to_u8 equals the documented packing of decode().
use arbitrary::Unstructured;
use openjp2::{ChannelType, ColorSpace, Decoder, Encoder, Format, Image, ImageComponent, Samples, OutputFormat, Progression};
use std::num::NonZeroUsize;

#[path = "check.rs"]
mod check;

#[derive(Debug)]
pub struct Case {
    pub image: Image,
    pub encoder: Encoder,
    pub format: Format,
    pub reversible: bool,
    pub lossless: bool,
    pub mct: bool,
    pub threads: usize,
    pub resolutions: Option<u32>,
    pub layers: usize,
    pub tile: Option<(u32, u32)>,
    pub checks: u8,
}

fn gen(u: &mut Unstructured) -> arbitrary::Result<Case> {
    let wild = u.ratio(1, 8)?; // occasionally allow out-of-spec parameters
    let width: u32 = u.int_in_range(1..=48)?;
    let height: u32 = u.int_in_range(1..=48)?;
    let big_origin = wild && u.ratio(1, 4)?;
    let x0: u32 = if big_origin { u.int_in_range(0..=i32::MAX as u32)? } else if u.ratio(1, 4)? { u.int_in_range(0..=70)? } else { 0 };
    let y0: u32 = if big_origin { u.int_in_range(0..=i32::MAX as u32)? } else if u.ratio(1, 4)? { u.int_in_range(0..=70)? } else { 0 };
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
    let same_sub = u.ratio(1, 2)?;
    let mut comps = Vec::new();
    for ci in 0..ncomp {
        let (dx, dy) = if (!same_sub || ci > 0) && u.ratio(1, 4)? {
            if wild { (u.int_in_range(0..=300)?, u.int_in_range(0..=300)?) } else { (u.int_in_range(1..=4)?, u.int_in_range(1..=4)?) }
        } else {
            (1u32, 1u32)
        };
        let (dxs, dys) = (dx.max(1), dy.max(1));
        let (x1, y1) = (x0.saturating_add(width), y0.saturating_add(height));
        let (mut cw, mut ch) = (x1.div_ceil(dxs) - x0.div_ceil(dxs), y1.div_ceil(dys) - y0.div_ceil(dys));
        if wild && u.ratio(1, 4)? {
            cw = u.int_in_range(0..=64)?;
            ch = u.int_in_range(0..=64)?;
        }
        let (prec, signed) = if same_prec {
            (prec0, sgnd0)
        } else if wild {
            (u.int_in_range(0..=40)?, u.arbitrary()?)
        } else {
            (u.int_in_range(1..=16)?, u.arbitrary()?)
        };
        let p = prec.clamp(1, 38) as u32;
        let (lo, hi): (i64, i64) = if signed { (-(1i64 << (p - 1)), (1i64 << (p - 1)) - 1) } else { (0, (1i64 << p) - 1) };
        let out_of_range = wild && u.ratio(1, 4)?;
        let n = cw as usize * ch as usize;
        let mut data = Vec::with_capacity(n);
        let pattern: u8 = u.arbitrary()?;
        let mut s = u.arbitrary::<u32>()? | 1;
        for i in 0..n {
            let v: i64 = if out_of_range {
                if p > 31 { u.arbitrary::<i64>().unwrap_or(i as i64) } else { u.arbitrary::<i32>().unwrap_or(i as i32) as i64 }
            } else {
                match pattern % 5 {
                    0 => lo + (i as i64 % (hi - lo + 1)),
                    1 => if i % 2 == 0 { lo } else { hi },
                    2 => {
                        s ^= s << 13;
                        s ^= s >> 17;
                        s ^= s << 5;
                        lo + (s as i64).rem_euclid(hi - lo + 1)
                    }
                    3 => if (i / cw.max(1) as usize + i % cw.max(1) as usize) % 7 == 0 { hi } else { lo },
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
        let ct = match u.int_in_range(0..=15u8)? {
            0 | 1 => ChannelType::Opacity,
            2 => ChannelType::PremultipliedOpacity,
            3 => ChannelType::Unspecified,
            _ => ChannelType::Color,
        };
        comps.push(comp.with_subsampling(dx, dy).with_channel_type(ct));
    }
    let Ok(image) = Image::new(width, height, color_space, comps) else {
        return Err(arbitrary::Error::IncorrectFormat);
    };
    let mut image = image.with_origin(x0, y0);
    if u.ratio(1, 4)? {
        let len = if wild && u.ratio(1, 4)? { 0 } else { u.int_in_range(1..=300)? };
        let mut icc: Vec<u8> = (0..len).map(|i| (i * 31 % 251) as u8).collect();
        if len >= 4 {
            icc[..4].copy_from_slice(&(len as u32).to_be_bytes());
        }
        image = image.with_icc_profile(icc);
    }

    let format = *u.choose(&[Format::J2k, Format::J2k, Format::Jp2, Format::Jp2, Format::Auto])?;
    let threads = *u.choose(&[0usize, 0, 1, 3])?;
    let irreversible = u.ratio(1, 3)?;
    let mct = u.arbitrary()?;
    let nrates = if wild { u.int_in_range(0..=6)? } else { u.int_in_range(0..=3)? };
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
    let mut encoder = Encoder::new().format(format).threads(threads).irreversible(irreversible).mct(mct);
    if !(rates.len() == 1 && rates[0] == 0.0 && u.arbitrary()?) {
        encoder = encoder.quality_layers(&rates);
    }
    let mut resolutions = None;
    if u.arbitrary()? {
        let n = if wild { u.int_in_range(0..=40)? } else { u.int_in_range(1..=7)? };
        encoder = encoder.resolutions(n);
        resolutions = Some(n);
    }
    if u.ratio(1, 3)? {
        let (cw, ch) = if wild {
            (u.int_in_range(0..=2048)?, u.int_in_range(0..=2048)?)
        } else {
            (1u32 << u.int_in_range(2..=10)?, 1u32 << u.int_in_range(2..=10)?)
        };
        encoder = encoder.code_block_size(cw, ch);
    }
    if u.arbitrary()? {
        let p = *u.choose(&[Progression::Lrcp, Progression::Rlcp, Progression::Rpcl, Progression::Pcrl, Progression::Cprl])?;
        encoder = encoder.progression(p);
    }
    let mut tile = None;
    if u.ratio(1, 3)? {
        let t = if wild {
            (u.arbitrary()?, u.arbitrary()?)
        } else {
            (u.int_in_range(1..=48)?, u.int_in_range(1..=48)?)
        };
        encoder = encoder.tile_size(t.0, t.1);
        tile = Some(t);
    }
    let lossless = !irreversible && (rates.is_empty() || rates.contains(&0.0));
    let checks = u.arbitrary()?;
    Ok(Case {
        image,
        encoder,
        format,
        reversible: !irreversible,
        lossless,
        mct,
        threads,
        resolutions,
        layers: rates.len().max(1),
        tile,
        checks,
    })
}

pub fn run(bytes: &[u8]) {
    let mut u = Unstructured::new(bytes);
    let Ok(case) = gen(&mut u) else { return };
    // Bound the work: tiny tiles on a big image means thousands of tiles.
    if let Some((tw, th)) = case.tile {
        let n = (case.image.width as u64).div_ceil(tw.max(1) as u64) * (case.image.height as u64).div_ceil(th.max(1) as u64);
        if n > 256 {
            return;
        }
    }
    let Ok(encoded) = case.encoder.encode(&case.image) else {
        return;
    };
    assert_ne!(case.format, Format::Auto, "Format::Auto encode succeeded");
    let img = &case.image;

    // Thread-count independence of the encoded bytes.
    if case.checks & 1 != 0 {
        let other = if case.threads == 0 { 3 } else { 0 };
        let again = case.encoder.clone().threads(other).encode(img).expect("encode failed with another thread count");
        assert!(again == encoded, "encoded bytes depend on the thread count");
    }

    assert_eq!(Format::detect(&encoded), Some(case.format), "Format::detect of encoder output");
    let info = Decoder::new()
        .inspect(&encoded)
        .unwrap_or_else(|e| panic!("inspect of freshly encoded stream failed: {e:?}"));
    check::info_consistent(&info);
    assert_eq!((info.width, info.height, info.x0, info.y0), (img.width, img.height, img.x0, img.y0), "inspect geometry vs input");
    assert_eq!(info.components.len(), img.components.len(), "inspect ncomp vs input");
    for (i, (a, b)) in img.components.iter().zip(&info.components).enumerate() {
        assert_eq!((a.width, a.height, a.dx, a.dy, a.precision, a.signed), (b.width, b.height, b.dx, b.dy, b.precision, b.signed), "inspect comp {i} vs input");
    }
    if let Some(n) = case.resolutions {
        assert_eq!(info.num_resolutions, n, "inspect num_resolutions vs resolutions()");
    }
    assert_eq!(info.num_layers as usize, case.layers, "inspect num_layers vs quality_layers()");
    if let Some((tw, th)) = case.tile {
        assert_eq!((info.tiles.width, info.tiles.height), (tw, th), "inspect tile size vs tile_size()");
    }
    let jp2 = case.format == Format::Jp2;
    if jp2 {
        assert_eq!(info.icc_profile, img.icc_profile, "inspect ICC vs input");
    } else {
        assert!(info.icc_profile.is_none(), "raw codestream reports an ICC profile");
    }

    let dec = match Decoder::new().threads(case.threads).decode(&encoded) {
        Ok(d) => d,
        Err(e) => panic!("decode of freshly encoded stream failed: {e:?}"),
    };
    let full_area = (img.x0, img.y0, img.x0 + img.width, img.y0 + img.height);
    check::image_geometry(&dec, full_area, 0);
    assert_eq!(dec.components.len(), img.components.len(), "decoded ncomp");
    for (i, (a, b)) in img.components.iter().zip(&dec.components).enumerate() {
        assert_eq!((a.width, a.height, a.dx, a.dy), (b.width, b.height, b.dx, b.dy), "comp {i} geometry");
        assert_eq!((a.precision, a.signed), (b.precision, b.signed), "comp {i} precision/signedness");
        if jp2 {
            let want = if a.channel_type.is_alpha() { a.channel_type } else { ChannelType::Color };
            let got = if b.channel_type == ChannelType::Unspecified { ChannelType::Color } else { b.channel_type };
            assert_eq!(got, want, "comp {i} channel type round trip");
        }
        if case.lossless && a.data != b.data {
            panic!("lossless mismatch in component {i}");
        }
    }
    if jp2 {
        assert_eq!(dec.icc_profile, img.icc_profile, "ICC round trip");
    }

    if case.reversible {
        reversible_checks(&case, &encoded, &info, &dec, u.take_rest());
    }
    // Documented (as in OpenJPEG): the NOMINAL tile size (or the image size
    // when untiled) must be at least 2^(n-1) for resolutions(n); tiles clipped
    // by the image edge may be smaller. Checked last so it masks nothing.
    if let Some(n) = case.resolutions {
        let (tw, th) = case.tile.unwrap_or((img.width, img.height));
        let min = tw.min(th) as u64;
        assert!(min >= 1u64 << (n - 1), "resolutions({n}) accepted for image {}x{} tile {:?}", img.width, img.height, case.tile);
    }
}

fn reversible_checks(case: &Case, encoded: &[u8], info: &openjp2::ImageInfo, dec: &Image, rest: &[u8]) {
    let img = &case.image;
    let encoded = encoded.to_vec();
    let full_area = (img.x0, img.y0, img.x0 + img.width, img.y0 + img.height);
    let mut v = Unstructured::new(rest);
    let pick = |v: &mut Unstructured, n: u32| -> u32 { v.int_in_range(0..=n.saturating_sub(1)).unwrap_or(0) };
    let r = pick(&mut v, info.num_resolutions.min(4));
    let full_r = if r == 0 {
        dec.clone()
    } else {
        let empty = img.components.iter().any(|c| {
            check::comp_extent(full_area.0, full_area.2, c.dx, r) == 0
                || check::comp_extent(full_area.1, full_area.3, c.dy, r) == 0
        });
        match Decoder::new().reduce(r).decode(&encoded) {
            Ok(d) => {
                assert!(!empty, "reduce {r} accepted although a component is empty at that level");
                d
            }
            // Documented: a request leaving some component without samples is
            // rejected up front with InvalidParameter.
            Err(openjp2::Error::InvalidParameter(_)) if empty => return,
            Err(e) => panic!("reduce decode of fresh stream failed (reduce {r}): {e:?}"),
        }
    };
    if r != 0 {
        check::image_geometry(&full_r, full_area, r);
    }
    // Region (+ reduce) must equal the crop of the full (reduced) decode.
    if case.checks & 2 != 0 {
        let x = img.x0 + pick(&mut v, img.width);
        let y = img.y0 + pick(&mut v, img.height);
        let rw = 1 + pick(&mut v, img.x0 + img.width - x);
        let rh = 1 + pick(&mut v, img.y0 + img.height - y);
        let area = (x, y, x + rw, y + rh);
        // A region inside the image can still be empty for a sub-sampled
        // (or reduced) component; reported separately from other failures.
        let empty_comp = img.components.iter().any(|c| {
            check::comp_extent(area.0, area.2, c.dx, r) == 0 || check::comp_extent(area.1, area.3, c.dy, r) == 0
        });
        let reg = match Decoder::new().threads(case.threads).reduce(r).region(x, y, rw, rh).decode(&encoded) {
            Ok(reg) => reg,
            // Documented: rejected up front with InvalidParameter.
            Err(openjp2::Error::InvalidParameter(_)) if empty_comp => return,
            Err(e) if empty_comp => {
                panic!("region with an empty component gave the wrong error: region ({x},{y}) {rw}x{rh} reduce {r}: {e:?}")
            }
            Err(e) => panic!("region decode of fresh stream failed: region ({x},{y}) {rw}x{rh} reduce {r}: {e:?}"),
        };
        check::image_geometry(&reg, area, r);
        check::region_matches_crop(&full_r, &reg, area, (img.x0, img.y0), r);
    }
    // Component selection (without MCT the samples are the plain components).
    if case.checks & 4 != 0 && !case.mct {
        let n = img.components.len() as u16;
        let k = pick(&mut v, n as u32) as u16;
        let sel = if n > 1 && v.arbitrary::<bool>().unwrap_or(false) { vec![k, (k + 1) % n] } else { vec![k] };
        let part = Decoder::new()
            .reduce(r)
            .components(&sel)
            .decode(&encoded)
            .unwrap_or_else(|e| panic!("component-selection decode failed: {e:?}"));
        assert_eq!(part.components.len(), sel.len(), "selected component count");
        for (i, &k) in sel.iter().enumerate() {
            let (a, b) = (&full_r.components[k as usize], &part.components[i]);
            assert_eq!((a.width, a.height), (b.width, b.height), "selected comp {k} size");
            if a.data != b.data {
                panic!("selected comp {k} differs from full decode");
            }
        }
    }
    // Packed output vs documented packing of the planes.
    if case.checks & 8 != 0 {
        let c = v.arbitrary::<u8>().unwrap_or(0);
        let out = match c % 3 {
            0 => OutputFormat::Gray8 { channel: (c as usize >> 2) % (img.components.len() + 1) },
            1 => OutputFormat::Interleaved8 { channels: NonZeroUsize::new((c as usize >> 2) % 4 + 1).unwrap() },
            _ => OutputFormat::Rgba8 {
                alpha: if c & 4 != 0 { openjp2::AlphaMode::Opaque } else { openjp2::AlphaMode::FromComponent((c as usize >> 3) % 5) },
            },
        };
        let want = check::ref_pack(&full_r, &out);
        let got = Decoder::new().reduce(r).decode_to_u8(&encoded, out);
        match (got, want) {
            (Ok(p), Some(w)) => assert!(p.pixels == w, "decode_to_u8 differs from packed planes"),
            (Ok(_), None) => panic!("decode_to_u8 accepted {out:?} that the planes cannot satisfy"),
            (Err(e), Some(_)) => panic!("decode_to_u8 rejected {out:?} ({e:?}) although planes support it"),
            (Err(_), None) => {}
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
                .map(|k| format!("{}x{} d{}x{} prec{} sgnd{} {:?} data[..4]={:?}", k.width, k.height, k.dx, k.dy, k.precision, k.signed, k.channel_type, k.data.iter().take(4).collect::<Vec<i64>>()))
                .collect();
            format!(
                "image {}x{} @({},{}) {:?} icc={:?}\n  comps: {:#?}\n  opts: {:?}\n  lossless: {} checks: {:#x}",
                c.image.width,
                c.image.height,
                c.image.x0,
                c.image.y0,
                c.image.color_space,
                c.image.icc_profile.as_ref().map(|i| i.len()),
                comps,
                c.encoder,
                c.lossless,
                c.checks
            )
        }
        Err(e) => format!("gen error {e:?}"),
    }
}
