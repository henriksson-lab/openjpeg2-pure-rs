//! ITU-T T.801 | ISO/IEC 15444-2 (JPEG 2000 Part 2) component and sample
//! extensions, decoder side.
//!
//! Clause references are to ITU-T Rec. T.801 (08/2002):
//! - Annex A.3: the DCO, VMS, CBD, MCT, MCC, MCO and NLT marker segments,
//!   A.2.4 the extended quantization styles of QCD/QCC.
//! - Annex B: variable DC offset.
//! - Annex C: variable scalar (deadzone) quantization.
//! - Annex D: trellis coded quantization (TCQ) dequantization.
//! - Annex E: visual masking.
//! - Annex J: multiple component transformations (array-based dependency and
//!   decorrelation transforms, reversible and irreversible, and the
//!   wavelet-based transform with the T.800 5-3 / 9-7 kernels), component
//!   collections and transform stages.
//! - Annex K: non-linear point transformations (gamma and LUT style).
//!
//! The marker segments are parsed into [`Part2Tcp`] (one per tile coding
//! parameter set; the tile's copy starts as a clone of the main header's, so
//! tile-part header segments override main header ones as the precedence rules
//! require). The per-tile reconstruction runs after the inverse 2-D wavelet
//! transform ([`run_components`]).

use std::sync::Arc;

/// Rsiz bits (Table A.2).
pub const RSIZ_PART2: u16 = 0x8000;
/// Rsiz: Part 2 with the arbitrary decomposition style capability (T.801
/// Table A.2).
pub const RSIZ_PART2_ADS: u16 = 0x8020;
pub const RSIZ_DCO: u16 = 0x0001;
pub const RSIZ_VSQ: u16 = 0x0002;
pub const RSIZ_TCQ: u16 = 0x0004;
pub const RSIZ_VMS: u16 = 0x0008;
pub const RSIZ_MCT: u16 = 0x0100;
pub const RSIZ_NLT: u16 = 0x0200;
pub const RSIZ_ROI: u16 = 0x0400;
pub const RSIZ_PPQ: u16 = 0x0800;

/// Largest component count of a codestream (SIZ, CBD, MCC: 1..=16384).
const MAX_COMPS: usize = 16384;

/// Error from Part 2 marker parsing or reconstruction: a message for the
/// event reporter.
pub type P2Result<T> = Result<T, String>;

fn be(data: &[u8], off: &mut usize, n: usize) -> P2Result<u64> {
    let end = off
        .checked_add(n)
        .filter(|&e| e <= data.len())
        .ok_or_else(|| "marker segment too short".to_string())?;
    let v = data[*off..end]
        .iter()
        .fold(0u64, |a, &b| (a << 8) | u64::from(b));
    *off = end;
    Ok(v)
}

/// One MCT marker segment, or series of them (A.3.7).
#[derive(Clone, Debug)]
pub struct MctArray {
    /// Array index (1..=255) from Imct.
    pub index: u8,
    /// 0 dependency, 1 decorrelation, 2 offset (Table A.33).
    pub atype: u8,
    /// 0 i16, 1 i32, 2 f32, 3 f64.
    pub etype: u8,
    /// Ymct: index of the last segment of the series.
    pub ymct: u16,
    /// Zmct expected for the next segment of the series.
    pub next_z: u32,
    /// Header the series was read in (0 main, 1 tile-part).
    pub tag: u8,
    /// Concatenated SPmct bytes.
    pub data: Arc<Vec<u8>>,
}

/// One MCC marker segment, or series of them (A.3.8).
#[derive(Clone, Debug)]
pub struct MccSeries {
    pub index: u8,
    pub ymcc: u16,
    pub qmcc: u16,
    pub next_z: u32,
    pub tag: u8,
    /// Concatenated collection bytes (after Zmcc/Imcc/Ymcc/Qmcc).
    pub data: Arc<Vec<u8>>,
}

/// Non-linearity type (Table A.44).
#[derive(Clone, Debug)]
pub enum NltKind {
    /// Tnlt = 0: no transformation.
    None,
    /// Tnlt = 1, Table A.45.
    Gamma { e: f64, s: f64, t: f64, a: f64, b: f64 },
    /// Tnlt = 2, Table A.46.
    Lut {
        dmin: f64,
        dmax: f64,
        ptval: u8,
        values: Arc<Vec<u32>>,
    },
    /// A reserved Tnlt value: ignored (the capability is "useful", not
    /// required, Table A.2 note c).
    Reserved(u8),
}

/// NLT marker segment (A.3.10).
#[derive(Clone, Debug)]
pub struct Nlt {
    /// Cnlt: component index or 65535 for all.
    pub comp: u16,
    /// BDnlt: sign bit 7, depth - 1 in bits 0..6.
    pub bd: u8,
    pub kind: NltKind,
    pub tag: u8,
}

/// VMS marker segment (A.3.2, E.3).
#[derive(Clone, Copy, Debug)]
pub struct Vms {
    pub comp: u16,
    pub minlevel: u8,
    pub respect_block_boundaries: bool,
    pub win_width: u8,
    pub bits_retained: u8,
    pub alpha: f64,
    pub beta: f64,
    pub tag: u8,
}

/// Part 2 component/sample parameters of a main header or tile.
#[derive(Clone, Debug, Default)]
pub struct Part2Tcp {
    pub mct: Vec<MctArray>,
    pub mcc: Vec<MccSeries>,
    /// MCO: the MCC index of each inverse transform stage.
    pub mco: Option<Vec<u8>>,
    /// DCO offsets, one per codestream component.
    pub dco: Option<Arc<Vec<f64>>>,
    pub nlt: Vec<Nlt>,
    pub vms: Vec<Vms>,
    /// CBD: BDcbd per reconstructed image component (main header only).
    pub cbd: Option<Arc<Vec<u8>>>,
}

/// Extended quantization of one tile-component (A.2.4, Annexes C and D).
#[derive(Clone, Debug, Default)]
pub struct QuantExt {
    /// Trellis coded quantization (Sqcx 9 or 10).
    pub tcq: bool,
    /// Deadzone adjustment nz_b per step-size index; a single entry applies
    /// to every sub-band (derived deadzone, Equation C-2).
    pub nz: Vec<f32>,
}

impl QuantExt {
    /// nz for the step-size index `band` (0 when not signalled).
    pub fn nz_for(&self, band: usize) -> f32 {
        match self.nz.len() {
            0 => 0.0,
            1 => self.nz[0],
            _ => self.nz.get(band).copied().unwrap_or(0.0),
        }
    }
}

/// Precision and signedness from a BDcbd / BDnlt byte (Tables A.31, A.43):
/// depth 1..=38. Depths above 31 cannot be held in the i32 image samples and
/// are rejected.
pub fn bd_to_prec(bd: u8) -> P2Result<(u32, bool)> {
    let prec = u32::from(bd & 0x7f) + 1;
    if prec > 38 {
        return Err(format!("reserved bit depth value {}", bd & 0x7f));
    }
    if prec > 31 {
        return Err(format!("bit depth {prec} exceeds the supported 31 bits"));
    }
    Ok((prec, bd & 0x80 != 0))
}

// ---------------------------------------------------------------------------
// Marker segment parsing. `data` is the segment body after the length field;
// `tag` is 0 in the main header and 1 in a tile-part header.
// ---------------------------------------------------------------------------

/// MCT (A.3.7, Table A.32/A.33).
pub fn parse_mct(p2: &mut Part2Tcp, data: &[u8], tag: u8) -> P2Result<()> {
    let mut off = 0;
    let z = be(data, &mut off, 2)? as u32;
    let imct = be(data, &mut off, 2)? as u16;
    let index = (imct & 0xff) as u8;
    let atype = ((imct >> 8) & 3) as u8;
    let etype = ((imct >> 10) & 3) as u8;
    if index == 0 {
        return Err("MCT array index 0 is reserved".into());
    }
    if atype == 3 {
        return Err("reserved MCT array type".into());
    }
    if imct & 0xf000 != 0 {
        return Err("reserved bits set in Imct".into());
    }
    let pos = p2
        .mct
        .iter()
        .position(|m| m.index == index && m.atype == atype);
    if z == 0 {
        let ymct = be(data, &mut off, 2)? as u16;
        let rec = MctArray {
            index,
            atype,
            etype,
            ymct,
            next_z: 1,
            tag,
            data: Arc::new(data[off..].to_vec()),
        };
        match pos {
            Some(p) => p2.mct[p] = rec,
            None => {
                if p2.mct.len() >= 3 * 255 {
                    return Err("too many MCT arrays".into());
                }
                p2.mct.push(rec);
            }
        }
        return Ok(());
    }
    let Some(p) = pos else {
        return Err(format!("MCT segment Zmct={z} without a first segment"));
    };
    let rec = &mut p2.mct[p];
    if rec.tag != tag || rec.next_z != z || z > u32::from(rec.ymct) || rec.etype != etype {
        return Err(format!("MCT segment Zmct={z} out of series order"));
    }
    let v = Arc::make_mut(&mut rec.data);
    v.try_reserve(data.len() - off)
        .map_err(|_| "out of memory for MCT array".to_string())?;
    v.extend_from_slice(&data[off..]);
    rec.next_z += 1;
    Ok(())
}

/// MCC (A.3.8, Table A.34). The collections are parsed when the series is
/// used ([`parse_collections`]).
pub fn parse_mcc(p2: &mut Part2Tcp, data: &[u8], tag: u8) -> P2Result<()> {
    let mut off = 0;
    let z = be(data, &mut off, 2)? as u32;
    let index = be(data, &mut off, 1)? as u8;
    let pos = p2.mcc.iter().position(|m| m.index == index);
    if z == 0 {
        let ymcc = be(data, &mut off, 2)? as u16;
        let qmcc = be(data, &mut off, 2)? as u16;
        if qmcc > 16383 {
            return Err("Qmcc out of range".into());
        }
        let rec = MccSeries {
            index,
            ymcc,
            qmcc,
            next_z: 1,
            tag,
            data: Arc::new(data[off..].to_vec()),
        };
        match pos {
            Some(p) => p2.mcc[p] = rec,
            None => p2.mcc.push(rec),
        }
        return Ok(());
    }
    let Some(p) = pos else {
        return Err(format!("MCC segment Zmcc={z} without a first segment"));
    };
    let rec = &mut p2.mcc[p];
    if rec.tag != tag || rec.next_z != z || z > u32::from(rec.ymcc) {
        return Err(format!("MCC segment Zmcc={z} out of series order"));
    }
    let v = Arc::make_mut(&mut rec.data);
    v.try_reserve(data.len() - off)
        .map_err(|_| "out of memory for MCC data".to_string())?;
    v.extend_from_slice(&data[off..]);
    rec.next_z += 1;
    Ok(())
}

/// MCO (A.3.9, Table A.40).
pub fn parse_mco(p2: &mut Part2Tcp, data: &[u8]) -> P2Result<()> {
    let mut off = 0;
    let n = be(data, &mut off, 1)? as usize;
    if data.len() != 1 + n {
        return Err("MCO length does not match Nmco".into());
    }
    p2.mco = Some(data[1..].to_vec());
    Ok(())
}

/// CBD (A.3.6, Tables A.29-A.31).
pub fn parse_cbd(p2: &mut Part2Tcp, data: &[u8]) -> P2Result<()> {
    let mut off = 0;
    let ncbd = be(data, &mut off, 2)? as usize;
    let n = ncbd & 0x7fff;
    if n == 0 || n > MAX_COMPS {
        return Err("CBD component count out of range".into());
    }
    let depths = if ncbd & 0x8000 != 0 {
        if data.len() != 3 {
            return Err("CBD length does not match Ncbd".into());
        }
        vec![data[2]; n]
    } else {
        if data.len() != 2 + n {
            return Err("CBD length does not match Ncbd".into());
        }
        data[2..].to_vec()
    };
    for &bd in &depths {
        bd_to_prec(bd).map_err(|e| format!("CBD: {e}"))?;
    }
    p2.cbd = Some(Arc::new(depths));
    Ok(())
}

