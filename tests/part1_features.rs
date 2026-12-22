//! ITU-T T.800 | ISO/IEC 15444-1 decoder features beyond OpenJPEG's limits,
//! on streams derived from this crate's own (LRCP, one layer) encodings.

use openjp2::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent};

/// A lossless 1-component 8-bit J2K: 13x11 pixels, 3 resolution levels,
/// LRCP, one layer, one tile (one tile-part).
fn base_stream() -> (Vec<u8>, Vec<i32>) {
    let (w, h) = (13u32, 11u32);
    let data: Vec<i32> = (0..w * h).map(|i| ((i * 37 + i / 7) % 256) as i32).collect();
    let comp = ImageComponent::new(w, h, 8, false, data.clone()).unwrap();
    let img = Image::new(w, h, ColorSpace::Greyscale, vec![comp]).unwrap();
    let bytes = Encoder::new()
        .format(Format::J2k)
        .resolutions(3)
        .encode(&img)
        .unwrap();
    (bytes, data)
}

/// A POC marker segment (Csiz < 257: one-byte component fields).
fn poc(entries: &[(u8, u8, u16, u8, u8, u8)]) -> Vec<u8> {
    let mut v = vec![0xff, 0x5f];
    v.extend_from_slice(&((2 + 7 * entries.len()) as u16).to_be_bytes());
    for &(rs, cs, lye, re, ce, p) in entries {
        v.extend_from_slice(&[rs, cs]);
        v.extend_from_slice(&lye.to_be_bytes());
        v.extend_from_slice(&[re, ce, p]);
    }
    v
}

/// Progressions that reproduce the stream's LRCP order (one resolution
/// each), padded with `n - 3` changes whose packets were all already sent.
fn poc_entries(n: usize) -> Vec<(u8, u8, u16, u8, u8, u8)> {
    let mut e: Vec<_> = (0..3u8).map(|r| (r, 0, 1, r + 1, 1, 0)).collect();
    e.extend((0..n - 3).map(|k| (0, 0, 1, 3, 1, (k % 5) as u8)));
    e
}

fn find(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).position(|w| w == needle).unwrap()
}

/// More than 31 progression order changes (C's limit): A.6.6 bounds them
/// only by Lpoc, in the main header and in tile-part headers.
#[test]
fn many_progression_order_changes() {
    let (bytes, data) = base_stream();
    let sot = find(&bytes, &[0xff, 0x90]);
    for n in [5, 31, 32, 200, 9361] {
        let mut s = bytes[..sot].to_vec();
        s.extend(poc(&poc_entries(n)));
        s.extend_from_slice(&bytes[sot..]);
        let img = Decoder::new().decode(&s).unwrap();
        assert_eq!(img.components[0].data, data, "main-header POC, {n} changes");
    }

    // The same in the tile-part header (Psot grows by the segment length).
    let sod = find(&bytes, &[0xff, 0x93]);
    let seg = poc(&poc_entries(64));
    let mut s = bytes[..sod].to_vec();
    let psot = u32::from_be_bytes(s[sot + 6..sot + 10].try_into().unwrap());
    s[sot + 6..sot + 10].copy_from_slice(&(psot + seg.len() as u32).to_be_bytes());
    s.extend(seg);
    s.extend_from_slice(&bytes[sod..]);
    let img = Decoder::new().decode(&s).unwrap();
    assert_eq!(img.components[0].data, data, "tile-part POC");
}

/// Insert a marker segment before the first SOT, adjusting nothing else.
fn insert_main(bytes: &[u8], seg: &[u8]) -> Vec<u8> {
    let sot = find(bytes, &[0xff, 0x90]);
    let mut s = bytes[..sot].to_vec();
    s.extend_from_slice(seg);
    s.extend_from_slice(&bytes[sot..]);
    s
}

