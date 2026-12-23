//! JPEG 2000 Part 2 (ITU-T T.801 | ISO/IEC 15444-2) wavelet extensions:
//! arbitrary transformation kernels (ATK marker, Annexes G and H) and
//! downsampling factor styles (DFS marker, Annex F).
//!
//! Clause references are to ITU-T T.801 (08/2002).
//!
//! * DFS (A.3.3, F.1.2, F.2.5): every decomposition level splits the
//!   lower resolution horizontally and vertically (LL/HL/LH/HH, as in
//!   Part 1), horizontally only (LX/HX) or vertically only (XL/XH).
//!   Levels past the signalled ones repeat the last signalled split
//!   (INIT_S_R, Figure F.11). A component's splits are kept as two bit
//!   masks of the levels that do *not* split horizontally / vertically, so
//!   the all-zero default is the Part 1 (dyadic) decomposition.
//! * ATK (A.3.5): lifting kernels, reversible (integer, H-3) or
//!   irreversible (H-4 plus the K scaling, H-1/H-2), with whole-sample
//!   symmetric (WS, Annex G) or arbitrary (ARB, Annex H) lifting filters and
//!   whole-sample symmetric or constant boundary extension. WS kernels are
//!   unfolded into ARB form (H.1.2), so one lifting engine serves both.
//!
//! Lifting step order: the steps are applied in synthesis in the order the
//! ATK marker signals them, the first one updating the sub-sequence of
//! parity `minit` and the following ones alternating. This is how both the
//! Kakadu-produced conformance streams (`atk_rev_53_rounding.j2c` signals
//! the 5-3 update step first) and the HTJ2K `ATK_DFS_*` streams are
//! written, and it reproduces their reference images exactly (lossless) or
//! within one count. T.801 (08/2002) Equations G-2/H-3 index the steps the
//! other way round (synthesis from s = NLS-1 down to 0, Tables G.2 to G.6
//! listing analysis order); the codestreams in the field follow the order
//! above.

use super::dwt::DwtError;
use super::tcd;
use std::sync::Arc;

/// Pcap bit of Part 2 (T.800 A.5.2: bit `32 - i` for Part `i`).
pub const PCAP_PART2: u32 = 1 << 30;

/// Highest decomposition level a mask can describe (Part 1 allows 32).
pub const MAX_LEVELS: u32 = 32;

/// One lifting step in ARB form (Annex H): the samples of parity `parity`
/// are updated, at absolute index `t`, with the taps
/// `t + 1 - 2 * parity + 2 * (k + off)` for `k` in `0..taps`.
#[derive(Clone, Debug, PartialEq)]
pub struct LiftStep {
    pub parity: u8,
    pub off: i32,
    /// Reversible kernels only: base-2 scaling exponent and additive residue.
    pub eps: u32,
    pub beta: i64,
    /// Integer lifting coefficients (reversible kernels).
    pub coef_i: Vec<i64>,
    /// Real lifting coefficients (irreversible kernels).
    pub coef_f: Vec<f64>,
}

/// An arbitrary transformation kernel (A.3.5), in synthesis order.
#[derive(Clone, Debug, PartialEq)]
pub struct AtkKernel {
    /// Satk index (2..=255; the built-in Part 1 kernels use 0 and 1).
    pub index: u8,
    pub reversible: bool,
    /// Exten = WS (true) or CON (false).
    pub symmetric_extension: bool,
    /// Irreversible scaling factor K (1 for reversible kernels).
    pub k: f64,
    pub steps: Vec<LiftStep>,
}

/// Part 2 wavelet state of a tile-component (stored in `opj_tccp`).
#[derive(Clone, Debug, Default)]
pub struct Part2Tccp {
    /// DFS marker index named by the main-header COC (0: none).
    pub dfs_index: u8,
    /// Levels (bit `lev - 1`) that do not split horizontally / vertically.
    pub no_hsplit: u32,
    pub no_vsplit: u32,
    /// Transformation byte when it names an ATK marker (2..=255, 0: none).
    pub atk_index: u8,
    /// The resolved kernel of `atk_index`.
    pub kernel: Option<Arc<AtkKernel>>,
    /// Non-zero: the number of decomposition levels is the element count
    /// Idfs of this DFS marker, resolved at the end of the main header (a
    /// COD naming a DFS marker without precinct sizes, see
    /// `read_sp_cod_sp_coc`).
    pub nl_from_dfs: u8,
    /// ADS marker index named by a tile-part COD/COC (0: none, A.3.4).
    pub ads_index: u8,
    /// Split trees of decomposition levels `1..=NL` resolved from the ADS
    /// marker (with the DFS); None without ADS (simple splits per level).
    pub trees: Option<Arc<Vec<Node>>>,
    /// Single sample overlap (COD/COC SSO field, Annex I.3).
    pub sso: Option<Sso>,
    /// Arbitrary regions of interest (RGN Srgn 1 / 2, Annex L) that apply
    /// to the tile-component.
    pub rois: Vec<RoiShape>,
}

/// One region of interest of an RGN marker segment with Srgn 1 or 2
/// (T.801 A.2.5, Table A.18), on the reference grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoiShape {
    /// Scaling value s (binary shift).
    pub shift: u8,
    /// Ellipse (Srgn 2, L-10) or rectangle (Srgn 1, L-9).
    pub ellipse: bool,
    pub xa: u32,
    pub ya: u32,
    pub xb: u32,
    pub yb: u32,
}

impl RoiShape {
    /// Whether reference grid point (x, y) is inside (L-9 / L-10).
    fn contains(&self, x: u64, y: u64) -> bool {
        let (xa, ya, xb, yb) = (u64::from(self.xa), u64::from(self.ya), u64::from(self.xb), u64::from(self.yb));
        if self.ellipse {
            let (dx, dy) = (x.abs_diff(xa), y.abs_diff(ya));
            if dx > xb || dy > yb {
                return false;
            }
            // Rearrange L-10 to avoid summing two 128-bit products.
            // After the bounds check every factor fits in 32 bits.
            let (a, b) = (u128::from(xb), u128::from(yb));
            let (dx, dy) = (u128::from(dx), u128::from(dy));
            b * b * dx * dx <= a * a * (b * b - dy * dy)
        } else {
            x >= xa && x < xa + xb && y >= ya && y < ya + yb
        }
    }
}

/// Parses the SPrgn of Srgn 1 / 2 (Table A.18).
pub fn parse_roi(ellipse: bool, d: &[u8]) -> Option<RoiShape> {
    if d.len() != 17 {
        return None;
    }
    let w = |i: usize| u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]);
    Some(RoiShape { shift: d[0], ellipse, xa: w(1), ya: w(5), xb: w(9), yb: w(13) })
}

/// The ROI scaling map of a tile-component (Annex L.3): per coefficient,
/// at its position in the (full resolution) sub-band buffer layout,
/// `max_i(s_i * M_i)` with `M_i` the decomposed mask of ROI `i`.
#[derive(Debug)]
pub struct RoiMap {
    pub data: Vec<i32>,
    pub stride: usize,
}