/// DCO (A.3.1, Tables A.20/A.21).
pub fn parse_dco(p2: &mut Part2Tcp, data: &[u8], numcomps: u32) -> P2Result<()> {
    let mut off = 0;
    let sdco = be(data, &mut off, 1)?;
    let size = match sdco {
        0 => 1,
        1 => 2,
        2 => 4,
        3 => 8,
        _ => return Err("reserved Sdco value".into()),
    };
    if data.len() != 1 + size * numcomps as usize {
        return Err("DCO length does not match Csiz".into());
    }
    let mut offs = Vec::with_capacity(numcomps as usize);
    for _ in 0..numcomps {
        let raw = be(data, &mut off, size)?;
        offs.push(match sdco {
            0 => raw as f64,
            1 => f64::from(raw as u16 as i16),
            2 => f64::from(f32::from_bits(raw as u32)),
            _ => f64::from_bits(raw),
        });
    }
    if offs.iter().any(|v| !v.is_finite()) {
        return Err("non-finite DC offset".into());
    }
    p2.dco = Some(Arc::new(offs));
    Ok(())
}

/// NLT (A.3.10, Tables A.41-A.46).
pub fn parse_nlt(p2: &mut Part2Tcp, data: &[u8], tag: u8, numcomps: u32) -> P2Result<()> {
    let mut off = 0;
    let comp = be(data, &mut off, 2)? as u16;
    if comp != 65535 && u32::from(comp) >= numcomps.max(MAX_COMPS as u32).min(16384) {
        return Err("NLT component index out of range".into());
    }
    let bd = be(data, &mut off, 1)? as u8;
    let tnlt = be(data, &mut off, 1)? as u8;
    let fixed = |data: &[u8], off: &mut usize| -> P2Result<f64> {
        let int = be(data, off, 1)? as f64;
        let frac = be(data, off, 2)? as f64;
        Ok(int + frac / 65535.0)
    };
    let kind = match tnlt {
        0 => NltKind::None,
        1 => {
            if data.len() != 4 + 15 {
                return Err("NLT gamma length".into());
            }
            let e = fixed(data, &mut off)?;
            let s = fixed(data, &mut off)?;
            let t = fixed(data, &mut off)?;
            let a = fixed(data, &mut off)?;
            let b = fixed(data, &mut off)?;
            NltKind::Gamma { e, s, t, a, b }
        }
        2 => {
            let npoints = be(data, &mut off, 2)? as usize;
            if npoints == 0 || npoints > 8191 {
                return Err("NLT Npoints out of range".into());
            }
            let dmin = be(data, &mut off, 4)? as f64 / 4294967295.0;
            let dmax = be(data, &mut off, 4)? as f64 / 4294967295.0;
            let ptval = be(data, &mut off, 1)? as u8;
            let psi = match ptval {
                1..=8 => 1,
                9..=16 => 2,
                17..=32 => 4,
                _ => return Err("NLT PTval out of range".into()),
            };
            // Npoints holds the number of points minus one (Table A.46).
            if data.len() - off != (npoints + 1) * psi {
                return Err("NLT LUT length does not match Npoints".into());
            }
            if dmax <= dmin {
                return Err("NLT LUT requires Dmax > Dmin".into());
            }
            let mut values = Vec::with_capacity(npoints + 1);
            for _ in 0..=npoints {
                values.push(be(data, &mut off, psi)? as u32);
            }
            NltKind::Lut {
                dmin,
                dmax,
                ptval,
                values: Arc::new(values),
            }
        }
        t => NltKind::Reserved(t),
    };
    if !matches!(kind, NltKind::None | NltKind::Reserved(_)) {
        bd_to_prec(bd).map_err(|e| format!("NLT: {e}"))?;
    }
    let rec = Nlt {
        comp,
        bd,
        kind,
        tag,
    };
    match p2.nlt.iter().position(|n| n.comp == comp && n.tag == tag) {
        Some(p) => p2.nlt[p] = rec,
        None => {
            if p2.nlt.len() >= 2 * (MAX_COMPS + 1) {
                return Err("too many NLT marker segments".into());
            }
            p2.nlt.push(rec)
        }
    }
    Ok(())
}

/// VMS (A.3.2, Tables A.22-A.24).
pub fn parse_vms(p2: &mut Part2Tcp, data: &[u8], tag: u8) -> P2Result<()> {
    if data.len() != 7 {
        return Err("VMS length must be 9".into());
    }
    let mut off = 0;
    let comp = be(data, &mut off, 2)? as u16;
    if comp != 65535 && comp > 16383 {
        return Err("VMS component index out of range".into());
    }
    let svms = data[2];
    let minlevel = svms & 0x7f;
    if minlevel > 32 {
        return Err("VMS minlevel out of range".into());
    }
    let win_width = data[3];
    if win_width > 8 {
        return Err("VMS window width out of range".into());
    }
    let rec = Vms {
        comp,
        minlevel,
        respect_block_boundaries: svms & 0x80 != 0,
        win_width,
        bits_retained: data[4],
        alpha: f64::from(data[5]) / 128.0,
        beta: f64::from(data[6]) / 128.0,
        tag,
    };
    match p2.vms.iter().position(|v| v.comp == comp && v.tag == tag) {
        Some(p) => p2.vms[p] = rec,
        None => {
            if p2.vms.len() >= 2 * (MAX_COMPS + 1) {
                return Err("too many VMS marker segments".into());
            }
            p2.vms.push(rec)
        }
    }
    Ok(())
}

impl Part2Tcp {
    /// The NLT applying to component `c` (A.3.10 precedence: tile-part
    /// component > tile-part default > main component > main default).
    pub fn nlt_for(&self, c: usize) -> Option<&Nlt> {
        let pick = |tag: u8| {
            self.nlt
                .iter()
                .find(|n| n.tag == tag && usize::from(n.comp) == c && n.comp != 65535)
                .or_else(|| self.nlt.iter().find(|n| n.tag == tag && n.comp == 65535))
        };
        pick(1)
            .or_else(|| pick(0))
            .filter(|n| matches!(n.kind, NltKind::Gamma { .. } | NltKind::Lut { .. }))
    }

    /// The VMS parameters applying to component `c` (A.3.2 precedence).
    pub fn vms_for(&self, c: usize) -> Option<&Vms> {
        let pick = |tag: u8| {
            self.vms
                .iter()
                .find(|v| v.tag == tag && usize::from(v.comp) == c && v.comp != 65535)
                .or_else(|| self.vms.iter().find(|v| v.tag == tag && v.comp == 65535))
        };
        pick(1).or_else(|| pick(0))
    }
}

// ---------------------------------------------------------------------------
// Multiple component transformation (Annex J).
// ---------------------------------------------------------------------------

/// One component collection of an MCC marker segment (A.3.8).
#[derive(Clone, Debug)]
pub struct Collection {
    /// Xmcc & 3: 0 dependency, 1 decorrelation, 3 wavelet.
    pub xtype: u8,
    pub inputs: Vec<u16>,
    pub outputs: Vec<u16>,
    pub t: u32,
    pub o: u32,
}

/// Parse the collections of a complete MCC series (A.3.8).
pub fn parse_collections(mcc: &MccSeries) -> P2Result<Vec<Collection>> {
    if mcc.next_z != u32::from(mcc.ymcc) + 1 {
        return Err(format!("MCC {} series is incomplete", mcc.index));
    }
    let d = &mcc.data[..];
    let mut off = 0;
    let mut out = Vec::new();
    let read_list = |d: &[u8], off: &mut usize| -> P2Result<Vec<u16>> {
        let raw = be(d, off, 2)? as usize;
        let n = raw & 0x7fff;
        if n == 0 || n > MAX_COMPS {
            return Err("MCC component count out of range".into());
        }
        let w = if raw & 0x8000 != 0 { 2 } else { 1 };
        if d.len() - *off < n * w {
            return Err("MCC marker segment too short".into());
        }
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            let c = be(d, off, w)? as usize;
            if c >= MAX_COMPS {
                return Err("MCC component index out of range".into());
            }
            v.push(c as u16);
        }
        Ok(v)
    };
    for _ in 0..mcc.qmcc {
        let x = be(d, &mut off, 1)? as u8;
        let xtype = x & 3;
        if xtype == 2 || x & 0xfc != 0 {
            return Err("reserved MCC collection type".into());
        }
        let inputs = read_list(d, &mut off)?;
        let outputs = read_list(d, &mut off)?;
        let t = be(d, &mut off, 3)? as u32;
        let o = if xtype == 3 {
            be(d, &mut off, 4)? as u32
        } else {
            0
        };
        out.push(Collection {
            xtype,
            inputs,
            outputs,
            t,
            o,
        });
    }
    if off != d.len() {
        return Err("MCC marker segment has trailing bytes".into());
    }
    Ok(out)
}

/// The values of an MCT array as f64 (Table A.33 element types).
fn mct_values(m: &MctArray) -> P2Result<Vec<f64>> {
    if m.next_z != u32::from(m.ymct) + 1 {
        return Err(format!("MCT {} series is incomplete", m.index));
    }
    let size = match m.etype {
        0 => 2,
        1 | 2 => 4,
        _ => 8,
    };
    if !m.data.len().is_multiple_of(size) {
        return Err(format!("MCT {} data is not a whole number of elements", m.index));
    }
    let mut v = Vec::new();
    v.try_reserve_exact(m.data.len() / size)
        .map_err(|_| "out of memory for MCT array".to_string())?;
    for ch in m.data.chunks_exact(size) {
        let raw = ch.iter().fold(0u64, |a, &b| (a << 8) | u64::from(b));
        let x = match m.etype {
            0 => f64::from(raw as u16 as i16),
            1 => f64::from(raw as u32 as i32),
            2 => f64::from(f32::from_bits(raw as u32)),
            _ => f64::from_bits(raw),
        };
        if !x.is_finite() {
            return Err(format!("MCT {} holds a non-finite value", m.index));
        }
        v.push(x);
    }
    Ok(v)
}

/// A reconstructed (intermediate) component: `w * h` samples plus the
/// codestream component whose geometry it carries.
#[derive(Clone, Debug)]
pub struct Comp {
    pub v: Vec<f64>,
    pub geo: usize,
}