/// 33 resolution levels (NL = 32, the A.6.1 maximum): a 1x1 lossless image
/// coded with NL = 0, re-signalled with 32 more levels whose bands are all
/// empty (32 empty packets, QCD exponents for the 96 extra bands).
#[test]
fn thirty_three_resolutions() {
    let comp = ImageComponent::new(1, 1, 8, false, vec![201]).unwrap();
    let img = Image::new(1, 1, ColorSpace::Greyscale, vec![comp]).unwrap();
    let b = Encoder::new()
        .format(Format::J2k)
        .resolutions(1)
        .encode(&img)
        .unwrap();
    let (cod, qcd) = (find(&b, &[0xff, 0x52]), find(&b, &[0xff, 0x5c]));
    let (sot, sod) = (find(&b, &[0xff, 0x90]), find(&b, &[0xff, 0x93]));
    let qcd_end = qcd + 2 + usize::from(u16::from_be_bytes([b[qcd + 2], b[qcd + 3]]));
    let nl = 32u8;
    let mut s = b[..cod].to_vec();
    let mut c = b[cod..qcd].to_vec();
    c[9] = nl; // SPcod: number of decomposition levels
    s.extend(c);
    // QCD, no quantization, guard bits 2: LL exponent 8, then HL/LH/HH 9/9/10.
    let mut q = vec![0x40, 8 << 3];
    for _ in 0..nl {
        q.extend_from_slice(&[9 << 3, 9 << 3, 10 << 3]);
    }
    s.extend_from_slice(&[0xff, 0x5c]);
    s.extend_from_slice(&((2 + q.len()) as u16).to_be_bytes());
    s.extend(q);
    s.extend_from_slice(&b[qcd_end..sot]);
    let mut body = b[sod + 2..b.len() - 2].to_vec();
    body.extend(std::iter::repeat_n(0u8, usize::from(nl)));
    let mut t = b[sot..sod].to_vec();
    t[6..10].copy_from_slice(&((sod - sot + 2 + body.len()) as u32).to_be_bytes());
    s.extend(t);
    s.extend_from_slice(&[0xff, 0x93]);
    s.extend(body);
    s.extend_from_slice(&[0xff, 0xd9]);
    let info = Decoder::new().inspect(&s).unwrap();
    assert_eq!(info.num_resolutions, 33);
    assert_eq!(Decoder::new().decode(&s).unwrap().components[0].data, [201]);
    assert_eq!(
        Decoder::new().reduce(32).decode(&s).unwrap().components[0].data,
        [201]
    );
}

/// Precinct size 2^0 x 2^0 at resolution 0 (A.6.1 allows PPx = PPy = 0
/// only there): a 3x1 image with NL = 0 has three 1x1 precincts, each
/// holding one 1x1 code-block, so its packets are those of three 1x1
/// images.
#[test]
fn unit_precincts_at_resolution_zero() {
    let values = [201, 17, 90];
    let streams: Vec<Vec<u8>> = values
        .iter()
        .map(|&v| {
            let comp = ImageComponent::new(1, 1, 8, false, vec![v]).unwrap();
            let img = Image::new(1, 1, ColorSpace::Greyscale, vec![comp]).unwrap();
            Encoder::new()
                .format(Format::J2k)
                .resolutions(1)
                .encode(&img)
                .unwrap()
        })
        .collect();
    let b = &streams[0];
    let (cod, qcd) = (find(b, &[0xff, 0x52]), find(b, &[0xff, 0x5c]));
    let (sot, sod) = (find(b, &[0xff, 0x90]), find(b, &[0xff, 0x93]));
    let mut s = b[..cod].to_vec();
    s[8..12].copy_from_slice(&3u32.to_be_bytes()); // Xsiz (after SOC)
    s[24..28].copy_from_slice(&3u32.to_be_bytes()); // XTsiz
    let mut c = b[cod..cod + 14].to_vec();
    c[3] += 1; // Lcod: one precinct-size byte
    c[4] |= 1; // Scod: precincts defined
    s.extend(c);
    s.push(0x00); // PPx = PPy = 0 at resolution 0
    s.extend_from_slice(&b[qcd..sot]);
    let body: Vec<u8> = streams
        .iter()
        .flat_map(|x| x[find(x, &[0xff, 0x93]) + 2..x.len() - 2].to_vec())
        .collect();
    let mut t = b[sot..sod].to_vec();
    t[6..10].copy_from_slice(&((sod - sot + 2 + body.len()) as u32).to_be_bytes());
    s.extend(t);
    s.extend_from_slice(&[0xff, 0x93]);
    s.extend(body);
    s.extend_from_slice(&[0xff, 0xd9]);
    assert_eq!(Decoder::new().decode(&s).unwrap().components[0].data, values);
}