impl RoiMap {
    /// Smallest and largest value over a `w` x `h` window at `(x, y)`.
    pub fn range(&self, x: usize, y: usize, w: usize, h: usize) -> (i32, i32) {
        let (mut lo, mut hi) = (i32::MAX, 0);
        for j in y..y + h {
            let row = j * self.stride;
            for &v in self.data.get(row + x..row + x + w).unwrap_or(&[]) {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        (if lo == i32::MAX { 0 } else { lo }, hi)
    }

    /// Value at `(x, y)` (0 outside).
    #[inline]
    pub fn at(&self, x: usize, y: usize) -> i32 {
        self.data.get(y * self.stride + x).copied().unwrap_or(0)
    }
}

/// One-dimensional ROI mask decomposition (L.3.4, L-11 / L-12; with SSO
/// L.3.4.1, L-13 / L-14): the inverse transform's lifting steps in reverse
/// order; a non-zero target marks the samples its update reads, with the
/// largest scaling value, after the boundary extension of the kernel.
fn mask_lift(kernel: &AtkKernel, line: &mut Line<i64>, n: usize, i0: i64, sso: Option<i64>) {
    let m = line.margin;
    if n == 1 {
        return;
    }
    let i0_odd = i0 & 1 == 1;
    let mut prev = vec![0i64; n];
    for step in kernel.steps.iter().rev() {
        prev.copy_from_slice(&line.buf[m..m + n]);
        let first = usize::from((step.parity == 1) != i0_odd);
        let base = 1 - 2 * i64::from(step.parity) + 2 * i64::from(step.off);
        let taps = step.coef_i.len().max(step.coef_f.len()) as i64;
        let mut j = first;
        while j < n {
            let v = prev[j];
            if v != 0 {
                let abs = i0 + j as i64;
                let interval = match sso {
                    None => Some(None),
                    Some(dc) => sso_interval(abs, i0, n, dc).map(Some),
                };
                if let Some(interval) = interval {
                    for k in 0..taps {
                        let t = abs + base + 2 * k;
                        let idx = match interval {
                            Some((lo, hi)) => (pse_in(t, lo, hi) - i0) as usize,
                            None => {
                                let rel = t - i0;
                                if (0..n as i64).contains(&rel) {
                                    rel as usize
                                } else {
                                    extend(rel, n, kernel.symmetric_extension)
                                }
                            }
                        };
                        let slot = &mut line.buf[m + idx];
                        *slot = (*slot).max(v);
                    }
                }
            }
            j += 2;
        }
    }
}

impl Part2Tccp {
    /// Whether the tile-component uses a Part 2 decomposition or kernel
    /// (and so the Part 2 geometry and inverse transform).
    pub fn is_active(&self) -> bool {
        self.kernel.is_some()
            || self.no_hsplit != 0
            || self.no_vsplit != 0
            || self.trees.is_some()
            || self.sso.is_some()
    }

    /// Splits (horizontal, vertical) of decomposition level `lev` (1-based).
    pub fn split(&self, lev: u32) -> (bool, bool) {
        if lev == 0 || lev > MAX_LEVELS {
            return (true, true);
        }
        let bit = 1u32 << (lev - 1);
        (self.no_hsplit & bit == 0, self.no_vsplit & bit == 0)
    }

    /// GET_HOR_DEPTH / GET_VER_DEPTH (Figure F.3): number of horizontal and
    /// vertical splits in decomposition levels `1..=lev`.
    pub fn depths(&self, lev: u32) -> (u32, u32) {
        let lev = lev.min(MAX_LEVELS);
        let mask = if lev == 32 {
            u32::MAX
        } else {
            (1u32 << lev) - 1
        };
        (
            lev - (self.no_hsplit & mask).count_ones(),
            lev - (self.no_vsplit & mask).count_ones(),
        )
    }
}

/// Part 2 per-tile state (stored in `opj_tcp`): ATK markers of the tile's
/// first tile-part header, and the main-header COD level count.
#[derive(Clone, Debug, Default)]
pub struct Part2Tcp {
    pub atks: Vec<Arc<AtkKernel>>,
    /// Number of resolutions (NL + 1) signalled by the COD of this header,
    /// 0 before a COD was read. A COC naming a DFS marker takes NL from it.
    pub cod_numres: u32,
    /// The COD of this header named DFS marker `cod_nl_from_dfs` without
    /// precinct sizes: its NL is resolved at the end of the main header.
    pub cod_nl_from_dfs: u8,
    /// ADS markers of the tile's first tile-part header.
    pub ads: Vec<Ads>,
    /// QPD / QPC markers of the tile's headers.
    pub qp: Vec<Qp>,
    /// RGN markers with Srgn 1 / 2 of the tile's first tile-part header.
    pub rgn: Vec<(Option<u16>, RoiShape)>,
    /// Per component, the QPD / QPC entries that apply to the tile in
    /// precedence order (A.3.11 / A.3.12), set at the end of its header.
    pub qp_eff: Vec<Vec<Qp>>,
}

/// One QPD (`comp` None) or QPC marker segment (T.801 A.3.11 / A.3.12):
/// the quantization of the sub-bands of resolution level `lev` within
/// precinct `prec`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Qp {
    pub comp: Option<u16>,
    pub lev: u8,
    pub prec: u16,
    /// Table A.12 style (0 none, 1 scalar derived, 2 scalar expounded).
    pub qntsty: u8,
    pub numgbits: u8,
    /// (exponent, mantissa) per sub-band of the resolution level.
    pub steps: Vec<(i32, i32)>,
}

/// Parses a QPD (`numcomps` None) or QPC marker segment body.
pub fn parse_qp(d: &[u8], numcomps: Option<u32>) -> Result<Qp, String> {
    fn take(r: &mut &[u8], n: usize) -> Result<u32, String> {
        if r.len() < n {
            return Err("QPD/QPC marker segment too short".into());
        }
        let (b, rest) = r.split_at(n);
        *r = rest;
        Ok(b.iter().fold(0u32, |a, &x| a << 8 | u32::from(x)))
    }
    let mut r = d;
    let comp = match numcomps {
        Some(nc) => {
            let c = take(&mut r, if nc > 256 { 2 } else { 1 })?;
            if c >= nc {
                return Err("QPC marker segment for a component that does not exist".into());
            }
            Some(c as u16)
        }
        None => None,
    };
    let pl = take(&mut r, 1)?;
    let lev = (pl & 0x7f) as u8;
    if lev > 32 {
        return Err("QPD/QPC resolution level out of range (Table A.47)".into());
    }
    let prec = take(&mut r, if pl & 0x80 != 0 { 2 } else { 1 })? as u16;
    let s = take(&mut r, 1)?;
    let qntsty = (s & 0x1f) as u8;
    let numgbits = (s >> 5) as u8;
    if qntsty > 2 {
        return Err("QPD/QPC with an extended quantization style (deadzone, TCQ) is not supported".into());
    }
    let mut steps = Vec::new();
    while !r.is_empty() {
        if qntsty == 0 {
            let v = take(&mut r, 1)?;
            steps.push(((v >> 3) as i32, 0));
        } else {
            let v = take(&mut r, 2)?;
            steps.push(((v >> 11) as i32, (v & 0x7ff) as i32));
            if qntsty == 1 {
                break;
            }
        }
    }
    if !r.is_empty() || steps.is_empty() {
        return Err("Error reading QPD/QPC marker segment".into());
    }
    Ok(Qp { comp, lev, prec, qntsty, numgbits, steps })
}


/// Part 2 main-header state (stored in `opj_cp`).
#[derive(Clone, Debug, Default)]
pub struct Part2Cp {
    /// CAP marker Pcap field and its Part 2 Ccap entry (0 if absent).
    pub pcap: u32,
    pub ccap2: u16,
    /// DFS markers: (Sdfs index, Ddfs split values).
    pub dfs: Vec<(u8, Vec<u8>)>,
    pub atks: Vec<Arc<AtkKernel>>,
    /// ADS markers of the main header.
    pub ads: Vec<Ads>,
    /// QPD / QPC markers of the main header.
    pub qp: Vec<Qp>,
    /// RGN markers with Srgn 1 / 2 of the main header (component, None:
    /// all components).
    pub rgn: Vec<(Option<u16>, RoiShape)>,
    /// TSSO (T.801 I.4, Table A.11 bits 14 / 12 / 13) of the main header
    /// COD: `(Hovlp, Vovlp)`.
    pub tsso: Option<(u8, u8)>,
}

/// TSSO (T.801 I.4.3): the part of tile `tileno` whose samples it
/// supplies to the image, on the grid of a component with sub-sampling
/// `(dx, dy)` reduced by `(lx, ly)` levels: the Part 1 tile (a sample
/// shared with the tile to the left / top comes from that tile when
/// Hovlp / Vovlp = 0, and from this one, its right / bottom neighbour's
/// left / top tile, when 1). Returns `(x0, y0, x1, y1)`.
#[allow(clippy::too_many_arguments)]
pub fn tsso_owned(
    t: (u32, u32, u32, u32, u32),
    img: (u32, u32, u32, u32),
    tileno: u32,
    dx: u32,
    dy: u32,
    lx: u32,
    ly: u32,
) -> (i64, i64, i64, i64) {
    let (tx0, ty0, tdx, tdy, tw) = t;
    let tw = tw.max(1);
    let (x0, x1) = tile_axis(tx0, tdx, tileno % tw, img.0, img.2, None);
    let (y0, y1) = tile_axis(ty0, tdy, tileno / tw, img.1, img.3, None);
    let c = |v: u32, d: u32, l: u32| -> i64 {
        let v = u64::from(v).div_ceil(u64::from(d.max(1)));
        if l >= 63 {
            i64::from(v > 0)
        } else {
            v.div_ceil(1u64 << l) as i64
        }
    };
    (c(x0, dx, lx), c(y0, dy, ly), c(x1, dx, lx), c(y1, dy, ly))
}

/// One axis of a tile on the reference grid: `[t0, t1)` for tile index
/// `p` with origin `to`, size `ts` and image extent `[i0, i1)`. With TSSO
/// overlap `ovl` (Hovlp / Vovlp) the tile is one sample larger (T.801
/// I-46 to I-49); otherwise T.800 B-7 to B-10. Saturating arithmetic.
pub fn tile_axis(to: u32, ts: u32, p: u32, i0: u32, i1: u32, ovl: Option<u8>) -> (u32, u32) {
    let s = to.saturating_add(p.saturating_mul(ts));
    let e = s.saturating_add(ts);
    match ovl {
        None => (s.max(i0), e.min(i1)),
        Some(o) => (
            s.saturating_sub(1 - u32::from(o.min(1))).max(i0),
            e.saturating_add(u32::from(o.min(1))).min(i1),
        ),
    }
}

/// Horizontal / vertical resolution shifts of resolution level `levelno`
/// (= NL - r) of a tile-component: the exponents of F-1. Part 1
/// tile-components give `(levelno, levelno)`.
pub fn res_shifts(p2: &Part2Tccp, levelno: u32) -> (u32, u32) {
    if p2.no_hsplit == 0 && p2.no_vsplit == 0 {
        (levelno, levelno)
    } else {
        p2.depths(levelno)
    }
}

/// Reads a big-endian unsigned value of `n` bytes at `*pos`.
fn take(data: &[u8], pos: &mut usize, n: usize) -> Result<u64, &'static str> {
    let end = pos.checked_add(n).ok_or("truncated marker segment")?;
    let bytes = data.get(*pos..end).ok_or("truncated marker segment")?;
    *pos = end;
    Ok(bytes.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b)))
}

