//! ITU-T T.803 | ISO/IEC 15444-4 decoder conformance runner.
//!
//! Decodes the Part 1 compliance codestreams (`p0_01.j2k` .. `p0_16.j2k`,
//! `p1_01.j2k` .. `p1_07.j2k`) and the JP2 compliance files (`file1.jp2` ..
//! `file9.jp2`) with the `openjp2` crate and compares the result with the
//! reference images by peak absolute error and mean squared error, per
//! component, against the tolerances of T.803 Annex C (Tables C.1, C.4: class
//! 0; C.6, C.7: class 1) and Table G.1 (JP2 files). Optionally also the
//! non-normative Kakadu (`a1_mono.j2c` ..) and Richter (`zoo1.jp2` ..) files
//! of openjpeg-data.
//!
//! Inputs are taken from directories given on the command line; nothing is
//! read from the repository. The layout matches openjpeg-data
//! (`input/conformance`, `baseline/conformance`); reference names
//! `c1p0_04_0.pgx` and `c1p0_04-0.pgx` are both accepted.
//!
//! The tolerance values are those of ISO/IEC 15444-4:2004 as transcribed in
//! OpenJPEG's `tests/conformance/CMakeLists.txt`; the T.803 text itself could
//! not be downloaded when this tool was written (itu.int refused the
//! request), so the tables below are not checked against the 2024 edition,
//! which relaxes some class-1 limits.
//!
//! Class 0 procedure. The class-0 reference images only match when
//! component 0 is decoded *without* the inverse multiple component
//! transformation, at the table's resolution reduction, restricted to the
//! top-left window of the reference's size when the reference is smaller
//! (`c0p0_03r0`, `c0p0_07`, `c0p0_15r0`, `c0p1_04r0`: one 128 x 128 tile),
//! and with samples of more than 8 bits shifted right to 8 bits. That is how
//! [`class0`] tests; it was reconstructed from the reference images because
//! the T.803 text was not available (OpenJPEG has these tests commented out).
//!
//! Usage:
//!   conformance --input DIR --baseline DIR [--set c0,c1,jp2,extra]
//!               [--only SUBSTR] [--threads N] [--fail-fast]
//! Exit status: 0 if every test passed, 1 otherwise, 2 on usage errors.

use openjp2::{ColorSpace, Decoder, Image};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Test tables
// ---------------------------------------------------------------------------

/// Which kind of reference / comparison a test uses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// Class 0: first component only, reduced resolution (T.803 C.2.1).
    Class0,
    /// Class 1: every component with a reference (T.803 C.2.2).
    Class1,
    /// JP2 file: decode, colour-convert to 8-bit sRGB, compare 3 channels
    /// (T.803 Annex G).
    Jp2,
    /// Not part of T.803: Kakadu / Richter files of openjpeg-data (PNM refs).
    Extra,
}

struct Test {
    name: String,
    kind: Kind,
    input: String,
    /// Reference base name (without component suffix / extension).
    reference: String,
    reduce: u32,
    /// Per-component peak absolute error and MSE limits. When shorter than
    /// the number of compared components, the last entry repeats.
    peak: Vec<f64>,
    mse: Vec<f64>,
}

fn t(
    name: impl Into<String>,
    kind: Kind,
    input: impl Into<String>,
    reference: impl Into<String>,
    reduce: u32,
    peak: &[f64],
    mse: &[f64],
) -> Test {
    Test {
        name: name.into(),
        kind,
        input: input.into(),
        reference: reference.into(),
        reduce,
        peak: peak.to_vec(),
        mse: mse.to_vec(),
    }
}

