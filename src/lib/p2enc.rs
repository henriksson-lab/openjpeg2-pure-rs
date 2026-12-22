//! JPEG 2000 Part 2 (ITU-T T.801 | ISO/IEC 15444-2) encoding: the
//! [`Part2`] options of [`crate::Encoder::part2`], their translation into
//! the coding parameters (`setup`) and the Part 2 marker segments of the
//! main and tile-part headers (`write_main_header`, `write_tile_header`).
//!
//! Clause references are to ITU-T T.801 (08/2002). Every option is read
//! back by this crate's decoder; the markers follow the conventions the
//! decoder documents (see the README, "Part 2").

use super::j2k::{opj_cp, opj_stepsize, opj_tccp, opj_tcp};
use super::p2wave::{self, AtkKernel, LiftStep, Node, Split, Sso};
use super::{event, openjpeg};
use std::sync::Arc;

/// A wavelet transformation kernel for [`Part2::kernel`] (ATK marker,
/// T.801 A.3.5 and Annexes G / H).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum WaveletKernel {
    /// The Part 1 reversible 5-3 transform signalled through an ATK marker
    /// (Table G.2).
    Reversible5x3,
    /// The reversible 13-7 transform of Table G.3.
    Reversible13x7,
    /// A reversible Haar (2-2) transform with constant boundary extension
    /// (arbitrary, ARB, kernel of Annex H).
    ReversibleHaar,
    /// The irreversible 5-3 transform of Table G.4.
    Irreversible5x3,
    /// The Part 1 irreversible 9-7 transform signalled through an ATK
    /// marker (Table G.6).
    Irreversible9x7,
    /// Any lifting kernel.
    Custom(LiftingKernel),
}

/// A lifting kernel in the arbitrary (ARB) form of Annex H.
#[derive(Clone, Debug, PartialEq)]
pub struct LiftingKernel {
    /// Integer lifting (`coefficients` must be integers) or real lifting.
    pub reversible: bool,
    /// Whole-sample symmetric (true) or constant (false) boundary extension.
    pub symmetric_extension: bool,
    /// Irreversible kernels: the scaling factor K (low-pass gain); ignored
    /// for reversible ones.
    pub k: f64,
    /// Lifting steps in synthesis order; their parities must alternate.
    pub steps: Vec<LiftingStep>,
}

/// One lifting step (Annex H): in synthesis the samples of parity `odd`
/// at absolute index `t` are reduced by
/// `(beta + sum_k a_k * x[t + 1 - 2 * odd + 2 * (k + offset)]) >> epsilon`
/// (reversible) or by `sum_k a_k * x[...]` (irreversible).
#[derive(Clone, Debug, PartialEq)]
pub struct LiftingStep {
    pub odd: bool,
    pub offset: i32,
    pub coefficients: Vec<f64>,
    /// Reversible kernels only.
    pub epsilon: u8,
    /// Reversible kernels only.
    pub beta: i64,
}

/// One way a decomposition level or sub-band is split (T.801 Tables F.3,
/// F.4), see [`Part2::decomposition`] and [`Part2::sub_levels`].
pub use super::p2wave::Split as DecompositionSplit;

/// A region of interest on the reference grid for
/// [`Part2::region_of_interest`] (T.801 Annex L.3.1 / L.3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoiRegion {
    /// Samples `x <= X < x + width`, `y <= Y < y + height` (L-9).
    Rectangle { x: u32, y: u32, width: u32, height: u32 },
    /// The ellipse with centre `(cx, cy)` and semi-axes `rx`, `ry` (L-10).
    Ellipse { cx: u32, cy: u32, rx: u32, ry: u32 },
}

/// JPEG 2000 Part 2 coding options for [`crate::Encoder::part2`].
///
/// Each option writes the corresponding T.801 marker segments and sets
/// the matching Rsiz capability bits; the result is decoded by this
/// crate's [`crate::Decoder`] but not by Part 1 decoders. The options
/// apply to every tile and component.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Part2 {
    pub(crate) kernel: Option<WaveletKernel>,
    pub(crate) decomposition: Vec<Split>,
    pub(crate) sub_levels: Option<(Vec<u8>, Vec<Option<Split>>)>,
    pub(crate) sso: Option<(u8, u8)>,
    pub(crate) anchor: (bool, bool),
    pub(crate) derived: bool,
    pub(crate) precincts: Vec<(u8, u8)>,
    pub(crate) rois: Vec<p2wave::RoiShape>,
}

