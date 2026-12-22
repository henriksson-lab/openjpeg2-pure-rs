//! HTJ2K (ITU-T T.814 | ISO/IEC 15444-15) encoding: `Encoder::high_throughput`.

use openjp2::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent, Progression};

/// xorshift64
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// A smooth gradient with `noise_bits` of noise, clamped to `prec` bits.
fn component(rng: &mut Rng, w: u32, h: u32, prec: u8, signed: bool, noise_bits: u32) -> ImageComponent {
    let max = (1i64 << prec) - 1;
    let data = (0..w * h)
        .map(|i| {
            let (x, y) = (i64::from(i % w), i64::from(i / w));
            let base = (x * 3 + y * 5) * max / (i64::from(w + h) * 5).max(1);
            let noise = if noise_bits == 0 {
                0
            } else {
                (rng.next() & ((1 << noise_bits) - 1)) as i64 - (1 << noise_bits) / 2
            };
            let v = (base + noise).clamp(0, max);
            (if signed { v - (1i64 << (prec - 1)) } else { v }) as i32
        })
        .collect();
    ImageComponent::new(w, h, prec, signed, data).unwrap()
}

fn image(rng: &mut Rng, w: u32, h: u32, ncomp: usize, prec: u8, signed: bool) -> Image {
    let noise = (u32::from(prec) / 2).max(1);
    let comps = (0..ncomp).map(|_| component(rng, w, h, prec, signed, noise)).collect();
    Image::new(w, h, ColorSpace::Unknown, comps).unwrap()
}

fn psnr(a: &Image, b: &Image) -> f64 {
    let (mut se, mut n) = (0.0f64, 0.0f64);
    for (ca, cb) in a.components.iter().zip(&b.components) {
        for (x, y) in ca.data.iter().zip(&cb.data) {
            se += (f64::from(*x) - f64::from(*y)).powi(2);
            n += 1.0;
        }
    }
    let peak = ((1u64 << a.components[0].precision) - 1) as f64;
    10.0 * (peak * peak / (se / n).max(1e-12)).log10()
}

fn ht() -> Encoder {
    Encoder::new().high_throughput(true)
}

#[test]
fn lossless_round_trips() {
    let mut rng = Rng(0x1234_5678);
    // (width, height, components, precision, signed, code-block, resolutions, tiles)
    type Case = (u32, u32, usize, u8, bool, (u32, u32), u32, Option<(u32, u32)>);
    let cases: &[Case] = &[
        (1, 1, 1, 8, false, (64, 64), 1, None),
        (2, 3, 1, 1, false, (4, 4), 1, None),
        (17, 9, 3, 8, false, (4, 1024), 3, None),
        (33, 65, 1, 12, true, (1024, 4), 4, None),
        (64, 64, 2, 16, false, (32, 128), 5, None),
        (75, 40, 1, 24, false, (64, 64), 6, None),
        (90, 70, 4, 10, true, (16, 16), 3, Some((40, 32))),
        (130, 5, 1, 5, false, (8, 512), 2, None),
    ];
    for &(w, h, nc, prec, signed, (cw, ch), res, tiles) in cases {
        let img = image(&mut rng, w, h, nc, prec, signed);
        let mut enc = ht().code_block_size(cw, ch).resolutions(res);
        if let Some((tw, th)) = tiles {
            enc = enc.tile_size(tw, th);
        }
        let cs = enc.encode(&img).unwrap();
        let dec = Decoder::new().decode(&cs).unwrap();
        assert!(dec == img, "{w}x{h} nc {nc} prec {prec} cb {cw}x{ch} res {res}");
    }
}

#[test]
fn progressions_subsampling_and_threads() {
    let mut rng = Rng(77);
    let c0 = component(&mut rng, 61, 47, 8, false, 4);
    let c1 = component(&mut rng, 31, 24, 8, false, 4).with_subsampling(2, 2);
    let c2 = component(&mut rng, 21, 47, 8, false, 4).with_subsampling(3, 1);
    let img = Image::new(61, 47, ColorSpace::Unknown, vec![c0, c1, c2]).unwrap();
    let mut first = None;
    for prog in [
        Progression::Lrcp,
        Progression::Rlcp,
        Progression::Rpcl,
        Progression::Pcrl,
        Progression::Cprl,
    ] {
        for threads in [0, 3] {
            let cs = ht()
                .progression(prog)
                .threads(threads)
                .code_block_size(8, 8)
                .encode(&img)
                .unwrap();
            assert!(Decoder::new().decode(&cs).unwrap() == img, "{prog:?}");
            if prog == Progression::Lrcp {
                // The output does not depend on the thread count.
                match &first {
                    None => first = Some(cs),
                    Some(f) => assert_eq!(f, &cs),
                }
            }
        }
    }
}