fn floor_div(a: i128, b: i128) -> i128 {
    let q = a / b;
    if a % b != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

/// floor((s + t/2) / t), the rounded partial sum of Equations J-4, J-5.
fn round_scaled(s: i128, t: i128) -> i128 {
    floor_div(2 * s + t, 2 * t)
}

fn to_int(x: f64) -> i128 {
    // Inputs of reversible transforms are integers; an irreversible
    // reconstruction feeding one is rounded to the nearest integer.
    x.round_ties_even() as i128
}

fn is_pow2(t: f64) -> bool {
    t >= 1.0 && t.fract() == 0.0 && (t as u64).is_power_of_two()
}

/// Inverse 1-D 5-3 reversible synthesis of a signal with first index `i0`
/// (T.800 F.3.6, F.3.7, F.3.8.1).
fn sr53(y: &[i128], i0: i64) -> Vec<i128> {
    let n = y.len() as i64;
    if n == 1 {
        return vec![if i0 & 1 == 0 { y[0] } else { y[0] / 2 }];
    }
    let i1 = i0 + n;
    let ext = |i: i64| -> i128 {
        let p = 2 * (n - 1);
        let m = (i - i0).rem_euclid(p);
        y[(m.min(p - m)) as usize]
    };
    let mut x = vec![0i128; n as usize];
    let get_even = |k: i64, x: &[i128]| -> i128 {
        // X(2n) per F-5, computed for any even k (also outside the signal).
        ext(k) - floor_div(ext(k - 1) + ext(k + 1) + 2, 4)
    };
    for k in i0..i1 {
        if k & 1 == 0 {
            x[(k - i0) as usize] = get_even(k, &x);
        }
    }
    for k in i0..i1 {
        if k & 1 != 0 {
            let xe0 = get_even(k - 1, &x);
            let xe1 = get_even(k + 1, &x);
            x[(k - i0) as usize] = ext(k) + floor_div(xe0 + xe1, 2);
        }
    }
    x
}

/// Inverse 1-D 9-7 irreversible synthesis (T.800 F.3.6, F.3.7, F.3.8.2).
fn sr97(y: &[f64], i0: i64) -> Vec<f64> {
    const A: f64 = -1.586_134_342_059_924;
    const B: f64 = -0.052_980_118_572_961;
    const G: f64 = 0.882_911_075_530_934;
    const D: f64 = 0.443_506_852_043_971;
    const K: f64 = 1.230_174_104_914_001;
    let n = y.len() as i64;
    if n == 1 {
        return vec![if i0 & 1 == 0 { y[0] } else { y[0] / 2.0 }];
    }
    let i1 = i0 + n;
    let p = 2 * (n - 1);
    let pseo = |i: i64| -> usize {
        let m = (i - i0).rem_euclid(p);
        m.min(p - m) as usize
    };
    // Extended signal over [i0-4, i1+4) (Tables F.2, F.3 maxima).
    let lo = i0 - 4;
    let hi = i1 + 4;
    let mut x: Vec<f64> = (lo..hi).map(|i| y[pseo(i)]).collect();
    let at = |i: i64| (i - lo) as usize;
    // STEP1 / STEP2: scaling.
    for i in lo..hi {
        if i & 1 == 0 {
            x[at(i)] *= K;
        } else {
            x[at(i)] *= 1.0 / K;
        }
    }
    let step = |x: &mut Vec<f64>, parity: i64, c: f64, from: i64, to: i64| {
        for i in from..to {
            if i.rem_euclid(2) == parity && i - 1 >= lo && i + 1 < hi {
                x[at(i)] -= c * (x[at(i - 1)] + x[at(i + 1)]);
            }
        }
    };
    step(&mut x, 0, D, i0 - 3, i1 + 3);
    step(&mut x, 1, G, i0 - 2, i1 + 2);
    step(&mut x, 0, B, i0 - 1, i1 + 1);
    step(&mut x, 1, A, i0, i1);
    (i0..i1).map(|i| x[at(i)]).collect()
}

/// Sub-band intervals of a 1-D signal on [i0, i1) after `nl` levels
/// (T.800 B-15 with the HL offsets): returns [(start, len)] for
/// NL LL, NL HL, (NL-1) HL, ..., 1 HL.
fn wavelet_bands(i0: i64, i1: i64, nl: u32) -> Vec<(i64, usize)> {
    let cdiv = |a: i64, s: u32| -> i64 { (a + (1i64 << s) - 1).div_euclid(1i64 << s) };
    let mut v = Vec::with_capacity(nl as usize + 1);
    let ll0 = cdiv(i0, nl);
    v.push((ll0, (cdiv(i1, nl) - ll0) as usize));
    for lev in (1..=nl).rev() {
        let off = 1i64 << (lev - 1);
        let s = cdiv(i0 - off, lev);
        v.push((s, (cdiv(i1 - off, lev) - s) as usize));
    }
    v
}

/// Inverse multi-level 1-D wavelet transform of one sample vector
/// (J.3.2.1), one level of synthesis given by `synth(y, u0)`.
fn idwt_vector<T: Copy + Default>(c: &[T], i0: i64, nl: u32, synth: &dyn Fn(&[T], i64) -> Vec<T>) -> Vec<T> {
    let n = c.len() as i64;
    let bands = wavelet_bands(i0, i0 + n, nl);
    let mut pos = bands[0].1;
    let mut ll: Vec<T> = c[..pos].to_vec();
    for lev in (1..=nl).rev() {
        let (hs, hl) = bands[(nl - lev + 1) as usize];
        let hp = &c[pos..pos + hl];
        pos += hl;
        let s = 1i64 << (lev - 1);
        let u0 = (i0 + s - 1).div_euclid(s);
        let u1 = (i0 + n + s - 1).div_euclid(s);
        let mut y = vec![T::default(); (u1 - u0) as usize];
        let ll0 = (u0 + 1).div_euclid(2);
        for (k, v) in y.iter_mut().enumerate() {
            let u = u0 + k as i64;
            *v = if u & 1 == 0 {
                ll[(u.div_euclid(2) - ll0) as usize]
            } else {
                hp[((u - 1).div_euclid(2) - hs) as usize]
            };
        }
        ll = if y.is_empty() { y } else { synth(&y, u0) };
    }
    ll
}

/// Forward multi-level 1-D wavelet transform of one sample vector, the
/// inverse of [`idwt_vector`] (J.3.2, informative): `analyse(x, u0)` does
/// one level in place on the interleaved signal. Output order: NL LL,
/// NL HP, ..., 1 HP.
pub(crate) fn fdwt_vector<T: Copy + Default>(x: &[T], i0: i64, nl: u32, analyse: &dyn Fn(&mut [T], i64)) -> Vec<T> {
    let n = x.len() as i64;
    let mut cur = x.to_vec();
    let mut highs: Vec<Vec<T>> = Vec::new();
    for lev in 1..=nl {
        let s = 1i64 << (lev - 1);
        let u0 = (i0 + s - 1).div_euclid(s);
        if !cur.is_empty() {
            analyse(&mut cur, u0);
        }
        let (mut lo, mut hi) = (Vec::new(), Vec::new());
        for (k, &v) in cur.iter().enumerate() {
            if (u0 + k as i64) & 1 == 0 {
                lo.push(v);
            } else {
                hi.push(v);
            }
        }
        highs.push(hi);
        cur = lo;
    }
    let mut out = cur;
    for h in highs.into_iter().rev() {
        out.extend(h);
    }
    debug_assert_eq!(out.len() as i64, n);
    out
}

/// Forward reversible decorrelation (the exact inverse of J-4 to J-6) of
/// one sample vector `p` in place: `t` is the (N + 1) x N array as
/// signalled, its scale entries already checked to be powers of 2.
pub(crate) fn decorr_rev_forward(t: &[i128], p: &mut [i128]) {
    let n = p.len();
    let row = &t[n * n..(n + 1) * n];
    let j = n - 1;
    let s: i128 = (0..n - 1).map(|i| row[i] * p[i]).sum();
    let v = if row[j] < 0 { -p[j] } else { p[j] };
    p[j] = v + round_scaled(s, row[j]);
    for l in (0..n).rev() {
        let j = n - 1 - l;
        let row = &t[l * n..(l + 1) * n];
        let s: i128 = (0..n).filter(|&i| i != j).map(|i| row[i] * p[i]).sum();
        p[j] += round_scaled(s, row[j]);
    }
}

/// Checks a reversible decorrelation array (J.3.1.1.3): scale factors
/// at row l, column N-1-l (and N-1 in the last row) powers of 2.
pub(crate) fn decorr_rev_valid(t: &[i128], n: usize) -> bool {
    t.len() == (n + 1) * n
        && (0..=n).all(|l| {
            let j = if l == n { n - 1 } else { n - 1 - l };
            let s = t[l * n + j];
            if l == n {
                s != 0 && s.unsigned_abs().is_power_of_two()
            } else {
                s > 0 && (s as u128).is_power_of_two()
            }
        })
}

fn idwt_vector_53(c: &[i128], i0: i64, nl: u32) -> Vec<i128> {
    idwt_vector(c, i0, nl, &|y, u0| sr53(y, u0))
}

fn idwt_vector_97(c: &[f64], i0: i64, nl: u32) -> Vec<f64> {
    idwt_vector(c, i0, nl, &|y, u0| sr97(y, u0))
}

/// Find an MCT array by index and type.
fn find_array(p2: &Part2Tcp, index: u32, atype: u8) -> P2Result<Vec<f64>> {
    let m = p2
        .mct
        .iter()
        .find(|m| u32::from(m.index) == index && m.atype == atype)
        .ok_or_else(|| format!("MCT array {index} (type {atype}) referenced by MCC is missing"))?;
    mct_values(m)
}

/// The transform of one collection, resolved against the MCT arrays.
enum Xform {
    DecorrIrr { t: Vec<f64>, o: Vec<f64> },
    DecorrRev { t: Vec<i128>, o: Vec<i128> },
    DepIrr { t: Vec<f64>, o: Vec<f64> },
    DepRev { t: Vec<i128>, o: Vec<i128> },
    Wav53 { nl: u32, off: i64, o: Vec<f64> },
    Wav97 { nl: u32, off: i64, o: Vec<f64> },
    WavAtk { k: Arc<crate::p2wave::AtkKernel>, nl: u32, off: i64, o: Vec<f64> },
}

fn ints(v: &[f64], what: &str) -> P2Result<Vec<i128>> {
    v.iter()
        .map(|&x| {
            if x.fract() == 0.0 && x.abs() < 9.0e15 {
                Ok(x as i128)
            } else {
                Err(format!("{what} of a reversible transform must be integers"))
            }
        })
        .collect()
}

fn resolve(p2: &Part2Tcp, c: &Collection, atks: &[Arc<crate::p2wave::AtkKernel>]) -> P2Result<Xform> {
    let n = c.inputs.len();
    let m = c.outputs.len();
    let offsets = |len: usize| -> P2Result<Vec<f64>> {
        let idx = (c.t >> 8) & 0xff;
        if idx == 0 {
            return Ok(vec![0.0; len]);
        }
        let o = find_array(p2, idx, 2)?;
        if o.len() != len {
            return Err(format!("MCT offset array {idx} has {} elements, {len} expected", o.len()));
        }
        Ok(o)
    };
    if c.xtype == 3 {
        // Wavelet-based (Table A.39).
        if n != m {
            return Err("wavelet MCC collection needs as many outputs as inputs".into());
        }
        if c.t & 0xc0_0000 != 0 {
            return Err("reserved bits set in Tmcc".into());
        }
        let nl = (c.t >> 16) & 0x3f;
        if nl > 32 {
            return Err("wavelet MCC decomposition levels out of range".into());
        }
        let o = offsets(m)?;
        let off = i64::from(c.o);
        return match c.t & 0xff {
            0 => Ok(Xform::Wav97 { nl, off, o }),
            1 => Ok(Xform::Wav53 { nl, off, o }),
            // An ATK marker (tile-part header first, then main header).
            k => match atks.iter().find(|a| u32::from(a.index) == k) {
                Some(a) => Ok(Xform::WavAtk { k: a.clone(), nl, off, o }),
                None => Err(format!("wavelet MCC collection: ATK marker {k} is missing")),
            },
        };
    }
    if c.t & 0xfe_0000 != 0 {
        return Err("reserved bits set in Tmcc".into());
    }
    let reversible = c.t & 0x1_0000 != 0;
    let tidx = c.t & 0xff;
    let array = |count: usize| -> P2Result<Option<Vec<f64>>> {
        if tidx == 0 {
            return Ok(None);
        }
        let t = find_array(p2, tidx, c.xtype)?;
        if t.len() != count {
            return Err(format!(
                "MCT array {tidx} has {} elements, {count} expected",
                t.len()
            ));
        }
        Ok(Some(t))
    };
    match (c.xtype, reversible) {
        (1, false) => {
            // J.3.1.1.1: M x N matrix, row-major; default identity.
            let t = array(m * n)?.unwrap_or_else(|| {
                (0..m * n)
                    .map(|k| if k / n == k % n { 1.0 } else { 0.0 })
                    .collect()
            });
            Ok(Xform::DecorrIrr { t, o: offsets(m)? })
        }
        (1, true) => {
            // J.3.1.1.3: (N + 1) x N single element steps.
            if n != m {
                return Err("reversible decorrelation needs as many outputs as inputs".into());
            }
            let t = match array((n + 1) * n)? {
                Some(t) => {
                    let t = ints(&t, "coefficients")?;
                    for l in 0..=n {
                        let j = if l == n { n - 1 } else { n - 1 - l };
                        let s = t[l * n + j];
                        let ok = if l == n {
                            s != 0 && (s.unsigned_abs()).is_power_of_two()
                        } else {
                            s > 0 && (s as u128).is_power_of_two()
                        };
                        if !ok {
                            return Err(
                                "reversible decorrelation scale factors must be powers of 2".into(),
                            );
                        }
                    }
                    t
                }
                None => {
                    let mut t = vec![0i128; (n + 1) * n];
                    for l in 0..n {
                        t[l * n + (n - 1 - l)] = 1;
                    }
                    t[n * n + (n - 1)] = 1;
                    t
                }
            };
            Ok(Xform::DecorrRev {
                t,
                o: ints(&offsets(m)?, "offsets")?,
            })
        }
        (0, false) => {
            // J.3.1.2.1: strictly lower triangular, t10, t20, t21, ...
            if n != m {
                return Err("dependency transform needs as many outputs as inputs".into());
            }
            let t = array(m * (m - 1) / 2)?.unwrap_or_else(|| vec![0.0; m * (m - 1) / 2]);
            Ok(Xform::DepIrr { t, o: offsets(m)? })
        }
        (0, true) => {
            // J.3.1.2.3: lower triangular with power-of-2 diagonal, t10, t11, ...
            if n != m {
                return Err("dependency transform needs as many outputs as inputs".into());
            }
            let count = m * (m + 1) / 2 - 1;
            let t = match array(count)? {
                Some(t) => {
                    let t = ints(&t, "coefficients")?;
                    // Diagonal positions: row i (1..m) ends at i(i+3)/2 - 1.
                    for i in 1..m {
                        let d = t[i * (i + 3) / 2 - 1];
                        if d <= 0 || !(d as u128).is_power_of_two() {
                            return Err(
                                "reversible dependency scale factors must be powers of 2".into()
                            );
                        }
                    }
                    t
                }
                None => {
                    let mut t = vec![0i128; count];
                    for i in 1..m {
                        t[i * (i + 3) / 2 - 1] = 1;
                    }
                    t
                }
            };
            Ok(Xform::DepRev {
                t,
                o: ints(&offsets(m)?, "offsets")?,
            })
        }
        _ => Err("reserved MCC collection type".into()),
    }
}

/// Apply one collection transform to the per-sample input vector `c`
/// (length N), writing the M outputs into `w`.
fn apply_sample(x: &Xform, c: &[f64], w: &mut [f64], tmp: &mut Vec<i128>) {
    let n = c.len();
    let m = w.len();
    match x {
        Xform::DecorrIrr { t, o } => {
            // Equation J-2.
            for (i, wi) in w.iter_mut().enumerate() {
                let row = &t[i * n..(i + 1) * n];
                *wi = row.iter().zip(c).map(|(a, b)| a * b).sum::<f64>() + o[i];
            }
        }
        Xform::DecorrRev { t, o } => {
            // Equations J-4 to J-6.
            tmp.clear();
            tmp.extend(c.iter().map(|&v| to_int(v)));
            let p = tmp;
            for l in 0..n {
                let j = n - 1 - l;
                let row = &t[l * n..(l + 1) * n];
                let s: i128 = (0..n)
                    .filter(|&i| i != j)
                    .map(|i| row[i].wrapping_mul(p[i]))
                    .fold(0i128, |a, b| a.wrapping_add(b));
                p[j] = p[j].wrapping_sub(round_scaled(s, row[j]));
            }
            let row = &t[n * n..(n + 1) * n];
            let j = n - 1;
            let s: i128 = (0..n - 1)
                .map(|i| row[i].wrapping_mul(p[i]))
                .fold(0i128, |a, b| a.wrapping_add(b));
            let v = p[j].wrapping_sub(round_scaled(s, row[j]));
            p[j] = if row[j] < 0 { v.wrapping_neg() } else { v };
            for i in 0..m {
                w[i] = p[i].wrapping_add(o[i]) as f64;
            }
        }
        Xform::DepIrr { t, o } => {
            // Equations J-11, J-12.
            let mut k = 0;
            for i in 0..m {
                let mut v = c[i] + o[i];
                for j in 0..i {
                    v += t[k] * w[j];
                    k += 1;
                }
                w[i] = v;
            }
        }
        Xform::DepRev { t, o } => {
            // Equations J-14, J-15.
            tmp.clear();
            let mut k = 0;
            for i in 0..m {
                let y = to_int(c[i]).wrapping_add(o[i]);
                let v = if i == 0 {
                    y
                } else {
                    let mut s = 0i128;
                    for j in 0..i {
                        s = s.wrapping_add(t[k].wrapping_mul(tmp[j]));
                        k += 1;
                    }
                    let d = t[k];
                    k += 1;
                    floor_div(s.wrapping_add(floor_div(d, 2)), d).wrapping_add(y)
                };
                tmp.push(v);
                w[i] = v as f64;
            }
        }
        Xform::Wav53 { nl, off, o } => {
            tmp.clear();
            tmp.extend(c.iter().map(|&v| to_int(v)));
            let r = idwt_vector_53(tmp, *off, *nl);
            for i in 0..m {
                w[i] = r[i] as f64 + o[i];
            }
        }
        Xform::WavAtk { k, nl, off, o } => {
            if k.reversible {
                let y: Vec<i64> = c.iter().map(|&v| to_int(v) as i64).collect();
                let r = idwt_vector(&y, *off, *nl, &|y, u0| {
                    let mut v = y.to_vec();
                    crate::p2wave::line_lift_rev(k, &mut v, u0, false);
                    v
                });
                for i in 0..m {
                    w[i] = r[i] as f64 + o[i];
                }
            } else {
                let r = idwt_vector(c, *off, *nl, &|y, u0| {
                    let mut v = y.to_vec();
                    crate::p2wave::line_lift_irr(k, &mut v, u0, false);
                    v
                });
                for i in 0..m {
                    w[i] = r[i] + o[i];
                }
            }
        }
        Xform::Wav97 { nl, off, o } => {
            let r = idwt_vector_97(c, *off, *nl);
            for i in 0..m {
                w[i] = r[i] + o[i];
            }
        }
    }
}

/// Inverse multiple component transformation of one tile (J.2): stages from
/// the MCO, collections from the MCC series, arrays from the MCT arrays.
/// `inputs` are the spatially reconstructed codestream components (I0);
/// `n_out` is Ncbd. Returns the reconstructed image components (None: a null
/// component, identically zero).
pub fn run_mct(
    p2: &Part2Tcp,
    atks: &[Arc<crate::p2wave::AtkKernel>],
    inputs: Vec<Option<Comp>>,
    lens: &[usize],
    n_out: usize,
) -> P2Result<Vec<Option<Comp>>> {
    let stages = p2.mco.clone().unwrap_or_default();
    let mut cur = inputs;
    for (k, &imcc) in stages.iter().enumerate() {
        let mcc = p2
            .mcc
            .iter()
            .find(|m| m.index == imcc)
            .ok_or_else(|| format!("MCO stage {k} references missing MCC {imcc}"))?;
        let cols = parse_collections(mcc)?;
        let last = k + 1 == stages.len();
        let mut next: Vec<Option<Comp>> = Vec::new();
        let mut written: Vec<bool> = Vec::new();
        for col in &cols {
            // DEF_INPUT_CC (J.2.3.1): an index past the components available
            // to the stage is not permitted; a null component reads as zero.
            if let Some(&bad) = col.inputs.iter().find(|&&c| usize::from(c) >= cur.len()) {
                return Err(format!(
                    "MCC {imcc} references intermediate component {bad} of {}",
                    cur.len()
                ));
            }
            let geo = col
                .inputs
                .iter()
                .find_map(|&c| cur[usize::from(c)].as_ref().map(|x| x.geo))
                .unwrap_or(0);
            let len = lens.get(geo).copied().unwrap_or(0);
            for &c in &col.inputs {
                if let Some(x) = &cur[usize::from(c)] {
                    if x.v.len() != len {
                        return Err("MCC collection components differ in size".into());
                    }
                }
            }
            let xf = resolve(p2, col, atks)?;
            let n = col.inputs.len();
            let m = col.outputs.len();
            let mut outs: Vec<Vec<f64>> = Vec::new();
            for _ in 0..m {
                let mut v = Vec::new();
                v.try_reserve_exact(len)
                    .map_err(|_| "out of memory for MCT output".to_string())?;
                v.resize(len, 0.0);
                outs.push(v);
            }
            let mut cv = vec![0f64; n];
            let mut wv = vec![0f64; m];
            let mut tmp = Vec::with_capacity(n);
            for s in 0..len {
                for (j, &ci) in col.inputs.iter().enumerate() {
                    cv[j] = cur[usize::from(ci)].as_ref().map_or(0.0, |x| x.v[s]);
                }
                apply_sample(&xf, &cv, &mut wv, &mut tmp);
                for (o, &v) in outs.iter_mut().zip(&wv) {
                    o[s] = v;
                }
            }
            // MAP_OUTPUT_CC (J.2.3.3).
            for (j, v) in outs.into_iter().enumerate() {
                let w = usize::from(col.outputs[j]);
                if last && w >= n_out {
                    // Beyond the CBD component count: not reconstructed.
                    continue;
                }
                if next.len() <= w {
                    next.resize(w + 1, None);
                    written.resize(w + 1, false);
                }
                if written[w] {
                    return Err(format!(
                        "MCC {imcc} produces intermediate component {w} twice"
                    ));
                }
                written[w] = true;
                next[w] = Some(Comp { v, geo });
            }
        }
        cur = next;
    }
    cur.resize(n_out, None);
    Ok(cur)
}

// ---------------------------------------------------------------------------
// Non-linear point transformation (Annex K).
// ---------------------------------------------------------------------------

/// Normalisation scale of a component of depth `prec` (Equation K-3).
pub(crate) fn nlt_scale(prec: u32, signed: bool) -> f64 {
    if signed {
        // The signed one-bit range is [-1, 0]. Use a unit scale so
        // both values survive normalization and the inverse mapping.
        ((2f64).powi(prec as i32 - 1) - 1.0).max(1.0)
    } else {
        (2f64).powi(prec as i32) - 1.0
    }
}

/// Apply the reverse non-linearity to an integer sample `y` of a component
/// with depth `by`/`sy`, producing a value in the output depth of `nlt`.
pub fn nlt_apply(nlt: &Nlt, y: f64, by: u32, sy: bool) -> f64 {
    let (bz, sz) = bd_to_prec(nlt.bd).unwrap_or((by, sy));
    match &nlt.kind {
        NltKind::Gamma { e, s, t, a, b } => {
            // Equation K-2 on normalised values (K.2.1.2).
            let fy = nlt_scale(by, sy);
            let fz = nlt_scale(bz, sz);
            let yn = y / fy;
            let zn = if yn < -t {
                -((-yn + b) / a).powf(1.0 / e)
            } else if yn <= *t {
                yn / s
            } else {
                ((yn + b) / a).powf(1.0 / e)
            };
            zn * fz
        }
        NltKind::Lut {
            dmin,
            dmax,
            ptval,
            values,
        } => {
            // Equations K-6 to K-9.
            let den = (2f64).powi(by as i32) - 1.0;
            let mut yn = if sy {
                (y + (2f64).powi(by as i32 - 1)) / den
            } else {
                y / den
            };
            yn = yn.clamp(*dmin, *dmax);
            let np = values.len();
            let delta = (dmax - dmin) / (np - 1) as f64;
            let kf = ((yn - dmin) / delta).floor();
            let k = (kf.max(0.0) as usize).min(np - 1);
            let tk = |i: usize| f64::from(values[i]) / ((2f64).powi(i32::from(*ptval)) - 1.0);
            let t0 = tk(k);
            let zn = if k + 1 < np {
                t0 + (yn - (dmin + k as f64 * delta)) / delta * (tk(k + 1) - t0)
            } else {
                t0
            };
            let fz = (2f64).powi(bz as i32) - 1.0;
            if sz {
                zn * fz - (2f64).powi(bz as i32 - 1)
            } else {
                zn * fz
            }
        }
        _ => y,
    }
}

/// Sample range of a component of depth `prec`.
pub fn range_of(prec: u32, signed: bool) -> (f64, f64) {
    if signed {
        (-(2f64).powi(prec as i32 - 1), (2f64).powi(prec as i32 - 1) - 1.0)
    } else {
        (0.0, (2f64).powi(prec as i32) - 1.0)
    }
}

/// Round to the nearest integer (ties to even, as the Part 1 DC level shift
/// does with `lrintf`) and clip to the component range.
pub fn round_clip(x: f64, lo: f64, hi: f64) -> i32 {
    let r = x.round_ties_even();
    if r.is_nan() {
        return lo as i32;
    }
    r.clamp(lo, hi) as i32
}

// ---------------------------------------------------------------------------
// Extended dequantization (Annexes C and D).
// ---------------------------------------------------------------------------

/// Step size (T.800 E-3) for a half-integer exponent: `exp2` is twice
/// epsilon_b, odd when derived quantization (E-5) meets a sub-band with an
/// odd number of single-direction decomposition levels (T.801 Table F.2,
/// `n_b = n + 1/2`).
pub(crate) fn half_exp_stepsize(mant: i32, rb: i32, exp2: i32) -> f32 {
    ((1.0 + f64::from(mant) / 2048.0) * 2.0f64.powf(f64::from(rb) - f64::from(exp2) / 2.0)) as f32
}

/// Dequantize one decoded code-block of an irreversible sub-band with the
/// Part 2 quantization extensions, in place: `data` holds the tier-1 output
/// (row-major, `w` columns), each nonzero value `d = 2|q| + 1` scaled by
/// the not yet decoded bit-planes (the Part 1 reconstruction is
/// `d * stepsize / 2`), and receives the reconstructed coefficients as f32
/// bit patterns, like the Part 1 path.
///
/// * Variable deadzone (C.2, Equation C-3): the Part 1 value moved towards
///   zero by `nz * stepsize`. The 2002 text prints `- nz` for negative
///   indices too; the symmetric `+ nz` (deadzone `2(1 - nz)stepsize`, C.1)
///   is used.
/// * TCQ (D.4): with every coding pass of the code-block decoded (`full`),
///   the full trellis dequantization of D.4.1 with the step size of
///   Equation D-1 (half the Part 1 one) and `r = 0.125` for `|q| <= 2`
///   (the suggested value, printed "01,25" in the 2002 text), else 0;
///   otherwise the approximate dequantization of D.4.2.
pub(crate) fn dequant_cblk(data: &mut [i32], w: usize, nz: f32, tcq: bool, full: bool, stepsize: f32) {
    let delta = f64::from(stepsize);
    let put = |v: f64| (v as f32).to_bits() as i32;
    if !tcq {
        let nz = f64::from(nz);
        for x in data.iter_mut() {
            let d = *x;
            *x = if d == 0 {
                0
            } else {
                let m = (f64::from(d.unsigned_abs()) * 0.5 - nz) * delta;
                put(if d < 0 { -m } else { m })
            };
        }
        return;
    }
    if !full || w == 0 {
        // D.4.2: zero the least significant bit of q, Part 1 reconstruction.
        for x in data.iter_mut() {
            let d = *x;
            if d == 0 {
                continue;
            }
            let a = d.unsigned_abs();
            let a = if a & 1 == 1 { (a - 1) & !3 | 1 } else { a };
            let m = f64::from(a) * 0.5 * delta;
            *x = put(if d < 0 { -m } else { m });
        }
        return;
    }
    // D.4.1, coefficients in the code-block scan order of T.800 D.1.
    const STATE_A1: [bool; 8] = [false, false, true, true, false, false, true, true];
    const NEXT: [[u8; 2]; 8] = [[0, 4], [4, 0], [1, 5], [5, 1], [6, 2], [2, 6], [7, 3], [3, 7]];
    let df = delta * 0.5;
    let h = data.len() / w;
    let mut s = 0usize;
    for y0 in (0..h).step_by(4) {
        for x in 0..w {
            for y in y0..(y0 + 4).min(h) {
                let i = y * w + x;
                let d = data[i];
                let mut q = i64::from(d.unsigned_abs() >> 1);
                if d < 0 {
                    q = -q;
                }
                let a1 = STATE_A1[s];
                if a1 && q.abs() == 1 {
                    q = -q;
                }
                let r = if q.abs() <= 2 { 0.125 } else { 0.0 };
                let rec = match (a1, q.signum()) {
                    (_, 0) => 0.0,
                    (false, 1) => (2 * q - 1) as f64 * df - r * df,
                    (false, _) => (2 * q) as f64 * df + r * df,
                    (true, 1) => (2 * q) as f64 * df - r * df,
                    (true, _) => (2 * q + 1) as f64 * df + r * df,
                };
                data[i] = if q == 0 { 0 } else { put(rec) };
                s = usize::from(NEXT[s][(q & 1) as usize]);
            }
        }
    }
}

/// Encoder side of the Part 2 quantization extensions for one code-block:
/// `data` holds the tier-1 input in code-block scan order (T.800 D.1),
/// each value the coefficient divided by the Part 1 step size with `frac`
/// fraction bits; it receives the quantizer indices in the same format
/// (index magnitude shifted up by `frac`, the fraction set to one half).
///
/// * Variable deadzone (C.1): `q = sign(y) floor(|y| / step + nz)`, the
///   quantizer whose reconstruction `(|q| + 1/2 - nz) step` is the
///   decoder's (C-3).
/// * TCQ (D.3): the Viterbi search of Table D.2 over the eight-state
///   trellis, with the reconstruction levels the decoder uses (D.4.1,
///   step size D-1 = half the Part 1 one, `r = 0.125` for `|q| <= 2`), and
///   the A1 negation of the indices +-1.
pub(crate) fn quant_cblk_enc(data: &mut [i32], frac: u32, nz: f32, tcq: bool) {
    let one = f64::from(1u32 << frac);
    let half = 1i32 << frac.saturating_sub(1);
    let put = |q: i64| -> i32 {
        let m = (q.unsigned_abs().min(1 << 24) as i32) << frac;
        let m = if q == 0 { 0 } else { m | half };
        if q < 0 {
            -m
        } else {
            m
        }
    };
    if !tcq {
        let nz = f64::from(nz);
        for x in data.iter_mut() {
            let v = f64::from(*x) / one;
            let q = (v.abs() + nz).floor().max(0.0) as i64;
            *x = put(if v < 0.0 { -q } else { q });
        }
        return;
    }
    const STATE_A1: [bool; 8] = [false, false, true, true, false, false, true, true];
    const NEXT: [[u8; 2]; 8] = [[0, 4], [4, 0], [1, 5], [5, 1], [6, 2], [2, 6], [7, 3], [3, 7]];
    // Reconstruction (units of the Part 1 step) of index q in a state of
    // union quantizer A1 (`a1`) or A0, after the A1 negation (D.4.1).
    let rec = |a1: bool, q: i64| -> f64 {
        let r = if q.abs() <= 2 { 0.125 } else { 0.0 };
        match (a1, q.signum()) {
            (_, 0) => 0.0,
            (false, 1) => ((2 * q - 1) as f64 - r) * 0.5,
            (false, _) => ((2 * q) as f64 + r) * 0.5,
            (true, 1) => ((2 * q) as f64 - r) * 0.5,
            (true, _) => ((2 * q + 1) as f64 + r) * 0.5,
        }
    };
    let n = data.len();
    let mut cost = [f64::INFINITY; 8];
    cost[0] = 0.0;
    // Per stage and state: (parent state, index leading here).
    let mut back: Vec<[(u8, i64); 8]> = Vec::with_capacity(n);
    for &x in data.iter() {
        let v = f64::from(x) / one;
        let q0 = v.round() as i64;
        let mut next = [f64::INFINITY; 8];
        let mut bp = [(0u8, 0i64); 8];
        for s in 0..8 {
            if !cost[s].is_finite() {
                continue;
            }
            let a1 = STATE_A1[s];
            // Best index of each parity (q = 0 is even).
            let mut best = [(f64::INFINITY, 0i64); 2];
            for q in (q0 - 2..=q0 + 2).chain(core::iter::once(0)) {
                let e = v - rec(a1, q);
                let d = e * e;
                let p = (q & 1) as usize;
                if d < best[p].0 {
                    best[p] = (d, q);
                }
            }
            for (p, &(d, q)) in best.iter().enumerate() {
                let t = usize::from(NEXT[s][p]);
                let c = cost[s] + d;
                if c < next[t] {
                    next[t] = c;
                    bp[t] = (s as u8, q);
                }
            }
        }
        cost = next;
        back.push(bp);
    }
    // Trace back (Table D.2), then the A1 negation of +-1.
    let mut s = (0..8).min_by(|&a, &b| cost[a].total_cmp(&cost[b])).unwrap_or(0);
    let mut qs = vec![0i64; n];
    for k in (0..n).rev() {
        let (p, q) = back[k][s];
        qs[k] = q;
        s = usize::from(p);
    }
    let mut st = 0usize;
    for (x, &q) in data.iter_mut().zip(&qs) {
        let coded = if STATE_A1[st] && q.abs() == 1 { -q } else { q };
        *x = put(coded);
        st = usize::from(NEXT[st][(q & 1) as usize]);
    }
}

// ---------------------------------------------------------------------------
// Visual masking (Annex E).
// ---------------------------------------------------------------------------

/// Whether visual masking applies to some component of a tile.
pub(crate) fn vms_active(rsiz: u16, p2: Option<&Part2Tcp>) -> bool {
    rsiz & RSIZ_PART2 != 0 && p2.is_some_and(|p| !p.vms.is_empty())
}

/// Masking compensation of one sub-band (E.3, Equations E-4 to E-6), in
/// raster order. `band` holds the dequantized coefficients `z` (row-major,
/// `w` columns, `stride` apart) and receives `x`. `block` gives the
/// code-block index of a sample position (respect_block_boundaries).
#[allow(clippy::too_many_arguments)]
pub(crate) fn vms_band(
    band: &mut [f32],
    w: usize,
    h: usize,
    stride: usize,
    vms: &Vms,
    gain: f64,
    delta: f64,
    mb: u32,
    ri: u32,
    block: &dyn Fn(usize, usize) -> (usize, usize),
    forward: bool,
) -> P2Result<()> {
    if w == 0 || h == 0 {
        return Ok(());
    }
    if vms.alpha == 0.0 {
        return Err("VMS alpha of 0".into());
    }
    let inv_alpha = 1.0 / vms.alpha;
    let beta = vms.beta;
    let a = (1000.0 / (2f64).powi(ri as i32 - 1)).powf(beta);
    let ww = usize::from(vms.win_width);
    let drop = mb.saturating_sub(u32::from(vms.bits_retained)).min(63);
    // |x^_k / gain|^beta of the samples already processed.
    let mut hat = Vec::new();
    hat.try_reserve_exact(w * h).map_err(|_| "out of memory for visual masking".to_string())?;
    hat.resize(w * h, 0f64);
    for y in 0..h {
        for x in 0..w {
            let blk = if vms.respect_block_boundaries { Some(block(x, y)) } else { None };
            let mut sum = 0f64;
            let mut count = 0usize;
            for ny in y.saturating_sub(ww)..=y {
                let (xa, xb) = if ny == y { (x.saturating_sub(ww), x) } else { (x.saturating_sub(ww), (x + ww + 1).min(w)) };
                for nx in xa..xb {
                    if let Some(b) = blk {
                        if block(nx, ny) != b {
                            continue;
                        }
                    }
                    sum += hat[ny * w + nx];
                    count += 1;
                }
            }
            let mask = if count == 0 { 1.0 } else { 1.0 + a * sum / count as f64 };
            if forward {
                // E.2 (encoder): z = sign(x) gain (|x| / gain)^alpha / mask,
                // then the decoder's mask update from the index the tier-1
                // coder will produce (T1_NMSEDEC_FRACBITS = 6 fraction bits).
                let xv = f64::from(band[y * stride + x]);
                let zm = (xv.abs() / gain).powf(vms.alpha) * gain / mask;
                let zf = zm as f32;
                band[y * stride + x] = if xv < 0.0 { -zf } else { zf };
                let fixed = crate::opj_includes::opj_lrintf(zf * (1.0f32 / delta as f32) * 64.0) as i64;
                let q = (fixed.max(0) >> 6) as u64;
                let qhat = if drop >= 64 { 0 } else { (q >> drop) << drop };
                let xhat = (qhat as f64 * delta / gain * mask).powf(inv_alpha);
                hat[y * w + x] = xhat.powf(beta);
                continue;
            }
            let z = f64::from(band[y * stride + x]);
            // E-5: bits_retained most significant of the Mb magnitude bits.
            let q = (z.abs() / delta).floor();
            let q = if q >= 9.0e18 { u64::MAX } else { q as u64 };
            let qhat = if drop >= 64 { 0 } else { (q >> drop) << drop };
            let xhat = (qhat as f64 * delta / gain * mask).powf(inv_alpha);
            hat[y * w + x] = xhat.powf(beta);
            let xi = (z.abs() / gain * mask).powf(inv_alpha) * gain;
            band[y * stride + x] = if z < 0.0 { -xi as f32 } else { xi as f32 };
        }
    }
    Ok(())
}

impl crate::tcd::opj_tcd {
    /// Visual masking compensation between dequantization and the inverse
    /// DWT (E.3) for the components with a VMS marker segment. Runs on the
    /// whole tile-component (visual masking forces whole-tile decoding).
    /// With `forward`, the encoder's masking (E.2) after the forward DWT.
    pub(crate) fn part2_visual_masking(&mut self, forward: bool) -> Result<(), crate::tcd::TcdError> {
        use crate::tcd::TcdError;
        // SAFETY: tcp, cp and image are the live views set up by decode_tile;
        // the tile components are owned by self and not otherwise borrowed.
        let (p2, image) = unsafe {
            let Some(p2) = (*self.tcp).p2c.as_deref() else {
                return Ok(());
            };
            (p2.clone(), &*self.image)
        };
        let tcp = unsafe { &*self.tcp };
        let Some(tile) = self.tcd_image_storage.as_deref_mut().and_then(|t| t.tile_storage.as_deref_mut()) else {
            return Err(TcdError::InconsistentTileData);
        };
        for (compno, tilec) in tile.comps.iter_mut().enumerate() {
            let Some(vms) = p2.vms_for(compno) else {
                continue;
            };
            let Some(tccp) = tcp.tccps_storage.get(compno) else {
                continue;
            };
            if tccp.qmfbid == 1 || tilec.data.is_null() {
                continue;
            }
            let ri = image.comps_storage.get(compno).map_or(8, |c| c.prec);
            let nres = tilec.minimum_num_resolutions as usize;
            let Some(top) = nres.checked_sub(1).and_then(|r| tilec.resolutions_storage.get(r)) else {
                continue;
            };
            let stride = (top.x1 - top.x0) as usize;
            let total = stride * (top.y1 - top.y0) as usize;
            // Irreversible coefficients are f32 bit patterns in the buffer.
            let mut buf: Vec<f32> = Vec::new();
            buf.try_reserve_exact(total).map_err(|_| TcdError::OutOfMemory)?;
            {
                let data: &[i32] = if forward {
                    crate::tcd::tilecomp_encode_samples(tilec)?
                } else {
                    &tilec.data_storage
                };
                if data.len() < total {
                    return Err(TcdError::InconsistentTileData);
                }
                buf.extend(data[..total].iter().map(|&v| f32::from_bits(v as u32)));
            }
            for resno in usize::from(vms.minlevel)..nres {
                let res = &tilec.resolutions_storage[resno];
                let (pw, ph) = if resno > 0 {
                    let p = &tilec.resolutions_storage[resno - 1];
                    ((p.x1 - p.x0) as usize, (p.y1 - p.y0) as usize)
                } else {
                    (0, 0)
                };
                let pdx = tccp.prcw_storage.get(resno).copied().unwrap_or(15);
                let pdy = tccp.prch_storage.get(resno).copied().unwrap_or(15);
                // Code-block partition of the bands (T.800 B.7; with a DFS,
                // Table F.2: an unsplit direction keeps the precinct size).
                let (hs, vs) = if resno == 0 {
                    (false, false)
                } else if tccp.p2.is_active() {
                    tccp.p2.split(tilec.numresolutions - resno as u32)
                } else {
                    (true, true)
                };
                let cbgw = if hs { pdx.saturating_sub(1) } else { pdx };
                let cbgh = if vs { pdy.saturating_sub(1) } else { pdy };
                let xcb = tccp.cblkw.min(cbgw).min(31);
                let ycb = tccp.cblkh.min(cbgh).min(31);
                for band in res.bands.iter().take(res.numbands as usize) {
                    let bw = (band.x1 - band.x0).max(0) as usize;
                    let bh = (band.y1 - band.y0).max(0) as usize;
                    let (mut ox, mut oy) = (
                        if band.bandno & 1 != 0 { pw } else { 0 },
                        if band.bandno & 2 != 0 { ph } else { 0 },
                    );
                    // T.801 Annex F / I.2: sub-band position, gain and
                    // code-block partition from tcd.
                    let (mut gain, mut xcb, mut ycb, mut ax, mut ay) =
                        ([1.0, 2.0, 2.0, 4.0][(band.bandno & 3) as usize], xcb, ycb, 0i64, 0i64);
                    if let Some((bx, by)) = band.p2_buf {
                        (ox, oy) = (bx as usize, by as usize);
                    }
                    if let Some((g, cx, cy, zx, zy)) = band.p2_geom {
                        gain = f64::from(1u32 << g.min(31));
                        (xcb, ycb, ax, ay) = (cx.min(31), cy.min(31), i64::from(zx), i64::from(zy));
                    }
                    if bw == 0 || bh == 0 || oy + bh > total / stride.max(1) || ox + bw > stride {
                        continue;
                    }
                    // T.800 Table E.1: log2 gain 0 (LL), 1 (HL, LH), 2 (HH).
                    let (bx0, by0) = (band.x0, band.y0);
                    let block = move |x: usize, y: usize| {
                        // +1: the cells before an anchor point have index -1.
                        ((((bx0 + x as i64 - ax) >> xcb) + 1) as usize, (((by0 + y as i64 - ay) >> ycb) + 1) as usize)
                    };
                    let mb = band.numbps.max(0) as u32;
                    vms_band(
                        &mut buf[oy * stride + ox..],
                        bw,
                        bh,
                        stride,
                        vms,
                        gain,
                        f64::from(band.stepsize),
                        mb,
                        ri,
                        &block,
                        forward,
                    )
                    .map_err(|_| TcdError::InconsistentTileData)?;
                }
            }
            let data: &mut [i32] = if forward {
                crate::tcd::tilecomp_encode_samples(tilec)?
            } else {
                &mut tilec.data_storage
            };
            for (d, v) in data[..total].iter_mut().zip(buf) {
                *d = v.to_bits() as i32;
            }
        }
        Ok(())
    }
}


// ---------------------------------------------------------------------------
// Tile-level reconstruction (runs after the inverse 2-D DWT).
// ---------------------------------------------------------------------------

/// One reconstructed image component of a tile when the Part 2 multiple
/// component transform defines the output components: `data` holds the
/// samples of `[x0, x1) x [y0, y1)` (component coordinates at the decoded
/// resolution), row-major.
#[derive(Clone, Debug, Default)]
pub struct P2OutComp {
    pub data: Vec<i32>,
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub resno_decoded: u32,
}

/// How a tile's components are reconstructed after the inverse DWT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileMode {
    /// Part 1 only (RCT/ICT, DC level shift).
    Part1,
    /// DCO and/or NLT, in place in the tile-component buffers.
    InPlace,
    /// A CBD marker segment defines the reconstructed image components
    /// (Annex J): they are produced into `opj_tcd::part2_out`.
    Output,
}

