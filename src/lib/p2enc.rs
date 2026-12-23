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
    pub(crate) dco: Option<Vec<i16>>,
    pub(crate) nlt: Option<Nonlinearity>,
    pub(crate) nlt_comp: Vec<(u16, Nonlinearity)>,
    pub(crate) vms: Option<VisualMasking>,
    /// QPD (component None) / QPC entries: resolution, precinct, scale.
    pub(crate) qp: Vec<(Option<u16>, u8, u16, f32)>,
    pub(crate) mct: Option<ComponentTransform>,
    pub(crate) quant: Option<Quantization>,
    pub(crate) tsso: Option<(bool, bool)>,
    /// Reconstructed component depths (CBD), set by [`forward_image`].
    pub(crate) recon: Vec<(u32, bool)>,
}

/// Non-linear point transform of the decoded samples (T.801 Annex K, NLT
/// marker A.3.10), applied by the decoder to every component. The
/// encoder applies its inverse to the input samples (searching the
/// monotonic decoder mapping), so the input keeps its bit depth.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Nonlinearity {
    /// Gamma-style curve (Tnlt 1, Table A.45, Equation K-2). Each
    /// parameter is coded as an 8.16 fixed point number (0 to 255.99998).
    /// The coded slope `s` must be positive, as must `e` and `a` when
    /// the sample range extends beyond the linear interval.
    Gamma { e: f64, s: f64, t: f64, a: f64, b: f64 },
    /// Look-up table (Tnlt 2, Table A.46, Equations K-6 to K-9): 2 to 8192
    /// `values` of `bits` (1..=32) bits each over the normalised input
    /// range `[dmin, dmax]` (0 <= dmin < dmax <= 1). Must be monotonic.
    Lookup { dmin: f64, dmax: f64, bits: u8, values: Vec<u32> },
}

/// Array-based multiple component transform (T.801 Annex J; MCT, MCC,
/// MCO and CBD markers, A.3.6 to A.3.9) across all components, which must
/// share size and sub-sampling. The decoder's offsets re-add the DC level
/// shift of unsigned components. The codestream components are signed,
/// with the smallest depth that holds them. Raw codestreams only
/// ([`crate::Format::J2k`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ComponentTransform {
    /// Irreversible decorrelation (J.3.1.1.1): the forward N x N matrix,
    /// row-major (codestream component i = row i times the image
    /// components); its inverse is signalled.
    Decorrelation(Vec<f64>),
    /// Irreversible dependency transform (J.3.1.2.1): the strictly lower
    /// triangular prediction weights `t10, t20, t21, t30, ...` (component
    /// i is coded as its difference from `sum_j t_ij x_j`).
    Dependency(Vec<f64>),
    /// Reversible dependency transform (J.3.1.2.3): `t10, t11, t20, t21,
    /// t22, ...`, row i holding the weights `t_i0 .. t_i(i-1)` and the
    /// divisor `t_ii` (a power of 2). Lossless with a reversible kernel.
    ReversibleDependency(Vec<i32>),
    /// Reversible decorrelation (J.3.1.1.3): the (N + 1) x N array of the
    /// MCT marker, row-major; row l holds the weights and, at column
    /// N - 1 - l, the positive power-of-2 divisor of step l, the last row
    /// the step for component N - 1 (divisor +-2^k at column N - 1, a
    /// negative one negates). Lossless with a reversible kernel.
    ReversibleDecorrelation(Vec<i32>),
    /// Wavelet transform across the components (J.3.2): `levels`
    /// decomposition levels (0..=32) of the component sequence, whose first
    /// component has index `offset` (Omcc). The built-in reversible 5-3 and
    /// irreversible 9-7 kernels are signalled directly, others by an ATK
    /// marker. Codestream components are in band order (lowest band
    /// first).
    Wavelet { kernel: WaveletKernel, levels: u8, offset: u32 },
}

/// ATK index used for the kernel of a wavelet-based component transform.
const MCT_ATK_INDEX: u8 = 3;

/// The ATK kernel of a wavelet component transform, or None for the
/// built-in 5-3 / 9-7 (Tmcc 1 / 0, Table A.39).
fn mct_atk(t: &ComponentTransform) -> Option<AtkKernel> {
    match t {
        ComponentTransform::Wavelet { kernel, .. } => match kernel {
            WaveletKernel::Reversible5x3 | WaveletKernel::Irreversible9x7 => None,
            k => {
                let mut a = kernel_of(k);
                a.index = MCT_ATK_INDEX;
                Some(a)
            }
        },
        _ => None,
    }
}

/// Visual masking parameters (VMS marker, Table A.22).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct VisualMasking {
    /// Exponent alpha, coded in 1/128 steps (0 < alpha < 2).
    pub alpha: f64,
    /// Exponent beta of the neighbourhood (0 <= beta < 2, 1/128 steps).
    pub beta: f64,
    /// First resolution level masked (0..=32).
    pub min_level: u8,
    /// Neighbourhood window half-width (0..=8).
    pub window: u8,
    /// Most significant magnitude bits of the neighbours used (Rvms).
    pub bits_retained: u8,
    /// Neighbourhoods do not cross code-block boundaries.
    pub respect_block_boundaries: bool,
}

impl VisualMasking {
    /// The given exponents, resolution levels from 1, window 2, 2 retained
    /// bits, neighbourhoods across code-blocks.
    pub fn new(alpha: f64, beta: f64) -> Self {
        Self { alpha, beta, min_level: 1, window: 2, bits_retained: 2, respect_block_boundaries: false }
    }
}

