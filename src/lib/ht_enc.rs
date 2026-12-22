//! High-throughput (HTJ2K) block encoder: ITU-T T.814 | ISO/IEC 15444-15.
//!
//! OpenJPEG 2.5 has no HT block encoder (its code-block style 0x40 merely
//! flags Part 1 MQ data as HT). This module produces HT cleanup segments
//! (clause 7.1, encoder procedures of informative Annex F) and HT refinement
//! segments (SigProp + MagRef, clauses 7.4 / 7.5 run in reverse with the
//! packers of F.4).
//!
//! Samples are passed in raster order as `u32` values holding the quantized
//! magnitude in bits 0..=30 and the sign in bit 31. A cleanup pass at
//! bit-plane `p` codes `mu_n = magnitude >> p` (F.2); the refinement passes of
//! the same HT set code bit-plane `p - 1`.

use super::ht_dec::{VLC_TBL0, VLC_TBL1};

/// Sign bit of an input sample.
pub(crate) const HT_SIGN: u32 = 0x8000_0000;

/// Largest suffix length Scup (clause 7.1.1: `2 <= Scup <= min(Lcup, 4079)`).
const MAX_SCUP: usize = 4079;
/// Lcup < 65535 (clause 7.1.1).
const MAX_LCUP: usize = 65534;
/// Lref < 2047 (clause 7.1.1).
const MAX_LREF: usize = 2046;

/// Why an HT segment could not be produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HtEncodeError {
    /// A segment exceeds a length limit of clause 7.1.1 (cannot happen for
    /// code-blocks of at most 4096 samples with magnitudes below 2^31).
    SegmentTooLong,
}

/// Builds a CxtVLC encoding table (F.3) from a decoder table of `ht_dec`.
///
/// Decoder entries are indexed by `context << 7 | next 7 VLC bits` and hold
/// the codeword length (bits 0-2), u_off (bit 3), rho (bits 4-7), the EMB
/// known-1 pattern (bits 8-11) and the EMB known-bit pattern (bits 12-15)
/// (Annex C tables). Encoder entries are indexed by
/// `n_q = eps + 16 * rho + 256 * c_q` and hold `cwd << 8 | len << 4 | e_k`.
/// Among matching codewords the one with the most known EMB bits is chosen
/// (F.3 NOTE 1), then the shortest.
const fn build_enc_table(dec: &[u16; 1024]) -> [u16; 2048] {
    let mut out = [0u16; 2048];
    let mut score = [0u8; 2048];
    let mut c = 0usize;
    while c < 8 {
        let mut idx = 0usize;
        while idx < 128 {
            let e = dec[c * 128 + idx];
            let len = (e & 7) as usize;
            // Visit each codeword once (the decoder table repeats it for
            // every value of the bits that follow it).
            if len != 0 && (idx >> len) == 0 {
                let uoff = (e >> 3) & 1;
                let rho = ((e >> 4) & 0xF) as usize;
                let e1 = (e >> 8) & 0xF;
                let ek = (e >> 12) & 0xF;
                let s = (ek.count_ones() as u8) * 8 + (8 - len as u8);
                let mut eps = 0usize;
                while eps < 16 {
                    let valid = (eps & !rho) == 0
                        && if uoff == 0 {
                            eps == 0
                        } else {
                            eps != 0 && ((eps as u16) & ek) == e1
                        };
                    let i = (c << 8) | (rho << 4) | eps;
                    if valid && s > score[i] {
                        score[i] = s;
                        out[i] = ((idx as u16) << 8) | ((len as u16) << 4) | ek;
                    }
                    eps += 1;
                }
            }
            idx += 1;
        }
        c += 1;
    }
    out
}

/// CxtVLC encoding table for the first row of quads (CxtVLC_table_0).
static ENC_TBL0: [u16; 2048] = build_enc_table(&VLC_TBL0);
/// CxtVLC encoding table for the other rows of quads (CxtVLC_table_1).
static ENC_TBL1: [u16; 2048] = build_enc_table(&VLC_TBL1);

/// MEL exponent table MEL_E (Table 2).
const MEL_E: [u32; 13] = [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 5];