/// IEEE 754 binary128 bit pattern to the nearest f64 (truncating the
/// mantissa; ATK coefficients are far inside the f64 range).
fn f128_to_f64(hi: u64, lo: u64) -> f64 {
    let sign = if hi >> 63 != 0 { -1.0 } else { 1.0 };
    let exp = ((hi >> 48) & 0x7fff) as i32;
    let mant_hi = hi & 0xffff_ffff_ffff;
    // 52 most significant of the 112 mantissa bits.
    let mant = (mant_hi << 4) | (lo >> 60);
    if exp == 0 {
        // Subnormal binary128: far below any f64 a kernel can use.
        return sign * 0.0;
    }
    if exp == 0x7fff {
        return f64::NAN;
    }
    let e = exp - 16383;
    if e > 1023 {
        return sign * f64::INFINITY;
    }
    if e < -1022 {
        return sign * 0.0;
    }
    f64::from_bits(((e + 1023) as u64) << 52 | mant) * sign
}

/// Reads one Coeff_Typ value (Table A.28) as f64.
fn take_coeff(data: &[u8], pos: &mut usize, typ: u32) -> Result<f64, &'static str> {
    Ok(match typ {
        0 => take(data, pos, 1)? as u8 as i8 as f64,
        1 => take(data, pos, 2)? as u16 as i16 as f64,
        2 => f32::from_bits(take(data, pos, 4)? as u32) as f64,
        3 => f64::from_bits(take(data, pos, 8)?),
        _ => {
            let hi = take(data, pos, 8)?;
            let lo = take(data, pos, 8)?;
            f128_to_f64(hi, lo)
        }
    })
}

/// Integer value of a reversible-kernel parameter.
fn int_param(v: f64) -> Result<i64, &'static str> {
    if v.is_finite() && v.fract() == 0.0 && v.abs() <= (1u64 << 40) as f64 {
        Ok(v as i64)
    } else {
        Err("reversible ATK kernel with non-integer lifting parameters")
    }
}

/// Parses an ATK marker segment body (after Latk), A.3.5 / Table A.28.
pub fn parse_atk(data: &[u8]) -> Result<AtkKernel, &'static str> {
    let mut pos = 0usize;
    let satk = take(data, &mut pos, 2)? as u32;
    let index = (satk & 0xff) as u8;
    if index < 2 {
        return Err("ATK marker index 0 and 1 are reserved for the Part 1 kernels");
    }
    let typ = (satk >> 8) & 7;
    if typ > 4 {
        return Err("ATK marker with a reserved coefficient type");
    }
    if satk & 0x8000 != 0 {
        return Err("ATK marker with reserved Satk bits set");
    }
    let ws_filter = satk & 0x0800 != 0;
    let reversible = satk & 0x1000 != 0;
    let minit = ((satk >> 13) & 1) as u8;
    // WS filters imply whole-sample symmetric extension (Table A.28).
    let symmetric_extension = ws_filter || satk & 0x4000 != 0;
    let k = if reversible {
        1.0
    } else {
        let k = take_coeff(data, &mut pos, typ)?;
        if !k.is_finite() || k == 0.0 {
            return Err("ATK marker with an invalid scaling factor K");
        }
        k
    };
    let nsteps = take(data, &mut pos, 1)? as usize;
    let mut steps = Vec::with_capacity(nsteps);
    for s in 0..nsteps {
        let parity = minit ^ (s as u8 & 1);
        let mut off = if ws_filter {
            0
        } else {
            take(data, &mut pos, 1)? as u8 as i8 as i32
        };
        let (eps, beta) = if reversible {
            let eps = take(data, &mut pos, 1)? as u32;
            let beta = int_param(take_coeff(data, &mut pos, typ)?)?;
            if eps > 48 {
                return Err("ATK marker lifting step exponent is too large");
            }
            (eps, beta)
        } else {
            (0, 0)
        };
        let ntaps = take(data, &mut pos, 1)? as usize;
        let mut coefs = Vec::with_capacity(ntaps * 2);
        for _ in 0..ntaps {
            let a = take_coeff(data, &mut pos, typ)?;
            if !a.is_finite() {
                return Err("ATK marker with a non-finite lifting coefficient");
            }
            coefs.push(a);
        }
        if ws_filter {
            // H.1.2: duplicate the coefficients, reverse the first half,
            // offset m_s - L_s.
            let mut unfolded: Vec<f64> = coefs.iter().rev().copied().collect();
            unfolded.extend_from_slice(&coefs);
            off = i32::from(parity) - ntaps as i32;
            coefs = unfolded;
        }
        let (coef_i, coef_f) = if reversible {
            (
                coefs
                    .iter()
                    .map(|&a| int_param(a))
                    .collect::<Result<Vec<_>, _>>()?,
                Vec::new(),
            )
        } else {
            (Vec::new(), coefs)
        };
        steps.push(LiftStep {
            parity,
            off,
            eps,
            beta,
            coef_i,
            coef_f,
        });
    }
    if pos != data.len() {
        return Err("ATK marker segment length does not match its content");
    }
    Ok(AtkKernel {
        index,
        reversible,
        symmetric_extension,
        k,
        steps,
    })
}

/// Parses a DFS marker segment body (after Ldfs), A.3.3: returns the index
/// and the Idfs split values (1: both, 2: horizontal, 3: vertical).
pub fn parse_dfs(data: &[u8]) -> Result<(u8, Vec<u8>), &'static str> {
    let mut pos = 0usize;
    let sdfs = take(data, &mut pos, 2)?;
    if sdfs == 0 || sdfs > 127 {
        return Err("DFS marker index out of range");
    }
    let count = take(data, &mut pos, 1)? as usize;
    if data.len() != pos + count.div_ceil(4) {
        return Err("DFS marker segment length does not match its element count");
    }
    let splits = (0..count)
        .map(|i| (data[pos + i / 4] >> (6 - 2 * (i % 4))) & 3)
        .collect();
    Ok((sdfs as u8, splits))
}

/// The (no horizontal split, no vertical split) level masks of a DFS split
/// list, levels past the list repeating its last entry (Figure F.11); an
/// empty list is the dyadic decomposition. `Err(level)` names a level whose
/// value is 0 (splits neither way, so that resolution would have no
/// sub-bands).
pub fn dfs_masks(splits: &[u8]) -> Result<(u32, u32), u32> {
    let (mut no_h, mut no_v) = (0u32, 0u32);
    let mut last = 1u8;
    for lev in 1..=MAX_LEVELS {
        let d = splits.get(lev as usize - 1).copied().unwrap_or(last);
        last = d;
        let bit = 1u32 << (lev - 1);
        match d {
            1 => {}
            2 => no_v |= bit,
            3 => no_h |= bit,
            _ => return Err(lev),
        }
    }
    Ok((no_h, no_v))
}

/// The Part 1 5-3 reversible transform as an ATK kernel (Table G.2, in
/// synthesis order).
pub fn kernel_53() -> AtkKernel {
    AtkKernel {
        index: 1,
        reversible: true,
        symmetric_extension: true,
        k: 1.0,
        steps: vec![
            LiftStep {
                parity: 0,
                off: -1,
                eps: 2,
                beta: 2,
                coef_i: vec![1, 1],
                coef_f: Vec::new(),
            },
            LiftStep {
                parity: 1,
                off: 0,
                eps: 1,
                beta: 1,
                coef_i: vec![-1, -1],
                coef_f: Vec::new(),
            },
        ],
    }
}

/// The Part 1 9-7 irreversible transform as an ATK kernel (T.800 F.3.8.2,
/// Table G.6, in synthesis order).
pub fn kernel_97() -> AtkKernel {
    let step = |parity: u8, a: f64| LiftStep {
        parity,
        off: i32::from(parity) - 1,
        eps: 0,
        beta: 0,
        coef_i: Vec::new(),
        coef_f: vec![a, a],
    };
    AtkKernel {
        index: 0,
        reversible: false,
        symmetric_extension: true,
        k: 1.230_174_104_914_001,
        steps: vec![
            step(0, 0.443_506_852_043_971),
            step(1, 0.882_911_075_530_934),
            step(0, -0.052_980_118_572_961),
            step(1, -1.586_134_342_059_924),
        ],
    }
}

impl AtkKernel {
    /// Scale of the high-pass sub-band in synthesis.
    ///
    /// T.801 (H-2, G-5) scales it by 1/K, K being chosen by the encoder so
    /// that the kernel is normalised (G.2.1.2). Kakadu, which wrote the
    /// irreversible ATK conformance stream `atk_irv_k.j2c` with a K that
    /// does not normalise the kernel, scales the high band by half the
    /// analysis high-pass gain at Nyquist instead, so that it carries the
    /// sub-band gain 2 of T.800 Table E-1 whatever K is; its reference
    /// image is reproduced only that way. For a normalised kernel both are
    /// 1/K (the built-in 9-7 agrees to the last bit of f64).
    pub fn high_scale(&self) -> f64 {
        // Analysis lifting (reverse synthesis order, updates added) of the
        // Nyquist sequence even = 1, odd = -1.
        let (mut even, mut odd) = (1.0f64, -1.0f64);
        for step in self.steps.iter().rev() {
            let sum: f64 = step.coef_f.iter().sum();
            if step.parity == 0 {
                even += sum * odd;
            } else {
                odd += sum * even;
            }
        }
        odd.abs() / 2.0
    }

