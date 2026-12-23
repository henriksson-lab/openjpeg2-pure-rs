//! Components of up to 38 bits (ITU-T T.800 Table A.11) and coefficients
//! beyond 31 bits: lossless round trips through the wide pipeline.

use openjp2::{ColorSpace, Decoder, Encoder, Image, ImageComponent, Samples};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 11
    }
}

/// Samples spanning the whole `prec`-bit range (extremes included), with
/// smooth and noisy regions.
fn samples(rng: &mut Rng, w: u32, h: u32, prec: u8, signed: bool, span_bits: u8, extremes: bool) -> Vec<i64> {
    let lo = if signed { -(1i64 << (prec - 1)) } else { 0 };
    let hi = lo + (1i64 << prec) - 1;
    // At 38 bits the (DC-shifted) minimum has magnitude 2^37, one bit-plane
    // beyond the largest Mb a stream can signal (G + εb - 1 <= 7 + 31 - 1,
    // T.800 Table A.30): it cannot be coded.
    let lo = if prec == 38 { lo + 1 } else { lo };
    let mid = lo + (1i64 << (prec - 1));
    let span = 1i64 << span_bits.min(prec);
    (0..w * h)
        .map(|i| {
            let (x, y) = (i64::from(i % w), i64::from(i / w));
            let v = match i % 17 {
                0 if extremes => lo,
                1 if extremes => hi,
                _ => mid + ((x * 7919 + y * 104729) % span) - span / 2 + (rng.next() as i64 % 64),
            };
            v.clamp(lo, hi)
        })
        .collect()
}

fn comp(w: u32, h: u32, prec: u8, signed: bool, data: Vec<i64>) -> ImageComponent {
    let data = if prec > 31 {
        Samples::I64(data)
    } else {
        Samples::I32(data.into_iter().map(|v| v as i32).collect())
    };
    ImageComponent::from_samples(w, h, prec, signed, data).unwrap()
}

fn assert_same(a: &Image, b: &Image, what: &str) {
    assert_eq!(a.components.len(), b.components.len(), "{what}");
    for (k, (ca, cb)) in a.components.iter().zip(&b.components).enumerate() {
        assert_eq!((ca.width, ca.height, ca.precision, ca.signed), (cb.width, cb.height, cb.precision, cb.signed), "{what} comp {k}");
        if ca.data != cb.data {
            let first = ca.data.iter().zip(&cb.data).position(|(x, y)| x != y);
            panic!("{what} comp {k}: samples differ (first at {first:?})");
        }
        assert_eq!(matches!(cb.data, Samples::I64(_)), cb.precision > 31, "{what}: storage");
    }
}

/// Widest precision whose full range (extremes included) codes losslessly
/// through a 5-3 decomposition: high-pass coefficients gain up to two bits.
const EXTREMES_MAX_PREC: u8 = 37;

/// Every precision 1..=38, signed and unsigned, reversible: exact.
#[test]
fn lossless_every_precision() {
    let mut rng = Rng(7);
    for prec in 1u8..=38 {
        for signed in [false, true] {
            // Full-range data needs Mb = G + 30 <= 37 bit-planes (T.800
            // Table A.30): the widest precisions code losslessly without a
            // wavelet transform, with narrower spans of values beyond.
            for (numres, span) in [(1, 38), (3, 33), (6, 32)] {
                let (w, h) = (45, 37);
                let img = Image::new(w, h, ColorSpace::Greyscale, vec![comp(w, h, prec, signed, samples(&mut rng, w, h, prec, signed, span, numres == 1 || prec <= EXTREMES_MAX_PREC))]).unwrap();
                let enc = Encoder::new().resolutions(numres);
                let what = format!("prec {prec} signed {signed} numres {numres}");
                let bytes = match enc.encode(&img) {
                    Ok(b) => b,
                    Err(e) => panic!("{what}: {e}"),
                };
                let out = Decoder::new().decode(&bytes).unwrap_or_else(|e| panic!("{what}: {e}"));
                assert_same(&img, &out, &what);
            }
        }
    }
}

/// `OPJ_WIDE_OUT=dir cargo test --release --test wide_precision -- --ignored`:
/// writes `p<prec><s|u>_<case>.j2k` streams (25- to 31-bit samples, wide
/// encoder) with the expected samples as little-endian `i64` in a `.raw`
/// file next to each, for decoding by another decoder (the OpenJPEG C
/// decoder handles these precisions: `opj_decompress -i x.j2k -o x.pgx`).
#[test]
#[ignore]
fn write_oracle_streams() {
    let Ok(dir) = std::env::var("OPJ_WIDE_OUT") else {
        return;
    };
    let mut rng = Rng(11);
    for prec in 25u8..=31 {
        for signed in [false, true] {
            for (case, enc, span) in [
                ("r1", Encoder::new().resolutions(1), 31),
                ("r4", Encoder::new().resolutions(4), 29),
                ("t", Encoder::new().resolutions(3).tile_size(32, 32), 28),
                ("i", Encoder::new().resolutions(5).irreversible(true), 31),
            ] {
                let (w, h) = (61, 47);
                let data = samples(&mut rng, w, h, prec, signed, span, prec <= 29);
                let img = Image::new(w, h, ColorSpace::Greyscale, vec![comp(w, h, prec, signed, data.clone())]).unwrap();
                let bytes = enc.encode(&img).unwrap();
                let name = format!("{dir}/p{prec}{}_{case}", if signed { 's' } else { 'u' });
                std::fs::write(format!("{name}.j2k"), &bytes).unwrap();
                // The expected samples: the input for reversible coding, our
                // decode for irreversible.
                let expect: Vec<i64> = if case == "i" {
                    Decoder::new().decode(&bytes).unwrap().components[0].data.iter().collect()
                } else {
                    data
                };
                let raw: Vec<u8> = expect.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(format!("{name}.raw"), raw).unwrap();
            }
        }
    }
}

