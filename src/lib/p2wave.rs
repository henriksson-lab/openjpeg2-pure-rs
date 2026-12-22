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
}

impl Part2Tccp {
    /// Whether the tile-component uses a Part 2 decomposition or kernel
    /// (and so the Part 2 geometry and inverse transform).
    pub fn is_active(&self) -> bool {
        self.kernel.is_some() || self.no_hsplit != 0 || self.no_vsplit != 0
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

/// 1D_SR_ARB for a reversible kernel on `line.buf[margin..margin + n]`,
/// whose first sample has absolute index parity `i0_odd`.
fn synth_rev(kernel: &AtkKernel, line: &mut Line<i64>, n: usize, i0_odd: bool) {
    let m = line.margin;
    if n == 1 {
        if i0_odd {
            line.buf[m] /= 2;
        }
        return;
    }
    for step in &kernel.steps {
        line.fill_margins(n, kernel.symmetric_extension);
        let first = usize::from((step.parity == 1) != i0_odd);
        let base = 1 - 2 * i64::from(step.parity) + 2 * i64::from(step.off);
        let mut j = first;
        while j < n {
            let start = (m + j) as i64 + base;
            let mut acc = step.beta;
            for (k, &a) in step.coef_i.iter().enumerate() {
                acc += a * line.buf[(start + 2 * k as i64) as usize];
            }
            line.buf[m + j] -= acc >> step.eps;
            j += 2;
        }
    }
}

/// 1D_SR_ARB for an irreversible kernel (1D_SCALER then the lifting steps).
fn synth_irr(kernel: &AtkKernel, line: &mut Line<f64>, n: usize, i0_odd: bool) {
    let m = line.margin;
    if n == 1 {
        if i0_odd {
            line.buf[m] *= 0.5;
        }
        return;
    }
    let (low_scale, high_scale) = (kernel.k, kernel.high_scale());
    for j in 0..n {
        let odd = (j & 1 == 1) != i0_odd;
        line.buf[m + j] *= if odd { high_scale } else { low_scale };
    }
    for step in &kernel.steps {
        line.fill_margins(n, kernel.symmetric_extension);
        let first = usize::from((step.parity == 1) != i0_odd);
        let base = 1 - 2 * i64::from(step.parity) + 2 * i64::from(step.off);
        let mut j = first;
        while j < n {
            let start = (m + j) as i64 + base;
            let mut acc = 0.0;
            for (k, &a) in step.coef_f.iter().enumerate() {
                acc += a * line.buf[(start + 2 * k as i64) as usize];
            }
            line.buf[m + j] -= acc;
            j += 2;
        }
    }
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

/// One horizontal (`stride_step == 1`) or vertical synthesis pass over
/// `count` lines of length `n` starting at `data[start]`: the low-pass
/// samples (`sn` of them) are stored first, then the high-pass ones;
/// the output is interleaved in place.
#[allow(clippy::too_many_arguments)]
fn pass<T: Sample>(
    data: &mut [i32],
    line: &mut Line<T>,
    synth: &dyn Fn(&mut Line<T>, usize, bool),
    n: usize,
    sn: usize,
    i0_odd: bool,
    count: usize,
    line_step: usize,
    sample_step: usize,
) {
    let m = line.margin;
    for c in 0..count {
        let base = c * line_step;
        let (mut lo, mut hi) = (0usize, sn);
        for j in 0..n {
            let odd = (j & 1 == 1) != i0_odd;
            let src = if odd {
                hi += 1;
                hi - 1
            } else {
                lo += 1;
                lo - 1
            };
            line.buf[m + j] = T::load(data[base + src * sample_step]);
        }
        synth(line, n, i0_odd);
        for j in 0..n {
            data[base + j * sample_step] = line.buf[m + j].store();
        }
    }
}

/// Inverse DWT of a whole tile-component with a Part 2 decomposition and/or
/// kernel (MOD_IDWT, F.3.1, with the H.2 one-dimensional reconstruction):
/// reconstructs resolutions `1..numres` in place in `tilec.data`.
pub fn decode_tilec(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
    p2: &Part2Tccp,
    reversible: bool,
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
    let res: Vec<(i32, i32, usize, usize)> = tilec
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
    if tilec.data.is_null()
        || !core::ptr::eq(tilec.data, tilec.data_storage.as_ptr())
        || extent > tilec.data_storage.len()
    {
        return Err(DwtError::InvalidGeometry);
    }
    let data = &mut tilec.data_storage[..];
    let margin = kernel.reach();
    let maxlen = maxw.max(maxh);
    let total_levels = tilec.numresolutions;
    let mut line_i = Line::<i64>::new(if reversible { maxlen } else { 0 }, margin);
    let mut line_f = Line::<f64>::new(if reversible { 0 } else { maxlen }, margin);
    let synth_i = |l: &mut Line<i64>, n: usize, odd: bool| synth_rev(kernel, l, n, odd);
    let synth_f = |l: &mut Line<f64>, n: usize, odd: bool| synth_irr(kernel, l, n, odd);

    for r in 1..numres as usize {
        let (px0, py0, pw, ph) = res[r - 1];
        let (x0, y0, w, h) = res[r];
        // Resolution r holds the sub-bands of decomposition level NL - r + 1.
        let lev = total_levels - r as u32;
        let (hs, vs) = p2.split(lev);
        let half = |a: i32| (a as i64 + 1) >> 1;
        let sn_h = (half(x0 + w as i32) - half(x0)) as usize;
        let sn_v = (half(y0 + h as i32) - half(y0)) as usize;
        let h_ok = if hs {
            pw == sn_h && i64::from(px0) == half(x0)
        } else {
            pw == w && px0 == x0
        };
        let v_ok = if vs {
            ph == sn_v && i64::from(py0) == half(y0)
        } else {
            ph == h && py0 == y0
        };
        if !h_ok || !v_ok || (!hs && !vs) {
            return Err(DwtError::InvalidGeometry);
        }
        if w == 0 || h == 0 {
            continue;
        }
        if hs {
            if reversible {
                pass(
                    data,
                    &mut line_i,
                    &synth_i,
                    w,
                    sn_h,
                    x0 & 1 == 1,
                    h,
                    stride,
                    1,
                );
            } else {
                pass(
                    data,
                    &mut line_f,
                    &synth_f,
                    w,
                    sn_h,
                    x0 & 1 == 1,
                    h,
                    stride,
                    1,
                );
            }
        }
        if vs {
            if reversible {
                pass(
                    data,
                    &mut line_i,
                    &synth_i,
                    h,
                    sn_v,
                    y0 & 1 == 1,
                    w,
                    1,
                    stride,
                );
            } else {
                pass(
                    data,
                    &mut line_f,
                    &synth_f,
                    h,
                    sn_v,
                    y0 & 1 == 1,
                    w,
                    1,
                    stride,
                );
            }
        }
    }
    Ok(())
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
        synth_rev(kernel, &mut line, n, i0_odd);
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