/// The reconstruction mode of a tile with parameters `p2` in a codestream
/// with capabilities `rsiz`.
pub fn tile_mode(rsiz: u16, p2: Option<&Part2Tcp>) -> TileMode {
    let Some(p2) = p2 else {
        return TileMode::Part1;
    };
    if rsiz & RSIZ_PART2 == 0 {
        return TileMode::Part1;
    }
    if rsiz & RSIZ_MCT != 0 && p2.cbd.is_some() {
        return TileMode::Output;
    }
    if p2.dco.is_some() || p2.nlt.iter().any(|n| matches!(n.kind, NltKind::Gamma { .. } | NltKind::Lut { .. })) {
        return TileMode::InPlace;
    }
    TileMode::Part1
}

/// Number of reconstructed image components when the CBD defines them.
pub fn output_numcomps(rsiz: u16, p2: Option<&Part2Tcp>) -> Option<usize> {
    if tile_mode(rsiz, p2) == TileMode::Output {
        p2.and_then(|p| p.cbd.as_ref()).map(|c| c.len())
    } else {
        None
    }
}

/// The codestream component whose sample grid reconstructed image component
/// `n` inherits under the main header's MCO/MCC (J.2.3: a collection's
/// inputs share one grid, its outputs take it). Null components and
/// components no stage produces fall back to component 0.
pub fn output_geometry_source(p2: &Part2Tcp, n: usize, numcomps: usize) -> usize {
    let stages = p2.mco.clone().unwrap_or_default();
    let mut idx = n;
    for &imcc in stages.iter().rev() {
        let Some(cols) = p2
            .mcc
            .iter()
            .find(|m| m.index == imcc)
            .and_then(|m| parse_collections(m).ok())
        else {
            return 0;
        };
        let Some(col) = cols
            .iter()
            .find(|c| c.outputs.iter().any(|&w| usize::from(w) == idx))
        else {
            return 0;
        };
        idx = usize::from(col.inputs[0]);
    }
    if idx < numcomps {
        idx
    } else {
        0
    }
}