/// TLM in every Stlm form (A.7.1: ST = 0, 1, 2 tile-index sizes, SP = 0, 1
/// length sizes), also split over two markers; the decoder uses it to seek
/// tiles in a region decode.
#[test]
fn tlm_variants() {
    let (w, h) = (40u32, 36u32);
    let data: Vec<i32> = (0..w * h).map(|i| ((i * 13 + i / 5) % 251) as i32).collect();
    let comp = ImageComponent::new(w, h, 8, false, data.clone()).unwrap();
    let img = Image::new(w, h, ColorSpace::Greyscale, vec![comp]).unwrap();
    let bytes = Encoder::new()
        .format(Format::J2k)
        .resolutions(2)
        .tile_size(16, 16)
        .encode(&img)
        .unwrap();
    // Tile-part lengths in stream order (one tile-part per tile, in order).
    let mut lens = Vec::new();
    let mut o = find(&bytes, &[0xff, 0x90]);
    while bytes[o..o + 2] == [0xff, 0x90] {
        let psot = u32::from_be_bytes(bytes[o + 6..o + 10].try_into().unwrap());
        lens.push(psot);
        o += psot as usize;
    }
    assert_eq!(lens.len(), 9);
    let reference = Decoder::new().region(17, 3, 20, 30).decode(&bytes).unwrap();
    for st in 0..3u8 {
        for sp in 0..2u8 {
            let entry = |i: usize, v: &mut Vec<u8>| {
                match st {
                    1 => v.push(i as u8),
                    2 => v.extend_from_slice(&(i as u16).to_be_bytes()),
                    _ => {}
                }
                if sp == 0 {
                    v.extend_from_slice(&(lens[i] as u16).to_be_bytes());
                } else {
                    v.extend_from_slice(&lens[i].to_be_bytes());
                }
            };
            let tlm = |z: u8, range: std::ops::Range<usize>| {
                let mut body = vec![z, (sp << 6) | (st << 4)];
                for i in range {
                    entry(i, &mut body);
                }
                let mut seg = vec![0xff, 0x55];
                seg.extend_from_slice(&((2 + body.len()) as u16).to_be_bytes());
                seg.extend(body);
                seg
            };
            let one = insert_main(&bytes, &tlm(0, 0..9));
            let mut two_segs = tlm(0, 0..4);
            two_segs.extend(tlm(1, 4..9));
            let two = insert_main(&bytes, &two_segs);
            for s in [one, two] {
                assert_eq!(Decoder::new().decode(&s).unwrap().components[0].data, data);
                let part = Decoder::new().region(17, 3, 20, 30).decode(&s).unwrap();
                assert_eq!(part, reference, "ST={st} SP={sp}");
            }
        }
    }
}

/// RGN: Srgn 0 (implicit max-shift) is the only Part 1 ROI style (A.6.3);
/// a reserved style is an error rather than a max-shift misdecode.
#[test]
fn rgn_reserved_style_rejected() {
    let (bytes, data) = base_stream();
    let rgn = |srgn: u8| insert_main(&bytes, &[0xff, 0x5e, 0x00, 0x05, 0x00, srgn, 0x00]);
    assert_eq!(Decoder::new().decode(&rgn(0)).unwrap().components[0].data, data);
    assert!(Decoder::new().decode(&rgn(1)).is_err());
}
