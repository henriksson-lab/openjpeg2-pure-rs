//! Discrete wavelet transform (ITU-T T.800 Annex F) of whole
//! tile-components held in `i64` (reversible 5-3, F.3.8.1 / F.4.8.1) or
//! `f64` (irreversible 9-7, F.3.8.2 / F.4.8.2) buffers, for samples wider
//! than the 32-bit transforms of `dwt` can hold (precisions above 31 bits
//! decoded, above 24 bits encoded; T.800 allows 38, Table A.11).
//!
//! The lifting structure, boundary handling (symmetric extension, F.3.7)
//! and the single-sample cases follow `dwt` exactly (the 9-7 constants
//! included, OpenJPEG's `2/K` approximation for the high-pass scaling), so
//! that the reversible transform gives the same integers and the
//! irreversible one the same values to within floating-point precision.

/// 9-7 lifting parameters (F.3.8.2.1, Table F.4).
const ALPHA: f64 = -1.586_134_342_059_924;
const BETA: f64 = -0.052_980_118_572_961;
const GAMMA: f64 = 0.882_911_075_530_934;
const DELTA: f64 = 0.443_506_852_043_971;
const K: f64 = 1.230_174_104_914_001;
/// High-pass synthesis scaling of the 32-bit decoder (C `opj_c13318`).
const TWO_INV_K: f64 = 1.625_732_422;

/// Geometry of one resolution level: `(x0, y0, width, height)`.
pub(crate) type Level = (i64, i64, usize, usize);

/// Errors of the wide transforms (inconsistent geometry or buffer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DwtWideError;

/// Symmetric extension index (F.3.7) for a line of length `n >= 2`.
#[inline]
fn refl(k: isize, n: usize) -> usize {
    if k < 0 {
        (-k) as usize
    } else if k as usize >= n {
        2 * (n - 1) - k as usize
    } else {
        k as usize
    }
}

/// Interleave a deinterleaved line (`sn` low-pass samples first) into `out`:
/// local position `k` is low-pass iff `k + cas` is even.
fn interleave<T: Copy>(src: &[T], out: &mut [T], sn: usize, cas: usize) {
    let (mut lo, mut hi) = (0, sn);
    for (k, o) in out.iter_mut().enumerate() {
        if (k + cas).is_multiple_of(2) {
            *o = src[lo];
            lo += 1;
        } else {
            *o = src[hi];
            hi += 1;
        }
    }
}

/// Inverse of [`interleave`].
fn deinterleave<T: Copy>(src: &[T], out: &mut [T], sn: usize, cas: usize) {
    let (mut lo, mut hi) = (0, sn);
    for (k, &v) in src.iter().enumerate() {
        if (k + cas).is_multiple_of(2) {
            out[lo] = v;
            lo += 1;
        } else {
            out[hi] = v;
            hi += 1;
        }
    }
}

/// Number of low-pass samples of a line of length `n` starting at parity
/// `cas`.
fn low_count(n: usize, cas: usize) -> usize {
    (n + 1 - cas) / 2
}

/// Inverse 5-3 of one interleaved line (F.3.8.1).
fn inv53(x: &mut [i64], cas: usize) {
    let n = x.len();
    if n == 1 {
        if cas == 1 {
            // F.3.6, as the 32-bit decoder: X = Y / 2 (truncating).
            x[0] /= 2;
        }
        return;
    }
    if n == 0 {
        return;
    }
    let mut k = cas;
    while k < n {
        let l = x[refl(k as isize - 1, n)];
        let r = x[refl(k as isize + 1, n)];
        x[k] -= (l + r + 2) >> 2;
        k += 2;
    }
    let mut k = 1 - cas;
    while k < n {
        let l = x[refl(k as isize - 1, n)];
        let r = x[refl(k as isize + 1, n)];
        x[k] += (l + r) >> 1;
        k += 2;
    }
}

