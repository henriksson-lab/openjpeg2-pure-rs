//! ITU-T T.801 (JPEG 2000 Part 2) wavelet extensions: ATK kernels
//! (Annexes G/H) and DFS decompositions (Annex F).
//!
//! The streams are Part 1 encodes re-signalled with the equivalent Part 2
//! markers: a 5-3 / 9-7 COD becomes an ATK carrying the same kernel, and a
//! DFS whose levels all split both ways is the dyadic decomposition. Both
//! must decode like the Part 1 original, at every reduction and for regions.

use openjp2::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent};

fn make_image(w: u32, h: u32, ncomp: u32) -> Image {
    let components = (0..ncomp)
        .map(|c| {
            let data = (0..w * h)
                .map(|i| {
                    let (x, y) = (i % w, i / w);
                    ((x * 3 + y * 5 + c * 40 + (x * y) % 17) % 256) as i32
                })
                .collect();
            ImageComponent::new(w, h, 8, false, data).unwrap()
        })
        .collect();
    let cs = if ncomp == 3 {
        ColorSpace::Srgb
    } else {
        ColorSpace::Greyscale
    };
    Image::new(w, h, cs, components).unwrap()
}

fn encode(image: &Image, irreversible: bool) -> Vec<u8> {
    Encoder::new()
        .irreversible(irreversible)
        .mct(false)
        .resolutions(4)
        .encode(image)
        .unwrap()
}

/// Main-header segments: (marker, offset of the marker, segment length).
fn segments(d: &[u8]) -> (Vec<(u16, usize, usize)>, usize) {
    let mut i = 2;
    let mut segs = Vec::new();
    loop {
        let m = u16::from_be_bytes([d[i], d[i + 1]]);
        if m == 0xff90 {
            return (segs, i);
        }
        let l = usize::from(u16::from_be_bytes([d[i + 2], d[i + 3]]));
        segs.push((m, i, l));
        i += 2 + l;
    }
}

fn marker(code: u16, body: &[u8]) -> Vec<u8> {
    let mut v = code.to_be_bytes().to_vec();
    v.extend_from_slice(&(body.len() as u16 + 2).to_be_bytes());
    v.extend_from_slice(body);
    v
}

/// ATK 2: the reversible 5-3 kernel (WS, 16-bit coefficients); ATK 3: the
/// irreversible 9-7 kernel (WS, 64-bit floats). Steps in synthesis order.
fn atk_markers() -> Vec<u8> {
    // Satk: index 2, 16-bit coefficients, WS, reversible, WS extension; Natk 2.
    let mut a53 = vec![0x59, 0x02, 2];
    a53.extend([2, 0, 2, 1, 0, 1]); // Eatk 2, Batk 2, LCatk 1, Aatk 1
    a53.extend([1, 0, 1, 1, 0xff, 0xff]); // Eatk 1, Batk 1, LCatk 1, Aatk -1
    let mut a97 = vec![0x4b, 0x03];
    a97.extend(1.230174104914001f64.to_be_bytes());
    a97.push(4);
    for a in [
        0.443506852043971f64,
        0.882911075530934,
        -0.052980118572961,
        -1.586134342059924,
    ] {
        a97.push(1);
        a97.extend(a.to_be_bytes());
    }
    let mut v = marker(0xff79, &a53);
    v.extend(marker(0xff79, &a97));
    v
}

fn set_rsiz(d: &mut [u8], siz: usize, bits: u16) {
    let r = u16::from_be_bytes([d[siz + 4], d[siz + 5]]) | bits;
    d[siz + 4..siz + 6].copy_from_slice(&r.to_be_bytes());
}