impl Part2 {
    /// No Part 2 option set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Wavelet kernel signalled by an ATK marker (A.3.5; Annexes G and H).
    /// Its reversibility replaces [`crate::Encoder::irreversible`].
    pub fn kernel(mut self, kernel: WaveletKernel) -> Self {
        self.kernel = Some(kernel);
        self
    }

    /// Per-level splits (DFS marker, A.3.3 and Annex F), finest level
    /// first: [`DecompositionSplit::Both`] is the Part 1 (dyadic) level,
    /// `Hor` / `Ver` split one direction only. Levels past the end of the
    /// list repeat its last entry. At most 255 entries.
    pub fn decomposition(mut self, splits: &[Split]) -> Self {
        self.decomposition = splits.to_vec();
        self
    }

    /// Further splits of the high-pass sub-bands (ADS marker, A.3.4 and
    /// Annex F): `max_sub_levels[l]` (1..=3) is the maximum number of
    /// sub-levels at decomposition level `l + 1` (the last value repeats),
    /// `splits` the sub-band splits in the order of Figure F.13
    /// (`None`: not split further). Written in each tile-part header.
    pub fn sub_levels(mut self, max_sub_levels: &[u8], splits: &[Option<Split>]) -> Self {
        self.sub_levels = Some((max_sub_levels.to_vec(), splits.to_vec()));
        self
    }

    /// Single sample overlap transform (Annex I.3) with cells of
    /// `2^xc` x `2^yc` samples (`xc`, `yc` in 0..=15). Needs a
    /// whole-sample symmetric kernel.
    pub fn single_sample_overlap(mut self, xc: u8, yc: u8) -> Self {
        self.sso = Some((xc, yc));
        self
    }

    /// Code-block anchor point (CBAP, Annex I.2): the precinct and
    /// code-block partitions start at 1 instead of 0 in the selected
    /// directions.
    pub fn code_block_anchor(mut self, zx: bool, zy: bool) -> Self {
        self.anchor = (zx, zy);
        self
    }

    /// Adds a region of interest coded `shift` bit-planes above the
    /// background (scaling based method, T.801 Annex L; RGN marker with
    /// Srgn 1 / 2). Several regions may be given; a coefficient takes the
    /// largest shift of the regions whose masks contain it. Not with
    /// [`crate::Encoder::high_throughput`].
    pub fn region_of_interest(mut self, shift: u8, region: RoiRegion) -> Self {
        let (ellipse, xa, ya, xb, yb) = match region {
            RoiRegion::Rectangle { x, y, width, height } => (false, x, y, width, height),
            RoiRegion::Ellipse { cx, cy, rx, ry } => (true, cx, cy, rx, ry),
        };
        self.rois.push(p2wave::RoiShape { shift, ellipse, xa, ya, xb, yb });
        self
    }

    /// Precinct size exponents `(PPx, PPy)` per resolution, lowest first
    /// (T.800 A.6.1; the last entry repeats). Each must be 1..=15 (0 is
    /// allowed for resolution 0). Empty: the default 2^15 precincts.
    pub fn precincts(mut self, sizes: &[(u8, u8)]) -> Self {
        self.precincts = sizes.to_vec();
        self
    }

    /// Irreversible kernels: signal only the lowest sub-band's step size
    /// (scalar derived quantization, T.800 E-5 with the `n_b` of Table F.2).
    pub fn derived_quantization(mut self, derived: bool) -> Self {
        self.derived = derived;
        self
    }
}

/// ATK index used for a custom kernel.
const ATK_INDEX: u8 = 2;
/// DFS and ADS marker index.
const DFS_INDEX: u8 = 1;
const ADS_INDEX: u8 = 1;