/// MEL encoder and bit packer (F.3 `encodeMEL`, F.4 `emitMELBit`).
struct Mel {
    buf: Vec<u8>,
    rem: u32,
    tmp: u32,
    k: usize,
    run: u32,
    t: u32,
}

impl Mel {
    fn new() -> Self {
        Mel {
            buf: Vec::new(),
            rem: 8,
            tmp: 0,
            k: 0,
            run: 0,
            t: 1 << MEL_E[0],
        }
    }

    fn emit_bit(&mut self, bit: u32) {
        self.tmp = (self.tmp << 1) | bit;
        self.rem -= 1;
        if self.rem == 0 {
            self.buf.push(self.tmp as u8);
            self.rem = if self.tmp == 0xFF { 7 } else { 8 };
            self.tmp = 0;
        }
    }

    fn encode(&mut self, sym: bool) {
        if !sym {
            self.run += 1;
            if self.run >= self.t {
                self.emit_bit(1);
                self.run = 0;
                self.k = (self.k + 1).min(12);
                self.t = 1 << MEL_E[self.k];
            }
        } else {
            self.emit_bit(0);
            let mut e = MEL_E[self.k];
            while e > 0 {
                e -= 1;
                self.emit_bit((self.run >> e) & 1);
            }
            self.run = 0;
            self.k = self.k.saturating_sub(1);
            self.t = 1 << MEL_E[self.k];
        }
    }

    /// `termMEL` (F.3).
    fn terminate(&mut self) {
        if self.run > 0 {
            self.emit_bit(1);
        }
    }
}

/// VLC bit packer (F.4 `initVLCPacker` / `emitVLCBits`); bytes are written
/// forwards and reversed when the cleanup segment is assembled.
struct Vlc {
    buf: Vec<u8>,
    bits: u32,
    tmp: u32,
    last: u32,
}

impl Vlc {
    fn new() -> Self {
        Vlc {
            buf: vec![0xFF],
            bits: 4,
            tmp: 0xF,
            last: 0xFF,
        }
    }

    fn emit(&mut self, mut cwd: u32, mut len: u32) {
        while len > 0 {
            self.tmp |= (cwd & 1) << self.bits;
            cwd >>= 1;
            len -= 1;
            self.bits += 1;
            if self.last > 0x8F && self.tmp == 0x7F {
                self.bits += 1;
            }
            if self.bits == 8 {
                self.buf.push(self.tmp as u8);
                self.last = self.tmp;
                self.tmp = 0;
                self.bits = 0;
            }
        }
    }
}

/// Forward bit packer with stuffing after 0xFF, used for the MagSgn and the
/// SigProp byte-streams (F.4 `emitMagSgnBits` / `emitSPBit`).
struct Fwd {
    buf: Vec<u8>,
    bits: u32,
    max: u32,
    tmp: u32,
}

impl Fwd {
    fn new() -> Self {
        Fwd {
            buf: Vec::new(),
            bits: 0,
            max: 8,
            tmp: 0,
        }
    }

    fn emit(&mut self, mut val: u64, mut len: u32) {
        while len > 0 {
            self.tmp |= ((val & 1) as u32) << self.bits;
            val >>= 1;
            len -= 1;
            self.bits += 1;
            if self.bits == self.max {
                self.buf.push(self.tmp as u8);
                self.max = if self.tmp == 0xFF { 7 } else { 8 };
                self.tmp = 0;
                self.bits = 0;
            }
        }
    }

    /// `termMSPacker` (F.4).
    fn terminate_ms(&mut self) {
        if self.bits > 0 {
            while self.bits < self.max {
                self.tmp |= 1 << self.bits;
                self.bits += 1;
            }
            if self.tmp != 0xFF {
                self.buf.push(self.tmp as u8);
            }
        } else if self.max == 7 {
            // Discard a trailing 0xFF (the decoder synthesizes it).
            self.buf.pop();
        }
    }
}

/// Backward bit packer for the MagRef byte-stream (F.4 `emitMRBit`).
struct Rev {
    buf: Vec<u8>,
    bits: u32,
    tmp: u32,
    last: u32,
}

impl Rev {
    fn new() -> Self {
        Rev {
            buf: Vec::new(),
            bits: 0,
            tmp: 0,
            last: 0xFF,
        }
    }