fn rgb(rng: &mut Rng, w: u32, h: u32, prec: u8, signed: bool, sub: bool) -> Image {
    let comps = (0..3)
        .map(|c| {
            let (dx, dy) = if sub && c > 0 { (2, 2) } else { (1, 1) };
            let (cw, ch) = (w.div_ceil(dx), h.div_ceil(dy));
            comp(cw, ch, prec, signed, samples(rng, cw, ch, prec, signed, prec.min(30), false))
                .with_subsampling(dx, dy)
        })
        .collect();
    Image::new(w, h, ColorSpace::Srgb, comps).unwrap()
}

/// Wide components through tiles, sub-sampling, the RCT, several layers,
/// and threaded, region, reduced and component-subset decoding.
#[test]
fn wide_tiles_mct_and_decoder_options() {
    let mut rng = Rng(3);
    for prec in [26u8, 32, 35] {
        for signed in [false, true] {
            let (w, h) = (75, 53);
            let img = rgb(&mut rng, w, h, prec, signed, false);
            for enc in [
                Encoder::new().mct(true),
                Encoder::new().mct(true).tile_size(32, 24).resolutions(3),
                Encoder::new().code_block_size(16, 16).quality_layers(&[0.0]),
            ] {
                let bytes = enc.encode(&img).unwrap();
                let full = Decoder::new().decode(&bytes).unwrap();
                assert_same(&img, &full, &format!("prec {prec} {enc:?}"));
                let threaded = Decoder::new().threads(4).decode(&bytes).unwrap();
                assert_same(&full, &threaded, "threads");
                // Region: the matching window of the full decode.
                let (x0, y0, x1, y1) = (9u32, 13u32, 50u32, 41u32);
                let reg = Decoder::new().region(x0, y0, x1 - x0, y1 - y0).decode(&bytes).unwrap();
                for (cf, cr) in full.components.iter().zip(&reg.components) {
                    assert_eq!((cr.width, cr.height), (x1 - x0, y1 - y0));
                    for y in 0..cr.height {
                        for x in 0..cr.width {
                            let a = cf.data.get(((y + y0) * cf.width + x + x0) as usize);
                            assert_eq!(a, cr.data.get((y * cr.width + x) as usize), "region");
                        }
                    }
                }
                if format!("{enc:?}").contains("mct: false") {
                    // (With the MCT, a single component is not inverse transformed.)
                    let sub = Decoder::new().components(&[1]).decode(&bytes).unwrap();
                    assert_eq!(sub.components[0].data, full.components[1].data);
                }
                let red = Decoder::new().reduce(1).decode(&bytes).unwrap();
                assert_eq!(red.components[0].width, w.div_ceil(2));
                assert!(red.components[0].data.iter().all(|v| {
                    let p = u32::from(prec);
                    if signed { v >= -(1i64 << (p - 1)) && v < (1i64 << (p - 1)) } else { v >= 0 && v < (1i64 << p) }
                }));
            }
            // Sub-sampled chroma (no MCT).
            let img = rgb(&mut rng, w, h, prec, signed, true);
            let bytes = Encoder::new().encode(&img).unwrap();
            assert_same(&img, &Decoder::new().decode(&bytes).unwrap(), "subsampled");
        }
    }
}

/// Irreversible (9-7, ICT) coding of wide components: close to the input.
#[test]
fn wide_irreversible_is_close() {
    let mut rng = Rng(5);
    for prec in [16u8, 17, 18, 19, 20, 21, 22, 23, 24, 25, 30, 33, 38] {
        let img = rgb(&mut rng, 64, 40, prec, false, false);
        let bytes = Encoder::new().irreversible(true).mct(true).encode(&img).unwrap();
        let out = Decoder::new().decode(&bytes).unwrap();
        for (a, b) in img.components.iter().zip(&out.components) {
            let worst = a.data.iter().zip(&b.data).map(|(x, y)| (x - y).abs()).max().unwrap();
            // Step sizes grow with exponents clamped to 31 (T.800 Table A.30).
            let tol = 1i64 << (prec - 12);
            assert!(worst <= tol, "prec {prec}: {worst} > {tol}");
        }
    }
}