fn tests() -> Vec<Test> {
    let mut v = Vec::new();

    // Table C.1 - Class 0 Profile 0: reduce, peak, MSE (first component).
    let c0p0: [(u32, f64, f64); 16] = [
        (0, 0.0, 0.0),
        (0, 0.0, 0.0),
        (0, 0.0, 0.0), // p0_03: two references, r0 and r1
        (3, 33.0, 55.8),
        (3, 54.0, 68.0),
        (3, 109.0, 743.0),
        (0, 10.0, 0.34),
        (5, 7.0, 6.72),
        (2, 4.0, 1.47),
        (0, 10.0, 2.84),
        (0, 0.0, 0.0),
        (0, 0.0, 0.0),
        (0, 0.0, 0.0),
        (2, 0.0, 0.0),
        (0, 0.0, 0.0), // p0_15: r0 and r1
        (0, 0.0, 0.0),
    ];
    for (i, &(r, p, m)) in c0p0.iter().enumerate() {
        let n = i + 1;
        let input = format!("p0_{n:02}.j2k");
        if n == 3 || n == 15 {
            for rr in 0..2 {
                v.push(t(
                    format!("C0P0 p0_{n:02} r{rr}"),
                    Kind::Class0,
                    &input,
                    format!("c0p0_{n:02}r{rr}"),
                    rr,
                    &[p],
                    &[m],
                ));
            }
        } else {
            v.push(t(
                format!("C0P0 p0_{n:02}"),
                Kind::Class0,
                &input,
                format!("c0p0_{n:02}"),
                r,
                &[p],
                &[m],
            ));
        }
    }

    // Table C.4 - Class 0 Profile 1.
    let c0p1: [(u32, f64, f64); 7] = [
        (0, 0.0, 0.0),
        (3, 35.0, 74.0),
        (3, 28.0, 18.8),
        (0, 2.0, 0.550), // p1_04: r0 and r3
        (4, 128.0, 16384.0),
        (1, 128.0, 16384.0),
        (0, 0.0, 0.0),
    ];
    for (i, &(r, p, m)) in c0p1.iter().enumerate() {
        let n = i + 1;
        let input = format!("p1_{n:02}.j2k");
        if n == 4 {
            for rr in [0, 3] {
                v.push(t(
                    format!("C0P1 p1_{n:02} r{rr}"),
                    Kind::Class0,
                    &input,
                    format!("c0p1_{n:02}r{rr}"),
                    rr,
                    &[p],
                    &[m],
                ));
            }
        } else {
            v.push(t(
                format!("C0P1 p1_{n:02}"),
                Kind::Class0,
                &input,
                format!("c0p1_{n:02}"),
                r,
                &[p],
                &[m],
            ));
        }
    }

    // Table C.6 - Class 1 Profile 0: reduce, per-component peak / MSE.
    let c1p0: [(u32, &[f64], &[f64]); 16] = [
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[5.0, 4.0, 6.0], &[0.776, 0.626, 1.070]),
        (0, &[2.0, 2.0, 2.0, 0.0], &[0.302, 0.307, 0.269, 0.0]),
        (
            0,
            &[635.0, 403.0, 378.0, 0.0],
            &[11287.0, 6124.0, 3968.0, 0.0],
        ),
        (0, &[0.0], &[0.0]),
        (1, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
        (0, &[0.0], &[0.0]),
    ];
    for (i, &(r, p, m)) in c1p0.iter().enumerate() {
        let n = i + 1;
        v.push(t(
            format!("C1P0 p0_{n:02}"),
            Kind::Class1,
            format!("p0_{n:02}.j2k"),
            format!("c1p0_{n:02}"),
            r,
            p,
            m,
        ));
    }

    // Table C.7 - Class 1 Profile 1.
    let c1p1: [(&[f64], &[f64]); 7] = [
        (&[0.0], &[0.0]),
        (&[5.0, 4.0, 6.0], &[0.765, 0.616, 1.051]),
        (&[2.0, 2.0, 1.0, 0.0], &[0.3, 0.210, 0.200, 0.0]),
        (&[624.0], &[3080.0]),
        (&[40.0, 40.0, 40.0], &[8.458, 9.816, 10.154]),
        (&[2.0, 2.0, 2.0], &[0.6, 0.6, 0.6]),
        (&[0.0, 0.0], &[0.0, 0.0]),
    ];
    for (i, &(p, m)) in c1p1.iter().enumerate() {
        let n = i + 1;
        v.push(t(
            format!("C1P1 p1_{n:02}"),
            Kind::Class1,
            format!("p1_{n:02}.j2k"),
            format!("c1p1_{n:02}"),
            0,
            p,
            m,
        ));
    }

    // Table G.1 - JP2 files: 8-bit sRGB output, peak error 4 (OpenJPEG adds
    // an MSE limit of 1).
    for n in 1..=9 {
        v.push(t(
            format!("JP2 file{n}"),
            Kind::Jp2,
            format!("file{n}.jp2"),
            format!("jp2_{n}"),
            0,
            &[4.0],
            &[1.0],
        ));
    }

    // Not T.803: openjpeg-data's Kakadu and Richter files, with OpenJPEG's
    // tolerances.
    for name in [
        "a1_mono",
        "a2_colr",
        "a3_mono",
        "a4_colr",
        "a5_mono",
        "a6_mono_colr",
        "b1_mono",
        "b2_mono",
        "b3_mono",
        "c1_mono",
        "c2_mono",
        "d1_colr",
        "d2_colr",
        "e1_colr",
        "e2_colr",
        "f1_mono",
        "f2_mono",
        "g1_colr",
        "g2_colr",
        "g3_colr",
        "g4_colr",
    ] {
        v.push(t(
            format!("KDU {name}"),
            Kind::Extra,
            format!("{name}.j2c"),
            name,
            0,
            &[4.0],
            &[1.0],
        ));
    }
    for name in ["subsampling_1", "subsampling_2", "zoo1", "zoo2"] {
        v.push(t(
            format!("RIC {name}"),
            Kind::Extra,
            format!("{name}.jp2"),
            name,
            0,
            &[4.0],
            &[2.0],
        ));
    }
    v
}

// ---------------------------------------------------------------------------
// Planes and reference readers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Plane {
    w: usize,
    h: usize,
    data: Vec<i64>,
}

fn rd_u16(b: &[u8], o: usize, be: bool) -> Option<u16> {
    let s = b.get(o..o + 2)?;
    Some(if be {
        u16::from_be_bytes([s[0], s[1]])
    } else {
        u16::from_le_bytes([s[0], s[1]])
    })
}

fn rd_u32(b: &[u8], o: usize, be: bool) -> Option<u32> {
    let s = b.get(o..o + 4)?;
    let a = [s[0], s[1], s[2], s[3]];
    Some(if be {
        u32::from_be_bytes(a)
    } else {
        u32::from_le_bytes(a)
    })
}