fn kernel_of(k: &WaveletKernel) -> AtkKernel {
    let ws = |parity: u8, eps: u32, beta: i64, a: &[f64], rev: bool| {
        let mut coefs: Vec<f64> = a.iter().rev().copied().collect();
        coefs.extend_from_slice(a);
        LiftStep {
            parity,
            off: i32::from(parity) - a.len() as i32,
            eps,
            beta,
            coef_i: if rev { coefs.iter().map(|&c| c as i64).collect() } else { Vec::new() },
            coef_f: if rev { Vec::new() } else { coefs },
        }
    };
    let atk = |reversible: bool, k: f64, steps: Vec<LiftStep>| AtkKernel {
        index: ATK_INDEX,
        reversible,
        symmetric_extension: true,
        k,
        steps,
    };
    match k {
        WaveletKernel::Reversible5x3 => atk(true, 1.0, vec![ws(0, 2, 2, &[1.0], true), ws(1, 1, 1, &[-1.0], true)]),
        // Table G.3 (analysis order: step 0 predicts the odd samples).
        WaveletKernel::Reversible13x7 => atk(
            true,
            1.0,
            vec![ws(0, 4, 8, &[5.0, -1.0], true), ws(1, 4, 8, &[-9.0, 1.0], true)],
        ),
        WaveletKernel::ReversibleHaar => AtkKernel {
            index: ATK_INDEX,
            reversible: true,
            symmetric_extension: false,
            k: 1.0,
            steps: vec![
                LiftStep { parity: 0, off: 0, eps: 1, beta: 1, coef_i: vec![1], coef_f: Vec::new() },
                LiftStep { parity: 1, off: 0, eps: 0, beta: 0, coef_i: vec![-1], coef_f: Vec::new() },
            ],
        },
        WaveletKernel::Irreversible5x3 => atk(false, 1.0, vec![ws(0, 0, 0, &[0.25], false), ws(1, 0, 0, &[-0.5], false)]),
        WaveletKernel::Irreversible9x7 => {
            let mut k = p2wave::kernel_97();
            k.index = ATK_INDEX;
            k
        }
        WaveletKernel::Custom(c) => AtkKernel {
            index: ATK_INDEX,
            reversible: c.reversible,
            symmetric_extension: c.symmetric_extension,
            k: if c.reversible { 1.0 } else { c.k },
            steps: c
                .steps
                .iter()
                .map(|s| LiftStep {
                    parity: u8::from(s.odd),
                    off: s.offset,
                    eps: u32::from(s.epsilon),
                    beta: if c.reversible { s.beta } else { 0 },
                    coef_i: if c.reversible { s.coefficients.iter().map(|&a| a as i64).collect() } else { Vec::new() },
                    coef_f: if c.reversible { Vec::new() } else { s.coefficients.clone() },
                })
                .collect(),
        },
    }
}

/// Checks a kernel the decoder can read back (A.3.5).
fn check_kernel(k: &WaveletKernel, kernel: &AtkKernel) -> Result<(), String> {
    if let WaveletKernel::Custom(c) = k {
        if c.steps.is_empty() || c.steps.len() > 255 {
            return Err("kernel: 1..=255 lifting steps".into());
        }
        for (i, s) in c.steps.iter().enumerate() {
            if s.odd != ((i % 2 == 1) != c.steps[0].odd) {
                return Err("kernel: lifting step parities must alternate".into());
            }
            if s.coefficients.is_empty() || s.coefficients.len() > 255 {
                return Err("kernel: 1..=255 coefficients per step".into());
            }
            if !(-128..=127).contains(&s.offset) {
                return Err("kernel: step offsets must fit 8 bits".into());
            }
            if s.coefficients.iter().any(|a| !a.is_finite()) {
                return Err("kernel: coefficients must be finite".into());
            }
            if c.reversible {
                if s.coefficients.iter().any(|a| a.fract() != 0.0 || a.abs() > 32767.0) {
                    return Err("kernel: reversible coefficients must be 16-bit integers".into());
                }
                if s.epsilon > 48 || s.beta.abs() > 32767 {
                    return Err("kernel: reversible epsilon <= 48 and 16-bit beta".into());
                }
            }
        }
        if !c.reversible && (!c.k.is_finite() || c.k == 0.0) {
            return Err("kernel: K must be finite and non-zero".into());
        }
    }
    if !kernel.reversible && !(kernel.high_scale().is_finite() && kernel.high_scale() > 0.0) {
        return Err("kernel: zero high-pass gain".into());
    }
    Ok(())
}

/// The WS form of a kernel (Annex G) if it has one: per step the
/// coefficients `a_k` of taps `+-(2k + 1)`.
pub(crate) fn ws_form(kernel: &AtkKernel) -> Option<Vec<Vec<f64>>> {
    if !kernel.symmetric_extension {
        return None;
    }
    kernel
        .steps
        .iter()
        .map(|s| {
            let c: Vec<f64> = if kernel.reversible {
                s.coef_i.iter().map(|&a| a as f64).collect()
            } else {
                s.coef_f.clone()
            };
            let l = c.len() / 2;
            (c.len().is_multiple_of(2)
                && l > 0
                && s.off == i32::from(s.parity) - l as i32
                && (0..l).all(|i| c[i] == c[c.len() - 1 - i]))
            .then(|| c[l..].to_vec())
        })
        .collect()
}