/// Forward 5-3 of one interleaved line (F.4.8.1).
fn fwd53(x: &mut [i64], cas: usize) {
    let n = x.len();
    if n == 1 {
        if cas == 1 {
            // As the 32-bit encoder: a lone odd sample is doubled.
            x[0] *= 2;
        }
        return;
    }
    if n == 0 {
        return;
    }
    let mut k = 1 - cas;
    while k < n {
        let l = x[refl(k as isize - 1, n)];
        let r = x[refl(k as isize + 1, n)];
        x[k] -= (l + r) >> 1;
        k += 2;
    }
    let mut k = cas;
    while k < n {
        let l = x[refl(k as isize - 1, n)];
        let r = x[refl(k as isize + 1, n)];
        x[k] += (l + r + 2) >> 2;
        k += 2;
    }
}

/// One 9-7 lifting step on the samples of parity `start`.
#[inline]
fn lift97(x: &mut [f64], start: usize, c: f64) {
    let n = x.len();
    let mut k = start;
    while k < n {
        let l = x[refl(k as isize - 1, n)];
        let r = x[refl(k as isize + 1, n)];
        x[k] += (l + r) * c;
        k += 2;
    }
}

/// Inverse 9-7 of one interleaved line (F.3.8.2, OpenJPEG scaling).
fn inv97(x: &mut [f64], cas: usize) {
    let n = x.len();
    if n <= 1 {
        return;
    }
    let (lo, hi) = (cas, 1 - cas);
    for k in (lo..n).step_by(2) {
        x[k] *= K;
    }
    for k in (hi..n).step_by(2) {
        x[k] *= TWO_INV_K;
    }
    lift97(x, lo, -DELTA);
    lift97(x, hi, -GAMMA);
    lift97(x, lo, -BETA);
    lift97(x, hi, -ALPHA);
}

/// Forward 9-7 of one interleaved line (F.4.8.2, OpenJPEG scaling).
fn fwd97(x: &mut [f64], cas: usize) {
    let n = x.len();
    if n <= 1 {
        return;
    }
    let (lo, hi) = (cas, 1 - cas);
    lift97(x, hi, ALPHA);
    lift97(x, lo, BETA);
    lift97(x, hi, GAMMA);
    lift97(x, lo, DELTA);
    for k in (lo..n).step_by(2) {
        x[k] *= 1.0 / K;
    }
    for k in (hi..n).step_by(2) {
        x[k] *= K;
    }
}

/// Checks the levels against the buffer: `levels[r]` is resolution `r`
/// (0 = lowest); every level must fit `stride` columns and `data`.
fn check(levels: &[Level], stride: usize, len: usize) -> Result<(), DwtWideError> {
    for (r, &(x0, y0, w, h)) in levels.iter().enumerate() {
        if w > stride || (h > 0 && w > 0 && (h - 1) * stride + w > len) {
            return Err(DwtWideError);
        }
        if r > 0 {
            let (_, _, pw, ph) = levels[r - 1];
            let cas_x = (x0 & 1) as usize;
            let cas_y = (y0 & 1) as usize;
            if (w > 0 && pw != low_count(w, cas_x)) || (h > 0 && ph != low_count(h, cas_y)) {
                return Err(DwtWideError);
            }
        }
    }
    Ok(())
}