/// Precision/signedness of reconstructed component `n` before any NLT.
fn recon_depth(p2: &Part2Tcp, n: usize, siz: &[(u32, bool)], mode: TileMode) -> (u32, bool) {
    if mode == TileMode::Output {
        if let Some(bd) = p2.cbd.as_ref().and_then(|c| c.get(n)) {
            if let Ok(d) = bd_to_prec(*bd) {
                return d;
            }
        }
    }
    siz.get(n).copied().unwrap_or((8, false))
}

/// Precision/signedness of decoded component `n` (after the NLT, K.1.3).
pub fn final_depth(p2: &Part2Tcp, n: usize, siz: &[(u32, bool)], mode: TileMode) -> (u32, bool) {
    let d = recon_depth(p2, n, siz, mode);
    match p2.nlt_for(n) {
        Some(nlt) => bd_to_prec(nlt.bd).unwrap_or(d),
        None => d,
    }
}

/// Finish one reconstructed sample: offset already applied; round/clip to
/// the reconstructed depth, apply the NLT, round/clip to the final depth.
fn finish_sample(x: f64, rd: (u32, bool), nlt: Option<&Nlt>) -> i32 {
    let (lo, hi) = range_of(rd.0, rd.1);
    let y = round_clip(x, lo, hi);
    match nlt {
        None => y,
        Some(n) => {
            let (bz, sz) = bd_to_prec(n.bd).unwrap_or(rd);
            let (zl, zh) = range_of(bz, sz);
            round_clip(nlt_apply(n, f64::from(y), rd.0, rd.1), zl, zh)
        }
    }
}