    fn emit(&mut self, bit: u32) {
        self.tmp |= bit << self.bits;
        self.bits += 1;
        if self.last > 0x8F && self.tmp == 0x7F {
            self.bits += 1;
        }
        if self.bits == 8 {
            self.buf.push(self.tmp as u8);
            self.last = self.tmp;
            self.tmp = 0;
            self.bits = 0;
        }
    }
}

/// U-VLC code of Table 3 for `u >= 1`: (prefix, prefix length, suffix,
/// suffix length, extension, extension length), each little-endian.
fn uvlc(u: u32) -> (u32, u32, u32, u32, u32, u32) {
    match u {
        0 => (0, 0, 0, 0, 0, 0),
        1 => (1, 1, 0, 0, 0, 0),
        2 => (2, 2, 0, 0, 0, 0),
        3 | 4 => (4, 3, u - 3, 1, 0, 0),
        5..=32 => (0, 3, u - 5, 5, 0, 0),
        _ => (0, 3, 28 + (u - 33) % 4, 5, (u - 33) / 4, 4),
    }
}

/// Magnitude exponent E_n (clause 7.3.2): smallest E with 2*mu - 1 < 2^E.
#[inline]
fn exponent(mu: u32) -> u32 {
    if mu == 0 {
        0
    } else {
        64 - (2 * u64::from(mu) - 1).leading_zeros()
    }
}

/// One quad of the cleanup pass: samples j = 0 (top-left), 1 (bottom-left),
/// 2 (top-right), 3 (bottom-right) (clause 7.2).
#[derive(Clone, Copy, Default)]
struct Quad {
    rho: u32,
    e: [u32; 4],
    /// MagSgn values v_n = 2 (mu_n - 1) + s_n.
    v: [u64; 4],
    emax: u32,
}