/// PGX (T.803 B.2.4): `PG <ML|LM> [+|-]<depth> <w> <h>\n` then raw samples,
/// 1, 2 or 4 bytes each.
fn read_pgx(path: &Path) -> Result<Plane, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let nl = b.iter().position(|&c| c == b'\n').ok_or("PGX: no header")?;
    let hdr = std::str::from_utf8(&b[..nl]).map_err(|_| "PGX: bad header")?;
    let mut it = hdr.split_whitespace();
    if it.next() != Some("PG") {
        return Err("PGX: bad magic".into());
    }
    let be = match it.next() {
        Some("ML") => true,
        Some("LM") => false,
        _ => return Err("PGX: bad byte order".into()),
    };
    let mut depth = it.next().ok_or("PGX: no depth")?;
    let mut signed = false;
    if let Some(d) = depth.strip_prefix('-') {
        signed = true;
        depth = d;
    } else if let Some(d) = depth.strip_prefix('+') {
        depth = d;
    }
    // The sign may be a separate token ("PG ML + 8 128 128").
    if depth.is_empty() {
        depth = it.next().ok_or("PGX: no depth")?;
    }
    let depth: u32 = depth.parse().map_err(|_| "PGX: bad depth")?;
    let w: usize = it.next().and_then(|s| s.parse().ok()).ok_or("PGX: w")?;
    let h: usize = it.next().and_then(|s| s.parse().ok()).ok_or("PGX: h")?;
    let bps = if depth <= 8 {
        1
    } else if depth <= 16 {
        2
    } else {
        4
    };
    let body = &b[nl + 1..];
    if body.len() < w * h * bps {
        return Err("PGX: short data".into());
    }
    let mut data = Vec::with_capacity(w * h);
    for i in 0..w * h {
        let o = i * bps;
        let v: i64 = match (bps, signed) {
            (1, false) => i64::from(body[o]),
            (1, true) => i64::from(body[o] as i8),
            (2, false) => i64::from(rd_u16(body, o, be).unwrap()),
            (2, true) => i64::from(rd_u16(body, o, be).unwrap() as i16),
            (_, false) => i64::from(rd_u32(body, o, be).unwrap()),
            (_, true) => i64::from(rd_u32(body, o, be).unwrap() as i32),
        };
        data.push(v);
    }
    Ok(Plane { w, h, data })
}