impl crate::tcd::opj_tcd {
    /// Part 2 replacement for `mct_decode` + `dc_level_shift_decode`
    /// (Annexes B, J, K). Called after the inverse DWT of the tile.
    pub(crate) fn part2_component_decode(
        &mut self,
        mode: TileMode,
        p_manager: &mut dyn crate::event::EventReporter,
    ) -> Result<(), crate::tcd::TcdError> {
        use crate::tcd::{tilecomp_output_geometry, TcdError};
        self.part2_out.clear();
        // SAFETY: tcp / image / cp are the borrowed views set up by
        // decode_tile; they point at the codec's cp and private image,
        // separate allocations from the tcd's own tile storage.
        let (tcp, image, rsiz) = unsafe { (&*self.tcp, &*self.image, (*self.cp).rsiz) };
        let Some(p2) = tcp.p2c.as_deref() else {
            return Ok(());
        };
        let mct_active = mode == TileMode::Output
            && tcp.mct & 6 != 0
            && p2.mco.as_ref().is_some_and(|m| !m.is_empty());
        // Part 1 RCT/ICT on components 0..2 when no Part 2 transform runs.
        if !mct_active && tcp.mct == 1 && !self.mct_decode(p_manager) {
            return Err(TcdError::MctDecodeFailed);
        }
        let whole = self.whole_tile_decoding;
        let numcomps = image.numcomps as usize;
        let siz: Vec<(u32, bool)> = image.comps_storage[..numcomps]
            .iter()
            .map(|c| (c.prec, c.sgnd != 0))
            .collect();
        let used = self.used_component.clone();
        let tile = self
            .tcd_image_storage
            .as_mut()
            .and_then(|t| t.tile_storage.as_mut())
            .ok_or(TcdError::InconsistentTileData)?;
        if tile.comps.len() < numcomps || tcp.tccps_storage.len() < numcomps {
            return Err(TcdError::InvalidComponent);
        }
        let dco = if mct_active { None } else { p2.dco.clone() };
        if mct_active && p2.dco.is_some() {
            p_manager.emit(
                crate::event::EventKind::Warning,
                "DCO ignored: it shall not be used with the multiple component transform",
            );
        }

        // Geometry and sample buffer of each codestream component.
        struct Src {
            w: u32,
            h: u32,
            stride: usize,
            win: bool,
            x0: i64,
            y0: i64,
            resno: u32,
        }
        let mut srcs: Vec<Option<Src>> = Vec::with_capacity(numcomps);
        for c in 0..numcomps {
            if !used.is_empty() && !used[c] {
                srcs.push(None);
                continue;
            }
            let resno = image.comps_storage[c].resno_decoded;
            let tilec = &tile.comps[c];
            let (w, h, extra, win) = tilecomp_output_geometry(tilec, resno, whole)
                .ok_or(TcdError::InconsistentTileData)?;
            let res = &tilec.resolutions_storage[resno as usize];
            let (x0, y0) = if win {
                (i64::from(res.win_x0), i64::from(res.win_y0))
            } else {
                (res.x0, res.y0)
            };
            let buf_len = if win {
                tilec.data_win_storage.len()
            } else {
                tilec.data_storage.len()
            };
            let stride = w as usize + extra as usize;
            if w != 0 && h != 0 && (h as usize - 1) * stride + w as usize > buf_len {
                return Err(TcdError::InconsistentTileData);
            }
            srcs.push(Some(Src {
                w,
                h,
                stride,
                win,
                x0,
                y0,
                resno,
            }));
        }
        let float_comp: Vec<bool> = (0..numcomps)
            .map(|c| tcp.tccps_storage[c].qmfbid != 1)
            .collect();

        if mode == TileMode::InPlace {
            for c in 0..numcomps {
                let Some(s) = &srcs[c] else { continue };
                let offset = match &dco {
                    Some(d) => d.get(c).copied().unwrap_or(0.0),
                    None => f64::from(tcp.tccps_storage[c].m_dc_level_shift),
                };
                let rd = siz[c];
                let nlt = p2.nlt_for(c);
                let buf = if s.win {
                    &mut tile.comps[c].data_win_storage
                } else {
                    &mut tile.comps[c].data_storage
                };
                for row in 0..s.h as usize {
                    let base = row * s.stride;
                    for v in &mut buf[base..base + s.w as usize] {
                        let x = if float_comp[c] {
                            f64::from(f32::from_bits(*v as u32))
                        } else {
                            f64::from(*v)
                        };
                        *v = finish_sample(x + offset, rd, nlt);
                    }
                }
            }
            return Ok(());
        }

        // Output mode: extract the spatially reconstructed components.
        let ncbd = p2.cbd.as_ref().map_or(0, |c| c.len());
        let mut lens = Vec::with_capacity(numcomps);
        let mut inputs: Vec<Option<Comp>> = Vec::with_capacity(numcomps);
        for c in 0..numcomps {
            let Some(s) = &srcs[c] else {
                lens.push(0);
                inputs.push(None);
                continue;
            };
            let n = s.w as usize * s.h as usize;
            lens.push(n);
            let mut v = Vec::new();
            v.try_reserve_exact(n).map_err(|_| TcdError::OutOfMemory)?;
            let buf = if s.win {
                &tile.comps[c].data_win_storage
            } else {
                &tile.comps[c].data_storage
            };
            for row in 0..s.h as usize {
                let base = row * s.stride;
                for &x in &buf[base..base + s.w as usize] {
                    v.push(if float_comp[c] {
                        f64::from(f32::from_bits(x as u32))
                    } else {
                        f64::from(x)
                    });
                }
            }
            if !mct_active {
                // No transform in this tile (Nmco = 0): Part 1 DC level
                // shift (J.2.1), or the DCO offsets.
                let off = match &dco {
                    Some(d) => d.get(c).copied().unwrap_or(0.0),
                    None => f64::from(tcp.tccps_storage[c].m_dc_level_shift),
                };
                for x in &mut v {
                    *x += off;
                }
            }
            inputs.push(Some(Comp { v, geo: c }));
        }
        let recon = if mct_active {
            // ATK markers of the tile, then of the main header.
            // SAFETY: cp is the codec's live coding parameters (as above).
            let main_atks = unsafe { &(*self.cp).p2.atks };
            let atks: Vec<_> = tcp.p2.atks.iter().chain(main_atks.iter()).cloned().collect();
            match run_mct(p2, &atks, inputs, &lens, ncbd) {
                Ok(r) => r,
                Err(e) => {
                    p_manager.emit(
                        crate::event::EventKind::Error,
                        &format!("Multiple component transform: {e}"),
                    );
                    return Err(TcdError::MctDecodeFailed);
                }
            }
        } else {
            let mut r = inputs;
            r.resize(ncbd, None);
            r.truncate(ncbd);
            r
        };
        let mut outs = Vec::with_capacity(ncbd);
        for (n, comp) in recon.into_iter().enumerate() {
            let geo = comp.as_ref().map_or(0, |c| c.geo);
            let Some(s) = srcs.get(geo).and_then(|s| s.as_ref()) else {
                outs.push(P2OutComp::default());
                continue;
            };
            let rd = recon_depth(p2, n, &siz, mode);
            let nlt = p2.nlt_for(n);
            let len = s.w as usize * s.h as usize;
            let mut data = Vec::new();
            data.try_reserve_exact(len).map_err(|_| TcdError::OutOfMemory)?;
            match comp {
                Some(c) => data.extend(c.v.iter().map(|&x| finish_sample(x, rd, nlt))),
                None => data.resize(len, finish_sample(0.0, rd, None)),
            }
            outs.push(P2OutComp {
                data,
                x0: s.x0,
                y0: s.y0,
                x1: s.x0 + i64::from(s.w),
                y1: s.y0 + i64::from(s.h),
                resno_decoded: s.resno,
            });
        }
        self.part2_out = outs;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wavelet_53_inverts_forward() {
        // Forward 5-3 (T.800 F.4.8.1) on [i0, i0+n), then inverse.
        fn fwd53(x: &[i128], i0: i64) -> Vec<i128> {
            let n = x.len() as i64;
            if n == 1 {
                return vec![if i0 & 1 == 0 { x[0] } else { 2 * x[0] }];
            }
            let p = 2 * (n - 1);
            let ext = |i: i64| x[((i - i0).rem_euclid(p)).min(p - (i - i0).rem_euclid(p)) as usize];
            let odd = |k: i64| ext(k) - floor_div(ext(k - 1) + ext(k + 1), 2);
            (i0..i0 + n)
                .map(|k| {
                    if k & 1 != 0 {
                        odd(k)
                    } else {
                        ext(k) + floor_div(odd(k - 1) + odd(k + 1) + 2, 4)
                    }
                })
                .collect()
        }
        for n in 1..12usize {
            for i0 in 0..4i64 {
                let x: Vec<i128> = (0..n as i128).map(|v| (v * 37 + 11) % 23 - 7).collect();
                let y = fwd53(&x, i0);
                // One level: deinterleave into [LL, HL].
                let mut c: Vec<i128> = (i0..i0 + n as i64)
                    .filter(|k| k & 1 == 0)
                    .map(|k| y[(k - i0) as usize])
                    .collect();
                c.extend(
                    (i0..i0 + n as i64)
                        .filter(|k| k & 1 != 0)
                        .map(|k| y[(k - i0) as usize]),
                );
                assert_eq!(idwt_vector_53(&c, i0, 1), x, "n={n} i0={i0}");
            }
        }
    }

    #[test]
    fn reversible_dependency_roundtrip() {
        // Forward J-16 vs inverse J-15 with M = 3.
        let t: Vec<i128> = vec![3, 4, -5, 7, 8]; // t10 t11 t20 t21 t22
        let o = [5i128, -3, 2];
        let x = Xform::DepRev {
            t: t.clone(),
            o: o.to_vec(),
        };
        let wsrc = [100i128, -40, 77];
        // Forward (informative J-16, with the evident C2 typo fixed).
        let c0 = wsrc[0] - o[0];
        let s1 = t[0] * wsrc[0] + floor_div(t[1], 2);
        let c1 = -floor_div(s1, t[1]) + wsrc[1] - o[1];
        let s2 = t[2] * wsrc[0] + t[3] * wsrc[1] + floor_div(t[4], 2);
        let c2 = -floor_div(s2, t[4]) + wsrc[2] - o[2];
        let mut w = [0f64; 3];
        let mut tmp = Vec::new();
        apply_sample(&x, &[c0 as f64, c1 as f64, c2 as f64], &mut w, &mut tmp);
        assert_eq!(w, [100.0, -40.0, 77.0]);
    }

    // -- End-to-end decodes of generated Part 2 codestreams ---------------

    use crate::api::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent};