/// Part 1 stream -> same transform signalled through ATK markers.
fn to_atk(src: &[u8]) -> Vec<u8> {
    let mut d = src.to_vec();
    let (segs, _) = segments(&d);
    let siz = segs.iter().find(|s| s.0 == 0xff51).unwrap();
    set_rsiz(&mut d, siz.1, 0x8040);
    let cod = segs.iter().find(|s| s.0 == 0xff52).unwrap();
    let t = cod.1 + 4 + 9;
    d[t] = if d[t] == 1 { 2 } else { 3 };
    let at = siz.1 + 2 + siz.2;
    let mut out = d[..at].to_vec();
    out.extend(atk_markers());
    out.extend_from_slice(&d[at..]);
    out
}

/// Part 1 stream -> DFS 1 (all levels split both ways) named by a COC per
/// component.
fn to_dfs(src: &[u8], ddfs: u8) -> Vec<u8> {
    let mut d = src.to_vec();
    let (segs, main_end) = segments(&d);
    let siz = segs.iter().find(|s| s.0 == 0xff51).unwrap();
    set_rsiz(&mut d, siz.1, 0x8020);
    let csiz = u16::from_be_bytes([d[siz.1 + 4 + 34], d[siz.1 + 4 + 35]]);
    let cod = segs.iter().find(|s| s.0 == 0xff52).unwrap();
    let body = d[cod.1 + 4..cod.1 + 2 + cod.2].to_vec();
    let mut spcod = body[5..].to_vec();
    spcod[0] = 0x81;
    let mut ins = marker(0xff72, &[0, 1, 1, ddfs]);
    for c in 0..csiz {
        let mut b = vec![c as u8, body[0] & 1];
        b.extend_from_slice(&spcod);
        ins.extend(marker(0xff53, &b));
    }
    let mut out = d[..main_end].to_vec();
    out.extend(ins);
    out.extend_from_slice(&d[main_end..]);
    out
}

/// Part 1 stream -> the COD itself names DFS 1 (Idfs = NL elements, all
/// splitting both ways), placed after the COD.
fn to_cod_dfs(src: &[u8]) -> Vec<u8> {
    let mut d = src.to_vec();
    let (segs, main_end) = segments(&d);
    let siz = segs.iter().find(|s| s.0 == 0xff51).unwrap();
    set_rsiz(&mut d, siz.1, 0x8020);
    let cod = segs.iter().find(|s| s.0 == 0xff52).unwrap();
    let nl = d[cod.1 + 4 + 5];
    assert!(nl <= 4);
    d[cod.1 + 4 + 5] = 0x81;
    // NL two-bit elements of value 1.
    let packed = (0..4).fold(0u8, |acc, i| acc | if i < nl { 1 << (6 - 2 * i) } else { 0 });
    let mut out = d[..main_end].to_vec();
    out.extend(marker(0xff72, &[0, 1, nl, packed]));
    out.extend_from_slice(&d[main_end..]);
    out
}

fn decode(d: &[u8], reduce: u32, region: Option<(u32, u32, u32, u32)>) -> Image {
    let mut dec = Decoder::new().format(Format::J2k).reduce(reduce);
    if let Some((x, y, w, h)) = region {
        dec = dec.region(x, y, w, h);
    }
    dec.decode(d).unwrap()
}

fn peak(a: &Image, b: &Image) -> i32 {
    assert_eq!(a.components.len(), b.components.len());
    let mut pk = 0;
    for (x, y) in a.components.iter().zip(&b.components) {
        assert_eq!((x.width, x.height), (y.width, y.height));
        for (p, q) in x.data.iter().zip(&y.data) {
            pk = pk.max((p - q).abs() as i32);
        }
    }
    pk
}

fn check_equivalent(orig: &[u8], p2: &[u8], tolerance: i32) {
    for reduce in 0..4 {
        for region in [None, Some((5, 7, 30, 21))] {
            let a = decode(orig, reduce, region);
            let b = decode(p2, reduce, region);
            let pk = peak(&a, &b);
            assert!(
                pk <= tolerance,
                "reduce {reduce} region {region:?}: peak {pk}"
            );
        }
    }
}