/// Whether the tile-components use a whole-sample symmetric kernel (the
/// built-in ones are).
fn is_ws(kernel: Option<&AtkKernel>) -> bool {
    kernel.is_none_or(|k| ws_form(k).is_some())
}

fn put16(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&(x as u16).to_be_bytes());
}

/// An ATK marker segment body (A.3.5, Table A.28).
fn atk_body(kernel: &AtkKernel) -> Vec<u8> {
    let ws = ws_form(kernel);
    let fits16 = |a: f64| a.fract() == 0.0 && a.abs() <= 32767.0;
    let all: Vec<f64> = kernel
        .steps
        .iter()
        .flat_map(|s| {
            s.coef_i
                .iter()
                .map(|&a| a as f64)
                .chain(s.coef_f.iter().copied())
                .chain(std::iter::once(s.beta as f64))
        })
        .collect();
    // Coeff_Typ: 16-bit integers for reversible kernels, else 64-bit floats.
    let typ: u32 = if kernel.reversible && all.iter().all(|&a| fits16(a)) { 1 } else { 3 };
    let coef = |v: &mut Vec<u8>, a: f64| {
        if typ == 1 {
            put16(v, a as i16 as u16 as u32);
        } else {
            v.extend_from_slice(&a.to_bits().to_be_bytes());
        }
    };
    let minit = kernel.steps.first().map_or(0, |s| u32::from(s.parity));
    let satk = u32::from(kernel.index)
        | (typ << 8)
        | (u32::from(ws.is_some()) << 11)
        | (u32::from(kernel.reversible) << 12)
        | (minit << 13)
        | (u32::from(kernel.symmetric_extension) << 14);
    let mut v = Vec::new();
    put16(&mut v, satk);
    if !kernel.reversible {
        coef(&mut v, kernel.k);
    }
    v.push(kernel.steps.len() as u8);
    for (i, s) in kernel.steps.iter().enumerate() {
        if ws.is_none() {
            v.push(s.off as i8 as u8);
        }
        if kernel.reversible {
            v.push(s.eps as u8);
            coef(&mut v, s.beta as f64);
        }
        let c: Vec<f64> = match &ws {
            Some(w) => w[i].clone(),
            None if kernel.reversible => s.coef_i.iter().map(|&a| a as f64).collect(),
            None => s.coef_f.clone(),
        };
        v.push(c.len() as u8);
        for a in c {
            coef(&mut v, a);
        }
    }
    v
}

/// Packs two-bit elements (DFS / ADS strings).
fn pack2(v: &mut Vec<u8>, e: &[u8]) {
    v.push(e.len() as u8);
    for chunk in e.chunks(4) {
        let mut b = 0u8;
        for (i, &x) in chunk.iter().enumerate() {
            b |= (x & 3) << (6 - 2 * i);
        }
        v.push(b);
    }
}

/// Appends a marker segment.
fn segment(out: &mut Vec<u8>, code: u16, body: &[u8]) -> Result<(), String> {
    if body.len() > 65533 {
        return Err(format!("marker 0x{code:04X} segment too long"));
    }
    out.extend_from_slice(&code.to_be_bytes());
    put16(out, body.len() as u32 + 2);
    out.extend_from_slice(body);
    Ok(())
}

/// Encoder-side Part 2 state stored in `opj_cp` (`cp.p2enc`).
#[derive(Clone, Debug, Default)]
pub struct EncState {
    pub opts: Part2,
    pub kernel: Option<Arc<AtkKernel>>,
    pub dfs: Vec<u8>,
    pub ads: Option<p2wave::Ads>,
}

impl EncState {
    /// Rsiz capability bits (Table A.2).
    fn rsiz(&self) -> u16 {
        let mut r = 0x8000u16;
        if !self.dfs.is_empty() || self.ads.is_some() {
            r |= 0x0020;
        }
        if let Some(k) = &self.kernel {
            r |= 0x0040;
            if ws_form(k).is_some() {
                r |= 0x0080;
            }
        }
        if self.opts.sso.is_some() {
            r |= 0x0010;
        }
        if !self.opts.rois.is_empty() {
            r |= 0x0400;
        }
        r
    }
}

