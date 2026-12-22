//! T.801 A.3.11 / A.3.12 precinct-dependent quantization (QPD / QPC),
//! decode: marker segments are inserted into encoded streams.

use openjp2::{ColorSpace, Decoder, Encoder, Image, ImageComponent, Part2};

fn image(w: u32, h: u32) -> Image {
    let data = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            ((x * 7 + y * 3 + (x * y) % 23) % 256) as i32
        })
        .collect();
    Image::new(w, h, ColorSpace::Greyscale, vec![ImageComponent::new(w, h, 8, false, data).unwrap()]).unwrap()
}

/// Position and body of the first marker segment `code` in the main header.
fn find_marker(s: &[u8], code: u16) -> Option<(usize, Vec<u8>)> {
    let mut i = 2;
    while i + 4 <= s.len() {
        let m = u16::from_be_bytes([s[i], s[i + 1]]);
        if m == 0xFF90 {
            return None;
        }
        let l = u16::from_be_bytes([s[i + 2], s[i + 3]]) as usize;
        if m == code {
            return Some((i, s[i + 4..i + 2 + l].to_vec()));
        }
        i += 2 + l;
    }
    None
}

/// Inserts `seg` (marker and body) before the first SOT and sets the
/// precinct-dependent quantization capability.
fn insert(s: &[u8], code: u16, body: &[u8]) -> Vec<u8> {
    let sot = (0..s.len() - 1).find(|&i| s[i] == 0xFF && s[i + 1] == 0x90).unwrap();
    let mut out = s[..sot].to_vec();
    out.extend_from_slice(&code.to_be_bytes());
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
    out.extend_from_slice(&s[sot..]);
    let rsiz = u16::from_be_bytes([out[6], out[7]]) | 0x8800;
    out[6..8].copy_from_slice(&rsiz.to_be_bytes());
    out
}

fn encode(irr: bool) -> Vec<u8> {
    let p2 = Part2::new().precincts(&[(4, 4)]);
    Encoder::new().irreversible(irr).resolutions(3).code_block_size(8, 8).part2(Some(p2)).encode(&image(64, 64)).unwrap()
}

/// QPD body for resolution 2, precinct 5 with the QCD's step sizes of that
/// resolution, each exponent changed by `de`.
fn qpd_from_qcd(s: &[u8], de: i32, qpc: bool) -> Vec<u8> {
    let (_, qcd) = find_marker(s, 0xFF5C).unwrap();
    let sq = qcd[0];
    let mut body = if qpc { vec![0u8] } else { vec![] };
    body.extend_from_slice(&[2, 5, sq]);
    if sq & 0x1f == 0 {
        for b in 4..7 {
            body.push((((qcd[1 + b] >> 3) as i32 + de) as u8) << 3);
        }
    } else {
        for b in 4..7 {
            let v = u16::from_be_bytes([qcd[1 + 2 * b], qcd[2 + 2 * b]]);
            let e = ((v >> 11) as i32 + de) as u16;
            body.extend_from_slice(&((e << 11) | (v & 0x7ff)).to_be_bytes());
        }
    }
    body
}

fn decode(s: &[u8]) -> Vec<i32> {
    Decoder::new().decode(s).unwrap().components[0].data.clone()
}

#[test]
fn qpd_with_the_qcd_values_changes_nothing() {
    for irr in [false, true] {
        let s = encode(irr);
        let base = decode(&s);
        for qpc in [false, true] {
            let t = insert(&s, if qpc { 0xFF5B } else { 0xFF5A }, &qpd_from_qcd(&s, 0, qpc));
            assert_eq!(decode(&t), base, "irr {irr} qpc {qpc}");
        }
    }
}

#[test]
fn qpd_changes_only_its_precinct() {
    let s = encode(true);
    let base = decode(&s);
    // A smaller exponent doubles the step size within precinct 5 of
    // resolution 2 (16 x 16 samples at (16, 16)).
    let t = insert(&s, 0xFF5A, &qpd_from_qcd(&s, -1, false));
    let out = decode(&t);
    let mut changed = 0;
    for y in 0..64 {
        for x in 0..64 {
            if out[y * 64 + x] != base[y * 64 + x] {
                changed += 1;
                assert!((8..40).contains(&x) && (8..40).contains(&y), "change at ({x}, {y})");
            }
        }
    }
    assert!(changed > 0);
}

#[test]
fn malformed_qpd_is_a_clean_error() {
    let s = encode(true);
    for body in [vec![], vec![2], vec![40, 0, 0x22, 0, 0], vec![2, 5, 0x05, 0, 0], vec![2, 5, 0x22, 0]] {
        let t = insert(&s, 0xFF5A, &body);
        assert!(Decoder::new().decode(&t).is_err(), "{body:?}");
    }
    // Fewer step sizes than sub-bands.
    let t = insert(&s, 0xFF5A, &[2, 5, 0x42, 0x40, 0]);
    assert!(Decoder::new().decode(&t).is_err());
    // A QPC naming a component that does not exist.
    let mut body = qpd_from_qcd(&s, 0, true);
    body[0] = 3;
    assert!(Decoder::new().decode(&insert(&s, 0xFF5B, &body)).is_err());
}
