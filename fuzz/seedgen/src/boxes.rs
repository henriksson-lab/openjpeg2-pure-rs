//! Hand-built JP2 box structures around crate-encoded codestreams: ICC
//! (colr method 2/3), palettes (pclr), component mappings (cmap) and channel
//! definitions (cdef), valid and subtly invalid combinations.
use openjp2::{ColorSpace, Encoder, Image, ImageComponent};

fn bx(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    v.extend_from_slice(t);
    v.extend_from_slice(body);
    v
}

fn ihdr(w: u32, h: u32, nc: u16, bpc: u8) -> Vec<u8> {
    let mut b = h.to_be_bytes().to_vec();
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&nc.to_be_bytes());
    b.extend_from_slice(&[bpc, 7, 0, 0]);
    bx(b"ihdr", &b)
}

fn colr_enum(cs: u32) -> Vec<u8> {
    let mut b = vec![1, 0, 0];
    b.extend_from_slice(&cs.to_be_bytes());
    bx(b"colr", &b)
}

fn colr_icc(meth: u8, icc: &[u8]) -> Vec<u8> {
    let mut b = vec![meth, 0, 0];
    b.extend_from_slice(icc);
    bx(b"colr", &b)
}

/// `cols` = per-column B byte (bitdepth-1 | 0x80 signed); entries generated.
fn pclr(ne: u16, cols: &[u8]) -> Vec<u8> {
    let mut b = ne.to_be_bytes().to_vec();
    b.push(cols.len() as u8);
    b.extend_from_slice(cols);
    for e in 0..ne as u32 {
        for (j, &c) in cols.iter().enumerate() {
            let bits = (c & 0x7f) as u32 + 1;
            let v = (e * (j as u32 + 3) * 2654435761u32.wrapping_mul(j as u32 + 1)) >> 7;
            let v = v & ((1u64 << bits) - 1) as u32;
            let nb = bits.div_ceil(8) as usize;
            b.extend_from_slice(&v.to_be_bytes()[4 - nb..]);
        }
    }
    bx(b"pclr", &b)
}

fn cmap(m: &[(u16, u8, u8)]) -> Vec<u8> {
    let mut b = vec![];
    for &(c, t, p) in m {
        b.extend_from_slice(&c.to_be_bytes());
        b.extend_from_slice(&[t, p]);
    }
    bx(b"cmap", &b)
}

fn cdef(d: &[(u16, u16, u16)]) -> Vec<u8> {
    let mut b = (d.len() as u16).to_be_bytes().to_vec();
    for &(c, t, a) in d {
        for v in [c, t, a] {
            b.extend_from_slice(&v.to_be_bytes());
        }
    }
    bx(b"cdef", &b)
}

fn jp2(hdr: &[Vec<u8>], cs: &[u8]) -> Vec<u8> {
    let mut v = vec![0, 0, 0, 12, b'j', b'P', b' ', b' ', 13, 10, 0x87, 10];
    v.extend(bx(b"ftyp", b"jp2 \0\0\0\0jp2 "));
    v.extend(bx(b"jp2h", &hdr.concat()));
    v.extend(bx(b"jp2c", cs));
    v
}

fn codestream(w: u32, h: u32, comps: &[(u8, u32)], tile: Option<u32>) -> Vec<u8> {
    let cs = comps
        .iter()
        .enumerate()
        .map(|(c, &(prec, d))| {
            let (cw, ch) = (w.div_ceil(d), h.div_ceil(d));
            let max = (1i64 << prec) - 1;
            let data = (0..cw * ch).map(|i| ((i as i64 * 13 + c as i64 * 5) % (max + 1)) as i32).collect();
            ImageComponent::new(cw, ch, prec, false, data).unwrap().with_subsampling(d, d)
        })
        .collect();
    let img = Image::new(w, h, ColorSpace::Unknown, cs).unwrap();
    let mut e = Encoder::new().resolutions(3);
    if let Some(t) = tile {
        e = e.tile_size(t, t);
    }
    e.encode(&img).unwrap()
}