/// Encodes the HT cleanup pass at bit-plane `p` of a `w` x `h` code-block
/// and appends the HT cleanup segment to `out`; returns its length Lcup.
pub(crate) fn encode_cleanup(
    samples: &[u32],
    w: usize,
    h: usize,
    p: u32,
    out: &mut Vec<u8>,
) -> Result<usize, HtEncodeError> {
    debug_assert!(samples.len() >= w * h && p < 31);
    let qw = w.div_ceil(2);
    let qh = h.div_ceil(2);
    let mut mel = Mel::new();
    let mut vlc = Vlc::new();
    let mut ms = Fwd::new();
    // Exponents of the bottom sample row of the previous / current quad row,
    // padded by two zero columns (context and predictor neighbours).
    let mut e_prev = vec![0u32; 2 * qw + 2];
    let mut e_cur = vec![0u32; 2 * qw + 2];

    let load = |qx: usize, qy: usize| -> Quad {
        let mut q = Quad::default();
        for j in 0..4 {
            let x = 2 * qx + (j >> 1);
            let y = 2 * qy + (j & 1);
            if x >= w || y >= h {
                continue;
            }
            let s = samples[y * w + x];
            let mu = (s & !HT_SIGN) >> p;
            if mu != 0 {
                q.rho |= 1 << j;
                q.e[j] = exponent(mu);
                q.emax = q.emax.max(q.e[j]);
                q.v[j] = 2 * (u64::from(mu) - 1) + u64::from(s >> 31);
            }
        }
        q
    };

    for qy in 0..qh {
        let first_row = qy == 0;
        let tbl: &[u16; 2048] = if first_row { &ENC_TBL0 } else { &ENC_TBL1 };
        let mut left_rho = 0u32;
        let mut qx = 0;
        while qx < qw {
            let mut quads = [Quad::default(); 2];
            let mut u = [0u32; 2];
            let nq = if qx + 1 < qw { 2 } else { 1 };
            for (i, quad) in quads.iter_mut().enumerate().take(nq) {
                let x = qx + i;
                let q = load(x, qy);
                *quad = q;
                // Context c_q (formulas (1) and (2)).
                let c = if first_row {
                    let l = left_rho;
                    ((l & 1) | ((l >> 1) & 1)) | (((l >> 2) & 1) << 1) | (((l >> 3) & 1) << 2)
                } else {
                    let sx = 2 * x;
                    let sig = |e: u32| u32::from(e != 0);
                    let nw = if x > 0 { sig(e_prev[sx - 1]) } else { 0 };
                    let n = sig(e_prev[sx]);
                    let ne = sig(e_prev[sx + 1]);
                    let nf = if x + 1 < qw { sig(e_prev[sx + 2]) } else { 0 };
                    let wsw = ((left_rho >> 2) | (left_rho >> 3)) & 1;
                    (nw | n) | (wsw << 1) | ((ne | nf) << 2)
                };
                // Exponent predictor kappa_q (formula (5)) and bound U_q (F.2).
                let kappa = if first_row || (q.rho & (q.rho.wrapping_sub(1))) == 0 {
                    1
                } else {
                    let sx = 2 * x;
                    let nw = if x > 0 { e_prev[sx - 1] } else { 0 };
                    let nf = if x + 1 < qw { e_prev[sx + 2] } else { 0 };
                    let m = nw.max(e_prev[sx]).max(e_prev[sx + 1]).max(nf);
                    m.saturating_sub(1).max(1)
                };
                let big_u = q.emax.max(kappa);
                u[i] = if q.rho != 0 { big_u - kappa } else { 0 };
                let mut eps = 0u32;
                if u[i] > 0 {
                    for j in 0..4 {
                        if q.e[j] == q.emax {
                            eps |= 1 << j;
                        }
                    }
                }
                if c == 0 {
                    mel.encode(q.rho != 0);
                }
                let mut ek = 0;
                if q.rho != 0 || c != 0 {
                    let t = u32::from(tbl[((c << 8) | (q.rho << 4) | eps) as usize]);
                    debug_assert!((t >> 4) & 7 != 0, "missing CxtVLC codeword");
                    vlc.emit(t >> 8, (t >> 4) & 7);
                    ek = t & 0xF;
                }
                // MagSgn bits: m_n = sigma_n * U_q - k_n (F.3).
                for j in 0..4 {
                    if q.rho & (1 << j) != 0 {
                        let m = big_u - ((ek >> j) & 1);
                        ms.emit(q.v[j], m);
                    }
                }
                e_cur[2 * x] = q.e[1];
                e_cur[2 * x + 1] = q.e[3];
                left_rho = q.rho;
            }
            // U-VLC codes for the quad-pair (clause 7.3.6, F.3), interleaved
            // as prefixes, suffixes, extensions (clause 7.3.4).
            let mut codes = [uvlc(u[0]), uvlc(u[1])];
            if first_row && nq == 2 && u[0] > 0 && u[1] > 0 {
                let sym = u[0].min(u[1]) > 2;
                mel.encode(sym);
                if sym {
                    codes = [uvlc(u[0] - 2), uvlc(u[1] - 2)];
                } else if u[0] > 2 {
                    codes[1] = (u[1] - 1, 1, 0, 0, 0, 0);
                }
            }
            for c in &codes[..nq] {
                vlc.emit(c.0, c.1);
            }
            for c in &codes[..nq] {
                vlc.emit(c.2, c.3);
            }
            for c in &codes[..nq] {
                vlc.emit(c.4, c.5);
            }
            qx += 2;
        }
        core::mem::swap(&mut e_prev, &mut e_cur);
        e_cur.iter_mut().for_each(|e| *e = 0);
    }

    // Termination (F.4 termMELandVLCPackers, termMSPacker).
    mel.terminate();
    let mel_tmp = (mel.tmp << mel.rem) & 0xFF;
    let mel_mask = (0xFFu32 << mel.rem) & 0xFF;
    let vlc_mask = 0xFFu32 >> (8 - vlc.bits);
    if (mel_mask | vlc_mask) != 0 {
        let fuse = mel_tmp | vlc.tmp;
        // Like OpenJPH, do not fuse into the byte holding the first VLC bits
        // (the one whose low nibble carries Scup), which costs at most a byte.
        if (((fuse ^ mel_tmp) & mel_mask) | ((fuse ^ vlc.tmp) & vlc_mask)) == 0
            && fuse != 0xFF
            && vlc.buf.len() > 1
        {
            mel.buf.push(fuse as u8);
        } else {
            mel.buf.push(mel_tmp as u8);
            vlc.buf.push(vlc.tmp as u8);
        }
    }
    ms.terminate_ms();

    let scup = mel.buf.len() + vlc.buf.len();
    let lcup = ms.buf.len() + scup;
    if !(2..=MAX_SCUP).contains(&scup) || lcup > MAX_LCUP {
        return Err(HtEncodeError::SegmentTooLong);
    }
    let start = out.len();
    out.extend_from_slice(&ms.buf);
    out.extend_from_slice(&mel.buf);
    out.extend(vlc.buf.iter().rev());
    let end = out.len();
    out[end - 1] = (scup >> 4) as u8;
    out[end - 2] = (out[end - 2] & 0xF0) | (scup & 0xF) as u8;
    debug_assert_eq!(end - start, lcup);
    Ok(lcup)
}