/// Applies the Part 2 options to the coding parameters set up by
/// `opj_j2k_setup_encoder` (all tiles): kernels, decompositions, SSO,
/// CBAP, quantization step sizes, Rsiz.
pub(crate) fn setup(
    cp: &mut opj_cp,
    image: &openjpeg::opj_image,
    opts: &Part2,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    match setup_inner(cp, image, opts) {
        Ok(()) => true,
        Err(e) => {
            p_manager.emit(event::EventKind::Error, &format!("Part 2: {e}"));
            false
        }
    }
}

fn setup_inner(cp: &mut opj_cp, image: &openjpeg::opj_image, opts: &Part2) -> Result<(), String> {
    let mut st = EncState {
        opts: opts.clone(),
        ..Default::default()
    };
    if let Some(k) = &opts.kernel {
        let kernel = kernel_of(k);
        check_kernel(k, &kernel)?;
        st.kernel = Some(Arc::new(kernel));
    }
    if opts.decomposition.len() > 255 {
        return Err("decomposition: at most 255 levels".into());
    }
    st.dfs = opts.decomposition.iter().map(|s| s.code()).collect();
    if let Some((theta, splits)) = &opts.sub_levels {
        if theta.is_empty() || theta.len() > 255 || splits.len() > 255 {
            return Err("sub_levels: 1..=255 level counts and at most 255 splits".into());
        }
        if theta.iter().any(|t| !(1..=3).contains(t)) {
            return Err("sub_levels: sub-level counts must be 1..=3".into());
        }
        st.ads = Some(p2wave::Ads {
            index: ADS_INDEX,
            theta: theta.clone(),
            ds: splits.iter().map(|s| s.map_or(0, |s| s.code())).collect(),
        });
    }
    if let Some((xc, yc)) = opts.sso {
        if xc > 15 || yc > 15 {
            return Err("single_sample_overlap: exponents must be 0..=15".into());
        }
        if !is_ws(st.kernel.as_deref()) {
            return Err("single_sample_overlap needs a whole-sample symmetric kernel".into());
        }
        if let Some(k) = st.kernel.as_deref() {
            if !k.reversible && p2wave::sso_ratios(k).is_none() {
                return Err("single_sample_overlap: kernel with a zero DC gain".into());
            }
        }
    }
    let (no_h, no_v) = p2wave::dfs_masks(&st.dfs).map_err(|l| format!("decomposition level {l} without split"))?;
    let numcomps = image.numcomps as usize;
    for tcp in cp.tcps_storage.iter_mut() {
        if opts.anchor != (false, false) {
            let position = |p: openjpeg::opj_prog_order| {
                !matches!(p, openjpeg::opj_prog_order::Lrcp | openjpeg::opj_prog_order::Rlcp)
            };
            if position(tcp.prg) || (tcp.poc && (0..=tcp.numpocs as usize).any(|i| position(tcp.pocs[i].prg))) {
                return Err("code_block_anchor: LRCP and RLCP progressions only".into());
            }
        }
        if !opts.precincts.is_empty() {
            tcp.csty |= 1;
        }
        if opts.anchor.0 {
            tcp.csty |= 0x08;
        }
        if opts.anchor.1 {
            tcp.csty |= 0x10;
        }
        for (compno, tccp) in tcp.tccps_storage.iter_mut().enumerate().take(numcomps) {
            let prec = image.comps_storage[compno].prec;
            if let Some(&last) = opts.precincts.last() {
                tccp.csty |= 1;
                let nres = tccp.numresolutions as usize;
                if tccp.prcw_storage.len() < nres {
                    tccp.prcw_storage.resize(nres, 15);
                }
                if tccp.prch_storage.len() < nres {
                    tccp.prch_storage.resize(nres, 15);
                }
                for r in 0..nres {
                    let (px, py) = opts.precincts.get(r).copied().unwrap_or(last);
                    if px > 15 || py > 15 || (r > 0 && (px == 0 || py == 0)) {
                        return Err("precincts: exponents 1..=15 (0 only at resolution 0)".into());
                    }
                    tccp.prcw_storage[r] = u32::from(px);
                    tccp.prch_storage[r] = u32::from(py);
                }
            }
            if let Some(k) = &st.kernel {
                tccp.p2.kernel = Some(k.clone());
                tccp.p2.atk_index = ATK_INDEX;
                tccp.qmfbid = u32::from(k.reversible);
            }
            if tccp.qmfbid == 1 {
                tccp.qntsty = 0;
            } else {
                tccp.qntsty = if opts.derived { 1 } else { 2 };
            }
            if !st.dfs.is_empty() {
                tccp.p2.dfs_index = DFS_INDEX;
                tccp.p2.no_hsplit = no_h;
                tccp.p2.no_vsplit = no_v;
            }
            if let Some(ads) = &st.ads {
                let trees = p2wave::build_trees(tccp.numresolutions - 1, &st.dfs, &ads.theta, &ads.ds)?;
                tccp.p2.ads_index = ADS_INDEX;
                tccp.p2.trees = Some(Arc::new(trees));
            }
            tccp.p2.sso = opts.sso.map(|(xc, yc)| Sso { xc, yc });
            if !opts.rois.is_empty() {
                if tccp.cblksty & 0x40 != 0 {
                    return Err("region_of_interest: not with HTJ2K code-blocks".into());
                }
                if opts.rois.len() > 255 {
                    return Err("region_of_interest: at most 255 regions".into());
                }
                tccp.roishift = 0;
                tccp.p2.rois = opts.rois.clone();
            }
            stepsizes(tccp, prec)?;
        }
    }
    cp.rsiz = st.rsiz();
    cp.p2enc = Some(Box::new(st));
    Ok(())
}