    /// Left / right reach of the lifting taps relative to an updated sample.
    fn reach(&self) -> usize {
        self.steps
            .iter()
            .map(|s| {
                let taps = s.coef_i.len().max(s.coef_f.len()) as i64;
                let lo = 1 - 2 * i64::from(s.parity) + 2 * i64::from(s.off);
                let hi = lo + 2 * (taps - 1).max(0);
                lo.abs().max(hi.abs()) as usize + 2
            })
            .max()
            .unwrap_or(2)
    }
}

/// Maps a local index outside `0..n` (n >= 2) onto the signal.
#[inline]
fn extend(idx: i64, n: usize, symmetric: bool) -> usize {
    let n = n as i64;
    if symmetric {
        // PSE_O (T.800 F-4), period 2 (n - 1).
        let period = 2 * (n - 1);
        let mut p = idx.rem_euclid(period);
        if p >= n {
            p = period - p;
        }
        p as usize
    } else if idx < 0 {
        // 1D_EXT_CON (H.2.4.3): constant per parity.
        (idx & 1) as usize
    } else if (n - 1 - idx) & 1 == 0 {
        (n - 1) as usize
    } else {
        (n - 2) as usize
    }
}

/// Scratch for one-dimensional synthesis: the signal with `margin`
/// extension samples on both sides.
struct Line<T> {
    buf: Vec<T>,
    margin: usize,
}

impl<T: Copy + Default> Line<T> {
    fn new(max_len: usize, margin: usize) -> Self {
        Self {
            buf: vec![T::default(); max_len + 2 * margin],
            margin,
        }
    }

    fn fill_margins(&mut self, n: usize, symmetric: bool) {
        let m = self.margin;
        for t in 0..m {
            let left = extend(t as i64 - m as i64, n, symmetric);
            self.buf[t] = self.buf[m + left];
            let right = extend((n + t) as i64, n, symmetric);
            self.buf[m + n + t] = self.buf[m + right];
        }
    }
}

/// Maps index `a` into the closed interval `[lo, hi]` by whole-sample
/// symmetric extension (PSE_O, T.800 F-4, used per SSO interval: T.801 I-11).
#[inline]
fn pse_in(a: i64, lo: i64, hi: i64) -> i64 {
    if hi <= lo {
        return lo;
    }
    let period = 2 * (hi - lo);
    let mut p = (a - lo).rem_euclid(period);
    if p > hi - lo {
        p = period - p;
    }
    lo + p
}

/// The SSO interval `[n_p, n_p+1]` (T.801 I-10) holding absolute index
/// `abs` of a signal `i0..i0 + n`, or `None` for an interval end point
/// that is a multiple of `dc` (left unmodified, or scaled, by the lifting).
#[inline]
fn sso_interval(abs: i64, i0: i64, n: usize, dc: i64) -> Option<(i64, i64)> {
    // dC is a power of two, so for dC >= 2 the end points are even; odd
    // samples are always lifted (Equations I-18 / I-19 carry no dC
    // condition), also when dC = 1, within their two even neighbours.
    let dc = if abs & 1 == 1 { dc.max(2) } else { dc };
    if abs.rem_euclid(dc) == 0 {
        return None;
    }
    let k = abs.div_euclid(dc) * dc;
    Some((k.max(i0), (k + dc).min(i0 + n as i64 - 1)))
}

/// One-dimensional lifting of a reversible kernel on
/// `line.buf[margin..margin + n]`, the signal's first sample having absolute
/// index `i0`: synthesis (1D_SR_ARB, H.2; steps in marker order, updates
/// subtracted) or, with `forward`, the exact inverse analysis (1D_SD_ARB,
/// H.3, informative). `sso`: the SSO interval length dC (Annex I.3,
/// Equations I-12 / I-15): samples at multiples of dC stay unmodified and
/// the others only see samples of their own interval.
fn lift_rev(kernel: &AtkKernel, line: &mut Line<i64>, n: usize, i0: i64, sso: Option<i64>, forward: bool) {
    let m = line.margin;
    let i0_odd = i0 & 1 == 1;
    if n == 1 {
        if i0_odd {
            if forward {
                line.buf[m] *= 2;
            } else {
                line.buf[m] /= 2;
            }
        }
        return;
    }
    let nsteps = kernel.steps.len();
    for si in 0..nsteps {
        let step = &kernel.steps[if forward { nsteps - 1 - si } else { si }];
        if sso.is_none() {
            line.fill_margins(n, kernel.symmetric_extension);
        }
        let first = usize::from((step.parity == 1) != i0_odd);
        let base = 1 - 2 * i64::from(step.parity) + 2 * i64::from(step.off);
        let mut j = first;
        while j < n {
            let mut acc = step.beta;
            match sso {
                None => {
                    let start = (m + j) as i64 + base;
                    for (k, &a) in step.coef_i.iter().enumerate() {
                        acc += a * line.buf[(start + 2 * k as i64) as usize];
                    }
                }
                Some(dc) => {
                    let abs = i0 + j as i64;
                    let Some((lo, hi)) = sso_interval(abs, i0, n, dc) else {
                        j += 2;
                        continue;
                    };
                    for (k, &a) in step.coef_i.iter().enumerate() {
                        let t = pse_in(abs + base + 2 * k as i64, lo, hi);
                        acc += a * line.buf[m + (t - i0) as usize];
                    }
                }
            }
            let d = acc >> step.eps;
            if forward {
                line.buf[m + j] += d;
            } else {
                line.buf[m + j] -= d;
            }
            j += 2;
        }
    }
}

/// Per lifting step (marker order) the factor by which an SSO interval end
/// point of the updated parity is scaled in analysis (T.801 I-13 / I-16):
/// `B_t / B_(t-2)` with the B of Equation G-1 computed in analysis order,
/// so that such a sample ends with the kernel's DC gain, which does not
/// depend on the neighbouring SSO block. End points are even (see
/// `sso_interval`), so only the steps updating even samples have a ratio
/// (1 for the others). `None` if one of those is zero or not finite.
pub fn sso_ratios(kernel: &AtkKernel) -> Option<Vec<f64>> {
    let n = kernel.steps.len();
    let mut ratios = vec![1.0; n];
    let (mut b2, mut b1) = (1.0f64, 1.0f64);
    for t in 0..n {
        let s = n - 1 - t;
        let d: f64 = kernel.steps[s].coef_f.iter().sum();
        let b = d * b1 + b2;
        if kernel.steps[s].parity == 0 {
            let r = b / b2;
            if r == 0.0 || !r.is_finite() {
                return None;
            }
            ratios[s] = r;
        }
        b2 = b1;
        b1 = b;
    }
    Some(ratios)
}

/// One-dimensional transform of an irreversible kernel (see `lift_rev`):
/// synthesis is 1D_SCALER then the lifting steps, analysis the lifting
/// steps in reverse order then 1D_SCALED. With SSO (`sso`: dC and the
/// `sso_ratios`), interval end points at multiples of dC are scaled
/// instead of lifted (I-13 / I-16).
fn lift_irr(
    kernel: &AtkKernel,
    line: &mut Line<f64>,
    n: usize,
    i0: i64,
    sso: Option<(i64, &[f64])>,
    forward: bool,
) {
    let m = line.margin;
    let i0_odd = i0 & 1 == 1;
    if n == 1 {
        if i0_odd {
            line.buf[m] *= if forward { 2.0 } else { 0.5 };
        }
        return;
    }
    let (low_scale, high_scale) = (kernel.k, kernel.high_scale());
    if !forward {
        for j in 0..n {
            let odd = (j & 1 == 1) != i0_odd;
            line.buf[m + j] *= if odd { high_scale } else { low_scale };
        }
    }
    let nsteps = kernel.steps.len();
    for si in 0..nsteps {
        let s = if forward { nsteps - 1 - si } else { si };
        let step = &kernel.steps[s];
        if sso.is_none() {
            line.fill_margins(n, kernel.symmetric_extension);
        }
        let first = usize::from((step.parity == 1) != i0_odd);
        let base = 1 - 2 * i64::from(step.parity) + 2 * i64::from(step.off);
        let mut j = first;
        while j < n {
            let mut acc = 0.0;
            match sso {
                None => {
                    let start = (m + j) as i64 + base;
                    for (k, &a) in step.coef_f.iter().enumerate() {
                        acc += a * line.buf[(start + 2 * k as i64) as usize];
                    }
                }
                Some((dc, ratios)) => {
                    let abs = i0 + j as i64;
                    let Some((lo, hi)) = sso_interval(abs, i0, n, dc) else {
                        if forward {
                            line.buf[m + j] *= ratios[s];
                        } else {
                            line.buf[m + j] /= ratios[s];
                        }
                        j += 2;
                        continue;
                    };
                    for (k, &a) in step.coef_f.iter().enumerate() {
                        let t = pse_in(abs + base + 2 * k as i64, lo, hi);
                        acc += a * line.buf[m + (t - i0) as usize];
                    }
                }
            }
            if forward {
                line.buf[m + j] += acc;
            } else {
                line.buf[m + j] -= acc;
            }
            j += 2;
        }
    }
    if forward {
        let (low_scale, high_scale) = (1.0 / low_scale, 1.0 / high_scale);
        for j in 0..n {
            let odd = (j & 1 == 1) != i0_odd;
            line.buf[m + j] *= if odd { high_scale } else { low_scale };
        }
    }
}