/// Encodes the HT SigProp and MagRef passes that refine bit-plane `p - 1`
/// after an HT cleanup pass at bit-plane `p >= 1` (clauses 7.4 and 7.5),
/// appending the HT refinement segment to `out`; returns its length Lref.
/// `new_sig[n]` (raster order) is set for the samples that become
/// significant in the SigProp pass.
pub(crate) fn encode_refinement(
    samples: &[u32],
    w: usize,
    h: usize,
    p: u32,
    vsc: bool,
    new_sig: &mut [bool],
    out: &mut Vec<u8>,
) -> Result<usize, HtEncodeError> {
    debug_assert!((1..31).contains(&p) && new_sig.len() >= w * h);
    let mag = |x: usize, y: usize| samples[y * w + x] & !HT_SIGN;
    // Padded (one sample on every side) cleanup significance `sigma`,
    // SigProp result `r`, and `nbr`: whether any sample of the propagation
    // neighbourhood is significant after the cleanup pass. In vertically
    // causal mode (bit 3 of SPcod/SPcoc) the neighbourhood excludes the next
    // stripe.
    let pw = w + 2;
    let idx = |x: usize, y: usize| (y + 1) * pw + x + 1;
    let mut sigma = vec![0u8; pw * (h + 2)];
    for y in 0..h {
        for x in 0..w {
            sigma[idx(x, y)] = u8::from((mag(x, y) >> p) != 0);
        }
    }
    let mut hor = vec![0u8; pw * (h + 2)];
    for y in 0..h {
        for x in 0..w {
            let i = idx(x, y);
            hor[i] = sigma[i - 1] | sigma[i] | sigma[i + 1];
        }
    }
    let mut nbr = vec![0u8; w * h];
    for y in 0..h {
        let below = !(vsc && (y + 1) % 4 == 0);
        for x in 0..w {
            let i = idx(x, y);
            nbr[y * w + x] = hor[i - pw] | hor[i] | if below { hor[i + pw] } else { 0 };
        }
    }
    let mut r = vec![0u8; pw * (h + 2)];
    new_sig[..w * h].iter_mut().for_each(|v| *v = false);
    let mut sp = Fwd::new();
    let mut mr = Rev::new();

    let mut y0 = 0;
    while y0 < h {
        let rows = (h - y0).min(4);
        let mut x0 = 0;
        while x0 < w {
            let cols = (w - x0).min(4);
            // Magnitude step for a column-group (decodeSigPropMag).
            for x in x0..x0 + cols {
                for y in y0..y0 + rows {
                    let i = idx(x, y);
                    if sigma[i] != 0 {
                        continue;
                    }
                    // Samples not yet scanned still have r = 0, so the whole
                    // neighbourhood can be tested for r (the scan-causal
                    // part is what matters).
                    let mbr = nbr[y * w + x]
                        | r[i - pw - 1]
                        | r[i - pw]
                        | r[i - pw + 1]
                        | r[i - 1]
                        | r[i + 1]
                        | r[i + pw - 1]
                        | r[i + pw]
                        | r[i + pw + 1];
                    if mbr != 0 {
                        let bit = (mag(x, y) >> (p - 1)) & 1;
                        sp.emit(u64::from(bit), 1);
                        r[i] = bit as u8;
                        new_sig[y * w + x] = bit != 0;
                    }
                }
            }
            // Sign step (decodeSigPropSign).
            for x in x0..x0 + cols {
                for y in y0..y0 + rows {
                    if new_sig[y * w + x] {
                        sp.emit(u64::from(samples[y * w + x] >> 31), 1);
                    }
                }
            }
            x0 += 4;
        }
        // MagRef (decodeMagRefValue) for the stripe.
        for x in 0..w {
            for y in y0..y0 + rows {
                if sigma[idx(x, y)] != 0 {
                    mr.emit((mag(x, y) >> (p - 1)) & 1);
                }
            }
        }
        y0 += 4;
    }

    // termSPandMRPackers (F.4).
    let mut sp_mask = 0xFFu32 >> (8 - sp.bits);
    sp_mask |= (1u32 << sp.max) & 0x80;
    let mr_mask = 0xFFu32 >> (8 - mr.bits);
    if (sp_mask | mr_mask) != 0 {
        let fuse = sp.tmp | mr.tmp;
        if (((fuse ^ sp.tmp) & sp_mask) | ((fuse ^ mr.tmp) & mr_mask)) == 0 {
            sp.buf.push(fuse as u8);
        } else {
            sp.buf.push(sp.tmp as u8);
            mr.buf.push(mr.tmp as u8);
        }
    }
    let lref = sp.buf.len() + mr.buf.len();
    if lref > MAX_LREF {
        return Err(HtEncodeError::SegmentTooLong);
    }
    out.extend_from_slice(&sp.buf);
    out.extend(mr.buf.iter().rev());
    Ok(lref)
}