/// The leaf sub-bands of a tile-component in packet order with, per
/// band, its log2 gain and its filter path (0: L, 1: H) per direction,
/// from the image down to the band.
fn band_paths(tccp: &opj_tccp) -> Vec<(u32, Vec<u8>, Vec<u8>)> {
    fn rec(node: &Node, h: Vec<u8>, v: Vec<u8>, gain: u32, out: &mut Vec<(u32, Vec<u8>, Vec<u8>)>, root: bool) {
        let Some(split) = node.split else {
            out.push((gain, h, v));
            return;
        };
        let (hs, vs) = split.hv();
        for (j, child) in node.children.iter().enumerate() {
            if root && j == 0 {
                continue;
            }
            let (ho, vo) = match split {
                Split::Both => ((j & 1) as u8, (j >> 1) as u8),
                Split::Hor => (j as u8, 0),
                Split::Ver => (0, j as u8),
            };
            let mut ch = h.clone();
            let mut cv = v.clone();
            if hs {
                ch.push(ho);
            }
            if vs {
                cv.push(vo);
            }
            rec(child, ch, cv, gain + (j as u32).div_ceil(2), out, false);
        }
    }
    let numres = tccp.numresolutions;
    let nl = numres - 1;
    let tree = |lev: u32| -> Node {
        if let Some(t) = tccp.p2.trees.as_ref().and_then(|t| t.get(lev as usize - 1)) {
            return t.clone();
        }
        let split = match tccp.p2.split(lev) {
            (true, true) => Split::Both,
            (true, false) => Split::Hor,
            _ => Split::Ver,
        };
        Node::simple(split)
    };
    // Low-pass path of the resolutions above decomposition level `lev`.
    let above = |lev: u32| -> (Vec<u8>, Vec<u8>) {
        let (mut h, mut v) = (Vec::new(), Vec::new());
        for l in 1..lev {
            let (hs, vs) = tccp.p2.split(l);
            if hs {
                h.push(0);
            }
            if vs {
                v.push(0);
            }
        }
        (h, v)
    };
    let mut out = Vec::new();
    let (h, v) = above(nl + 1);
    out.push((0, h, v));
    for resno in 1..numres {
        let lev = numres - resno;
        let (h, v) = above(lev);
        rec(&tree(lev), h, v, 0, &mut out, true);
    }
    out
}