    fn seg(marker: u16, body: &[u8]) -> Vec<u8> {
        let mut v = marker.to_be_bytes().to_vec();
        v.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(body);
        v
    }

    /// Lossless 5-3 codestream of `comps` (signed `prec`-bit planes).
    fn encode(w: u32, h: u32, prec: u8, signed: bool, comps: &[Vec<i32>], res: u32) -> Vec<u8> {
        let comps = comps
            .iter()
            .map(|c| ImageComponent::new(w, h, prec, signed, c.clone()).unwrap())
            .collect();
        let img = Image::new(w, h, ColorSpace::Unknown, comps).unwrap();
        Encoder::new().mct(false).resolutions(res).encode(&img).unwrap()
    }

    /// OR `rsiz` into SIZ, set the COD MCT byte, insert `main` before SOT.
    fn patch(cs: &[u8], rsiz: u16, cod_mct: Option<u8>, main: &[u8]) -> Vec<u8> {
        let mut v = cs.to_vec();
        let r = u16::from_be_bytes([v[6], v[7]]) | rsiz;
        v[6..8].copy_from_slice(&r.to_be_bytes());
        let cod = v.windows(2).position(|w| w == [0xff, 0x52]).unwrap();
        if let Some(m) = cod_mct {
            v[cod + 8] = m;
        }
        let sot = v.windows(2).position(|w| w == [0xff, 0x90]).unwrap();
        v.splice(sot..sot, main.iter().copied());
        v
    }

    fn decode(cs: &[u8]) -> Result<Image, crate::Error> {
        Decoder::new().format(Format::J2k).decode(cs)
    }

    fn mct(index: u8, atype: u8, etype: u8, values: &[f64]) -> Vec<u8> {
        let mut b = vec![0, 0];
        b.extend_from_slice(&(u16::from(index) | (u16::from(atype) << 8) | (u16::from(etype) << 10)).to_be_bytes());
        b.extend_from_slice(&[0, 0]);
        for &v in values {
            match etype {
                0 => b.extend_from_slice(&(v as i16).to_be_bytes()),
                1 => b.extend_from_slice(&(v as i32).to_be_bytes()),
                2 => b.extend_from_slice(&(v as f32).to_be_bytes()),
                _ => b.extend_from_slice(&v.to_be_bytes()),
            }
        }
        seg(0xff74, &b)
    }

    /// MCC with one collection: type, inputs, outputs, Tmcc.
    fn mcc(index: u8, xtype: u8, inputs: &[u8], outputs: &[u8], tmcc: u32) -> Vec<u8> {
        let mut b = vec![0, 0, index, 0, 0, 0, 1, xtype];
        b.extend_from_slice(&(inputs.len() as u16).to_be_bytes());
        b.extend_from_slice(inputs);
        b.extend_from_slice(&(outputs.len() as u16).to_be_bytes());
        b.extend_from_slice(outputs);
        b.extend_from_slice(&tmcc.to_be_bytes()[1..]);
        seg(0xff75, &b)
    }

    fn cbd(depths: &[(u8, bool)]) -> Vec<u8> {
        let mut b = (depths.len() as u16).to_be_bytes().to_vec();
        b.extend(depths.iter().map(|&(p, s)| (p - 1) | if s { 0x80 } else { 0 }));
        seg(0xff78, &b)
    }