/// Squared-error decreases (relative to coding nothing) for the HT set whose
/// cleanup pass is at bit-plane `p`, in units of squared quantization steps:
/// `(after cleanup, after cleanup + SigProp + MagRef)`. `x[n]` holds the
/// unquantized magnitudes (in step units), `samples` the quantized ones and
/// `new_sig` the SigProp result (ignored when `p == 0`). Reconstruction is at
/// the mid-point of the remaining uncertainty interval.
pub(crate) fn set_distortion(samples: &[u32], x: &[f64], p: u32, new_sig: Option<&[bool]>) -> (f64, f64) {
    let mut d_cup = 0.0;
    let mut d_full = 0.0;
    let scale = f64::from(1u32 << p);
    for (n, (&s, &xv)) in samples.iter().zip(x).enumerate() {
        let q = s & !HT_SIGN;
        let mu = q >> p;
        let before = xv * xv;
        let err = |rec: f64| (xv - rec) * (xv - rec);
        if mu != 0 {
            let rec = (f64::from(mu) + 0.5) * scale;
            d_cup += before - err(rec);
            if p > 0 {
                let mu2 = q >> (p - 1);
                d_full += before - err((f64::from(mu2) + 0.5) * scale * 0.5);
            }
        } else if p > 0 && new_sig.is_some_and(|ns| ns[n]) {
            d_full += before - err(1.5 * scale * 0.5);
        }
    }
    if p == 0 {
        d_full = d_cup;
    }
    (d_cup, d_full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cxtvlc_symbol_has_a_codeword() {
        for (t, tbl) in [&ENC_TBL0, &ENC_TBL1].iter().enumerate() {
            for c in 0..8u32 {
                for rho in 0..16u32 {
                    if c == 0 && rho == 0 {
                        continue;
                    }
                    for eps in 0..16u32 {
                        if eps & !rho != 0 {
                            continue;
                        }
                        let e = tbl[((c << 8) | (rho << 4) | eps) as usize];
                        assert_ne!((e >> 4) & 7, 0, "table {t} c {c} rho {rho} eps {eps}");
                        // The known bits it reports must be a subset of rho.
                        assert_eq!(u32::from(e & 0xF) & !rho, 0);
                    }
                }
            }
        }
    }

    #[test]
    fn uvlc_matches_table_3() {
        for u in 1..=74u32 {
            let (_, pl, s, sl, e, el) = uvlc(u);
            let pfx = match pl {
                1 => 1,
                2 => 2,
                _ if u <= 4 => 3,
                _ => 5,
            };
            assert_eq!(pfx + s + 4 * e, u, "u = {u}");
            assert!(s < (1 << sl.max(1)) && (el == 0 || e < 16));
        }
    }

    fn test_image(w: u32, h: u32, nc: usize, seed: u64) -> crate::api::Image {
        let mut st = seed | 1;
        let comps = (0..nc)
            .map(|c| {
                let data = (0..w * h)
                    .map(|i| {
                        st ^= st << 13;
                        st ^= st >> 7;
                        st ^= st << 17;
                        let (x, y) = (i % w, i / w);
                        ((x * 5 + y * 3 + c as u32 * 40) % 200 + (st % 48) as u32) as i32
                    })
                    .collect();
                crate::api::ImageComponent::new(w, h, 8, false, data).unwrap()
            })
            .collect();
        crate::api::Image::new(w, h, crate::api::ColorSpace::Unknown, comps).unwrap()
    }

    fn psnr(a: &crate::api::Image, b: &crate::api::Image) -> f64 {
        let mut se = 0.0;
        let mut n = 0.0;
        for (ca, cb) in a.components.iter().zip(&b.components) {
            for (x, y) in ca.data.iter().zip(&cb.data) {
                se += f64::from(x - y).powi(2);
                n += 1.0;
            }
        }
        10.0 * (255.0f64 * 255.0 / (se / n).max(1e-12)).log10()
    }

    /// Vertically causal context (bit 3) and HT|MIXED (bit 7) code-block
    /// styles, lossless and lossy, with one and several layers.
    #[test]
    fn causal_and_mixed_styles_round_trip() {
        use crate::api::{Decoder, Encoder};
        let img = test_image(70, 45, 2, 9);
        for bits in [0x08, 0x80, 0x88] {
            for layers in [&[0.0f32][..], &[30.0, 0.0]] {
                let cs = Encoder::new()
                    .high_throughput(true)
                    .mode_bits(bits)
                    .quality_layers(layers)
                    .code_block_size(16, 8)
                    .encode(&img)
                    .unwrap();
                // COD SPcod code-block style.
                let cod = cs.windows(2).position(|w| w == [0xFF, 0x52]).unwrap();
                assert_eq!(u32::from(cs[cod + 12]), 0x40 | bits as u32);
                let dec = Decoder::new().decode(&cs).unwrap();
                assert!(dec == img, "bits {bits:#x} layers {layers:?}");
            }
            // Lossy, with SigProp / MagRef passes: as good as without the
            // extra style bits.
            let lossy = |bits| {
                let cs = Encoder::new()
                    .high_throughput(true)
                    .mode_bits(bits)
                    .irreversible(true)
                    .quality_layers(&[5.0])
                    .encode(&img)
                    .unwrap();
                psnr(&img, &Decoder::new().decode(&cs).unwrap())
            };
            let (q0, q) = (lossy(0), lossy(bits));
            assert!(q > 24.0 && (q - q0).abs() < 0.5, "bits {bits:#x}: {q:.2} dB, {q0:.2} dB");
        }
        // Ccap15 bits 14-15 = 11 for HT|MIXED (T.814 Table A.2).
        let cs = Encoder::new().high_throughput(true).mode_bits(0x80).encode(&img).unwrap();
        let cap = cs.windows(2).position(|w| w == [0xFF, 0x50]).unwrap();
        assert_eq!(cs[cap + 8] & 0xC0, 0xC0);
    }

    #[test]
    fn code_block_style_validation() {
        use crate::api::{Decoder, Encoder};
        let img = test_image(16, 16, 1, 1);
        // Bit 7 without bit 6 is not a valid style.
        assert!(Encoder::new().mode_bits(0x80).encode(&img).is_err());
        // Part 1 style bits are dropped for HT code-blocks (reserved in
        // T.814 Table A.3).
        let cs = Encoder::new().high_throughput(true).mode_bits(0x3F).encode(&img).unwrap();
        let cod = cs.windows(2).position(|w| w == [0xFF, 0x52]).unwrap();
        assert_eq!(cs[cod + 12], 0x48);
        assert!(Decoder::new().decode(&cs).unwrap() == img);
    }

    #[test]
    fn exponents_follow_table_1() {
        for (mu, e) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 3), (5, 4), (8, 4), (9, 5), (16, 5)] {
            assert_eq!(exponent(mu), e);
        }
        assert_eq!(exponent(0x7FFF_FFFF), 32);
    }
}