/// One level of reversible lifting of the interleaved signal `v` whose
/// first sample has index `i0`: synthesis (H.2), or with `forward` the
/// analysis (H.3). Used across components by wavelet-based multiple
/// component transforms (T.801 J.3.2) with ATK kernels.
pub fn line_lift_rev(kernel: &AtkKernel, v: &mut [i64], i0: i64, forward: bool) {
    let n = v.len();
    if n == 0 {
        return;
    }
    let mut line = Line::<i64>::new(n, kernel.reach());
    line.buf[line.margin..line.margin + n].copy_from_slice(v);
    lift_rev(kernel, &mut line, n, i0, None, forward);
    v.copy_from_slice(&line.buf[line.margin..line.margin + n]);
}

/// Irreversible counterpart of [`line_lift_rev`] (Annex H, f64).
pub fn line_lift_irr(kernel: &AtkKernel, v: &mut [f64], i0: i64, forward: bool) {
    let n = v.len();
    if n == 0 {
        return;
    }
    let mut line = Line::<f64>::new(n, kernel.reach());
    line.buf[line.margin..line.margin + n].copy_from_slice(v);
    lift_irr(kernel, &mut line, n, i0, None, forward);
    v.copy_from_slice(&line.buf[line.margin..line.margin + n]);
}

/// Irreversible synthesis of one line `v` (first sample at index 0), for
/// the encoder's sub-band norms.
pub fn synth_f64(kernel: &AtkKernel, v: &mut [f64]) {
    let n = v.len();
    let mut line = Line::<f64>::new(n, kernel.reach());
    line.buf[line.margin..line.margin + n].copy_from_slice(v);
    lift_irr(kernel, &mut line, n, 0, None, false);
    v.copy_from_slice(&line.buf[line.margin..line.margin + n]);
}

/// Code-block anchor point (T.801 I.2, Table A.5): `(zx, zy)` from the
/// Scod bits 3 and 4.
pub fn cbap(csty: u32) -> (i64, i64) {
    (i64::from(csty >> 3 & 1), i64::from(csty >> 4 & 1))
}

/// Precinct partition of the interval `[r0, r1)` with precincts of
/// `2^p` anchored at `z` (T.801 I.2.1, Equations I-1 / I-2): the first
/// precinct's start and the precinct count. With `z = 0` this is the
/// Part 1 partition (T.800 B-16).
pub fn prc_grid(r0: i64, r1: i64, p: u32, z: i64) -> (i64, u64) {
    let p = p.min(62);
    let start = z + ((r0 - z) >> p << p);
    let end = z + (((r1 - z) + (1i64 << p) - 1) >> p << p);
    let count = if r0 >= r1 { 0 } else { ((end - start) >> p) as u64 };
    (start, count)
}

/// Sample access for the two buffer kinds (integer for reversible kernels,
/// f32 bit patterns in the i32 buffer for irreversible ones).
trait Sample: Copy + Default {
    fn load(v: i32) -> Self;
    fn store(self) -> i32;
}

impl Sample for i64 {
    fn load(v: i32) -> Self {
        i64::from(v)
    }
    fn store(self) -> i32 {
        self.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }
}

impl Sample for f64 {
    fn load(v: i32) -> Self {
        f64::from(f32::from_bits(v as u32))
    }
    fn store(self) -> i32 {
        (self as f32).to_bits() as i32
    }
}

/// One horizontal (`sample_step == 1`) or vertical pass over `count` lines
/// of length `n` starting at `data[base0]`, the signal starting at
/// absolute index `i0`. Synthesis reads the low-pass samples (`sn` of them)
/// first, then the high-pass ones, and writes the interleaved signal;
/// analysis (`forward`) the reverse.
#[allow(clippy::too_many_arguments)]
fn pass<T: Sample>(
    data: &mut [i32],
    line: &mut Line<T>,
    xform: &dyn Fn(&mut Line<T>, usize, i64),
    forward: bool,
    n: usize,
    sn: usize,
    i0: i64,
    base0: usize,
    count: usize,
    line_step: usize,
    sample_step: usize,
) {
    let m = line.margin;
    let i0_odd = i0 & 1 == 1;
    for c in 0..count {
        let base = base0 + c * line_step;
        let slot = |j: usize, lo: &mut usize, hi: &mut usize| {
            let odd = (j & 1 == 1) != i0_odd;
            if odd {
                *hi += 1;
                *hi - 1
            } else {
                *lo += 1;
                *lo - 1
            }
        };
        let (mut lo, mut hi) = (0usize, sn);
        if forward {
            for j in 0..n {
                line.buf[m + j] = T::load(data[base + j * sample_step]);
            }
            xform(line, n, i0);
            for j in 0..n {
                let dst = slot(j, &mut lo, &mut hi);
                data[base + dst * sample_step] = line.buf[m + j].store();
            }
        } else {
            for j in 0..n {
                let src = slot(j, &mut lo, &mut hi);
                line.buf[m + j] = T::load(data[base + src * sample_step]);
            }
            xform(line, n, i0);
            for j in 0..n {
                data[base + j * sample_step] = line.buf[m + j].store();
            }
        }
    }
}

/// One way a (sub-)band is split (Tables F.3 / F.4; DFS / ADS values 1..3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    /// Horizontally and vertically: LL, HL, LH, HH.
    Both,
    /// Horizontally only: LX, HX.
    Hor,
    /// Vertically only: XL, XH.
    Ver,
}

impl Split {
    /// The split of a DFS / ADS two-bit value (0: none).
    pub fn from_code(d: u8) -> Option<Split> {
        match d {
            1 => Some(Split::Both),
            2 => Some(Split::Hor),
            3 => Some(Split::Ver),
            _ => None,
        }
    }

    /// The two-bit DFS / ADS value.
    pub fn code(self) -> u8 {
        match self {
            Split::Both => 1,
            Split::Hor => 2,
            Split::Ver => 3,
        }
    }

    /// (horizontal, vertical) filtering.
    pub fn hv(self) -> (bool, bool) {
        match self {
            Split::Both => (true, true),
            Split::Hor => (true, false),
            Split::Ver => (false, true),
        }
    }

    /// J(ab), the number of sub-bands the split produces.
    pub fn children(self) -> usize {
        if self == Split::Both {
            4
        } else {
            2
        }
    }

    /// Horizontal / vertical filter (0: L, 1: H, 2: X) of child `j`.
    fn child_orient(self, j: usize) -> (u8, u8) {
        match self {
            Split::Both => ((j & 1) as u8, (j >> 1) as u8),
            Split::Hor => (j as u8, 2),
            Split::Ver => (2, j as u8),
        }
    }
}

/// A node of the split tree of one decomposition level (T.801 F.2.5, the
/// LUT S()): the root is the resolution split per the DFS (Table F.4);
/// further nodes are the sub-level splits of the ADS (Table F.3). Children
/// are in S() order (`j = 0..J`); the root's child 0 is the next lower
/// resolution and is never split here.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Node {
    pub split: Option<Split>,
    pub children: Vec<Node>,
}

impl Node {
    fn leaf() -> Node {
        Node::default()
    }

    /// A level root with leaf children (DFS-only and Part 1 levels).
    pub fn simple(split: Split) -> Node {
        Node {
            split: Some(split),
            children: vec![Node::leaf(); split.children()],
        }
    }
}

/// An ADS marker (A.3.4): index, IOads elements dθ (maximum sub-levels per
/// level) and ISads elements dS (sub-level splits, 0: none).
#[derive(Clone, Debug, PartialEq)]
pub struct Ads {
    pub index: u8,
    pub theta: Vec<u8>,
    pub ds: Vec<u8>,
}

/// Parses an ADS marker segment body (after Lads), A.3.4 / Table A.26.
pub fn parse_ads(data: &[u8]) -> Result<Ads, &'static str> {
    let mut pos = 0usize;
    let index = take(data, &mut pos, 1)? as u8;
    if !(1..=127).contains(&index) {
        return Err("ADS marker index out of range");
    }
    let mut strings = [Vec::new(), Vec::new()];
    for s in strings.iter_mut() {
        let count = take(data, &mut pos, 1)? as usize;
        let bytes = data
            .get(pos..pos + count.div_ceil(4))
            .ok_or("truncated ADS marker segment")?;
        *s = (0..count)
            .map(|i| (bytes[i / 4] >> (6 - 2 * (i % 4))) & 3)
            .collect();
        pos += count.div_ceil(4);
    }
    if pos != data.len() {
        return Err("ADS marker segment length does not match its element counts");
    }
    let [theta, ds] = strings;
    Ok(Ads { index, theta, ds })
}