/// Shared driver: inverse (`forward == false`, levels 1.. upwards, rows
/// then columns) or forward (levels downwards, columns then rows).
fn run<T: Copy + Default>(
    data: &mut [T],
    stride: usize,
    levels: &[Level],
    forward: bool,
    line_op: &dyn Fn(&mut [T], usize),
) -> Result<(), DwtWideError> {
    check(levels, stride, data.len())?;
    let maxlen = levels.iter().map(|l| l.2.max(l.3)).max().unwrap_or(0);
    let mut a = vec![T::default(); maxlen];
    let mut b = vec![T::default(); maxlen];
    let order: Vec<usize> = if forward {
        (1..levels.len()).rev().collect()
    } else {
        (1..levels.len()).collect()
    };
    for r in order {
        let (x0, y0, w, h) = levels[r];
        if w == 0 || h == 0 {
            continue;
        }
        let (cas_x, cas_y) = ((x0 & 1) as usize, (y0 & 1) as usize);
        let (sn_x, sn_y) = (levels[r - 1].2, levels[r - 1].3);
        let rows = |data: &mut [T], a: &mut [T], b: &mut [T]| {
            for j in 0..h {
                let row = &mut data[j * stride..j * stride + w];
                if forward {
                    line_op(row, cas_x);
                    deinterleave(row, &mut a[..w], sn_x, cas_x);
                    row.copy_from_slice(&a[..w]);
                } else {
                    interleave(row, &mut a[..w], sn_x, cas_x);
                    line_op(&mut a[..w], cas_x);
                    row.copy_from_slice(&a[..w]);
                }
            }
            let _ = b;
        };
        let cols = |data: &mut [T], a: &mut [T], b: &mut [T]| {
            for i in 0..w {
                for j in 0..h {
                    b[j] = data[j * stride + i];
                }
                if forward {
                    line_op(&mut b[..h], cas_y);
                    deinterleave(&b[..h], &mut a[..h], sn_y, cas_y);
                } else {
                    interleave(&b[..h], &mut a[..h], sn_y, cas_y);
                    line_op(&mut a[..h], cas_y);
                }
                for j in 0..h {
                    data[j * stride + i] = a[j];
                }
            }
        };
        if forward {
            cols(data, &mut a, &mut b);
            rows(data, &mut a, &mut b);
        } else {
            rows(data, &mut a, &mut b);
            cols(data, &mut a, &mut b);
        }
    }
    Ok(())
}

/// Inverse 5-3 of a tile-component: reconstructs `levels.last()` from the
/// sub-bands stored as by the tile coder (row stride `stride`).
pub(crate) fn decode_53(data: &mut [i64], stride: usize, levels: &[Level]) -> Result<(), DwtWideError> {
    run(data, stride, levels, false, &inv53)
}

/// Inverse 9-7 of a tile-component (see [`decode_53`]).
pub(crate) fn decode_97(data: &mut [f64], stride: usize, levels: &[Level]) -> Result<(), DwtWideError> {
    run(data, stride, levels, false, &inv97)
}

/// Forward 5-3 of a tile-component: decomposes `levels.last()` into the
/// sub-band layout the tile coder reads.
pub(crate) fn encode_53(data: &mut [i64], stride: usize, levels: &[Level]) -> Result<(), DwtWideError> {
    run(data, stride, levels, true, &fwd53)
}

/// Forward 9-7 of a tile-component (see [`encode_53`]).
pub(crate) fn encode_97(data: &mut [f64], stride: usize, levels: &[Level]) -> Result<(), DwtWideError> {
    run(data, stride, levels, true, &fwd97)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(x0: i64, y0: i64, w: usize, h: usize, n: u32) -> Vec<Level> {
        let mut v = Vec::new();
        for r in 0..n {
            let s = n - 1 - r;
            let c = |a: i64, l: usize| -> (i64, usize) {
                let a0 = (a + (1 << s) - 1) >> s;
                let a1 = (a + l as i64 + (1 << s) - 1) >> s;
                (a0, (a1 - a0) as usize)
            };
            let (rx, rw) = c(x0, w);
            let (ry, rh) = c(y0, h);
            v.push((rx, ry, rw, rh));
        }
        v
    }

    #[test]
    fn roundtrip_53() {
        for &(x0, y0, w, h, n) in &[(0, 0, 17, 9, 4), (3, 5, 1, 7, 3), (1, 1, 2, 2, 2), (7, 2, 33, 1, 5)] {
            let lv = levels(x0, y0, w, h, n);
            let orig: Vec<i64> = (0..w * h).map(|i| ((i as i64 * 7919) % 1000) * (1 << 30) - (1 << 38)).collect();
            let mut d = orig.clone();
            encode_53(&mut d, w, &lv).unwrap();
            decode_53(&mut d, w, &lv).unwrap();
            assert_eq!(d, orig);
        }
    }
}