    fn planes(w: u32, h: u32, n: usize, range: i32) -> Vec<Vec<i32>> {
        (0..n)
            .map(|c| {
                (0..(w * h) as i32)
                    .map(|i| ((i * (7 + 2 * c as i32) + (i / 5) * 3) % (2 * range + 1)) - range)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn irreversible_decorrelation_with_offsets_and_more_outputs() {
        let (w, h) = (13, 9);
        let cs = planes(w, h, 2, 60);
        // 2 inputs -> 3 outputs (output order 2, 0, 1); offsets 100, 0, -3.
        let t = [1.0, 0.5, 0.0, 1.0, 0.25, -0.25];
        let o = [100.0, 0.0, -3.0];
        let main = [
            cbd(&[(10, true); 3]),
            mct(1, 1, 3, &t),
            mct(2, 2, 1, &o),
            mcc(1, 1, &[0, 1], &[2, 0, 1], 1 | (2 << 8)),
            seg(0xff77, &[1, 1]),
        ]
        .concat();
        let data = patch(&encode(w, h, 9, true, &cs, 2), 0x8100, Some(2), &main);
        let img = decode(&data).unwrap();
        assert_eq!(img.components.len(), 3);
        for i in 0..(w * h) as usize {
            let c = [f64::from(cs[0][i]), f64::from(cs[1][i])];
            for j in 0..3 {
                let v = (t[2 * j] * c[0] + t[2 * j + 1] * c[1] + o[j]).round_ties_even().clamp(-512.0, 511.0) as i32;
                let out = [2, 0, 1][j];
                assert_eq!(img.components[out].data.as_i32().unwrap()[i], v, "sample {i} output {out}");
            }
        }
        assert!(img.components.iter().all(|c| c.precision == 10 && c.signed));
        // Component selection picks reconstructed components.
        let sel = Decoder::new().format(Format::J2k).components(&[2]).decode(&data).unwrap();
        assert_eq!(sel.components[0].data, img.components[2].data);
        // Region decode matches the whole decode.
        let reg = Decoder::new().format(Format::J2k).region(3, 2, 6, 5).decode(&data).unwrap();
        for y in 0..5usize {
            for x in 0..6usize {
                assert_eq!(reg.components[1].data.as_i32().unwrap()[y * 6 + x], img.components[1].data.as_i32().unwrap()[(y + 2) * w as usize + x + 3]);
            }
        }
    }

    #[test]
    fn reversible_wavelet_mct_is_lossless() {
        // Forward 5-3 across 5 components (one level, offset 1), inverse in
        // the decoder must restore the samples exactly.
        let (w, h) = (7, 6);
        let src = planes(w, h, 5, 100);
        let n = (w * h) as usize;
        let mut coded = vec![vec![0i32; n]; 5];
        for i in 0..n {
            let x: Vec<i128> = (0..5).map(|c| i128::from(src[c][i])).collect();
            // T.800 F.4.8.1 forward on [1, 6): odd positions 1, 3, 5 high-pass.
            let ext = |k: i64| x[((k - 1).rem_euclid(8)).min(8 - (k - 1).rem_euclid(8)) as usize];
            let hp = |k: i64| ext(k) - floor_div(ext(k - 1) + ext(k + 1), 2);
            let lp = |k: i64| ext(k) + floor_div(hp(k - 1) + hp(k + 1) + 2, 4);
            let y = [lp(2), lp(4), hp(1), hp(3), hp(5)];
            for c in 0..5 {
                coded[c][i] = y[c] as i32;
            }
        }
        let main = [
            cbd(&[(8, true); 5]),
            mcc(1, 3, &[0, 1, 2, 3, 4], &[0, 1, 2, 3, 4], 1 | (1 << 16)),
            seg(0xff77, &[1, 1]),
        ]
        .concat();
        let mut main = main;
        // Omcc = 1 follows the 24-bit Tmcc of the wavelet collection.
        let mcc_end = main.windows(2).position(|w| w == [0xff, 0x77]).unwrap();
        main.splice(mcc_end..mcc_end, 1u32.to_be_bytes());
        let l = main.windows(2).position(|w| w == [0xff, 0x75]).unwrap() + 2;
        let len = u16::from_be_bytes([main[l], main[l + 1]]) + 4;
        main[l..l + 2].copy_from_slice(&len.to_be_bytes());
        let data = patch(&encode(w, h, 11, true, &coded, 2), 0x8100, Some(4), &main);
        let img = decode(&data).unwrap();
        for c in 0..5 {
            assert_eq!(img.components[c].data, src[c], "component {c}");
        }
    }

    #[test]
    fn dco_and_lut_nlt() {
        let (w, h) = (8, 8);
        let cs = planes(w, h, 2, 100);
        // DCO (signed 16-bit offsets) 30 and 128; NLT LUT (2 points, identity
        // ramp 0..255 -> 0..15) on component 1 only.
        let mut dco = vec![1u8];
        dco.extend_from_slice(&30i16.to_be_bytes());
        dco.extend_from_slice(&128i16.to_be_bytes());
        let mut nlt = vec![0, 1, 3, 2, 0, 1];
        nlt.extend_from_slice(&0u32.to_be_bytes());
        nlt.extend_from_slice(&u32::MAX.to_be_bytes());
        nlt.extend_from_slice(&[8, 0, 255]);
        let main = [seg(0xff70, &dco), seg(0xff76, &nlt)].concat();
        let data = patch(&encode(w, h, 8, false, &cs.iter().map(|c| c.iter().map(|v| v + 128).collect()).collect::<Vec<_>>(), 2), 0x8201, None, &main);
        let img = decode(&data).unwrap();
        assert_eq!((img.components[1].precision, img.components[1].signed), (4, false));
        for i in 0..(w * h) as usize {
            assert_eq!(img.components[0].data.as_i32().unwrap()[i], (cs[0][i] + 30).clamp(0, 255));
            let y = (cs[1][i] + 128).clamp(0, 255);
            assert_eq!(img.components[1].data.as_i32().unwrap()[i], (f64::from(y) / 255.0 * 15.0).round_ties_even() as i32);
        }
    }

    #[test]
    fn malformed_component_segments_are_errors() {
        let (w, h) = (8, 8);
        let base = encode(w, h, 8, true, &planes(w, h, 3, 50), 2);
        let good = [mct(1, 1, 2, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]), mcc(1, 1, &[0, 1, 2], &[0, 1, 2], 1)].concat();
        let cases: Vec<Vec<u8>> = vec![
            // MCO references a missing MCC.
            [cbd(&[(8, true); 3]), good.clone(), seg(0xff77, &[1, 7])].concat(),
            // MCC references a missing MCT array.
            [cbd(&[(8, true); 3]), mcc(1, 1, &[0, 1, 2], &[0, 1, 2], 9), seg(0xff77, &[1, 1])].concat(),
            // Wrong array size for the collection.
            [cbd(&[(8, true); 3]), mct(1, 1, 2, &[1.0, 0.0]), mcc(1, 1, &[0, 1, 2], &[0, 1, 2], 1), seg(0xff77, &[1, 1])].concat(),
            // Input component beyond Csiz.
            [cbd(&[(8, true); 3]), mcc(1, 1, &[0, 1, 5], &[0, 1, 2], 0), seg(0xff77, &[1, 1])].concat(),
            // Truncated segments.
            [cbd(&[(8, true); 3]), seg(0xff75, &[0, 0, 1, 0])].concat(),
            seg(0xff78, &[0, 3, 7]),
            seg(0xff70, &[1, 0]),
            seg(0xff76, &[0, 0, 7]),
            seg(0xff71, &[0, 0, 1]),
            // Reserved MCT array type.
            seg(0xff74, &[0, 0, 3, 1, 0, 0]),
        ];
        for (k, main) in cases.iter().enumerate() {
            let data = patch(&base, 0x8301, Some(2), main);
            assert!(decode(&data).is_err(), "case {k}");
        }
    }

    /// Rewrite a 0-level reversible codestream to the 9-7 filter with QCD
    /// `style` and body (`eps` -> SPqcd bytes): the decoder sees the coded
    /// samples as quantization indices.
    fn requant(cs: &[u8], rsiz: u16, style: u8, body: impl Fn(u8) -> Vec<u8>) -> Vec<u8> {
        let mut v = patch(cs, rsiz, None, &[]);
        let cod = v.windows(2).position(|w| w == [0xff, 0x52]).unwrap();
        v[cod + 13] = 0;
        let q = v.windows(2).position(|w| w == [0xff, 0x5c]).unwrap();
        let len = usize::from(u16::from_be_bytes([v[q + 2], v[q + 3]]));
        let g = v[q + 4] >> 5;
        let eps = v[q + 5] >> 3;
        let mut b = vec![style | (g << 5)];
        b.extend(body(eps));
        v.splice(q..q + 2 + len, seg(0xff5c, &b));
        v
    }

    #[test]
    fn deadzone_and_tcq_codestreams() {
        let (w, h) = (9, 7);
        let q: Vec<i32> = (0..w * h).map(|i| (i as i32 * 5 % 17) - 8).collect();
        let base = encode(w, h, 12, true, std::slice::from_ref(&q), 1);
        // Delta = 1 + 1024/2048 for the LL band (Rb = eps).
        let step = |eps: u8| ((u16::from(eps) << 11) | 1024).to_be_bytes().to_vec();
        let delta = 1.5f64;
        // Style 5: nz = 0.25 per band.
        let data = requant(&base, 0x8002, 5, |e| [0x2000u16.to_be_bytes().to_vec(), step(e)].concat());
        let img = decode(&data).unwrap();
        for (i, &v) in q.iter().enumerate() {
            let x = if v == 0 { 0.0 } else { f64::from(v.signum()) * (f64::from(v.abs()) + 0.5 - 0.25) * delta };
            assert_eq!(img.components[0].data.as_i32().unwrap()[i], x.round_ties_even() as i32, "sample {i}");
        }
        // Style 10: TCQ, every pass decoded: compare with the unit-level
        // reconstruction in code-block scan order.
        let data = requant(&base, 0x8004, 10, step);
        let img = decode(&data).unwrap();
        let mut d: Vec<i32> = q.iter().map(|&v| if v == 0 { 0 } else { v.signum() * (2 * v.abs() + 1) }).collect();
        dequant_cblk(&mut d, w as usize, 0.0, true, true, delta as f32);
        for (i, &bits) in d.iter().enumerate() {
            let x = f64::from(f32::from_bits(bits as u32));
            assert_eq!(img.components[0].data.as_i32().unwrap()[i], x.round_ties_even() as i32, "sample {i}");
        }
    }

    #[test]
    fn visual_masking_whole_tile_and_region() {
        let (w, h) = (16, 12);
        let src = planes(w, h, 1, 120);
        let comps = vec![ImageComponent::new(w, h, 8, true, src[0].clone()).unwrap()];
        let img = Image::new(w, h, ColorSpace::Unknown, comps).unwrap();
        let cs = Encoder::new().irreversible(true).resolutions(3).encode(&img).unwrap();
        // minlevel 1, win_width 2, bits_retained 9, alpha 0.7, beta 0.2.
        let vms = seg(0xff71, &[0xff, 0xff, 1, 2, 9, 90, 26]);
        let data = patch(&cs, 0x8008, None, &vms);
        let plain = decode(&cs).unwrap();
        let full = decode(&data).unwrap();
        assert_ne!(full.components[0].data, plain.components[0].data);
        let reg = Decoder::new().format(Format::J2k).region(5, 3, 7, 6).decode(&data).unwrap();
        for y in 0..6usize {
            for x in 0..7usize {
                assert_eq!(reg.components[0].data.as_i32().unwrap()[y * 7 + x], full.components[0].data.as_i32().unwrap()[(y + 3) * w as usize + x + 5]);
            }
        }
    }

    #[test]
    fn deadzone_and_tcq_dequantization() {
        // Deadzone: |x| reduced by nz * delta.
        let mut d = [0i32, 5, -5, 9];
        dequant_cblk(&mut d, 4, 0.25, false, true, 2.0);
        let f: Vec<f32> = d.iter().map(|&v| f32::from_bits(v as u32)).collect();
        assert_eq!(f, [0.0, 4.5, -4.5, 8.5]);
        // TCQ, full: q = 2 (d = 5) in state 0 (A0) -> 3 delta_f - r delta_f;
        // state then 0 (even) -> q = 1 (d = 3) -> delta_f - r delta_f; odd -> 4.
        let mut d = [5i32, 3, -3, 0];
        dequant_cblk(&mut d, 1, 0.0, true, true, 2.0);
        let f: Vec<f32> = d.iter().map(|&v| f32::from_bits(v as u32)).collect();
        // delta_f = 1. Third sample in state 4 (A0): q = -1 -> -2 + 0.125.
        assert_eq!(f, [3.0 - 0.125, 1.0 - 0.125, -2.0 + 0.125, 0.0]);
        // TCQ, partial: LSB of q zeroed, Part 1 reconstruction.
        let mut d = [5i32, 7, 4];
        dequant_cblk(&mut d, 3, 0.0, true, false, 2.0);
        let f: Vec<f32> = d.iter().map(|&v| f32::from_bits(v as u32)).collect();
        assert_eq!(f, [5.0, 5.0, 4.0]);
    }
}