/// L2 norm of the synthesis basis function of a one-dimensional filter
/// path (image side first) for an irreversible kernel.
fn norm_1d(kernel: &AtkKernel, path: &[u8]) -> f64 {
    // Long paths: the leading low-pass stages scale the norm by a nearly
    // constant factor each; extrapolate beyond 10 stages.
    const MAX: usize = 10;
    if path.len() > MAX {
        let extra = path.len() - MAX;
        let a = norm_1d(kernel, &path[extra..]);
        let b = norm_1d(kernel, &path[extra - 1..]);
        let r = if a > 0.0 { b / a } else { 1.0 };
        return a * r.powi(extra as i32);
    }
    let nb = 16usize;
    let mut sig = vec![0.0f64; nb];
    sig[nb / 2] = 1.0;
    for &f in path.iter().rev() {
        let mut up = vec![0.0f64; sig.len() * 2];
        for (i, &x) in sig.iter().enumerate() {
            up[2 * i + usize::from(f)] = x;
        }
        p2wave::synth_f64(kernel, &mut up);
        sig = up;
    }
    sig.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// Quantization step sizes of a tile-component (Part 2 decompositions and
/// kernels): exponents `R_b` for reversible kernels; for irreversible ones
/// `1 / norm` of each sub-band's synthesis basis function (E-3).
fn stepsizes(tccp: &mut opj_tccp, prec: u32) -> Result<(), String> {
    let bands = band_paths(tccp);
    let builtin;
    let kernel: &AtkKernel = match tccp.p2.kernel.as_deref() {
        Some(k) => k,
        None => {
            builtin = if tccp.qmfbid == 1 { p2wave::kernel_53() } else { p2wave::kernel_97() };
            &builtin
        }
    };
    let mut steps = Vec::with_capacity(bands.len());
    for (gain, h, v) in &bands {
        let rb = prec as i32 + *gain as i32;
        let mut st = opj_stepsize::default();
        if tccp.qmfbid == 1 {
            st.expn = rb;
            st.mant = 0;
        } else {
            let norm = norm_1d(kernel, h) * norm_1d(kernel, v);
            let delta = if norm > 0.0 { 1.0 / norm } else { 1.0 };
            let s = ((delta * 8192.0).floor() as i64).clamp(1, i32::MAX as i64) as i32;
            super::dwt::opj_dwt_encode_stepsize(s, rb, &mut st);
            if !(0..=31).contains(&st.expn) {
                return Err("quantization step size out of range".into());
            }
        }
        steps.push(st);
    }
    if tccp.qntsty == 1 {
        // Scalar derived (T.800 E-5): only the first step size is signalled;
        // the decoder derives the others (as in `read_s_qcd_s_qcc` for Part 1
        // decompositions, in tcd from the sub-band levels for Part 2 ones).
        let s0 = steps[0];
        for (b, st) in steps.iter_mut().enumerate().skip(1) {
            st.expn = (s0.expn - ((b as i32 - 1) / 3)).max(0);
            st.mant = s0.mant;
        }
    }
    if steps.len() > 0x7fff {
        return Err("too many sub-bands".into());
    }
    if tccp.stepsizes_storage.len() < steps.len() {
        tccp.stepsizes_storage.resize(steps.len(), opj_stepsize::default());
    }
    tccp.stepsizes_storage[..steps.len()].copy_from_slice(&steps);
    tccp.stepsizes = tccp.stepsizes_storage.as_mut_ptr();
    Ok(())
}

/// Number of sub-bands of a tile-component.
fn num_bands(tccp: &opj_tccp) -> usize {
    band_paths(tccp).len()
}

/// SPcod / SPcoc (Table A.7) of a tile-component, levels byte given.
fn spcod(tccp: &opj_tccp, levels: u8, sso: bool) -> Vec<u8> {
    let mut v = vec![
        levels,
        (tccp.cblkw - 2) as u8,
        (tccp.cblkh - 2) as u8,
        tccp.cblksty as u8,
        if tccp.p2.atk_index != 0 { tccp.p2.atk_index } else { tccp.qmfbid as u8 },
    ];
    if sso {
        let s = tccp.p2.sso.unwrap_or_default();
        let field = if tccp.p2.sso.is_some() { 0x8000u32 } else { 0 } | (u32::from(s.yc) << 4) | u32::from(s.xc);
        put16(&mut v, field);
    }
    if tccp.csty & 1 != 0 {
        for r in 0..tccp.numresolutions as usize {
            v.push((tccp.prcw_storage[r] | (tccp.prch_storage[r] << 4)) as u8);
        }
    }
    v
}

/// SQcd / SQcc (Table A.12) of a tile-component.
fn sqcd(tccp: &opj_tccp) -> Vec<u8> {
    let mut v = vec![(tccp.qntsty | (tccp.numgbits << 5)) as u8];
    let n = if tccp.qntsty == 1 { 1 } else { num_bands(tccp) };
    for st in &tccp.stepsizes_storage[..n] {
        if tccp.qntsty == 0 {
            v.push((st.expn << 3) as u8);
        } else {
            put16(&mut v, ((st.expn as u32) << 11) | st.mant as u32);
        }
    }
    v
}

fn comp_index(v: &mut Vec<u8>, compno: usize, numcomps: usize) {
    if numcomps > 256 {
        put16(v, compno as u32);
    } else {
        v.push(compno as u8);
    }
}

/// The coding and quantization marker segments of the main header (COD,
/// COC, QCD, QCC) and the Part 2 ones (ATK, DFS, ADS), replacing the Part 1
/// COD / QCD / COC / QCC writers for Part 2 codestreams.
pub(crate) fn main_header(cp: &opj_cp, numcomps: usize) -> Result<Vec<u8>, String> {
    let st = cp.p2enc.as_deref().ok_or("no Part 2 state")?;
    let tcp: &opj_tcp = cp.tcps_storage.first().ok_or("no tile")?;
    let sso = cp.rsiz & 0x0010 != 0;
    let mut out = Vec::new();
    if let Some(k) = &st.kernel {
        segment(&mut out, 0xFF79, &atk_body(k))?;
    }
    if !st.dfs.is_empty() {
        let mut b = Vec::new();
        put16(&mut b, u32::from(DFS_INDEX));
        pack2(&mut b, &st.dfs);
        segment(&mut out, 0xFF72, &b)?;
    }
    if let Some(ads) = &st.ads {
        let mut b = vec![ads.index];
        pack2(&mut b, &ads.theta);
        pack2(&mut b, &ads.ds);
        segment(&mut out, 0xFF73, &b)?;
    }
    let t0 = &tcp.tccps_storage[0];
    // COD: dyadic level count (a COC per component names the DFS, which
    // takes NL from the COD).
    let mut cod = vec![tcp.csty as u8, tcp.prg as u8];
    put16(&mut cod, tcp.numlayers);
    cod.push(tcp.mct as u8);
    cod.extend(spcod(t0, (t0.numresolutions - 1) as u8, sso));
    segment(&mut out, 0xFF52, &cod)?;
    for compno in 0..numcomps {
        let t = &tcp.tccps_storage[compno];
        let differs = spcod(t, 0, sso) != spcod(t0, 0, sso) || t.numresolutions != t0.numresolutions;
        if t.p2.dfs_index != 0 || (compno > 0 && differs) {
            let mut b = Vec::new();
            comp_index(&mut b, compno, numcomps);
            b.push((t.csty & 1) as u8);
            let levels = if t.p2.dfs_index != 0 {
                0x80 | t.p2.dfs_index
            } else {
                (t.numresolutions - 1) as u8
            };
            b.extend(spcod(t, levels, sso));
            segment(&mut out, 0xFF53, &b)?;
        }
    }
    segment(&mut out, 0xFF5C, &sqcd(t0))?;
    // RGN with Srgn 1 / 2 (A.2.5, Tables A.16 to A.18), Crgn 65535: all
    // components.
    for r in &st.opts.rois {
        let mut b = vec![0xFF, 0xFF, if r.ellipse { 2 } else { 1 }, r.shift];
        for v in [r.xa, r.ya, r.xb, r.yb] {
            b.extend_from_slice(&v.to_be_bytes());
        }
        segment(&mut out, 0xFF5E, &b)?;
    }
    for compno in 1..numcomps {
        let t = &tcp.tccps_storage[compno];
        if sqcd(t) != sqcd(t0) {
            let mut b = Vec::new();
            comp_index(&mut b, compno, numcomps);
            b.extend(sqcd(t));
            segment(&mut out, 0xFF5D, &b)?;
        }
    }
    Ok(out)
}

/// Marker segments of a tile's first tile-part header: a COC per
/// component naming the ADS marker (Table A.9: only tile-part COD / COC
/// can name one).
pub(crate) fn tile_header(cp: &opj_cp, tileno: usize, numcomps: usize) -> Result<Vec<u8>, String> {
    let Some(st) = cp.p2enc.as_deref() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    if st.ads.is_none() {
        return Ok(out);
    }
    let tcp = cp.tcps_storage.get(tileno).ok_or("tile index")?;
    let sso = cp.rsiz & 0x0010 != 0;
    for compno in 0..numcomps {
        let t = &tcp.tccps_storage[compno];
        let mut b = Vec::new();
        comp_index(&mut b, compno, numcomps);
        b.push((t.csty & 1) as u8);
        b.extend(spcod(t, 0x80 | ADS_INDEX, sso));
        segment(&mut out, 0xFF53, &b)?;
    }
    Ok(out)
}