#[test]
fn codestream_signals_part_15() {
    let mut rng = Rng(5);
    let img = image(&mut rng, 32, 32, 1, 8, false);
    let cs = ht().encode(&img).unwrap();
    // SIZ Rsiz bit 14 (T.814 A.2).
    assert_eq!(&cs[0..4], &[0xFF, 0x4F, 0xFF, 0x51]);
    assert_eq!(u16::from_be_bytes([cs[6], cs[7]]) & 0x4000, 0x4000);
    // CAP right after SIZ with Pcap15 (A.3); Ccap15 = HTONLY, SINGLEHT,
    // reversible, B = 9 (8-bit samples with 2 guard bits, 5 levels).
    let lsiz = u16::from_be_bytes([cs[4], cs[5]]) as usize;
    let cap = &cs[4 + lsiz..];
    assert_eq!(&cap[0..4], &[0xFF, 0x50, 0x00, 0x08]);
    assert_eq!(&cap[4..8], &[0x00, 0x02, 0x00, 0x00]);
    let ccap = u16::from_be_bytes([cap[8], cap[9]]);
    assert_eq!(ccap & 0xFFE0, 0);
    assert!(ccap & 0x1F >= 1, "magnitude bound {ccap:#x}");
    // COD code-block style 0x40 (A.4).
    let cod = &cap[10..];
    assert_eq!(&cod[0..2], &[0xFF, 0x52]);
    assert_eq!(cod[12], 0x40);
    // Without high_throughput: no CAP, no Rsiz bit.
    let p1 = Encoder::new().encode(&img).unwrap();
    assert_eq!(u16::from_be_bytes([p1[6], p1[7]]) & 0x4000, 0);
    assert_eq!(&p1[4 + lsiz..4 + lsiz + 2], &[0xFF, 0x52]);
}

#[test]
fn lossy_rate_control_is_close_to_part_1() {
    let mut rng = Rng(99);
    let img = image(&mut rng, 128, 96, 1, 8, false);
    for ratio in [8.0f32, 20.0, 50.0] {
        let p1 = Encoder::new().irreversible(true).quality_layers(&[ratio]).encode(&img).unwrap();
        let h = ht().irreversible(true).quality_layers(&[ratio]).encode(&img).unwrap();
        let target = 128.0 * 96.0 / f64::from(ratio);
        assert!((h.len() as f64) < target * 1.05 + 300.0, "ratio {ratio}: {} bytes", h.len());
        let q1 = psnr(&img, &Decoder::new().decode(&p1).unwrap());
        let qh = psnr(&img, &Decoder::new().decode(&h).unwrap());
        assert!(qh > q1 - 3.0, "ratio {ratio}: HT {qh:.2} dB, Part 1 {q1:.2} dB");
    }
}

#[test]
fn quality_layers_refine() {
    let mut rng = Rng(3);
    let img = image(&mut rng, 96, 80, 3, 8, false);
    let cs = ht().quality_layers(&[40.0, 10.0, 0.0]).mct(true).encode(&img).unwrap();
    assert_eq!(Decoder::new().inspect(&cs).unwrap().num_layers, 3);
    // Several layers need several HT sets: Ccap15 bit 13 (MULTIHT).
    let lsiz = u16::from_be_bytes([cs[4], cs[5]]) as usize;
    assert_eq!(cs[4 + lsiz + 8] & 0x20, 0x20);
    let full = Decoder::new().decode(&cs).unwrap();
    assert!(full == img, "lossless last layer");
    let q1 = psnr(&img, &Decoder::new().layers(1).decode(&cs).unwrap());
    let q2 = psnr(&img, &Decoder::new().layers(2).decode(&cs).unwrap());
    assert!(q1 < q2 && q2.is_finite(), "{q1:.2} {q2:.2}");
    // Lossy layers with the 9/7 wavelet.
    let cs = ht().irreversible(true).quality_layers(&[60.0, 20.0, 5.0]).encode(&img).unwrap();
    let q: Vec<f64> = (1..=3)
        .map(|l| psnr(&img, &Decoder::new().layers(l).decode(&cs).unwrap()))
        .collect();
    assert!(q[0] < q[1] && q[1] < q[2], "{q:?}");
}

#[test]
fn jp2_container() {
    let mut rng = Rng(11);
    let img = image(&mut rng, 40, 30, 3, 8, false);
    let mut img = img;
    img.color_space = ColorSpace::Srgb;
    let jp2 = ht().format(Format::Jp2).encode(&img).unwrap();
    assert!(Decoder::new().decode(&jp2).unwrap() == img);
    // A JPH file (T.814 D.3): File Type box brand and compatibility 'jph '.
    assert_eq!(&jp2[16..28], b"ftypjph \0\0\0\0");
    assert_eq!(&jp2[28..32], b"jph ");
}