/// The split trees of decomposition levels `1..=nl` (index `lev - 1`) from
/// the DFS split list `dr` and the ADS strings (INIT_θ, INIT_S_R and LEV_S,
/// Figures F.9, F.11 and F.13). Lists shorter than needed repeat their last
/// level's entries (dθ: the last value; dR / dS: the last level's portion).
/// The "iR >= IR - 1" / "iS >= IS - 1" tests of Figure F.11 are read as
/// "the list is exhausted" (as printed, the example of Table F.5 would
/// repeat dR(1) at level 3).
pub fn build_trees(nl: u32, dr: &[u8], theta: &[u8], ds: &[u8]) -> Result<Vec<Node>, String> {
    struct St<'a> {
        dr: &'a [u8],
        ir: usize,
        ds: &'a [u8],
        is: usize,
    }
    fn lev_s(st: &mut St, root: bool, cnt: u8, max: u8) -> Result<Node, String> {
        if cnt == max {
            return Ok(Node::leaf());
        }
        let split = if root {
            let d = st.dr.get(st.ir).copied().unwrap_or(1);
            st.ir += 1;
            Split::from_code(d).ok_or("a decomposition level splits neither way")?
        } else {
            let d = *st
                .ds
                .get(st.is)
                .ok_or("ADS marker has too few sub-level elements")?;
            st.is += 1;
            match Split::from_code(d) {
                Some(s) => s,
                None => return Ok(Node::leaf()),
            }
        };
        let cnt = cnt + 1;
        let mut children = vec![Node::leaf(); split.children()];
        for j in (0..split.children()).rev() {
            if !(j == 0 && cnt == 1) {
                children[j] = lev_s(st, false, cnt, max)?;
            }
        }
        Ok(Node {
            split: Some(split),
            children,
        })
    }
    let mut st = St { dr, ir: 0, ds, is: 0 };
    let mut trees = Vec::with_capacity(nl as usize);
    let mut theta_last = 1u8;
    for lev in 1..=nl {
        if let Some(&t) = theta.get(lev as usize - 1) {
            theta_last = t;
        }
        if !(1..=3).contains(&theta_last) {
            return Err(format!("ADS sub-level count {theta_last} at decomposition level {lev}"));
        }
        let (last_r, last_s) = (st.ir, st.is);
        trees.push(lev_s(&mut st, true, 0, theta_last)?);
        if lev < nl {
            if st.is >= ds.len() {
                st.is = last_s;
            }
            if st.ir >= dr.len().max(1) && !dr.is_empty() {
                st.ir = last_r;
            }
        }
    }
    if st.is != ds.len() {
        return Err("ADS marker sub-level elements do not match the decomposition".into());
    }
    Ok(trees)
}

/// A leaf sub-band of a decomposition level, in packet order O()
/// (SET_SUBBAND_INFO, Figure F.5: depth first, children in S() order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leaf {
    /// Orientation for the coding contexts (Table F.1, PrimeOrient):
    /// 1 HL / HX, 2 LH / XH, 3 HH.
    pub orient: u32,
    /// Sub-band coordinates (B-15 per split, Table F.2).
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    /// Offset of the sub-band in the tile-component buffer.
    pub bx: u32,
    pub by: u32,
    /// log2 of the sub-band gain (Figure F.7: `gain * 2^ceil(j/2)` per split).
    pub log2_gain: u32,
    /// Horizontal / vertical splits from the resolution to the sub-band
    /// (precinct and code-block partitions, Table F.2).
    pub dh: u32,
    pub dv: u32,
}

#[inline]
fn half_lo(a: i64) -> i64 {
    (a + 1) >> 1
}

#[inline]
fn half_hi(a: i64) -> i64 {
    a >> 1
}

/// Coordinates and buffer offset of child `j` of a node with region
/// `(x0, y0, x1, y1)` at buffer `(bx, by)`.
fn child_geom(split: Split, j: usize, r: (i64, i64, i64, i64), b: (u32, u32)) -> ((i64, i64, i64, i64), (u32, u32)) {
    let (ho, vo) = split.child_orient(j);
    let axis = |o: u8, a0: i64, a1: i64, ba: u32| match o {
        0 => (half_lo(a0), half_lo(a1), ba),
        1 => (
            half_hi(a0),
            half_hi(a1),
            ba + (half_lo(a1) - half_lo(a0)) as u32,
        ),
        _ => (a0, a1, ba),
    };
    let (x0, x1, bx) = axis(ho, r.0, r.2, b.0);
    let (y0, y1, by) = axis(vo, r.1, r.3, b.1);
    ((x0, y0, x1, y1), (bx, by))
}

/// The leaf sub-bands of level tree `root` over the resolution region
/// `r` (coordinates of the resolution being split, at buffer offset 0).
pub fn leaves(root: &Node, r: (i64, i64, i64, i64)) -> Vec<Leaf> {
    fn rec(node: &Node, r: (i64, i64, i64, i64), b: (u32, u32), gain: u32, d: (u32, u32), orient: u32, out: &mut Vec<Leaf>) {
        let Some(split) = node.split else {
            out.push(Leaf {
                orient,
                x0: r.0,
                y0: r.1,
                x1: r.2,
                y1: r.3,
                bx: b.0,
                by: b.1,
                log2_gain: gain,
                dh: d.0,
                dv: d.1,
            });
            return;
        };
        let (h, v) = split.hv();
        for (j, child) in node.children.iter().enumerate() {
            let (cr, cb) = child_geom(split, j, r, b);
            rec(
                child,
                cr,
                cb,
                gain + (j as u32).div_ceil(2),
                (d.0 + u32::from(h), d.1 + u32::from(v)),
                orient,
                out,
            );
        }
    }
    let mut out = Vec::new();
    let Some(split) = root.split else {
        return out;
    };
    let (h, v) = split.hv();
    for (j, child) in root.children.iter().enumerate().skip(1) {
        let (ho, vo) = split.child_orient(j);
        // HL / HX -> 1, LH / XH -> 2, HH -> 3.
        let orient = u32::from(ho == 1) | (u32::from(vo == 1) << 1);
        let (cr, cb) = child_geom(split, j, r, (0, 0));
        rec(
            child,
            cr,
            cb,
            (j as u32).div_ceil(2),
            (u32::from(h), u32::from(v)),
            orient,
            &mut out,
        );
    }
    out
}

/// SSO parameters of a tile-component (Annex I.3): the cell width and
/// height exponents of the COD SSO field (XC = 2^xc, YC = 2^yc).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Sso {
    pub xc: u8,
    pub yc: u8,
}

/// Transform context of one tile-component.
struct Xform<'a> {
    kernel: &'a AtkKernel,
    reversible: bool,
    forward: bool,
    stride: usize,
    sso: Option<Sso>,
    ratios: Vec<f64>,
    line_i: Line<i64>,
    line_f: Line<f64>,
    /// ROI mask decomposition (`mask_lift`) instead of the transform.
    mask: bool,
}

impl Xform<'_> {
    /// dC of a signal reached through `depth` splits in its direction:
    /// the cell size divided by 2^depth (the SSO blocks of I.3.3 seen in
    /// the sub-band domain), at least 1. T.801 I.3.1.1 starts the inverse
    /// at XC / 2^NL, half of what the forward transform (I.3.2.1) uses at
    /// the same level; the forward value is used for both.
    fn dc(&self, exp: u8, depth: u32) -> Option<i64> {
        self.sso
            .map(|_| 1i64 << u32::from(exp).saturating_sub(depth).min(62))
    }

    #[allow(clippy::too_many_arguments)]
    fn run(&mut self, data: &mut [i32], n: usize, sn: usize, i0: i64, base0: usize, count: usize, line_step: usize, sample_step: usize, dc: Option<i64>) {
        let kernel = self.kernel;
        let forward = self.forward;
        if self.mask {
            let f = |l: &mut Line<i64>, n: usize, i0: i64| mask_lift(kernel, l, n, i0, dc);
            pass(data, &mut self.line_i, &f, true, n, sn, i0, base0, count, line_step, sample_step);
        } else if self.reversible {
            let f = |l: &mut Line<i64>, n: usize, i0: i64| lift_rev(kernel, l, n, i0, dc, forward);
            pass(data, &mut self.line_i, &f, forward, n, sn, i0, base0, count, line_step, sample_step);
        } else {
            let ratios = &self.ratios[..];
            let f = |l: &mut Line<f64>, n: usize, i0: i64| {
                lift_irr(kernel, l, n, i0, dc.map(|d| (d, ratios)), forward)
            };
            pass(data, &mut self.line_f, &f, forward, n, sn, i0, base0, count, line_step, sample_step);
        }
    }

    /// The split of one node: synthesis horizontally then vertically
    /// (T.800 F.3.2), analysis vertically then horizontally (F.4.2).
    fn split(&mut self, data: &mut [i32], split: Split, r: (i64, i64, i64, i64), b: (u32, u32), depth: (u32, u32)) {
        let (w, h) = ((r.2 - r.0) as usize, (r.3 - r.1) as usize);
        if w == 0 || h == 0 {
            return;
        }
        let (hs, vs) = split.hv();
        let base0 = b.1 as usize * self.stride + b.0 as usize;
        let sn_h = (half_lo(r.2) - half_lo(r.0)) as usize;
        let sn_v = (half_lo(r.3) - half_lo(r.1)) as usize;
        let sso = self.sso.unwrap_or_default();
        let (dch, dcv) = (self.dc(sso.xc, depth.0), self.dc(sso.yc, depth.1));
        let stride = self.stride;
        let hor = |x: &mut Self, data: &mut [i32]| x.run(data, w, sn_h, r.0, base0, h, stride, 1, dch);
        let ver = |x: &mut Self, data: &mut [i32]| x.run(data, h, sn_v, r.1, base0, w, 1, stride, dcv);
        match (self.forward, hs, vs) {
            (false, true, true) => {
                hor(self, data);
                ver(self, data);
            }
            (true, true, true) => {
                ver(self, data);
                hor(self, data);
            }
            (_, true, false) => hor(self, data),
            (_, false, true) => ver(self, data),
            (_, false, false) => {}
        }
    }

    /// Synthesis (or analysis) of the sub-tree `node` over region `r`.
    fn node(&mut self, data: &mut [i32], node: &Node, root: bool, r: (i64, i64, i64, i64), b: (u32, u32), depth: (u32, u32)) {
        let Some(split) = node.split else {
            return;
        };
        let (h, v) = split.hv();
        let child_depth = (depth.0 + u32::from(h), depth.1 + u32::from(v));
        if self.forward {
            self.split(data, split, r, b, depth);
        }
        for (j, child) in node.children.iter().enumerate() {
            if root && j == 0 {
                continue;
            }
            let (cr, cb) = child_geom(split, j, r, b);
            self.node(data, child, false, cr, cb, child_depth);
        }
        if !self.forward {
            self.split(data, split, r, b, depth);
        }
    }
}