/// Bright, smooth content at 21 to 24 bits, irreversible: the 32-bit
/// pipeline's coefficients would overflow (formerly decoded to garbage);
/// such components go through the wide pipeline.
#[test]
fn irreversible_bright_content_near_24_bits() {
    for prec in [19u8, 20, 21, 22, 24] {
        let (w, h) = (64u32, 40u32);
        let max = (1i64 << prec) - 1;
        let data: Vec<i64> = (0..w * h).map(|i| if i % 1000 == 999 { 0 } else { max - i64::from(i % 7) }).collect();
        let img = Image::new(w, h, ColorSpace::Greyscale, vec![comp(w, h, prec, false, data)]).unwrap();
        let out = Decoder::new().decode(&Encoder::new().irreversible(true).encode(&img).unwrap()).unwrap();
        let worst = img.components[0].data.iter().zip(&out.components[0].data).map(|(x, y)| (x - y).abs()).max().unwrap();
        assert!(worst <= 1i64 << (prec - 12), "prec {prec}: {worst}");
    }
}

/// Random configurations: every reversible encode that succeeds decodes
/// to its input (an encode may refuse coefficients beyond Mb).
#[test]
fn random_wide_configurations_round_trip() {
    let mut rng = Rng(99);
    let mut encoded = 0;
    for _ in 0..120 {
        let prec = 20 + (rng.next() % 19) as u8;
        let signed = rng.next() & 1 != 0;
        let (w, h) = (1 + (rng.next() % 70) as u32, 1 + (rng.next() % 50) as u32);
        let ncomp = if rng.next().is_multiple_of(3) { 3 } else { 1 };
        let span = (prec as u64 - (rng.next() % 6)).max(1) as u8;
        let extremes = rng.next().is_multiple_of(4);
        let comps: Vec<_> = (0..ncomp).map(|_| comp(w, h, prec, signed, samples(&mut rng, w, h, prec, signed, span, extremes))).collect();
        let img = Image::new(w, h, ColorSpace::Unknown, comps).unwrap();
        let cb = [4u32, 8, 16, 32, 64][(rng.next() % 5) as usize];
        let mut enc = Encoder::new()
            .resolutions(1 + (rng.next() % 4) as u32)
            .code_block_size(cb, cb)
            .mct(ncomp == 3 && rng.next() & 1 != 0);
        if rng.next().is_multiple_of(3) {
            enc = enc.tile_size(8 + (rng.next() % 40) as u32, 8 + (rng.next() % 40) as u32);
        }
        if rng.next().is_multiple_of(3) {
            enc = enc.quality_layers(&[40.0, 10.0, 0.0]);
        }
        let Ok(bytes) = enc.encode(&img) else { continue };
        encoded += 1;
        let out = Decoder::new().threads(1 + (rng.next() % 3) as usize).decode(&bytes).unwrap();
        assert_same(&img, &out, &format!("{enc:?} prec {prec} {w}x{h}"));
    }
    assert!(encoded > 80, "{encoded}");
}

/// Corrupted wide streams: clean errors or some image, never a panic.
#[test]
fn corrupted_wide_streams_do_not_panic() {
    let mut rng = Rng(1234);
    let img = rgb(&mut rng, 40, 30, 36, false, false);
    let good = Encoder::new().mct(true).resolutions(3).code_block_size(8, 8).encode(&img).unwrap();
    for i in 0..400 {
        let mut b = good.clone();
        match i % 3 {
            0 => {
                let n = 1 + (rng.next() as usize % 4);
                for _ in 0..n {
                    let k = rng.next() as usize % b.len();
                    b[k] ^= 1 << (rng.next() % 8);
                }
            }
            1 => b.truncate(rng.next() as usize % b.len()),
            _ => {
                // Header bytes (SIZ / COD / QCD live in the first ~100).
                let k = rng.next() as usize % 100.min(b.len());
                b[k] = rng.next() as u8;
            }
        }
        let _ = Decoder::new().decode(&b);
        let _ = Decoder::new().region(5, 5, 20, 10).reduce(1).decode(&b);
    }
}

#[test]
fn reversible_coefficients_near_tier1_limit() {
    for prec in [23, 24, 25] {
        let max = (1i64 << prec) - 1;
        let planes = (0..3).map(|c| {
            let samples = (0..256).map(|i| if (i % 16 + i / 16 + c) % 2 == 0 { 0 } else { max }).collect();
            comp(16, 16, prec, false, samples)
        }).collect();
        let rgb = Image::new(16, 16, ColorSpace::Srgb, planes).unwrap();
        let single = Image::new(1, 1, ColorSpace::Greyscale, vec![comp(1, 1, prec, false, vec![0])])
            .unwrap().with_origin(1, 1);
        for (img, encoder) in [
            (&rgb, Encoder::new().mct(true)),
            (&single, Encoder::new().tile_size(8, 8)),
        ] {
            let encoder = encoder.resolutions(2);
            let cs = encoder.encode(img).unwrap();
            assert_same(img, &Decoder::new().decode(&cs).unwrap(), "high-pass extremes");
            let ht = encoder.high_throughput(true).encode(img);
            if prec == 23 {
                assert_same(img, &Decoder::new().decode(&ht.unwrap()).unwrap(), "HT high-pass extremes");
            } else {
                assert!(ht.is_err());
            }
        }
    }
}