#[test]
fn atk_53_decodes_like_part1() {
    let orig = encode(&make_image(61, 43, 3), false);
    check_equivalent(&orig, &to_atk(&orig), 0);
}

#[test]
fn atk_97_decodes_like_part1() {
    // Part 1 decodes in f32 with OpenJPEG's normalisation, Part 2 in f64.
    let orig = encode(&make_image(61, 43, 1), true);
    check_equivalent(&orig, &to_atk(&orig), 1);
}

#[test]
fn dyadic_dfs_decodes_like_part1() {
    for irreversible in [false, true] {
        let orig = encode(&make_image(61, 43, 3), irreversible);
        check_equivalent(&orig, &to_dfs(&orig, 0x40), 0);
    }
}

#[test]
fn cod_naming_dfs_takes_levels_from_dfs() {
    for irreversible in [false, true] {
        let orig = encode(&make_image(61, 43, 3), irreversible);
        check_equivalent(&orig, &to_cod_dfs(&orig), 0);
    }
}

#[test]
fn malformed_part2_markers_are_rejected() {
    let orig = encode(&make_image(32, 32, 1), false);
    // A level that splits neither way (Ddfs value 0).
    let bad = to_dfs(&orig, 0x00);
    assert!(Decoder::new().decode(&bad).is_err());
    // Truncated / inconsistent ATK bodies, and COD naming a missing ATK.
    let atk = to_atk(&orig);
    let (segs, _) = segments(&atk);
    let first = segs.iter().find(|s| s.0 == 0xff79).unwrap();
    for cut in 1..first.2 - 2 {
        let mut d = atk.clone();
        let len = (first.2 - cut) as u16;
        d[first.1 + 2..first.1 + 4].copy_from_slice(&len.to_be_bytes());
        d.drain(first.1 + 2 + len as usize..first.1 + 2 + first.2);
        let _ = Decoder::new().decode(&d); // must not panic
    }
    let mut d = atk.clone();
    let cod = segments(&d).0.into_iter().find(|s| s.0 == 0xff52).unwrap();
    d[cod.1 + 4 + 9] = 9;
    assert!(Decoder::new().decode(&d).is_err());
}

/// The T.801 conformance-style streams of the HTJ2K fixture set, when present.
#[test]
fn atk_dfs_fixtures_reduce_geometry() {
    let root = env!("CARGO_MANIFEST_DIR");
    let dir = std::env::var("OPJ_TESTDATA").unwrap_or_else(|_| format!("{root}/testdata/htj2k"));
    let Ok(data) = std::fs::read(format!("{dir}/ATK_DFS_REV.j2c")) else {
        eprintln!("skipping: no ATK_DFS_REV.j2c fixture");
        return;
    };
    // DFS [both, both, H, H, H] on 3840x2160 (chroma dx = 2): F-1 per axis.
    let want = [
        (0, [(3840, 2160), (1920, 2160)]),
        (2, [(960, 540), (480, 540)]),
        (3, [(480, 540), (240, 540)]),
        (5, [(120, 540), (60, 540)]),
    ];
    for (reduce, dims) in want {
        let img = Decoder::new().reduce(reduce).decode(&data).unwrap();
        assert_eq!((img.width, img.height), dims[0]);
        assert_eq!((img.components[0].width, img.components[0].height), dims[0]);
        assert_eq!((img.components[1].width, img.components[1].height), dims[1]);
    }
}

/// Small enough for Miri (`cargo +nightly miri test --test part2_wavelet small`).
#[test]
fn small_part2_streams() {
    for irreversible in [false, true] {
        let orig = encode(&make_image(13, 11, 1), irreversible);
        let a = decode(&orig, 0, Some((2, 3, 7, 5)));
        for p2 in [to_atk(&orig), to_dfs(&orig, 0x40)] {
            let b = decode(&p2, 0, Some((2, 3, 7, 5)));
            assert!(peak(&a, &b) <= 1);
        }
    }
}