/// The split trees of a tile-component's decomposition levels: those of
/// its ADS, or one simple split per level from the DFS masks.
fn level_tree(p2: &Part2Tccp, lev: u32) -> Node {
    if let Some(t) = p2.trees.as_ref().and_then(|t| t.get(lev as usize - 1)) {
        return t.clone();
    }
    let split = match p2.split(lev) {
        (true, true) => Split::Both,
        (true, false) => Split::Hor,
        _ => Split::Ver,
    };
    Node::simple(split)
}

/// Number of sub-bands of decomposition level `lev` (Part 1: 3).
pub fn level_band_count(p2: &Part2Tccp, lev: u32) -> usize {
    fn count(n: &Node, root: bool) -> usize {
        match n.split {
            None => 1,
            Some(_) => n.children.iter().enumerate().filter(|(j, _)| !(root && *j == 0)).map(|(_, c)| count(c, false)).sum(),
        }
    }
    count(&level_tree(p2, lev), true)
}

/// The leaf sub-bands added by resolution `resno >= 1` of a tile-component
/// (decomposition level `numres - resno`), over resolution region `r`.
pub fn resolution_leaves(p2: &Part2Tccp, numres: u32, resno: u32, r: (i64, i64, i64, i64)) -> Vec<Leaf> {
    leaves(&level_tree(p2, numres - resno), r)
}

/// Inverse (or, with `forward`, forward) DWT of a whole tile-component with
/// a Part 2 decomposition and/or kernel (MOD_IDWT / MOD_FDWT, F.3.1 and
/// F.4.1, with the H.2 / H.3 one-dimensional transforms and the I.3 SSO
/// modification): transforms resolutions `1..numres` in place in
/// `tilec.data`. Sub-bands are laid out recursively, each split putting its
/// low-pass half first (the Part 1 layout for Part 1 decompositions).
pub fn transform_tilec(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
    p2: &Part2Tccp,
    reversible: bool,
    forward: bool,
) -> Result<(), DwtError> {
    if numres == 0 || numres > tilec.numresolutions {
        return Err(DwtError::InvalidGeometry);
    }
    if numres == 1 {
        return Ok(());
    }
    let builtin;
    let kernel: &AtkKernel = match &p2.kernel {
        Some(k) => k,
        None => {
            builtin = if reversible { kernel_53() } else { kernel_97() };
            &builtin
        }
    };
    if kernel.reversible != reversible {
        return Err(DwtError::InvalidGeometry);
    }
    let dims = |r: &tcd::opj_tcd_resolution| -> Result<(usize, usize), DwtError> {
        if r.x0 < 0 || r.y0 < 0 || r.x1 < r.x0 || r.y1 < r.y0 {
            return Err(DwtError::InvalidGeometry);
        }
        Ok(((r.x1 - r.x0) as usize, (r.y1 - r.y0) as usize))
    };
    let stride_res = tilec
        .minimum_num_resolutions
        .checked_sub(1)
        .and_then(|i| tilec.resolutions_storage.get(i as usize))
        .ok_or(DwtError::InvalidGeometry)?;
    let stride = dims(stride_res)?.0;
    let total_levels = tilec.numresolutions;
    let res: Vec<(i64, i64, usize, usize)> = tilec
        .resolutions_storage
        .get(..numres as usize)
        .ok_or(DwtError::InvalidGeometry)?
        .iter()
        .map(|r| dims(r).map(|(w, h)| (r.x0, r.y0, w, h)))
        .collect::<Result<_, _>>()?;
    let (_, _, maxw, maxh) = res[numres as usize - 1];
    if maxw == 0 || maxh == 0 {
        return Ok(());
    }
    if maxw > stride {
        return Err(DwtError::InvalidGeometry);
    }
    let extent = (maxh - 1)
        .checked_mul(stride)
        .and_then(|v| v.checked_add(maxw))
        .ok_or(DwtError::BufferSizeOverflow)?;
    let data: &mut [i32] = if forward {
        // Encoder: the tile's own buffer or the image component's.
        tcd::tilecomp_encode_samples(tilec).map_err(|_| DwtError::InvalidGeometry)?
    } else {
        if tilec.data.is_null() || !core::ptr::eq(tilec.data, tilec.data_storage.as_ptr()) {
            return Err(DwtError::InvalidGeometry);
        }
        &mut tilec.data_storage[..]
    };
    if extent > data.len() {
        return Err(DwtError::InvalidGeometry);
    }
    let ratios = if p2.sso.is_some() && !reversible {
        sso_ratios(kernel).ok_or(DwtError::InvalidGeometry)?
    } else {
        Vec::new()
    };
    let margin = kernel.reach();
    let maxlen = maxw.max(maxh);
    let mut x = Xform {
        kernel,
        reversible,
        forward,
        stride,
        sso: p2.sso,
        ratios,
        line_i: Line::new(if reversible { maxlen } else { 0 }, margin),
        line_f: Line::new(if reversible { 0 } else { maxlen }, margin),
        mask: false,
    };
    run_levels(&mut x, data, &res, numres, total_levels, p2)
}

/// The decomposition levels of `transform_tilec` (and `roi_map`): `res`
/// holds the resolution regions `(x0, y0, w, h)` of resolutions
/// `0..numres`.
fn run_levels(
    x: &mut Xform,
    data: &mut [i32],
    res: &[(i64, i64, usize, usize)],
    numres: u32,
    total_levels: u32,
    p2: &Part2Tccp,
) -> Result<(), DwtError> {
    let levels: Vec<usize> = if x.forward {
        (1..numres as usize).rev().collect()
    } else {
        (1..numres as usize).collect()
    };
    for r in levels {
        let (px0, py0, pw, ph) = res[r - 1];
        let (x0, y0, w, h) = res[r];
        // Resolution r holds the sub-bands of decomposition level NL - r + 1.
        let lev = total_levels - r as u32;
        let tree = level_tree(p2, lev);
        let Some(split) = tree.split else {
            return Err(DwtError::InvalidGeometry);
        };
        let (hs, vs) = split.hv();
        let region = (x0, y0, x0 + w as i64, y0 + h as i64);
        let sn_h = (half_lo(region.2) - half_lo(x0)) as usize;
        let sn_v = (half_lo(region.3) - half_lo(y0)) as usize;
        let h_ok = if hs {
            pw == sn_h && px0 == half_lo(x0)
        } else {
            pw == w && px0 == x0
        };
        let v_ok = if vs {
            ph == sn_v && py0 == half_lo(y0)
        } else {
            ph == h && py0 == y0
        };
        if !h_ok || !v_ok {
            return Err(DwtError::InvalidGeometry);
        }
        let depth = p2.depths(lev - 1);
        x.node(data, &tree, true, region, (0, 0), depth);
    }
    Ok(())
}