/// Part 2 quantization of irreversible coefficients (T.801 A.2.4).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Quantization {
    /// Variable deadzone (Annex C): reconstruction `(|q| + 1/2 - nz)` step
    /// sizes, deadzone `2 (1 - nz)` step sizes; `nz` in [-1, 1).
    Deadzone(f32),
    /// Trellis coded quantization (Annex D).
    Trellis,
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

    /// Overlapping tiles (TSSO, Annex I.4): every tile is one sample wider
    /// and higher, overlapping its right (`h_overlap`, Hovlp = 1) or left
    /// neighbour, and its bottom (`v_overlap`) or top one; a shared sample
    /// is taken from the tile Hovlp / Vovlp selects (I.4.3). Needs
    /// [`crate::Encoder::tile_size`] with sizes that are multiples of
    /// `2^NL` times the sub-sampling (I-50) and an image origin with
    /// `x0 mod (2^NL Rx) = 1 - Hovlp` (I-51, the tile origin is the image
    /// origin), so `h_overlap = false` needs `x0 > 0`.
    pub fn tile_overlap(mut self, h_overlap: bool, v_overlap: bool) -> Self {
        self.tsso = Some((h_overlap, v_overlap));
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

    /// DC offsets (DCO marker, A.3.1 and Annex B), one per component:
    /// subtracted before coding in place of the Part 1 DC level shift and
    /// added back by the decoder.
    pub fn dc_offsets(mut self, offsets: &[i16]) -> Self {
        self.dco = Some(offsets.to_vec());
        self
    }

    /// Non-linear point transform of the decoded samples (NLT marker).
    pub fn nonlinearity(mut self, nlt: Nonlinearity) -> Self {
        self.nlt = Some(nlt);
        self
    }

    /// Non-linear point transform of one (reconstructed) component (NLT
    /// marker with Cnlt = `component`), taking precedence over
    /// [`Part2::nonlinearity`] for it.
    pub fn component_nonlinearity(mut self, component: u16, nlt: Nonlinearity) -> Self {
        self.nlt_comp.retain(|(c, _)| *c != component);
        self.nlt_comp.push((component, nlt));
        self
    }

    /// Visual masking (VMS marker, A.3.2 and Annex E) of every component:
    /// irreversible coefficients are coded as `sign(x) g (|x| / g)^alpha`
    /// divided by a mask grown from the neighbouring, already coded
    /// coefficients (E.2); the decoder undoes it (E.3).
    pub fn visual_masking(mut self, vms: VisualMasking) -> Self {
        self.vms = Some(vms);
        self
    }

    fn set_qp(&mut self, component: Option<u16>, resolution: u8, precinct: u16, scale: f32) {
        // Match the decoder's replacement rule for repeated QPD / QPC markers.
        self.qp.retain(|&(c, r, p, _)| (c, r, p) != (component, resolution, precinct));
        self.qp.push((component, resolution, precinct, scale));
    }

    /// Precinct-dependent quantization (QPD marker, A.3.11): the sub-bands
    /// of `resolution` within precinct `precinct` use the default step
    /// sizes times `scale` (all components; irreversible kernels).
    /// Repeating the same resolution and precinct replaces the previous scale.
    pub fn precinct_quantization(mut self, resolution: u8, precinct: u16, scale: f32) -> Self {
        self.set_qp(None, resolution, precinct, scale);
        self
    }

    /// As [`Part2::precinct_quantization`] for one component (QPC marker,
    /// A.3.12), taking precedence over a QPD entry.
    pub fn component_precinct_quantization(mut self, component: u16, resolution: u8, precinct: u16, scale: f32) -> Self {
        self.set_qp(Some(component), resolution, precinct, scale);
        self
    }

    /// Multiple component transform (MCT / MCC / MCO / CBD markers).
    /// Replaces the RGB transform configured by [`crate::Encoder::mct`].
    pub fn component_transform(mut self, transform: ComponentTransform) -> Self {
        self.mct = Some(transform);
        self
    }

    /// Deadzone or trellis coded quantization (irreversible kernels; not
    /// with [`crate::Encoder::high_throughput`]).
    pub fn quantization(mut self, q: Quantization) -> Self {
        self.quant = Some(q);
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
                if s.epsilon > 48 || s.beta.unsigned_abs() > 32767 {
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
        if let Some(k) = self.opts.mct.as_ref().and_then(mct_atk) {
            r |= 0x0040;
            if ws_form(&k).is_some() {
                r |= 0x0080;
            }
        }
        if self.opts.sso.is_some() || self.opts.tsso.is_some() {
            r |= 0x0010;
        }
        if !self.opts.rois.is_empty() {
            r |= 0x0400;
        }
        if self.opts.dco.is_some() {
            r |= 0x0001;
        }
        match self.opts.quant {
            Some(Quantization::Deadzone(_)) => r |= 0x0002,
            Some(Quantization::Trellis) => r |= 0x0004,
            None => {}
        }
        if self.opts.mct.is_some() {
            r |= 0x0100;
        }
        if self.opts.nlt.is_some() || !self.opts.nlt_comp.is_empty() {
            r |= 0x0200;
        }
        if self.opts.vms.is_some() {
            r |= 0x0008;
        }
        if !self.opts.qp.is_empty() {
            r |= 0x0800;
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
    if let Some(d) = &opts.dco {
        if d.len() != numcomps {
            return Err(format!("dc_offsets: {} offsets for {numcomps} components", d.len()));
        }
        if opts.mct.is_some() {
            return Err("dc_offsets: not with a component transform (Annex B)".into());
        }
    }
    let quant_ext = match opts.quant {
        Some(Quantization::Deadzone(nz)) => {
            if !(-1.0..1.0).contains(&nz) {
                return Err("deadzone: nz must be in [-1, 1)".into());
            }
            // As coded (16-bit, Table A.13).
            Some(crate::part2::QuantExt { tcq: false, nz: vec![f32::from(nz_code(nz)) / 32768.0] })
        }
        Some(Quantization::Trellis) => Some(crate::part2::QuantExt { tcq: true, nz: Vec::new() }),
        None => None,
    };
    let vms = match &opts.vms {
        Some(v) => {
            let ok = v.alpha > 0.0
                && v.alpha < 2.0
                && (0.0..2.0).contains(&v.beta)
                && v.min_level <= 32
                && v.window <= 8
                && vms_code(v.alpha) != 0;
            if !ok {
                return Err("visual_masking: 0 < alpha < 2, 0 <= beta < 2, min_level <= 32, window <= 8".into());
            }
            if opts.quant.is_some() {
                return Err("visual_masking: not with deadzone / trellis quantization".into());
            }
            Some(crate::part2::Vms {
                comp: 65535,
                minlevel: v.min_level,
                respect_block_boundaries: v.respect_block_boundaries,
                win_width: v.window,
                bits_retained: v.bits_retained,
                alpha: f64::from(vms_code(v.alpha)) / 128.0,
                beta: f64::from(vms_code(v.beta)) / 128.0,
                tag: 0,
            })
        }
        None => None,
    };
    if !opts.qp.is_empty() && opts.quant.is_some() {
        return Err("precinct_quantization: not with deadzone / trellis quantization".into());
    }
    if opts.qp.iter().any(|q| q.0.is_some_and(|c| usize::from(c) >= numcomps)) {
        return Err("precinct_quantization: no such component".into());
    }
    for tcp in cp.tcps_storage.iter_mut() {
        if opts.mct.is_some() {
            // The Part 2 transform replaces RCT / ICT.
            tcp.mct = 0;
        }
        if let Some(v) = &vms {
            tcp.p2c.get_or_insert_with(Default::default).vms = vec![*v];
        }
        if !opts.qp.is_empty() {
            tcp.p2.qp_eff = vec![Vec::new(); numcomps];
        }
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
            if let Some(q) = &quant_ext {
                if tccp.qmfbid == 1 {
                    return Err("quantization: deadzone / trellis need an irreversible kernel".into());
                }
                if tccp.cblksty & 0x40 != 0 {
                    return Err("quantization: not with HTJ2K code-blocks".into());
                }
                tccp.p2q = Some(Box::new(q.clone()));
            }
            if let Some(d) = &opts.dco {
                tccp.m_dc_level_shift = i32::from(d[compno]);
            }
            if (vms.is_some() || !opts.qp.is_empty()) && tccp.qmfbid == 1 {
                return Err("visual_masking / precinct_quantization need an irreversible kernel".into());
            }
            if !opts.qp.is_empty() {
                // QPC entries first: they take precedence (A.3.12).
                let mut list = Vec::new();
                for &(comp, r, prec_idx, scale) in opts.qp.iter().filter(|q| q.0.is_some()).chain(opts.qp.iter().filter(|q| q.0.is_none())) {
                    if comp.is_some_and(|c| usize::from(c) != compno) {
                        continue;
                    }
                    if u32::from(r) >= tccp.numresolutions {
                        return Err("precinct_quantization: no such resolution".into());
                    }
                    if !(scale.is_finite() && scale > 0.0) {
                        return Err("precinct_quantization: scale must be positive".into());
                    }
                    list.push(qp_entry(tccp, prec, comp, r, prec_idx, scale)?);
                }
                tcp.p2.qp_eff[compno] = list;
            }
        }
    }
    if let Some((h, v)) = opts.tsso {
        // I-50 / I-51 use the LCM of the sub-sampling factors. Once
        // it exceeds the tile size no larger common multiple can fit.
        let alignment = |multiple: u64, factor: u64, size: u32| {
            let (mut x, mut y) = (multiple, factor);
            while y != 0 {
                (x, y) = (y, x % y);
            }
            let multiple = multiple / x * factor;
            (multiple <= u64::from(size)).then_some(multiple)
        };
        let comps = &image.comps_storage[..numcomps.min(image.comps_storage.len())];
        let nl = cp
            .tcps_storage
            .iter()
            .flat_map(|t| t.tccps_storage.iter().take(numcomps))
            .map(|t| t.numresolutions.saturating_sub(1))
            .max()
            .unwrap_or(0);
        let scale = 1u64 << nl;
        let mut mx = 1;
        let mut my = 1;
        for c in comps {
            mx = alignment(mx, u64::from(c.dx.max(1)), cp.tdx)
                .ok_or("tile_overlap: horizontal alignment exceeds tile width")?;
            my = alignment(my, u64::from(c.dy.max(1)), cp.tdy)
                .ok_or("tile_overlap: vertical alignment exceeds tile height")?;
        }
        let (mx, my) = (mx * scale, my * scale);
        let ok = u64::from(cp.tdx) % mx == 0
            && u64::from(cp.tdy) % my == 0
            && u64::from(cp.tx0) % mx == u64::from(!h)
            && u64::from(cp.ty0) % my == u64::from(!v);
        if !ok {
            return Err(format!(
                "tile_overlap: tile sizes must be multiples of {mx} x {my} and the origin {} mod {mx} = {}, {} mod {my} = {} (T.801 I-50 / I-51)",
                cp.tx0,
                u8::from(!h),
                cp.ty0,
                u8::from(!v)
            ));
        }
        cp.p2.tsso = Some((u8::from(h), u8::from(v)));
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
/// `sso`: write the SSO field (Rsiz SSO capability) with the TSSO bits
/// given (Table A.11: bit 14 TSSO, 13 Vovlp, 12 Hovlp).
fn spcod(tccp: &opj_tccp, levels: u8, sso: Option<u32>) -> Vec<u8> {
    let mut v = vec![
        levels,
        (tccp.cblkw - 2) as u8,
        (tccp.cblkh - 2) as u8,
        tccp.cblksty as u8,
        if tccp.p2.atk_index != 0 { tccp.p2.atk_index } else { tccp.qmfbid as u8 },
    ];
    if let Some(tsso) = sso {
        let s = tccp.p2.sso.unwrap_or_default();
        let field = if tccp.p2.sso.is_some() { 0x8000u32 } else { 0 } | tsso | (u32::from(s.yc) << 4) | u32::from(s.xc);
        put16(&mut v, field);
    }
    if tccp.csty & 1 != 0 {
        for r in 0..tccp.numresolutions as usize {
            v.push((tccp.prcw_storage[r] | (tccp.prch_storage[r] << 4)) as u8);
        }
    }
    v
}

/// A QPD / QPC entry (expounded style) for resolution `r`, precinct
/// `prec` of a tile-component: its sub-bands' step sizes times `scale`.
fn qp_entry(tccp: &opj_tccp, cprec: u32, comp: Option<u16>, r: u8, prec: u16, scale: f32) -> Result<p2wave::Qp, String> {
    let paths = band_paths(tccp);
    let nres = tccp.numresolutions;
    let base: usize = if r == 0 {
        0
    } else {
        1 + (1..u32::from(r)).map(|rr| p2wave::level_band_count(&tccp.p2, nres - rr)).sum::<usize>()
    };
    let count = if r == 0 { 1 } else { p2wave::level_band_count(&tccp.p2, nres - u32::from(r)) };
    let mut steps = Vec::with_capacity(count);
    for b in base..base + count {
        let st = tccp.stepsizes_storage.get(b).ok_or("precinct_quantization: band index")?;
        let gain = paths.get(b).map_or(0, |p| p.0) as i32;
        let rb = cprec as i32 + gain;
        let delta = (1.0 + f64::from(st.mant) / 2048.0) * 2f64.powi(rb - st.expn) * f64::from(scale);
        let s = ((delta * 8192.0).floor() as i64).clamp(1, i32::MAX as i64) as i32;
        let mut ns = opj_stepsize::default();
        super::dwt::opj_dwt_encode_stepsize(s, rb, &mut ns);
        if !(0..=31).contains(&ns.expn) {
            return Err("precinct_quantization: step size out of range".into());
        }
        steps.push((ns.expn, ns.mant));
    }
    Ok(p2wave::Qp { comp, lev: r, prec, qntsty: 2, numgbits: tccp.numgbits as u8, steps })
}

/// TSSO bits of the SSO field (Table A.11).
fn tsso_bits(cp: &opj_cp) -> u32 {
    cp.p2.tsso.map_or(0, |(h, v)| 0x4000 | (u32::from(v) << 13) | (u32::from(h) << 12))
}

// Table A.22 encodes each exponent in one byte. Use the same rounded
// value for coefficient processing and marker emission, even near 2.0.
fn vms_code(value: f64) -> u8 {
    (value * 128.0).round() as u8
}

/// The 16-bit deadzone adjustment (Table A.13: nz times 2^15).
fn nz_code(nz: f32) -> i16 {
    (f64::from(nz) * 32768.0).round().clamp(-32768.0, 32767.0) as i16
}

/// SQcd / SQcc (Table A.12) of a tile-component; Part 2 deadzone (styles
/// 3 / 4, Tables A.13 / A.14) and TCQ (9 / 10) styles from `tccp.p2q`.
fn sqcd(tccp: &opj_tccp) -> Vec<u8> {
    let derived = tccp.qntsty == 1;
    let (style, nz) = match tccp.p2q.as_deref() {
        Some(q) if q.tcq => (if derived { 9 } else { 10 }, None),
        Some(q) => (if derived { 3 } else { 4 }, Some(nz_code(q.nz_for(0)))),
        None => (tccp.qntsty, None),
    };
    let mut v = vec![(style | (tccp.numgbits << 5)) as u8];
    if let Some(nz) = nz {
        v.extend_from_slice(&nz.to_be_bytes());
    }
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
    let sso = (cp.rsiz & 0x0010 != 0).then_some(tsso_bits(cp));
    let mut out = Vec::new();
    if let Some(k) = &st.kernel {
        segment(&mut out, 0xFF79, &atk_body(k))?;
    }
    if let Some(k) = st.opts.mct.as_ref().and_then(mct_atk) {
        segment(&mut out, 0xFF79, &atk_body(&k))?;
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
    // Array-based multiple component transform (Table A.17 of T.801).
    cod.push(if st.opts.mct.is_some() { 2 } else { tcp.mct as u8 });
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
    component_markers(&st.opts, numcomps, &mut out)?;
    qp_markers(tcp, numcomps, &mut out)?;
    Ok(out)
}

/// QPD (A.3.11) and QPC (A.3.12) marker segments, expounded style. A
/// QPD entry whose step sizes differ between components is written as
/// one QPC per component.
fn qp_markers(tcp: &opj_tcp, numcomps: usize, out: &mut Vec<u8>) -> Result<(), String> {
    let body = |q: &p2wave::Qp, comp: Option<usize>| -> Vec<u8> {
        let mut b = Vec::new();
        if let Some(c) = comp {
            comp_index(&mut b, c, numcomps);
        }
        let wide = q.prec > 255;
        b.push(q.lev | if wide { 0x80 } else { 0 });
        if wide {
            put16(&mut b, u32::from(q.prec));
        } else {
            b.push(q.prec as u8);
        }
        b.push(2 | (q.numgbits << 5));
        for &(e, m) in &q.steps {
            put16(&mut b, ((e as u32) << 11) | m as u32);
        }
        b
    };
    let Some(first) = tcp.p2.qp_eff.first() else {
        return Ok(());
    };
    for q in first.iter().filter(|q| q.comp.is_none()) {
        let per: Vec<Option<&p2wave::Qp>> = (0..numcomps)
            .map(|c| tcp.p2.qp_eff.get(c).and_then(|l| l.iter().find(|e| e.comp.is_none() && e.lev == q.lev && e.prec == q.prec)))
            .collect();
        if per.iter().all(|e| e.is_some_and(|e| e.steps == q.steps && e.numgbits == q.numgbits)) {
            segment(out, 0xFF5A, &body(q, None))?;
        } else {
            for (c, e) in per.iter().enumerate() {
                if let Some(e) = e {
                    segment(out, 0xFF5B, &body(e, Some(c)))?;
                }
            }
        }
    }
    for (c, l) in tcp.p2.qp_eff.iter().enumerate() {
        for q in l.iter().filter(|q| q.comp.is_some()) {
            segment(out, 0xFF5B, &body(q, Some(c)))?;
        }
    }
    Ok(())
}

/// DCO (A.3.1), NLT (A.3.10), CBD (A.3.6), MCT / MCC / MCO (A.3.7 to
/// A.3.9) marker segments of the main header.
fn component_markers(o: &Part2, numcomps: usize, out: &mut Vec<u8>) -> Result<(), String> {
    if let Some(d) = &o.dco {
        // Sdco 1: signed 16-bit offsets (Table A.21).
        let mut b = vec![1u8];
        for v in d {
            b.extend_from_slice(&v.to_be_bytes());
        }
        segment(out, 0xFF70, &b)?;
    }
    if let Some(nl) = &o.nlt {
        // Default (Cnlt 65535): the depth of the components it applies to.
        let &(p, s) = (0..o.recon.len())
            .find(|&c| !o.nlt_comp.iter().any(|(k, _)| usize::from(*k) == c))
            .and_then(|c| o.recon.get(c))
            .or(o.recon.first())
            .ok_or("nonlinearity: no component depth")?;
        segment(out, 0xFF76, &nlt_body(nl, 0xFFFF, bd_byte(p, s))?)?;
    }
    for (c, nl) in &o.nlt_comp {
        let &(p, s) = o.recon.get(usize::from(*c)).ok_or("component_nonlinearity: no such component")?;
        segment(out, 0xFF76, &nlt_body(nl, *c, bd_byte(p, s))?)?;
    }
    if let Some(v) = &o.vms {
        // Table A.22: Cvms 65535 (all), Svms, Wvms, Rvms, Avms, Bvms.
        let b = [
            0xFF,
            0xFF,
            v.min_level | if v.respect_block_boundaries { 0x80 } else { 0 },
            v.window,
            v.bits_retained,
            vms_code(v.alpha),
            vms_code(v.beta),
        ];
        segment(out, 0xFF71, &b)?;
    }
    let Some(t) = &o.mct else {
        return Ok(());
    };
    let n = numcomps;
    let mut cbd = Vec::new();
    put16(&mut cbd, n as u32);
    cbd.extend(o.recon.iter().map(|&(p, s)| bd_byte(p, s)));
    if o.recon.len() != n {
        return Err("component_transform: reconstructed depths missing".into());
    }
    segment(out, 0xFF78, &cbd)?;
    let offsets: Vec<f64> = o.recon.iter().map(|&(p, s)| if s { 0.0 } else { f64::from(1u32 << (p - 1)) }).collect();
    let (xtype, rev, values, etype): (u8, bool, Vec<f64>, u8) = match t {
        ComponentTransform::Decorrelation(f) => (1, false, invert(f, n)?, 3),
        ComponentTransform::Dependency(w) => (0, false, w.clone(), 3),
        ComponentTransform::ReversibleDependency(w) => (0, true, w.iter().map(|&v| f64::from(v)).collect(), 1),
        ComponentTransform::ReversibleDecorrelation(w) => (1, true, w.iter().map(|&v| f64::from(v)).collect(), 1),
        ComponentTransform::Wavelet { kernel, .. } => (3, kernel_of(kernel).reversible, Vec::new(), 1),
    };
    let array = |atype: u8, etype: u8, vals: &[f64]| -> Vec<u8> {
        let mut b = vec![0, 0];
        put16(&mut b, 1 | (u32::from(atype) << 8) | (u32::from(etype) << 10));
        b.extend_from_slice(&[0, 0]);
        for &v in vals {
            match etype {
                1 => b.extend_from_slice(&(v as i32).to_be_bytes()),
                _ => b.extend_from_slice(&v.to_be_bytes()),
            }
        }
        b
    };
    let has_t = !values.is_empty();
    if has_t {
        segment(out, 0xFF74, &array(xtype, etype, &values)).map_err(|_| "component_transform: too many components for one MCT marker".to_string())?;
    }
    segment(out, 0xFF74, &array(2, if rev { 1 } else { 3 }, &offsets))?;
    let mut b = vec![0, 0, 1, 0, 0, 0, 1, xtype];
    let wide = n > 256;
    for _ in 0..2 {
        put16(&mut b, n as u32 | if wide { 0x8000 } else { 0 });
        for c in 0..n {
            if wide {
                put16(&mut b, c as u32);
            } else {
                b.push(c as u8);
            }
        }
    }
    if let ComponentTransform::Wavelet { kernel, levels, offset } = t {
        // Table A.39: kernel (0: 9-7, 1: 5-3, else ATK index), offsets
        // array, levels; then Omcc.
        let k = match kernel {
            WaveletKernel::Irreversible9x7 => 0,
            WaveletKernel::Reversible5x3 => 1,
            _ => u32::from(MCT_ATK_INDEX),
        };
        let tmcc = k | (1 << 8) | (u32::from(*levels) << 16);
        b.extend_from_slice(&tmcc.to_be_bytes()[1..]);
        b.extend_from_slice(&offset.to_be_bytes());
    } else {
        let tmcc = u32::from(has_t) | (1 << 8) | (u32::from(rev) << 16);
        b.extend_from_slice(&tmcc.to_be_bytes()[1..]);
    }
    segment(out, 0xFF75, &b)?;
    segment(out, 0xFF77, &[1, 1])?;
    Ok(())
}

/// BDcbd / BDnlt byte (Tables A.31 and A.43).
fn bd_byte(prec: u32, signed: bool) -> u8 {
    (prec.saturating_sub(1) as u8 & 0x7f) | if signed { 0x80 } else { 0 }
}

/// NLT marker body (Table A.41), Cnlt `comp` (65535: all components).
fn nlt_body(nl: &Nonlinearity, comp: u16, bd: u8) -> Result<Vec<u8>, String> {
    let mut b = comp.to_be_bytes().to_vec();
    b.push(bd);
    match nl {
        Nonlinearity::Gamma { e, s, t, a, b: bb } => {
            b.push(1);
            for &v in &[*e, *s, *t, *a, *bb] {
                if !(0.0..256.0).contains(&v) {
                    return Err("nonlinearity: gamma parameters must be in [0, 256)".into());
                }
                let int = v.floor();
                let frac = ((v - int) * 65535.0).round();
                b.push(int as u8);
                put16(&mut b, frac as u32);
            }
        }
        Nonlinearity::Lookup { dmin, dmax, bits, values } => {
            b.push(2);
            if values.len() < 2 || values.len() > 8192 {
                return Err("nonlinearity: 2 to 8192 table values".into());
            }
            if !(0.0 <= *dmin && dmin < dmax && *dmax <= 1.0) {
                return Err("nonlinearity: 0 <= dmin < dmax <= 1".into());
            }
            if !(1..=32).contains(bits) || values.iter().any(|&v| *bits < 32 && v >> bits != 0) {
                return Err("nonlinearity: table values must fit 1..=32 bits".into());
            }
            if !values.is_sorted() {
                return Err("nonlinearity: table values must be non-decreasing".into());
            }
            put16(&mut b, values.len() as u32 - 1);
            let [lo, hi] = [*dmin, *dmax].map(|d| (d * f64::from(u32::MAX)).round() as u32);
            if lo == hi {
                return Err("nonlinearity: dmin and dmax coincide at marker precision".into());
            }
            b.extend_from_slice(&lo.to_be_bytes());
            b.extend_from_slice(&hi.to_be_bytes());
            b.push(*bits);
            let size = match bits {
                1..=8 => 1,
                9..=16 => 2,
                _ => 4,
            };
            for &v in values {
                b.extend_from_slice(&v.to_be_bytes()[4 - size..]);
            }
        }
    }
    Ok(b)
}

/// Inverse of an n x n row-major matrix (Gauss-Jordan, partial pivoting).
fn invert(m: &[f64], n: usize) -> Result<Vec<f64>, String> {
    if m.len() != n * n || m.iter().any(|v| !v.is_finite()) {
        return Err(format!("component_transform: the matrix needs {n} x {n} finite values"));
    }
    let mut a = m.to_vec();
    let mut inv: Vec<f64> = (0..n * n).map(|k| if k / n == k % n { 1.0 } else { 0.0 }).collect();
    for col in 0..n {
        let piv = (col..n)
            .max_by(|&i, &j| a[i * n + col].abs().total_cmp(&a[j * n + col].abs()))
            .unwrap_or(col);
        if a[piv * n + col].abs() < 1e-12 {
            return Err("component_transform: singular matrix".into());
        }
        for k in 0..n {
            a.swap(col * n + k, piv * n + k);
            inv.swap(col * n + k, piv * n + k);
        }
        let p = a[col * n + col];
        for k in 0..n {
            a[col * n + k] /= p;
            inv[col * n + k] /= p;
        }
        for r in 0..n {
            if r != col {
                let f = a[r * n + col];
                if f != 0.0 {
                    for k in 0..n {
                        a[r * n + k] -= f * a[col * n + k];
                        inv[r * n + k] -= f * inv[col * n + k];
                    }
                }
            }
        }
    }
    Ok(inv)
}

/// The decoder's NLT of a component of depth `prec` / `signed`, as signalled.
fn nlt_of(nl: &Nonlinearity, prec: u32, signed: bool) -> Result<crate::part2::Nlt, String> {
    let body = nlt_body(nl, 0xFFFF, bd_byte(prec, signed))?;
    let mut p2 = crate::part2::Part2Tcp::default();
    crate::part2::parse_nlt(&mut p2, &body, 0, 1).map_err(|e| format!("nonlinearity: {e}"))?;
    let nlt = p2.nlt.pop().ok_or("nonlinearity")?;
    // Check K-2 divisors after rounding to the marker's fixed point format.
    if let crate::part2::NltKind::Gamma { e, s, t, a, .. } = nlt.kind {
        let (lo, hi) = crate::part2::range_of(prec, signed);
        let peak = (-lo).max(hi) / crate::part2::nlt_scale(prec, signed);
        if s == 0.0 || (peak > t && (e == 0.0 || a == 0.0)) {
            return Err("nonlinearity: gamma divisor rounds to zero".into());
        }
    }
    Ok(nlt)
}

/// Component and sample transforms applied to the input image before
/// coding (Annexes J and K, inverse of the decoder's): the inverse NLT,
/// then the forward multiple component transform. Returns the codestream
/// components (None: no such option), and records the reconstructed
/// depths in `opts.recon`.
pub(crate) fn forward_image(opts: &mut Part2, img: &crate::api::Image, jp2: bool) -> crate::Result<Option<crate::api::Image>> {
    let bad = |m: String| crate::Error::InvalidParameter(format!("part2: {m}"));
    opts.recon = img.components.iter().map(|c| (u32::from(c.precision), c.signed)).collect();
    if opts.nlt.is_none() && opts.mct.is_none() && opts.nlt_comp.is_empty() {
        return Ok(None);
    }
    // The original samples have already been validated against their declared
    // precision. Either storage width is fine when those values fit in i32.
    if img.components.iter().any(|c| c.precision > 31) {
        return Err(bad("component and sample transforms of components above 31 bits are not supported".into()));
    }
    let mut out = img.clone();
    let mut planes: Vec<Vec<i32>> = out
        .components
        .iter()
        .map(|c| c.data.iter().map(|v| v as i32).collect())
        .collect();
    if let Some((c, _)) = opts.nlt_comp.iter().find(|(c, _)| usize::from(*c) >= opts.recon.len()) {
        return Err(bad(format!("component_nonlinearity: no component {c}")));
    }
    let default_depths: Vec<(u32, bool)> = (0..opts.recon.len())
        .filter(|&c| !opts.nlt_comp.iter().any(|(k, _)| usize::from(*k) == c))
        .map(|c| opts.recon[c])
        .collect();
    if opts.nlt.is_some() && default_depths.windows(2).any(|w| w[0] != w[1]) {
        return Err(bad("nonlinearity: the components it applies to need the same depth".into()));
    }
    for (ci, plane) in planes.iter_mut().enumerate() {
        let Some(nl) = opts.nlt_comp.iter().find(|(k, _)| usize::from(*k) == ci).map(|(_, n)| n).or(opts.nlt.as_ref())
        else {
            continue;
        };
        let (p, s) = opts.recon[ci];
        if !(1..=16).contains(&p) {
            return Err(bad("nonlinearity: components of at most 16 bits".into()));
        }
        let nlt = nlt_of(nl, p, s).map_err(bad)?;
        let (lo, hi) = crate::part2::range_of(p, s);
        let (lo, hi) = (lo as i64, hi as i64);
        let table: Vec<i32> = (lo..=hi)
            .map(|y| crate::part2::round_clip(crate::part2::nlt_apply(&nlt, y as f64, p, s), lo as f64, hi as f64))
            .collect();
        if table.windows(2).any(|w| w[1] < w[0]) {
            return Err(bad("nonlinearity: the decoder mapping must be non-decreasing".into()));
        }
        {
            for v in plane.iter_mut() {
                let z = *v;
                let i = table.partition_point(|&f| f < z);
                let pick = match (i.checked_sub(1), table.get(i)) {
                    (Some(j), Some(&f)) if (z - table[j]) < (f - z) => j,
                    (Some(j), None) => j,
                    _ => i,
                };
                *v = (lo + pick as i64) as i32;
            }
        }
    }
    if let Some(t) = &opts.mct {
        if jp2 {
            return Err(bad("component_transform: raw codestreams only (Format::J2k)".into()));
        }
        let n = out.components.len();
        let c0 = &out.components[0];
        let geo = (c0.width, c0.height, c0.dx, c0.dy);
        if out.components.iter().any(|c| (c.width, c.height, c.dx, c.dy) != geo) {
            return Err(bad("component_transform: components must share size and sub-sampling".into()));
        }
        let off: Vec<f64> = opts.recon.iter().map(|&(p, s)| if s { 0.0 } else { f64::from(1u32 << (p - 1)) }).collect();
        let len = c0.data.len();
        let src: Vec<Vec<i32>> = planes.clone();
        let tri = n * (n - 1) / 2;
        match t {
            ComponentTransform::Decorrelation(f) => {
                invert(f, n).map_err(bad)?;
                for (i, plane) in planes.iter_mut().enumerate() {
                    let row = &f[i * n..(i + 1) * n];
                    for k in 0..len {
                        let v: f64 = (0..n).map(|j| row[j] * (f64::from(src[j][k]) - off[j])).sum();
                        plane[k] = transformed_sample(v.round_ties_even())?;
                    }
                }
            }
            ComponentTransform::Dependency(w) => {
                if w.len() != tri || w.iter().any(|v| !v.is_finite()) {
                    return Err(bad(format!("component_transform: {tri} finite dependency weights needed")));
                }
                let mut kk = 0;
                for i in 0..n {
                    let row = &w[kk..kk + i];
                    kk += i;
                    for k in 0..len {
                        let pred: f64 = (0..i).map(|j| row[j] * f64::from(src[j][k])).sum();
                        planes[i][k] = transformed_sample((f64::from(src[i][k]) - off[i] - pred).round_ties_even())?;
                    }
                }
            }
            ComponentTransform::ReversibleDependency(w) => {
                let count = (n * (n + 1) / 2).saturating_sub(1);
                if w.len() != count || n < 2 {
                    return Err(bad(format!("component_transform: {count} reversible dependency values needed (2 or more components)")));
                }
                let mut kk = 0;
                for i in 1..n {
                    let row = &w[kk..kk + i];
                    let d = i128::from(w[kk + i]);
                    kk += i + 1;
                    if d <= 0 || !(d as u64).is_power_of_two() {
                        return Err(bad("component_transform: reversible divisors must be powers of 2".into()));
                    }
                    for k in 0..len {
                        // The sum of several 31-bit samples times i32 weights can exceed i64.
                        let s: i128 = (0..i).map(|j| i128::from(row[j]) * i128::from(src[j][k])).sum();
                        let pred = (s + d.div_euclid(2)).div_euclid(d);
                        planes[i][k] = transformed_sample((i128::from(src[i][k]) - off[i] as i128 - pred) as f64)?;
                    }
                }
                for k in 0..len {
                    planes[0][k] = transformed_sample((i128::from(src[0][k]) - off[0] as i128) as f64)?;
                }
            }
            ComponentTransform::ReversibleDecorrelation(w) => {
                let t: Vec<i128> = w.iter().map(|&v| i128::from(v)).collect();
                if !crate::part2::decorr_rev_valid(&t, n) {
                    return Err(bad(format!(
                        "component_transform: {} reversible decorrelation values needed, scale entries powers of 2",
                        (n + 1) * n
                    )));
                }
                let mut p = vec![0i128; n];
                for k in 0..len {
                    for j in 0..n {
                        p[j] = i128::from(src[j][k]) - off[j] as i128;
                    }
                    crate::part2::decorr_rev_forward(&t, &mut p);
                    for j in 0..n {
                        planes[j][k] = transformed_sample(p[j] as f64)?;
                    }
                }
            }
            ComponentTransform::Wavelet { kernel, levels, offset } => {
                if *levels > 32 {
                    return Err(bad("component_transform: at most 32 wavelet levels".into()));
                }
                let a = kernel_of(kernel);
                check_kernel(kernel, &a).map_err(bad)?;
                let (nl, i0) = (u32::from(*levels), i64::from(*offset));
                for k in 0..len {
                    if a.reversible {
                        let x: Vec<i64> = (0..n).map(|j| i64::from(src[j][k]) - off[j] as i64).collect();
                        let c = crate::part2::fdwt_vector(&x, i0, nl, &|v, u0| p2wave::line_lift_rev(&a, v, u0, true));
                        for j in 0..n {
                            planes[j][k] = transformed_sample(c[j] as f64)?;
                        }
                    } else {
                        let x: Vec<f64> = (0..n).map(|j| f64::from(src[j][k]) - off[j]).collect();
                        let c = crate::part2::fdwt_vector(&x, i0, nl, &|v, u0| p2wave::line_lift_irr(&a, v, u0, true));
                        for j in 0..n {
                            planes[j][k] = transformed_sample(c[j].round_ties_even())?;
                        }
                    }
                }
            }
        }
        // Signed codestream components of the smallest depth that holds
        // them (no DC level shift is applied to them).
        for (c, plane) in out.components.iter_mut().zip(&planes) {
            let (mn, mx) = plane.iter().fold((0i64, 0i64), |(a, b), &v| (a.min(i64::from(v)), b.max(i64::from(v))));
            let mut p = 2u32;
            while p < 31 && (mn < -(1i64 << (p - 1)) || mx > (1i64 << (p - 1)) - 1) {
                p += 1;
            }
            c.precision = p as u8;
            c.signed = true;
        }
    }
    for (c, plane) in out.components.iter_mut().zip(planes) {
        c.data = crate::api::Samples::I32(plane);
    }
    Ok(Some(out))
}

fn transformed_sample(v: f64) -> crate::Result<i32> {
    const LIMIT: f64 = (1u32 << 30) as f64;
    if !(-LIMIT..LIMIT).contains(&v) {
        return Err(crate::Error::InvalidParameter(
            "part2: component_transform: transformed samples exceed 31 bits".into(),
        ));
    }
    Ok(v as i32)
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
    let sso = (cp.rsiz & 0x0010 != 0).then_some(tsso_bits(cp));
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