/// Binary PNM (P5 / P6), 8 or 16 bits.
fn read_pnm(path: &Path) -> Result<Vec<Plane>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut pos = 0;
    let mut fields = Vec::new();
    while fields.len() < 4 {
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < b.len() && b[pos] == b'#' {
            while pos < b.len() && b[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }
        let s = pos;
        while pos < b.len() && !b[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if s == pos {
            return Err("PNM: truncated header".into());
        }
        fields.push(String::from_utf8_lossy(&b[s..pos]).into_owned());
    }
    pos += 1;
    let nc = match fields[0].as_str() {
        "P5" | "P2" => 1,
        "P6" | "P3" => 3,
        m => return Err(format!("PNM: unsupported magic {m}")),
    };
    let w: usize = fields[1].parse().map_err(|_| "PNM: w")?;
    let h: usize = fields[2].parse().map_err(|_| "PNM: h")?;
    let max: u32 = fields[3].parse().map_err(|_| "PNM: maxval")?;
    if fields[0] == "P2" || fields[0] == "P3" {
        let text = String::from_utf8_lossy(b.get(pos..).unwrap_or(&[]));
        let vals: Vec<i64> = text
            .split_whitespace()
            .map(|t| t.parse().map_err(|_| "PNM: bad sample"))
            .collect::<Result<_, _>>()?;
        if vals.len() < w * h * nc {
            return Err("PNM: short data".into());
        }
        return Ok((0..nc)
            .map(|c| Plane {
                w,
                h,
                data: (0..w * h).map(|i| vals[i * nc + c]).collect(),
            })
            .collect());
    }
    let bps = if max > 255 { 2 } else { 1 };
    let body = b.get(pos..).unwrap_or(&[]);
    if body.len() < w * h * nc * bps {
        return Err("PNM: short data".into());
    }
    let mut planes = vec![
        Plane {
            w,
            h,
            data: Vec::with_capacity(w * h)
        };
        nc
    ];
    for i in 0..w * h {
        for (c, p) in planes.iter_mut().enumerate() {
            let o = (i * nc + c) * bps;
            let v = if bps == 2 {
                i64::from(u16::from_be_bytes([body[o], body[o + 1]]))
            } else {
                i64::from(body[o])
            };
            p.data.push(v);
        }
    }
    Ok(planes)
}

/// TIFF LZW (TIFF 6.0 section 13, with the "early change" code width rule).
fn lzw_decode(src: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut table: Vec<Vec<u8>> = (0..=255u8).map(|b| vec![b]).collect();
    table.push(Vec::new());
    table.push(Vec::new());
    let mut width = 9u32;
    let mut bitpos = 0usize;
    let mut prev: Option<Vec<u8>> = None;
    loop {
        if bitpos + width as usize > src.len() * 8 {
            break;
        }
        let mut code = 0usize;
        for _ in 0..width {
            let bit = (src[bitpos / 8] >> (7 - bitpos % 8)) & 1;
            code = (code << 1) | bit as usize;
            bitpos += 1;
        }
        if code == 257 {
            break;
        }
        if code == 256 {
            table.truncate(258);
            width = 9;
            prev = None;
            continue;
        }
        let entry = if code < table.len() && code != 256 && code != 257 {
            table[code].clone()
        } else if code == table.len() {
            let mut p = prev.clone().ok_or("LZW: bad first code")?;
            p.push(p[0]);
            p
        } else {
            return Err("LZW: bad code".into());
        };
        out.extend_from_slice(&entry);
        if let Some(mut p) = prev.take() {
            p.push(entry[0]);
            table.push(p);
        }
        prev = Some(entry);
        if table.len() + 1 >= (1 << width) && width < 12 {
            width += 1;
        }
    }
    Ok(out)
}

/// Baseline TIFF: 8-bit chunky samples, uncompressed or LZW, optional
/// horizontal predictor. Returns one plane per sample.
fn read_tiff(path: &Path) -> Result<Vec<Plane>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let be = match b.get(..2) {
        Some(b"MM") => true,
        Some(b"II") => false,
        _ => return Err("TIFF: bad byte order".into()),
    };
    let ifd = rd_u32(&b, 4, be).ok_or("TIFF: short")? as usize;
    let n = rd_u16(&b, ifd, be).ok_or("TIFF: short")? as usize;
    let mut tag = std::collections::HashMap::new();
    for k in 0..n {
        let e = ifd + 2 + 12 * k;
        let id = rd_u16(&b, e, be).ok_or("TIFF: short")?;
        let ty = rd_u16(&b, e + 2, be).ok_or("TIFF: short")?;
        let count = rd_u32(&b, e + 4, be).ok_or("TIFF: short")? as usize;
        let size = match ty {
            3 => 2,
            4 => 4,
            _ => 1,
        };
        let base = if count * size <= 4 {
            e + 8
        } else {
            rd_u32(&b, e + 8, be).ok_or("TIFF: short")? as usize
        };
        let mut vals = Vec::with_capacity(count);
        for i in 0..count {
            let v = match ty {
                3 => u32::from(rd_u16(&b, base + 2 * i, be).ok_or("TIFF: short")?),
                4 => rd_u32(&b, base + 4 * i, be).ok_or("TIFF: short")?,
                _ => u32::from(*b.get(base + i).ok_or("TIFF: short")?),
            };
            vals.push(v);
        }
        tag.insert(id, vals);
    }
    let get = |id: u16, d: u32| tag.get(&id).and_then(|v| v.first().copied()).unwrap_or(d);
    let w = get(256, 0) as usize;
    let h = get(257, 0) as usize;
    let spp = get(277, 1) as usize;
    let comp = get(259, 1);
    let pred = get(317, 1);
    if tag.get(&258).is_some_and(|v| v.iter().any(|&x| x != 8)) {
        return Err("TIFF: only 8-bit samples supported".into());
    }
    if get(284, 1) != 1 {
        return Err("TIFF: planar configuration 2 unsupported".into());
    }
    let offs = tag.get(&273).ok_or("TIFF: no strips")?;
    let lens = tag.get(&279).ok_or("TIFF: no strip lengths")?;
    let rps = get(278, h as u32) as usize;
    let mut raw = Vec::with_capacity(w * h * spp);
    for (&o, &l) in offs.iter().zip(lens) {
        let s = b
            .get(o as usize..o as usize + l as usize)
            .ok_or("TIFF: strip out of range")?;
        match comp {
            1 => raw.extend_from_slice(s),
            5 => {
                let mut d = lzw_decode(s)?;
                if pred == 2 {
                    for row in d.chunks_mut(w * spp) {
                        for i in spp..row.len() {
                            row[i] = row[i].wrapping_add(row[i - spp]);
                        }
                    }
                }
                let _ = rps;
                raw.extend_from_slice(&d);
            }
            c => return Err(format!("TIFF: compression {c} unsupported")),
        }
    }
    if raw.len() < w * h * spp {
        return Err(format!("TIFF: short data {} < {}", raw.len(), w * h * spp));
    }
    Ok((0..spp)
        .map(|c| Plane {
            w,
            h,
            data: (0..w * h).map(|i| i64::from(raw[i * spp + c])).collect(),
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Colour handling for JP2 / extra tests
// ---------------------------------------------------------------------------

/// Upsample component `c` to the `w x h` image area at origin `(x0, y0)` by
/// sample replication (nearest preceding sample on the reference grid).
/// Reference-grid positions before the component's first sample are 0, as in
/// `opj_decompress -upsample` (the Kakadu reference images agree).
fn upsample(img: &Image, c: usize) -> Plane {
    let comp = &img.components[c];
    let (w, h) = (img.width as usize, img.height as usize);
    let (dx, dy) = (comp.dx.max(1) as usize, comp.dy.max(1) as usize);
    let (x0, y0) = (img.x0 as usize, img.y0 as usize);
    let cx0 = x0.div_ceil(dx);
    let cy0 = y0.div_ceil(dy);
    let cw = comp.width as usize;
    let ch = comp.height as usize;
    let mut data = Vec::with_capacity(w * h);
    for y in 0..h {
        let sy = ((y0 + y) / dy)
            .saturating_sub(cy0)
            .min(ch.saturating_sub(1));
        for x in 0..w {
            if y0 + y < cy0 * dy || x0 + x < cx0 * dx {
                data.push(0);
                continue;
            }
            let sx = ((x0 + x) / dx)
                .saturating_sub(cx0)
                .min(cw.saturating_sub(1));
            data.push(i64::from(comp.data[sy * cw + sx]));
        }
    }
    Plane { w, h, data }
}

/// sYCC -> sRGB (T.800 Annex M / IEC 61966-2-1 Amd 1), as OpenJPEG's
/// `sycc_to_rgb`.
fn sycc_to_rgb(p: &mut [Plane], prec: u32) {
    let offset = 1i64 << (prec - 1);
    let upb = (1i64 << prec) - 1;
    for i in 0..p[0].data.len() {
        let y = p[0].data[i];
        let cb = p[1].data[i] - offset;
        let cr = p[2].data[i] - offset;
        let (cbf, crf) = (cb as f64, cr as f64);
        let r = y + (1.402 * crf) as i64;
        let g = y - (0.344 * cbf + 0.714 * crf) as i64;
        let b = y + (1.772 * cbf) as i64;
        p[0].data[i] = r.clamp(0, upb);
        p[1].data[i] = g.clamp(0, upb);
        p[2].data[i] = b.clamp(0, upb);
    }
}

/// A tone reproduction curve from an ICC `curv` or `para` tag.
enum Trc {
    Gamma(f64),
    Table(Vec<f64>),
    Para(u16, [f64; 7]),
}

impl Trc {
    fn eval(&self, x: f64) -> f64 {
        match self {
            Trc::Gamma(g) => x.powf(*g),
            Trc::Table(t) => {
                if t.len() == 1 {
                    return t[0];
                }
                let f = x.clamp(0.0, 1.0) * (t.len() - 1) as f64;
                let i = (f.floor() as usize).min(t.len() - 2);
                let fr = f - i as f64;
                t[i] * (1.0 - fr) + t[i + 1] * fr
            }
            Trc::Para(ty, p) => {
                let (g, a, b, c, d, e, f) = (p[0], p[1], p[2], p[3], p[4], p[5], p[6]);
                match ty {
                    0 => x.powf(g),
                    1 => {
                        if x >= -b / a {
                            (a * x + b).powf(g)
                        } else {
                            0.0
                        }
                    }
                    2 => {
                        if x >= -b / a {
                            (a * x + b).powf(g) + c
                        } else {
                            c
                        }
                    }
                    3 => {
                        if x >= d {
                            (a * x + b).powf(g)
                        } else {
                            c * x
                        }
                    }
                    _ => {
                        if x >= d {
                            (a * x + b).powf(g) + e
                        } else {
                            c * x + f
                        }
                    }
                }
            }
        }
    }
}

struct Icc {
    gray: bool,
    trc: Vec<Trc>,
    /// Columns rXYZ, gXYZ, bXYZ (PCS, D50).
    m: [[f64; 3]; 3],
}

fn s15(b: &[u8], o: usize) -> Option<f64> {
    Some(rd_u32(b, o, true)? as i32 as f64 / 65536.0)
}

fn parse_icc(p: &[u8]) -> Result<Icc, String> {
    let cs = p.get(16..20).ok_or("ICC: short")?;
    let gray = match cs {
        b"GRAY" => true,
        b"RGB " => false,
        _ => {
            return Err(format!(
                "ICC: colour space {:?}",
                String::from_utf8_lossy(cs)
            ))
        }
    };
    let n = rd_u32(p, 128, true).ok_or("ICC: short")? as usize;
    let mut tags = std::collections::HashMap::new();
    for i in 0..n {
        let e = 132 + 12 * i;
        let sig = p.get(e..e + 4).ok_or("ICC: short")?.to_vec();
        let off = rd_u32(p, e + 4, true).ok_or("ICC: short")? as usize;
        let len = rd_u32(p, e + 8, true).ok_or("ICC: short")? as usize;
        tags.insert(sig, p.get(off..off + len).ok_or("ICC: tag out of range")?);
    }
    let trc = |sig: &[u8]| -> Result<Trc, String> {
        let t = *tags
            .get(sig)
            .ok_or_else(|| format!("ICC: no {}", String::from_utf8_lossy(sig)))?;
        match t.get(..4) {
            Some(b"curv") => {
                let n = rd_u32(t, 8, true).ok_or("ICC: short curv")? as usize;
                if n == 0 {
                    Ok(Trc::Gamma(1.0))
                } else if n == 1 {
                    Ok(Trc::Gamma(
                        f64::from(rd_u16(t, 12, true).ok_or("ICC")?) / 256.0,
                    ))
                } else {
                    let mut v = Vec::with_capacity(n);
                    for i in 0..n {
                        v.push(f64::from(rd_u16(t, 12 + 2 * i, true).ok_or("ICC")?) / 65535.0);
                    }
                    Ok(Trc::Table(v))
                }
            }
            Some(b"para") => {
                let ty = rd_u16(t, 8, true).ok_or("ICC")?;
                let np = [1, 3, 4, 5, 7][usize::from(ty.min(4))];
                let mut pr = [0.0; 7];
                for (i, x) in pr.iter_mut().enumerate().take(np) {
                    *x = s15(t, 12 + 4 * i).ok_or("ICC")?;
                }
                Ok(Trc::Para(ty, pr))
            }
            _ => Err("ICC: unsupported TRC type".into()),
        }
    };
    let xyz = |sig: &[u8]| -> Result<[f64; 3], String> {
        let t = *tags.get(sig).ok_or("ICC: no colorant")?;
        Ok([
            s15(t, 8).ok_or("ICC")?,
            s15(t, 12).ok_or("ICC")?,
            s15(t, 16).ok_or("ICC")?,
        ])
    };
    if gray {
        Ok(Icc {
            gray,
            trc: vec![trc(b"kTRC")?],
            m: [[0.0; 3]; 3],
        })
    } else {
        let (r, g, b) = (xyz(b"rXYZ")?, xyz(b"gXYZ")?, xyz(b"bXYZ")?);
        Ok(Icc {
            gray,
            trc: vec![trc(b"rTRC")?, trc(b"gTRC")?, trc(b"bTRC")?],
            m: [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]],
        })
    }
}

#[allow(clippy::needless_range_loop)]
fn inv3(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let d = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let (a, b) = ((j + 1) % 3, (j + 2) % 3);
            let (c, e) = ((i + 1) % 3, (i + 2) % 3);
            r[i][j] = (m[a][c] * m[b][e] - m[a][e] * m[b][c]) / d;
        }
    }
    r
}

fn srgb_encode(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    if l <= 0.003_130_8 {
        12.92 * l
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

/// Apply a matrix/TRC (or grey TRC) input profile, the JP2 restricted ICC
/// profile class (T.800 I.5.3.3.1), and convert to sRGB (D50-adapted sRGB
/// matrix, as littleCMS's built-in sRGB profile). Output keeps `prec`.
fn apply_icc(p: &mut Vec<Plane>, prec: u32, icc: &Icc) {
    let max = ((1u64 << prec) - 1) as f64;
    // sRGB primaries adapted to D50 (Bradford), as in littleCMS.
    let srgb_d50 = [
        [0.436_074_7, 0.385_064_9, 0.143_080_4],
        [0.222_504_5, 0.716_878_6, 0.060_616_9],
        [0.013_932_2, 0.097_104_5, 0.714_173_3],
    ];
    let to_rgb = inv3(srgb_d50);
    let n = p[0].data.len();
    if icc.gray {
        let mut out = vec![p[0].clone(), p[0].clone(), p[0].clone()];
        for i in 0..n {
            let y = icc.trc[0].eval(p[0].data[i] as f64 / max);
            let v = (srgb_encode(y) * max).round() as i64;
            for o in out.iter_mut() {
                o.data[i] = v;
            }
        }
        *p = out;
        return;
    }
    for i in 0..n {
        let lin: Vec<f64> = (0..3)
            .map(|c| icc.trc[c].eval(p[c].data[i] as f64 / max))
            .collect();
        let xyz: Vec<f64> = (0..3)
            .map(|r| icc.m[r][0] * lin[0] + icc.m[r][1] * lin[1] + icc.m[r][2] * lin[2])
            .collect();
        for c in 0..3 {
            let l = to_rgb[c][0] * xyz[0] + to_rgb[c][1] * xyz[1] + to_rgb[c][2] * xyz[2];
            p[c].data[i] = (srgb_encode(l) * max).round() as i64;
        }
    }
}

/// Scale a `prec`-bit plane to 8 bits, as `opj_decompress -p 8S`.
fn scale_to_8(p: &mut Plane, prec: u32) {
    if prec > 8 {
        for v in p.data.iter_mut() {
            *v >>= prec - 8;
        }
    } else if prec < 8 {
        let num = 255i64;
        let den = (1i64 << prec) - 1;
        for v in p.data.iter_mut() {
            *v = *v * num / den;
        }
    }
}

/// JP2 test output: 3 x 8-bit sRGB planes at full image resolution.
fn jp2_rgb(img: &Image, icc: Option<&[u8]>) -> Result<Vec<Plane>, String> {
    let nc = img.components.len();
    let prec = u32::from(img.components[0].precision);
    let use_c = if nc >= 3 { 3 } else { 1 };
    let mut p: Vec<Plane> = (0..use_c).map(|c| upsample(img, c)).collect();
    // Unsigned output: shift signed samples.
    for (c, pl) in p.iter_mut().enumerate() {
        let comp = &img.components[c];
        if comp.signed {
            let off = 1i64 << (comp.precision - 1);
            pl.data.iter_mut().for_each(|v| *v += off);
        }
    }
    if let Some(icc) = icc {
        let prof = parse_icc(icc)?;
        if use_c == 3 && img.color_space == ColorSpace::Sycc {
            sycc_to_rgb(&mut p, prec);
        }
        apply_icc(&mut p, prec, &prof);
    } else if use_c == 3 && img.color_space == ColorSpace::Sycc {
        sycc_to_rgb(&mut p, prec);
    }
    if p.len() == 1 {
        p = vec![p[0].clone(), p[0].clone(), p[0].clone()];
    }
    for (c, pl) in p.iter_mut().enumerate() {
        let pr = if icc.is_some() {
            prec
        } else {
            u32::from(img.components[c.min(use_c - 1)].precision)
        };
        scale_to_8(pl, pr);
    }
    Ok(p)
}

// ---------------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------------

struct CompResult {
    peak: i64,
    mse: f64,
    peak_lim: f64,
    mse_lim: f64,
    ok: bool,
    note: String,
}

fn compare(a: &Plane, r: &Plane, peak_lim: f64, mse_lim: f64) -> CompResult {
    if a.w != r.w || a.h != r.h {
        return CompResult {
            peak: -1,
            mse: f64::NAN,
            peak_lim,
            mse_lim,
            ok: false,
            note: format!("size {}x{} != ref {}x{}", a.w, a.h, r.w, r.h),
        };
    }
    let mut peak = 0i64;
    let mut se = 0f64;
    for (x, y) in a.data.iter().zip(&r.data) {
        let d = (x - y).abs();
        peak = peak.max(d);
        se += (d as f64) * (d as f64);
    }
    let mse = se / (a.data.len().max(1) as f64);
    CompResult {
        peak,
        mse,
        peak_lim,
        mse_lim,
        ok: peak as f64 <= peak_lim && mse <= mse_lim + 1e-9,
        note: String::new(),
    }
}

fn plane_of(img: &Image, c: usize) -> Plane {
    let comp = &img.components[c];
    Plane {
        w: comp.width as usize,
        h: comp.height as usize,
        data: comp.data.iter().map(|&v| i64::from(v)).collect(),
    }
}

fn find_ref(dir: &Path, base: &str, comp: Option<usize>, ext: &str) -> Option<PathBuf> {
    let names: Vec<String> = match comp {
        Some(c) => vec![format!("{base}_{c}.{ext}"), format!("{base}-{c}.{ext}")],
        None => vec![format!("{base}.{ext}")],
    };
    names.into_iter().map(|n| dir.join(n)).find(|p| p.exists())
}

fn lim(v: &[f64], i: usize) -> f64 {
    v[i.min(v.len() - 1)]
}

/// Class 0 test (T.803 C.2.1, procedure as reconstructed from the reference
/// images, see the module documentation): component 0 only, before the
/// inverse multiple component transformation, at the table's resolution
/// reduction; when the reference is smaller than the reduced image only the
/// top-left window of the reference's size is decoded (a region decode);
/// samples of more than 8 bits are compared after a right shift to 8 bits.
fn class0(bytes: &[u8], test: &Test, rp: &Plane, threads: usize) -> Result<CompResult, String> {
    let r = test.reduce;
    let mut dec = Decoder::new().threads(threads).reduce(r).components(&[0]);
    let info = dec.inspect(bytes).map_err(|e| format!("inspect: {e}"))?;
    let c0 = info.components.first().ok_or("no components")?;
    let (dx, dy) = (c0.dx.max(1), c0.dy.max(1));
    // Reduced component-0 extent (T.800 B.2, B.5).
    let cx0 = info.x0.div_ceil(dx);
    let cy0 = info.y0.div_ceil(dy);
    let rw = ((cx0 + c0.width).div_ceil(1 << r) - cx0.div_ceil(1 << r)) as usize;
    let rh = ((cy0 + c0.height).div_ceil(1 << r) - cy0.div_ceil(1 << r)) as usize;
    if rw > rp.w || rh > rp.h {
        let w = ((rp.w as u32 * dx) << r).min(info.width);
        let h = ((rp.h as u32 * dy) << r).min(info.height);
        dec = dec.region(info.x0, info.y0, w, h);
    }
    let img = dec.decode(bytes).map_err(|e| format!("decode: {e}"))?;
    let mut p = plane_of(&img, 0);
    let prec = u32::from(img.components[0].precision);
    if prec > 8 {
        p.data.iter_mut().for_each(|v| *v >>= prec - 8);
    }
    Ok(compare(&p, rp, test.peak[0], test.mse[0]))
}

/// Run one test; returns per-component results or an error string.
fn run(
    test: &Test,
    input: &Path,
    baseline: &Path,
    threads: usize,
) -> Result<Vec<CompResult>, String> {
    let path = input.join(&test.input);
    let bytes =
        std::fs::read(&path).map_err(|e| format!("missing input {}: {e}", path.display()))?;
    let dec = Decoder::new().threads(threads).reduce(test.reduce);
    let info = dec.inspect(&bytes).map_err(|e| format!("inspect: {e}"))?;
    let img = if test.kind == Kind::Class0 {
        None
    } else {
        Some(dec.decode(&bytes).map_err(|e| format!("decode: {e}"))?)
    };
    let img = img.as_ref();
    let mut out = Vec::new();
    match test.kind {
        Kind::Class0 => {
            let r = find_ref(baseline, &test.reference, None, "pgx")
                .ok_or_else(|| format!("missing reference {}.pgx", test.reference))?;
            let rp = read_pgx(&r)?;
            out.push(class0(&bytes, test, &rp, threads)?);
        }
        Kind::Class1 => {
            let img = img.ok_or("no image")?;
            for c in 0..img.components.len() {
                let Some(r) = find_ref(baseline, &test.reference, Some(c), "pgx") else {
                    if c == 0 {
                        return Err(format!("missing reference {}_0.pgx", test.reference));
                    }
                    break;
                };
                let rp = read_pgx(&r)?;
                out.push(compare(
                    &plane_of(img, c),
                    &rp,
                    lim(&test.peak, c),
                    lim(&test.mse, c),
                ));
            }
        }
        Kind::Jp2 => {
            let r = find_ref(baseline, &test.reference, None, "tif")
                .ok_or_else(|| format!("missing reference {}.tif", test.reference))?;
            let rp = read_tiff(&r)?;
            let img = img.ok_or("no image")?;
            let ours = jp2_rgb(img, info.icc_profile.as_deref())?;
            for c in 0..3.min(rp.len()) {
                out.push(compare(
                    &ours[c],
                    &rp[c],
                    lim(&test.peak, c),
                    lim(&test.mse, c),
                ));
            }
        }
        Kind::Extra => {
            let refs: Vec<Plane> = if let Some(r) = find_ref(baseline, &test.reference, None, "ppm")
            {
                read_pnm(&r)?
            } else {
                let mut v = Vec::new();
                for c in 0.. {
                    let Some(r) = find_ref(baseline, &test.reference, Some(c), "pgm") else {
                        break;
                    };
                    v.extend(read_pnm(&r)?);
                }
                if v.is_empty() {
                    return Err(format!("missing reference {}.ppm", test.reference));
                }
                v
            };
            let img = img.ok_or("no image")?;
            // OpenJPEG's tests decode the Kakadu files with `-upsample` and
            // the Richter files without, which leaves equally sub-sampled
            // components (all by 2) at their own size.
            let same = !test.input.ends_with(".j2c")
                && img.components.iter().all(|c| {
                    (c.width, c.height) == (img.components[0].width, img.components[0].height)
                });
            let mut ours: Vec<Plane> = (0..img.components.len())
                .map(|c| {
                    if same {
                        plane_of(img, c)
                    } else {
                        upsample(img, c)
                    }
                })
                .collect();
            if img.components.len() >= 3 && img.color_space == ColorSpace::Sycc {
                let prec = u32::from(img.components[0].precision);
                sycc_to_rgb(&mut ours, prec);
            }
            if let Some(icc) = info.icc_profile.as_deref() {
                let prec = u32::from(img.components[0].precision);
                apply_icc(&mut ours, prec, &parse_icc(icc)?);
            }
            if refs.len() == 3 && ours.len() == 1 {
                ours = vec![ours[0].clone(), ours[0].clone(), ours[0].clone()];
            }
            for c in 0..refs.len().min(ours.len()) {
                out.push(compare(
                    &ours[c],
                    &refs[c],
                    lim(&test.peak, c),
                    lim(&test.mse, c),
                ));
            }
            if refs.len() > ours.len() {
                return Err(format!(
                    "{} reference planes, {} decoded",
                    refs.len(),
                    ours.len()
                ));
            }
        }
    }
    Ok(out)
}

/// Diagnostic: for a class-0 test, try reduce levels, MCT on/off, top-left
/// crops and down-shifts to 8 bits, and report the closest decodes.
fn search(test: &Test, input: &Path, baseline: &Path) {
    let Ok(bytes) = std::fs::read(input.join(&test.input)) else {
        return;
    };
    let Some(r) = find_ref(baseline, &test.reference, None, "pgx") else {
        return;
    };
    let Ok(rp) = read_pgx(&r) else { return };
    let Ok(info) = Decoder::new().inspect(&bytes) else {
        return;
    };
    for red in 0..info.num_resolutions {
        for mct in [true, false] {
            let mut d = Decoder::new().reduce(red);
            if !mct {
                d = d.components(&[0]);
            }
            let Ok(img) = d.decode(&bytes) else { continue };
            let full = plane_of(&img, 0);
            if full.w < rp.w || full.h < rp.h {
                continue;
            }
            let prec = u32::from(img.components[0].precision);
            for shift in [0, prec.saturating_sub(8)] {
                let mut crop = Plane {
                    w: rp.w,
                    h: rp.h,
                    data: Vec::new(),
                };
                for y in 0..rp.h {
                    for x in 0..rp.w {
                        crop.data.push(full.data[y * full.w + x] >> shift);
                    }
                }
                let c = compare(&crop, &rp, 0.0, 0.0);
                println!(
                    "    search r{red} mct={mct} crop={} shift={shift}: peak {} mse {:.4}",
                    full.w != rp.w || full.h != rp.h,
                    c.peak,
                    c.mse
                );
            }
        }
    }
}

fn main() {
    let mut input = None;
    let mut baseline = None;
    let mut sets: Vec<String> = vec!["c0".into(), "c1".into(), "jp2".into(), "extra".into()];
    let mut only: Option<String> = None;
    let mut threads = 0usize;
    let mut fail_fast = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--input" => input = args.next().map(PathBuf::from),
            "--baseline" => baseline = args.next().map(PathBuf::from),
            "--set" => {
                sets = args
                    .next()
                    .unwrap_or_default()
                    .split(',')
                    .map(str::to_string)
                    .collect()
            }
            "--only" => only = args.next(),
            "--threads" => threads = args.next().and_then(|s| s.parse().ok()).unwrap_or(0),
            "--fail-fast" => fail_fast = true,
            _ => {
                eprintln!("usage: conformance --input DIR --baseline DIR [--set c0,c1,jp2,extra] [--only SUBSTR] [--threads N] [--fail-fast]");
                std::process::exit(2);
            }
        }
    }
    let (Some(input), Some(baseline)) = (input, baseline) else {
        eprintln!("--input and --baseline are required");
        std::process::exit(2);
    };
    let mut total = 0;
    let mut failed = 0;
    println!(
        "{:<22} {:<6} {:>4}  peak/limit  mse/limit",
        "test", "result", "comp"
    );
    for test in tests() {
        let set = match test.kind {
            Kind::Class0 => "c0",
            Kind::Class1 => "c1",
            Kind::Jp2 => "jp2",
            Kind::Extra => "extra",
        };
        if !sets.iter().any(|s| s == set) {
            continue;
        }
        if only
            .as_ref()
            .is_some_and(|o| !test.name.contains(o.as_str()))
        {
            continue;
        }
        total += 1;
        let res = run(&test, &input, &baseline, threads);
        let ok = matches!(&res, Ok(v) if !v.is_empty() && v.iter().all(|c| c.ok));
        if !ok {
            failed += 1;
        }
        let tag = if ok { "PASS" } else { "FAIL" };
        let red = if test.reduce > 0 {
            format!(" (reduce {})", test.reduce)
        } else {
            String::new()
        };
        match res {
            Err(e) => println!("{:<22} {tag:<6}       {e}{red}", test.name),
            Ok(v) => {
                let parts: Vec<String> = v
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        if c.note.is_empty() {
                            format!(
                                "c{i}: {}/{} {:.4}/{}{}",
                                c.peak,
                                c.peak_lim,
                                c.mse,
                                c.mse_lim,
                                if c.ok { "" } else { " !" }
                            )
                        } else {
                            format!("c{i}: {} !", c.note)
                        }
                    })
                    .collect();
                println!(
                    "{:<22} {tag:<6} {:>4}  {}{red}",
                    test.name,
                    v.len(),
                    parts.join("; ")
                );
            }
        }
        if !ok && test.kind == Kind::Class0 && std::env::var_os("CONF_SEARCH").is_some() {
            search(&test, &input, &baseline);
        }
        if fail_fast && !ok {
            break;
        }
    }
    println!("\n{} / {} passed", total - failed, total);
    std::process::exit(if failed == 0 { 0 } else { 1 });
}