/// ROI scaling map of a tile-component (Annex L.3): the reference grid
/// masks of `rois` sampled at the component's samples (sample `(x, y)` at
/// reference grid point `(x * dx, y * dy)`, L.4.2), combined as
/// `max_i(s_i * M_i)` and decomposed like the coefficients (L.3.4, with the
/// tile-component's kernel, decomposition and SSO), in the sub-band
/// buffer layout of the full resolution. A max-dilation of the combined
/// map equals the combination of the per-ROI dilations.
pub fn roi_map(
    tilec: &tcd::opj_tcd_tilecomp,
    p2: &Part2Tccp,
    reversible: bool,
    rois: &[RoiShape],
    dx: u32,
    dy: u32,
) -> Result<RoiMap, DwtError> {
    let numres = tilec.numresolutions;
    let builtin;
    let kernel: &AtkKernel = match &p2.kernel {
        Some(k) => k,
        None => {
            builtin = if reversible { kernel_53() } else { kernel_97() };
            &builtin
        }
    };
    let res: Vec<(i64, i64, usize, usize)> = tilec
        .resolutions_storage
        .get(..numres as usize)
        .ok_or(DwtError::InvalidGeometry)?
        .iter()
        .map(|r| {
            if r.x0 < 0 || r.y0 < 0 || r.x1 < r.x0 || r.y1 < r.y0 {
                Err(DwtError::InvalidGeometry)
            } else {
                Ok((r.x0, r.y0, (r.x1 - r.x0) as usize, (r.y1 - r.y0) as usize))
            }
        })
        .collect::<Result<_, _>>()?;
    let &(x0, y0, w, h) = res.last().ok_or(DwtError::InvalidGeometry)?;
    let len = w.checked_mul(h).ok_or(DwtError::BufferSizeOverflow)?;
    let mut data: Vec<i32> = Vec::new();
    data.try_reserve_exact(len).map_err(|_| DwtError::BufferSizeOverflow)?;
    for j in 0..h {
        let ry = (y0 as u64 + j as u64) * u64::from(dy);
        for i in 0..w {
            let rx = (x0 as u64 + i as u64) * u64::from(dx);
            let s = rois
                .iter()
                .filter(|r| r.contains(rx, ry))
                .map(|r| i32::from(r.shift))
                .max()
                .unwrap_or(0);
            data.push(s);
        }
    }
    if numres > 1 && len > 0 {
        let maxlen = w.max(h);
        let mut x = Xform {
            kernel,
            reversible,
            forward: true,
            stride: w,
            sso: p2.sso,
            ratios: Vec::new(),
            line_i: Line::new(maxlen, kernel.reach()),
            line_f: Line::new(0, 0),
            mask: true,
        };
        run_levels(&mut x, &mut data, &res, numres, numres, p2)?;
    }
    Ok(RoiMap { data, stride: w })
}

/// Inverse DWT of a whole tile-component with a Part 2 decomposition and/or
/// kernel: see `transform_tilec`.
pub fn decode_tilec(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
    p2: &Part2Tccp,
    reversible: bool,
) -> Result<(), DwtError> {
    transform_tilec(tilec, numres, p2, reversible, false)
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Forward 1D lifting (H.3, informative), the exact inverse of
    /// `synth_rev` / `synth_irr`, for round-trip tests.
    fn analyze_rev(kernel: &AtkKernel, v: &mut [i64], i0_odd: bool) {
        let n = v.len();
        if n == 1 {
            if i0_odd {
                v[0] *= 2;
            }
            return;
        }
        let margin = kernel.reach();
        let mut line = Line::<i64>::new(n, margin);
        line.buf[margin..margin + n].copy_from_slice(v);
        for step in kernel.steps.iter().rev() {
            line.fill_margins(n, kernel.symmetric_extension);
            let first = usize::from((step.parity == 1) != i0_odd);
            let base = 1 - 2 * i64::from(step.parity) + 2 * i64::from(step.off);
            let mut j = first;
            while j < n {
                let start = (margin + j) as i64 + base;
                let mut acc = step.beta;
                for (k, &a) in step.coef_i.iter().enumerate() {
                    acc += a * line.buf[(start + 2 * k as i64) as usize];
                }
                line.buf[margin + j] += acc >> step.eps;
                j += 2;
            }
        }
        v.copy_from_slice(&line.buf[margin..margin + n]);
    }

    fn synth_vec(kernel: &AtkKernel, v: &mut [i64], i0_odd: bool) {
        let n = v.len();
        let margin = kernel.reach();
        let mut line = Line::<i64>::new(n, margin);
        line.buf[margin..margin + n].copy_from_slice(v);
        lift_rev(kernel, &mut line, n, i64::from(i0_odd), None, false);
        v.copy_from_slice(&line.buf[margin..margin + n]);
    }

    /// The 5-3 kernel matches T.800 F.3.8.1 directly.
    #[test]
    fn kernel_53_matches_part1_equations() {
        let y: Vec<i64> = vec![10, -3, 7, 4, -8, 2, 5, 1, 0];
        for i0 in 0..2usize {
            let mut ours = y.clone();
            synth_vec(&kernel_53(), &mut ours, i0 == 1);
            // Reference with explicit PSE extension, absolute indices i0..i0+n.
            let n = y.len() as i64;
            let get = |v: &Vec<i64>, i: i64| v[extend(i, n as usize, true)];
            let mut x = y.clone();
            let par = |j: i64| (j + i0 as i64) & 1;
            for j in 0..n {
                if par(j) == 0 {
                    let s = get(&x, j - 1) + get(&x, j + 1);
                    x[j as usize] -= (s + 2) >> 2;
                }
            }
            for j in 0..n {
                if par(j) == 1 {
                    let s = get(&x, j - 1) + get(&x, j + 1);
                    x[j as usize] += s >> 1;
                }
            }
            assert_eq!(ours, x, "i0 parity {i0}");
        }
    }

    #[test]
    fn reversible_kernels_round_trip() {
        // atk_rev_haar.j2c / atk_rev_53_rounding.j2c bodies (after Latk).
        let haar = parse_atk(&[
            0x11, 0x02, 0x02, 0x00, 0x01, 0x00, 0x01, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
            0x01, 0xff, 0xff,
        ])
        .unwrap();
        let r53 = parse_atk(&[
            0x59, 0x03, 0x02, 0x02, 0x00, 0x02, 0x01, 0x00, 0x01, 0x01, 0x00, 0x01, 0x01, 0xff,
            0xff,
        ])
        .unwrap();
        assert!(!haar.symmetric_extension && haar.reversible);
        assert!(r53.symmetric_extension && r53.reversible);
        for kernel in [&haar, &r53, &kernel_53()] {
            for n in 1..12usize {
                for i0 in 0..2 {
                    let x: Vec<i64> = (0..n as i64).map(|i| (i * 37 + 11) % 23 - 9).collect();
                    let mut y = x.clone();
                    analyze_rev(kernel, &mut y, i0 == 1);
                    synth_vec(kernel, &mut y, i0 == 1);
                    assert_eq!(y, x, "kernel {} n {n} i0 {i0}", kernel.index);
                }
            }
        }
    }

    #[test]
    fn ws_irreversible_kernel_unfolds_to_53() {
        // ATK_DFS_REV.j2c: irreversible WS kernel K = 1, alpha 1/4, -1/2.
        let k = parse_atk(&[
            0x4a, 0x02, 0x3f, 0x80, 0x00, 0x00, 0x02, 0x01, 0x3e, 0x80, 0x00, 0x00, 0x01, 0xbf,
            0x00, 0x00, 0x00,
        ])
        .unwrap();
        assert!(!k.reversible && k.symmetric_extension);
        assert_eq!(k.steps[0].parity, 0);
        assert_eq!(k.steps[0].off, -1);
        assert_eq!(k.steps[0].coef_f, vec![0.25, 0.25]);
        assert_eq!(k.steps[1].parity, 1);
        assert_eq!(k.steps[1].off, 0);
        assert_eq!(k.steps[1].coef_f, vec![-0.5, -0.5]);
    }

    #[test]
    fn ellipse_handles_full_reference_grid_exactly() {
        let max = u32::MAX;
        let r = u64::from(max);
        let circle = RoiShape {
            shift: 2,
            ellipse: true,
            xa: max,
            ya: max,
            xb: max,
            yb: max,
        };
        assert!(circle.contains(r, r));
        assert!(circle.contains(0, r));
        assert!(!circle.contains(0, r - 1));
        assert!(!circle.contains(0, 0));
        // A 3-4-5 triangle lies exactly on this circle.
        assert!(circle.contains(r - 3 * (r / 5), r - 4 * (r / 5)));
        assert!(!circle.contains(r - 3 * (r / 5), r - 4 * (r / 5) - 1));
        let segment = RoiShape { xb: 0, yb: 3, ..circle };
        assert!(segment.contains(r, r - 3));
        assert!(!segment.contains(r, r - 4));
    }

    #[test]
    fn high_scale_of_normalised_kernel_is_inverse_k() {
        let k = kernel_97();
        assert!(
            (k.high_scale() - 1.0 / k.k).abs() < 1e-9,
            "{}",
            k.high_scale()
        );
    }

    #[test]
    fn malformed_markers_are_rejected() {
        assert!(parse_atk(&[0x11, 0x01, 0x00]).is_err());
        assert!(parse_atk(&[0x11, 0x02]).is_err());
        assert!(parse_atk(&[0x11, 0x02, 0x01, 0x00, 0x01]).is_err());
        assert!(parse_atk(&[0x02, 0x02, 0x7f, 0xc0, 0x00, 0x00, 0x00]).is_err());
        assert_eq!(
            parse_dfs(&[0x00, 0x01, 0x05, 0x5a, 0x80]).unwrap().1,
            vec![1, 1, 2, 2, 2]
        );
        assert!(parse_dfs(&[0x00, 0x01, 0x05, 0x5a]).is_err());
        assert!(parse_dfs(&[0x00, 0x00, 0x00]).is_err());
        assert_eq!(dfs_masks(&[1, 0, 1]), Err(2));
        let (h, v) = dfs_masks(&[1, 2, 3]).unwrap();
        assert_eq!(h, !0b11);
        assert_eq!(v, 0b10);
        let p2 = Part2Tccp {
            no_hsplit: h,
            no_vsplit: v,
            ..Default::default()
        };
        assert_eq!(p2.depths(3), (2, 2));
        assert_eq!(p2.depths(5), (2, 4));
    }
}