pub fn write_all(out: &str) {
    let icc: Vec<u8> = {
        let mut v: Vec<u8> = (0..132u32).map(|i| (i * 7) as u8).collect();
        v[..4].copy_from_slice(&132u32.to_be_bytes());
        v[36..40].copy_from_slice(b"acsp");
        v
    };
    let g = codestream(16, 12, &[(8, 1)], None);
    let g4 = codestream(17, 9, &[(4, 1)], Some(8));
    let rgb = codestream(16, 16, &[(8, 1), (8, 1), (8, 1)], None);
    let rgba = codestream(12, 10, &[(8, 1), (8, 1), (8, 1), (8, 1)], Some(8));
    let ga = codestream(9, 9, &[(8, 1), (8, 1)], None);
    let sub = codestream(16, 16, &[(8, 1), (6, 2)], None);
    let mut files: Vec<(&str, Vec<u8>)> = vec![];
    let ih = |w, h, n, b| ihdr(w, h, n, b);
    // ICC variants
    files.push(("icc_gray", jp2(&[ih(16, 12, 1, 7), colr_icc(2, &icc)], &g)));
    files.push(("icc_rgb", jp2(&[ih(16, 16, 3, 7), colr_icc(2, &icc)], &rgb)));
    files.push(("icc_any_meth3", jp2(&[ih(16, 16, 3, 7), colr_icc(3, &icc)], &rgb)));
    files.push(("icc_tiny", jp2(&[ih(16, 12, 1, 7), colr_icc(2, &icc[..3])], &g)));
    files.push(("icc_two_colr", jp2(&[ih(16, 16, 3, 7), colr_enum(16), colr_icc(2, &icc)], &rgb)));
    files.push(("colr_lab", jp2(&[ih(16, 16, 3, 7), colr_enum(14)], &rgb)));
    files.push(("colr_sycc", jp2(&[ih(16, 16, 3, 7), colr_enum(18)], &rgb)));
    files.push(("colr_cmyk_on_rgb", jp2(&[ih(16, 16, 3, 7), colr_enum(12)], &rgb)));
    // Palettes
    let m3 = [(0u16, 1u8, 0u8), (0, 1, 1), (0, 1, 2)];
    files.push(("pclr_rgb8", jp2(&[ih(16, 12, 1, 7), colr_enum(16), pclr(256, &[7, 7, 7]), cmap(&m3)], &g)));
    files.push(("pclr_mixed_depth", jp2(&[ih(16, 12, 1, 7), colr_enum(16), pclr(256, &[15, 4, 0x87]), cmap(&m3)], &g)));
    files.push(("pclr_short", jp2(&[ih(16, 12, 1, 7), colr_enum(16), pclr(17, &[7, 7, 7]), cmap(&m3)], &g)));
    files.push(("pclr_one_entry", jp2(&[ih(16, 12, 1, 7), colr_enum(17), pclr(1, &[7]), cmap(&[(0, 1, 0)])], &g)));
    files.push(("pclr_4bit_idx", jp2(&[ih(17, 9, 1, 3), colr_enum(16), pclr(16, &[7, 7, 7]), cmap(&m3)], &g4)));
    files.push(("pclr_no_cmap", jp2(&[ih(16, 12, 1, 7), colr_enum(16), pclr(256, &[7, 7, 7])], &g)));
    files.push(("cmap_no_pclr", jp2(&[ih(16, 12, 1, 7), colr_enum(16), cmap(&m3)], &g)));
    files.push(("cmap_bad_comp", jp2(&[ih(16, 12, 1, 7), colr_enum(16), pclr(256, &[7, 7, 7]), cmap(&[(0, 1, 0), (3, 1, 1), (0, 1, 2)])], &g)));
    files.push(("cmap_bad_pcol", jp2(&[ih(16, 12, 1, 7), colr_enum(16), pclr(256, &[7, 7, 7]), cmap(&[(0, 1, 0), (0, 1, 7), (0, 1, 2)])], &g)));
    files.push(("cmap_direct_mix", jp2(&[ih(16, 16, 3, 7), colr_enum(16), pclr(256, &[7, 7]), cmap(&[(0, 1, 0), (1, 0, 0), (0, 1, 1)])], &rgb)));
    files.push(("cmap_dup_pcol", jp2(&[ih(16, 12, 1, 7), colr_enum(16), pclr(256, &[7, 7, 7]), cmap(&[(0, 1, 0), (0, 1, 0), (0, 1, 0)])], &g)));
    files.push(("pclr_sub_comp", jp2(&[ih(16, 16, 2, 7), colr_enum(16), pclr(64, &[7, 7, 7]), cmap(&[(1, 1, 0), (1, 1, 1), (0, 0, 0)])], &sub)));
    // Channel definitions
    files.push(("cdef_rgba", jp2(&[ih(12, 10, 4, 7), colr_enum(16), cdef(&[(0, 0, 1), (1, 0, 2), (2, 0, 3), (3, 1, 0)])], &rgba)));
    files.push(("cdef_swapped", jp2(&[ih(12, 10, 4, 7), colr_enum(16), cdef(&[(0, 0, 3), (1, 0, 2), (2, 0, 1), (3, 2, 0)])], &rgba)));
    files.push(("cdef_alpha_first", jp2(&[ih(12, 10, 4, 7), colr_enum(16), cdef(&[(3, 0, 1), (0, 1, 0), (1, 0, 2), (2, 0, 3)])], &rgba)));
    files.push(("cdef_dup", jp2(&[ih(12, 10, 4, 7), colr_enum(16), cdef(&[(0, 0, 1), (0, 0, 1), (2, 0, 3), (3, 1, 0)])], &rgba)));
    files.push(("cdef_bad_chan", jp2(&[ih(12, 10, 4, 7), colr_enum(16), cdef(&[(0, 0, 1), (1, 0, 2), (2, 0, 3), (9, 1, 0)])], &rgba)));
    files.push(("cdef_bad_asoc", jp2(&[ih(12, 10, 4, 7), colr_enum(16), cdef(&[(0, 0, 7), (1, 0, 2), (2, 0, 3), (3, 1, 0)])], &rgba)));
    files.push(("cdef_short", jp2(&[ih(12, 10, 4, 7), colr_enum(16), cdef(&[(3, 1, 0)])], &rgba)));
    files.push(("cdef_unspec", jp2(&[ih(12, 10, 4, 7), colr_enum(16), cdef(&[(0, 65535, 65535), (1, 0, 2), (2, 0, 3), (3, 1, 65535)])], &rgba)));
    files.push(("cdef_gray_alpha", jp2(&[ih(9, 9, 2, 7), colr_enum(17), cdef(&[(0, 0, 1), (1, 1, 0)])], &ga)));
    files.push(("cdef_gray_premul", jp2(&[ih(9, 9, 2, 7), colr_enum(17), cdef(&[(1, 0, 1), (0, 2, 0)])], &ga)));
    // Combinations
    files.push(("pclr_cdef", jp2(&[ih(16, 12, 1, 7), colr_enum(16), pclr(256, &[7, 7, 7, 7]), cmap(&[(0, 1, 0), (0, 1, 1), (0, 1, 2), (0, 1, 3)]), cdef(&[(0, 0, 3), (1, 0, 2), (2, 0, 1), (3, 1, 0)])], &g)));
    files.push(("pclr_cdef_icc", jp2(&[ih(16, 12, 1, 7), colr_icc(2, &icc), pclr(256, &[7, 7, 7]), cmap(&m3), cdef(&[(0, 0, 1), (1, 0, 2), (2, 0, 3)])], &g)));
    files.push(("cdef_icc_rgba", jp2(&[ih(12, 10, 4, 7), colr_icc(2, &icc), cdef(&[(0, 0, 1), (1, 0, 2), (2, 0, 3), (3, 1, 0)])], &rgba)));
    files.push(("ihdr_mismatch", jp2(&[ih(99, 3, 5, 15), colr_enum(16)], &rgb)));
    for (name, bytes) in files {
        std::fs::write(format!("{out}/box_{name}.jp2"), bytes).unwrap();
    }
}
