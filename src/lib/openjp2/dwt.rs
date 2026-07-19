//! Discrete wavelet transform: reversible 5/3 and irreversible 9/7, forward and inverse.
//!
//! Translated from the OpenJPEG core module `dwt`.

use super::{j2k, sparse_array, tcd, thread};
use core::mem::size_of;
use std::ptr::NonNull;

// Translation scaffold for OpenJPEG core module `dwt`.

const NB_ELTS_V8: usize = 8;
const PARALLEL_COLS_53: usize = 8;

/// Errors returned by discrete wavelet transform setup or execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DwtError {
    BufferSizeOverflow,
    SparseArray,
}

const OPJ_DWT_ALPHA: f32 = -1.586_134_3;
const OPJ_DWT_BETA: f32 = -0.052980118;
const OPJ_DWT_GAMMA: f32 = 0.882_911_1;
const OPJ_DWT_DELTA: f32 = 0.443_506_87;
const OPJ_K: f32 = 1.230_174_1;
const OPJ_INVK: f32 = 1.0 / 1.230_174_1;

const OPJ_DWT_NORMS: [[f64; 10]; 4] = [
    [
        1.000, 1.500, 2.750, 5.375, 10.68, 21.34, 42.67, 85.33, 170.7, 341.3,
    ],
    [
        1.038, 1.592, 2.919, 5.703, 11.33, 22.64, 45.25, 90.48, 180.9, 0.0,
    ],
    [
        1.038, 1.592, 2.919, 5.703, 11.33, 22.64, 45.25, 90.48, 180.9, 0.0,
    ],
    [
        0.7186, 0.9218, 1.586, 3.043, 6.019, 12.01, 24.00, 47.97, 95.93, 0.0,
    ],
];

const OPJ_DWT_NORMS_REAL: [[f64; 10]; 4] = [
    [
        1.000, 1.965, 4.177, 8.403, 16.90, 33.84, 67.69, 135.3, 270.6, 540.9,
    ],
    [
        2.022, 3.989, 8.355, 17.04, 34.27, 68.63, 137.3, 274.6, 549.0, 0.0,
    ],
    [
        2.022, 3.989, 8.355, 17.04, 34.27, 68.63, 137.3, 274.6, 549.0, 0.0,
    ],
    [
        2.080, 3.865, 8.307, 17.18, 34.71, 69.59, 139.3, 278.6, 557.2, 0.0,
    ],
];

/// Integer 5-3 wavelet line workspace and split low/high dimensions.
#[derive(Clone, Debug, Default)]
pub struct DwtLocal {
    /// C type: `i32 *`
    pub mem: *mut i32,
    pub mem_storage: Vec<i32>,
    /// C type: `i32`
    pub dn: i32,
    /// C type: `i32`
    pub sn: i32,
    /// C type: `i32`
    pub cas: i32,
}

/// Floating-point 9-7 wavelet vector workspace and active window bounds.
#[derive(Clone, Debug, Default)]
pub struct V8DwtLocal {
    /// C type: `V8 *`
    pub wavelet: *mut V8,
    pub wavelet_storage: Vec<V8>,
    /// C type: `i32`
    pub dn: i32,
    /// C type: `i32`
    pub sn: i32,
    /// C type: `i32`
    pub cas: i32,
    /// C type: `u32`
    pub win_l_x0: u32,
    /// C type: `u32`
    pub win_l_x1: u32,
    /// C type: `u32`
    pub win_h_x0: u32,
    /// C type: `u32`
    pub win_h_x1: u32,
}

/// Fixed-width vector of 9-7 wavelet coefficients.
#[derive(Clone, Copy, Debug, Default)]
pub struct V8 {
    pub f: [f32; NB_ELTS_V8],
}

pub type opj_encode_and_deinterleave_v_fnptr_type =
    unsafe fn(*mut i32, *mut i32, u32, bool, u32, u32);
pub type opj_encode_and_deinterleave_h_one_row_fnptr_type =
    unsafe fn(*mut i32, *mut i32, u32, bool);

/// Horizontal 5-3 DWT encode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtEncodeHJob {
    pub h: DwtLocal,
    pub rw: u32,
    pub w: u32,
    pub tiledp: *mut i32,
    pub min_j: u32,
    pub max_j: u32,
    pub p_function: opj_encode_and_deinterleave_h_one_row_fnptr_type,
}

/// Vertical 5-3 DWT encode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtEncodeVJob {
    pub v: DwtLocal,
    pub rh: u32,
    pub w: u32,
    pub tiledp: *mut i32,
    pub min_j: u32,
    pub max_j: u32,
    pub p_encode_and_deinterleave_v: opj_encode_and_deinterleave_v_fnptr_type,
}

/// Horizontal 5-3 DWT decode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtDecodeHJob {
    pub h: DwtLocal,
    pub rw: u32,
    pub w: u32,
    pub tiledp: *mut i32,
    pub min_j: u32,
    pub max_j: u32,
}

/// Vertical 5-3 DWT decode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtDecodeVJob {
    pub v: DwtLocal,
    pub rh: u32,
    pub w: u32,
    pub tiledp: *mut i32,
    pub min_j: u32,
    pub max_j: u32,
}

/// Horizontal 9-7 DWT decode job executed over vectorized rows.
#[derive(Debug)]
pub struct Dwt97DecodeHJob {
    pub h: V8DwtLocal,
    pub rw: u32,
    pub w: u32,
    pub aj: *mut f32,
    pub nb_rows: u32,
}

/// Vertical 9-7 DWT decode job executed over vectorized columns.
#[derive(Debug)]
pub struct Dwt97DecodeVJob {
    pub v: V8DwtLocal,
    pub rh: u32,
    pub w: u32,
    pub aj: *mut f32,
    pub nb_columns: u32,
}

/// Original C function: `opj_dwt_deinterleave_h` (openjpeg/src/lib/openjp2/dwt.c:231).
pub fn opj_dwt_deinterleave_h(a: &[i32], b: &mut [i32], dn: i32, sn: i32, cas: i32) {
    let mut dest = 0usize;
    let mut src = cas as usize;
    for _ in 0..sn {
        b[dest] = a[src];
        dest += 1;
        src += 2;
    }

    dest = sn as usize;
    src = (1 - cas) as usize;
    for _ in 0..dn {
        b[dest] = a[src];
        dest += 1;
        src += 2;
    }
}

// The scalar DwtLocal interleave/decode-1 path (opj_dwt_interleave_h/_v,
// opj_dwt_decode_1/_1_) was dead in this translation (superseded by the idwt53
// and v8 SIMD paths) and has been removed.

/// Original C function: `opj_idwt53_h_cas0` (openjpeg/src/lib/openjp2/dwt.c:386).
pub fn opj_idwt53_h_cas0(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
    // in_even = tiledp[k]; in_odd = tiledp[sn + k]
    let sn = sn as usize;
    assert!(len > 1);

    let mut s1n = tiledp[0];
    let mut d1n = tiledp[sn];
    let mut s0n = s1n - ((d1n + 1) >> 1);
    let mut i = 0;
    let mut j = 1;
    while i < len - 3 {
        let d1c = d1n;
        let s0c = s0n;
        s1n = tiledp[j as usize];
        d1n = tiledp[sn + j as usize];
        s0n = s1n - ((d1c + d1n + 2) >> 2);
        tmp[i as usize] = s0c;
        tmp[(i + 1) as usize] = d1c.wrapping_add(s0c.wrapping_add(s0n) >> 1);
        i += 2;
        j += 1;
    }

    tmp[i as usize] = s0n;
    if (len & 1) != 0 {
        tmp[(len - 1) as usize] = tiledp[((len - 1) / 2) as usize] - ((d1n + 1) >> 1);
        tmp[(len - 2) as usize] = d1n + ((s0n + tmp[(len - 1) as usize]) >> 1);
    } else {
        tmp[(len - 1) as usize] = d1n + s0n;
    }
    tiledp[..len as usize].copy_from_slice(&tmp[..len as usize]);
}

/// Original C function: `opj_idwt53_h_cas1` (openjpeg/src/lib/openjp2/dwt.c:595).
pub fn opj_idwt53_h_cas1(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
    // in_even = tiledp[sn + k]; in_odd = tiledp[k]
    let sn = sn as usize;
    assert!(len > 2);

    let mut s1 = tiledp[sn + 1];
    let mut dc = tiledp[0] - ((tiledp[sn] + s1 + 2) >> 2);
    tmp[0] = tiledp[sn] + dc;

    let mut i = 1;
    let mut j = 1;
    while i < len - 2 - if (len & 1) == 0 { 1 } else { 0 } {
        let s2 = tiledp[sn + (j + 1) as usize];
        let dn = tiledp[j as usize] - ((s1 + s2 + 2) >> 2);
        tmp[i as usize] = dc;
        tmp[(i + 1) as usize] = s1.wrapping_add(dn.wrapping_add(dc) >> 1);
        dc = dn;
        s1 = s2;
        i += 2;
        j += 1;
    }

    tmp[i as usize] = dc;
    if (len & 1) == 0 {
        let dn = tiledp[(len / 2 - 1) as usize] - ((s1 + 1) >> 1);
        tmp[(len - 2) as usize] = s1 + ((dn + dc) >> 1);
        tmp[(len - 1) as usize] = dn;
    } else {
        tmp[(len - 1) as usize] = s1 + dc;
    }
    tiledp[..len as usize].copy_from_slice(&tmp[..len as usize]);
}

/// Original C function: `opj_idwt53_h` (openjpeg/src/lib/openjp2/dwt.c:671).
pub unsafe fn opj_idwt53_h(dwt: *const DwtLocal, tiledp: *mut i32) {
    unsafe {
        let dwt = &*dwt;
        let sn = dwt.sn;
        let len = sn + dwt.dn;
        if dwt.cas == 0 {
            if len > 1 {
                opj_idwt53_h_cas0(
                    core::slice::from_raw_parts_mut(dwt.mem, len as usize),
                    sn,
                    len,
                    core::slice::from_raw_parts_mut(tiledp, len as usize),
                );
            }
        } else if len == 1 {
            *tiledp /= 2;
        } else if len == 2 {
            let out = dwt.mem;
            let in_even = tiledp.add(sn as usize);
            let in_odd = tiledp;
            *out.add(1) = *in_odd - ((*in_even + 1) >> 1);
            *out = *in_even + *out.add(1);
            core::ptr::copy_nonoverlapping(dwt.mem, tiledp, len as usize);
        } else if len > 2 {
            opj_idwt53_h_cas1(
                core::slice::from_raw_parts_mut(dwt.mem, len as usize),
                sn,
                len,
                core::slice::from_raw_parts_mut(tiledp, len as usize),
            );
        }
    }
}

/// Original C function: `opj_idwt53_v_cas0_mcols_SIMD` (openjpeg/src/lib/openjp2/dwt.c:773).
pub unsafe fn opj_idwt53_v_cas0_mcols_simd(
    tmp: *mut i32,
    sn: i32,
    len: i32,
    tiledp_col: *mut i32,
    stride: usize,
) {
    unsafe {
        for c in 0..PARALLEL_COLS_53 {
            opj_idwt3_v_cas0(
                core::slice::from_raw_parts_mut(tmp.add(c * len as usize), len as usize),
                sn,
                len,
                core::slice::from_raw_parts_mut(tiledp_col.add(c), (len as usize - 1) * stride + 1),
                stride,
            );
        }
    }
}

/// Original C function: `opj_idwt53_v_cas1_mcols_SIMD` (openjpeg/src/lib/openjp2/dwt.c:880).
pub unsafe fn opj_idwt53_v_cas1_mcols_simd(
    tmp: *mut i32,
    sn: i32,
    len: i32,
    tiledp_col: *mut i32,
    stride: usize,
) {
    unsafe {
        for c in 0..PARALLEL_COLS_53 {
            opj_idwt3_v_cas1(
                core::slice::from_raw_parts_mut(tmp.add(c * len as usize), len as usize),
                sn,
                len,
                core::slice::from_raw_parts_mut(tiledp_col.add(c), (len as usize - 1) * stride + 1),
                stride,
            );
        }
    }
}

/// Original C function: `opj_idwt3_v_cas0` (openjpeg/src/lib/openjp2/dwt.c:998).
pub fn opj_idwt3_v_cas0(tmp: &mut [i32], sn: i32, len: i32, tiledp_col: &mut [i32], stride: usize) {
    assert!(len > 1);
    let sn = sn as usize;
    let mut s1n = tiledp_col[0];
    let mut d1n = tiledp_col[sn * stride];
    let mut s0n = s1n - ((d1n + 1) >> 1);

    let mut i = 0;
    let mut j = 0;
    while i < len - 3 {
        let d1c = d1n;
        let s0c = s0n;
        s1n = tiledp_col[(j + 1) as usize * stride];
        d1n = tiledp_col[(sn + (j + 1) as usize) * stride];
        s0n = s1n.wrapping_sub(d1c.wrapping_add(d1n).wrapping_add(2) >> 2);
        tmp[i as usize] = s0c;
        tmp[(i + 1) as usize] = d1c.wrapping_add(s0c.wrapping_add(s0n) >> 1);
        i += 2;
        j += 1;
    }

    tmp[i as usize] = s0n;
    if (len & 1) != 0 {
        tmp[(len - 1) as usize] = tiledp_col[((len - 1) / 2) as usize * stride] - ((d1n + 1) >> 1);
        tmp[(len - 2) as usize] = d1n + ((s0n + tmp[(len - 1) as usize]) >> 1);
    } else {
        tmp[(len - 1) as usize] = d1n + s0n;
    }

    for i in 0..len as usize {
        tiledp_col[i * stride] = tmp[i];
    }
}

/// Original C function: `opj_idwt3_v_cas1` (openjpeg/src/lib/openjp2/dwt.c:1050).
pub fn opj_idwt3_v_cas1(tmp: &mut [i32], sn: i32, len: i32, tiledp_col: &mut [i32], stride: usize) {
    // in_even = tiledp_col[(sn + k) * stride]; in_odd = tiledp_col[k * stride]
    let sn = sn as usize;
    assert!(len > 2);

    let mut s1 = tiledp_col[(sn + 1) * stride];
    let mut dc = tiledp_col[0] - ((tiledp_col[sn * stride] + s1 + 2) >> 2);
    tmp[0] = tiledp_col[sn * stride] + dc;

    let mut i = 1;
    let mut j = 1;
    while i < len - 2 - if (len & 1) == 0 { 1 } else { 0 } {
        let s2 = tiledp_col[(sn + (j + 1) as usize) * stride];
        let dn = tiledp_col[j as usize * stride] - ((s1 + s2 + 2) >> 2);
        tmp[i as usize] = dc;
        tmp[(i + 1) as usize] = s1 + ((dn + dc) >> 1);
        dc = dn;
        s1 = s2;
        i += 2;
        j += 1;
    }
    tmp[i as usize] = dc;
    if (len & 1) == 0 {
        let dn = tiledp_col[(len / 2 - 1) as usize * stride] - ((s1 + 1) >> 1);
        tmp[(len - 2) as usize] = s1 + ((dn + dc) >> 1);
        tmp[(len - 1) as usize] = dn;
    } else {
        tmp[(len - 1) as usize] = s1 + dc;
    }

    for i in 0..len as usize {
        tiledp_col[i * stride] = tmp[i];
    }
}

/// Original C function: `opj_idwt53_v` (openjpeg/src/lib/openjp2/dwt.c:1099).
pub unsafe fn opj_idwt53_v(
    dwt: *const DwtLocal,
    mut tiledp_col: *mut i32,
    stride: usize,
    nb_cols: i32,
) {
    unsafe {
        let dwt = &*dwt;
        let sn = dwt.sn;
        let len = sn + dwt.dn;
        if dwt.cas == 0 {
            if len > 1 && nb_cols == PARALLEL_COLS_53 as i32 {
                opj_idwt53_v_cas0_mcols_simd(dwt.mem, sn, len, tiledp_col, stride);
                return;
            }
            if len > 1 {
                for _ in 0..nb_cols {
                    opj_idwt3_v_cas0(
                        core::slice::from_raw_parts_mut(dwt.mem, len as usize),
                        sn,
                        len,
                        core::slice::from_raw_parts_mut(
                            tiledp_col,
                            (len as usize - 1) * stride + 1,
                        ),
                        stride,
                    );
                    tiledp_col = tiledp_col.add(1);
                }
            }
        } else {
            if len == 1 {
                for _ in 0..nb_cols {
                    *tiledp_col /= 2;
                    tiledp_col = tiledp_col.add(1);
                }
                return;
            }
            if len == 2 {
                let out = dwt.mem;
                for _ in 0..nb_cols {
                    let in_even = tiledp_col.add(sn as usize * stride);
                    let in_odd = tiledp_col;
                    *out.add(1) = *in_odd - ((*in_even + 1) >> 1);
                    *out = *in_even + *out.add(1);
                    for i in 0..len {
                        *tiledp_col.add(i as usize * stride) = *out.add(i as usize);
                    }
                    tiledp_col = tiledp_col.add(1);
                }
                return;
            }
            if len > 2 && nb_cols == PARALLEL_COLS_53 as i32 {
                opj_idwt53_v_cas1_mcols_simd(dwt.mem, sn, len, tiledp_col, stride);
                return;
            }
            if len > 2 {
                for _ in 0..nb_cols {
                    opj_idwt3_v_cas1(
                        core::slice::from_raw_parts_mut(dwt.mem, len as usize),
                        sn,
                        len,
                        core::slice::from_raw_parts_mut(
                            tiledp_col,
                            (len as usize - 1) * stride + 1,
                        ),
                        stride,
                    );
                    tiledp_col = tiledp_col.add(1);
                }
            }
        }
    }
}

/// Original C function: `opj_dwt_encode_step1` (openjpeg/src/lib/openjp2/dwt.c:1183).
pub fn opj_dwt_encode_step1(w: &mut [f32], mut fw: usize, end: u32, c: f32) {
    for _ in 0..end {
        w[fw] *= c;
        fw += 2;
    }
}

/// Original C function: `opj_dwt_encode_step1_combined` (openjpeg/src/lib/openjp2/dwt.c:1194).
pub fn opj_dwt_encode_step1_combined(
    w: &mut [f32],
    mut fw: usize,
    iters_c1: u32,
    iters_c2: u32,
    c1: f32,
    c2: f32,
) {
    let mut i = 0;
    let iters_common = iters_c1.min(iters_c2);
    assert!((iters_c1 as i32 - iters_c2 as i32).abs() <= 1);
    while i + 3 < iters_common {
        w[fw] *= c1;
        w[fw + 1] *= c2;
        w[fw + 2] *= c1;
        w[fw + 3] *= c2;
        w[fw + 4] *= c1;
        w[fw + 5] *= c2;
        w[fw + 6] *= c1;
        w[fw + 7] *= c2;
        fw += 8;
        i += 4;
    }
    while i < iters_common {
        w[fw] *= c1;
        w[fw + 1] *= c2;
        fw += 2;
        i += 1;
    }
    if i < iters_c1 {
        w[fw] *= c1;
    } else if i < iters_c2 {
        w[fw + 1] *= c2;
    }
}

/// Original C function: `opj_dwt_encode_step2` (openjpeg/src/lib/openjp2/dwt.c:1235).
pub fn opj_dwt_encode_step2(w: &mut [f32], fl: usize, mut fw: usize, end: u32, m: u32, c: f32) {
    let imax = end.min(m);
    if imax > 0 {
        w[fw - 1] += (w[fl] + w[fw]) * c;
        fw += 2;
        let mut i = 1;
        while i + 3 < imax {
            w[fw - 1] += (w[fw - 2] + w[fw]) * c;
            w[fw + 1] += (w[fw] + w[fw + 2]) * c;
            w[fw + 3] += (w[fw + 2] + w[fw + 4]) * c;
            w[fw + 5] += (w[fw + 4] + w[fw + 6]) * c;
            fw += 8;
            i += 4;
        }
        while i < imax {
            w[fw - 1] += (w[fw - 2] + w[fw]) * c;
            fw += 2;
            i += 1;
        }
    }
    if m < end {
        assert!(m + 1 == end);
        w[fw - 1] += (2.0 * w[fw - 2]) * c;
    }
}

/// Original C function: `opj_dwt_encode_1_real` (openjpeg/src/lib/openjp2/dwt.c:1264).
pub fn opj_dwt_encode_1_real(w: &mut [f32], dn: i32, sn: i32, cas: i32) {
    assert!(dn + sn > 1);
    let (a, b) = if cas == 0 {
        (0usize, 1usize)
    } else {
        (1usize, 0usize)
    };
    opj_dwt_encode_step2(
        w,
        a,
        b + 1,
        dn as u32,
        dn.min(sn - b as i32) as u32,
        OPJ_DWT_ALPHA,
    );
    opj_dwt_encode_step2(
        w,
        b,
        a + 1,
        sn as u32,
        sn.min(dn - a as i32) as u32,
        OPJ_DWT_BETA,
    );
    opj_dwt_encode_step2(
        w,
        a,
        b + 1,
        dn as u32,
        dn.min(sn - b as i32) as u32,
        OPJ_DWT_GAMMA,
    );
    opj_dwt_encode_step2(
        w,
        b,
        a + 1,
        sn as u32,
        sn.min(dn - a as i32) as u32,
        OPJ_DWT_DELTA,
    );
    if a == 0 {
        opj_dwt_encode_step1_combined(w, 0, sn as u32, dn as u32, OPJ_INVK, OPJ_K);
    } else {
        opj_dwt_encode_step1_combined(w, 0, dn as u32, sn as u32, OPJ_K, OPJ_INVK);
    }
}

/// Original C function: `opj_dwt_encode_stepsize` (openjpeg/src/lib/openjp2/dwt.c:1315).
pub fn opj_dwt_encode_stepsize(
    stepsize: i32,
    numbps: i32,
    bandno_stepsize: &mut j2k::opj_stepsize,
) {
    let floor_log2 = stepsize.checked_ilog2().unwrap_or(0) as i32;
    let p = floor_log2 - 13;
    let n = 11 - floor_log2;
    bandno_stepsize.mant = (if n < 0 { stepsize >> -n } else { stepsize << n }) & 0x7ff;
    bandno_stepsize.expn = numbps - p;
}

/// Original C function: `opj_dwt_encode_and_deinterleave_h_one_row` (openjpeg/src/lib/openjp2/dwt.c:1332).
pub unsafe fn opj_dwt_encode_and_deinterleave_h_one_row(
    row: *mut i32,
    tmp: *mut i32,
    width: u32,
    even: bool,
) {
    unsafe {
        let sn = ((width + if even { 1 } else { 0 }) >> 1) as i32;
        let dn = (width - sn as u32) as i32;

        if even {
            if width > 1 {
                let mut i = 0;
                while i < sn - 1 {
                    *tmp.add((sn + i) as usize) = *row.add((2 * i + 1) as usize)
                        - ((*row.add((2 * i) as usize) + *row.add((2 * (i + 1)) as usize)) >> 1);
                    i += 1;
                }
                if width.is_multiple_of(2) {
                    *tmp.add((sn + i) as usize) =
                        *row.add((2 * i + 1) as usize) - *row.add((2 * i) as usize);
                }
                *row.add(0) += (*tmp.add(sn as usize) + *tmp.add(sn as usize) + 2) >> 2;
                i = 1;
                while i < dn {
                    *row.add(i as usize) = *row.add((2 * i) as usize)
                        + ((*tmp.add((sn + i - 1) as usize) + *tmp.add((sn + i) as usize) + 2)
                            >> 2);
                    i += 1;
                }
                if (width % 2) == 1 {
                    *row.add(i as usize) = *row.add((2 * i) as usize)
                        + ((*tmp.add((sn + i - 1) as usize) + *tmp.add((sn + i - 1) as usize) + 2)
                            >> 2);
                }
                core::ptr::copy_nonoverlapping(
                    tmp.add(sn as usize),
                    row.add(sn as usize),
                    dn as usize,
                );
            }
        } else if width == 1 {
            *row *= 2;
        } else {
            let mut i = 1;
            *tmp.add(sn as usize) = *row - *row.add(1);
            while i < sn {
                *tmp.add((sn + i) as usize) = *row.add((2 * i) as usize)
                    - ((*row.add((2 * i + 1) as usize) + *row.add((2 * (i - 1) + 1) as usize))
                        >> 1);
                i += 1;
            }
            if (width % 2) == 1 {
                *tmp.add((sn + i) as usize) =
                    *row.add((2 * i) as usize) - *row.add((2 * (i - 1) + 1) as usize);
            }

            i = 0;
            while i < dn - 1 {
                *row.add(i as usize) = *row.add((2 * i + 1) as usize)
                    + ((*tmp.add((sn + i) as usize) + *tmp.add((sn + i + 1) as usize) + 2) >> 2);
                i += 1;
            }
            if width.is_multiple_of(2) {
                *row.add(i as usize) = *row.add((2 * i + 1) as usize)
                    + ((*tmp.add((sn + i) as usize) + *tmp.add((sn + i) as usize) + 2) >> 2);
            }
            core::ptr::copy_nonoverlapping(tmp.add(sn as usize), row.add(sn as usize), dn as usize);
        }
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_h_one_row_real` (openjpeg/src/lib/openjp2/dwt.c:1386).
pub unsafe fn opj_dwt_encode_and_deinterleave_h_one_row_real(
    row_in: *mut i32,
    tmp_in: *mut i32,
    width: u32,
    even: bool,
) {
    unsafe {
        let row = row_in as *mut f32;
        let tmp = tmp_in as *mut f32;
        let sn = ((width + if even { 1 } else { 0 }) >> 1) as i32;
        let dn = (width - sn as u32) as i32;
        if width == 1 {
            return;
        }
        core::ptr::copy_nonoverlapping(row, tmp, width as usize);
        opj_dwt_encode_1_real(
            core::slice::from_raw_parts_mut(tmp, width as usize),
            dn,
            sn,
            if even { 0 } else { 1 },
        );
        opj_dwt_deinterleave_h(
            core::slice::from_raw_parts(tmp_in, width as usize),
            core::slice::from_raw_parts_mut(row_in, width as usize),
            dn,
            sn,
            if even { 0 } else { 1 },
        );
    }
}

/// Original C function: `opj_dwt_encode_h_func` (openjpeg/src/lib/openjp2/dwt.c:1416).
pub unsafe fn opj_dwt_encode_h_func(payload: thread::ThreadJobPayload, tls: &mut thread::RustTls) {
    unsafe {
        let _ = tls;
        let thread::ThreadJobPayload::DwtEncodeH(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt_encode_h_func");
        };
        job.h.mem = job.h.mem_storage.as_mut_ptr();
        let mut j = job.min_j;
        while j < job.max_j {
            let aj = job.tiledp.add(j as usize * job.w as usize);
            (job.p_function)(aj, job.h.mem, job.rw, job.h.cas == 0);
            j += 1;
        }
    }
}

/// Original C function: `opj_dwt_encode_v_func` (openjpeg/src/lib/openjp2/dwt.c:1443).
pub unsafe fn opj_dwt_encode_v_func(payload: thread::ThreadJobPayload, tls: &mut thread::RustTls) {
    unsafe {
        let _ = tls;
        let thread::ThreadJobPayload::DwtEncodeV(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt_encode_v_func");
        };
        job.v.mem = job.v.mem_storage.as_mut_ptr();
        let mut j = job.min_j;
        while j + NB_ELTS_V8 as u32 - 1 < job.max_j {
            (job.p_encode_and_deinterleave_v)(
                job.tiledp.add(j as usize),
                job.v.mem,
                job.rh,
                job.v.cas == 0,
                job.w,
                NB_ELTS_V8 as u32,
            );
            j += NB_ELTS_V8 as u32;
        }
        if j < job.max_j {
            (job.p_encode_and_deinterleave_v)(
                job.tiledp.add(j as usize),
                job.v.mem,
                job.rh,
                job.v.cas == 0,
                job.w,
                job.max_j - j,
            );
        }
    }
}

/// Original C function: `opj_dwt_fetch_cols_vertical_pass` (openjpeg/src/lib/openjp2/dwt.c:1473).
pub fn opj_dwt_fetch_cols_vertical_pass(
    array: &[i32],
    tmp: &mut [i32],
    height: u32,
    stride_width: u32,
    cols: u32,
) {
    let stride = stride_width as usize;
    if cols == NB_ELTS_V8 as u32 {
        for k in 0..height as usize {
            tmp[NB_ELTS_V8 * k..NB_ELTS_V8 * k + NB_ELTS_V8]
                .copy_from_slice(&array[k * stride..k * stride + NB_ELTS_V8]);
        }
    } else {
        for k in 0..height as usize {
            for c in 0..cols as usize {
                tmp[NB_ELTS_V8 * k + c] = array[c + k * stride];
            }
            for c in cols as usize..NB_ELTS_V8 {
                tmp[NB_ELTS_V8 * k + c] = 0;
            }
        }
    }
}

/// Original C function: `opj_dwt_deinterleave_v_cols` (openjpeg/src/lib/openjp2/dwt.c:1505).
pub fn opj_dwt_deinterleave_v_cols(
    src: &[i32],
    dst: &mut [i32],
    dn: i32,
    sn: i32,
    stride_width: u32,
    cas: i32,
    cols: u32,
) {
    let mut i = sn;
    let mut dest = 0usize;
    let mut s = cas as usize * NB_ELTS_V8;

    for _ in 0..2 {
        while i != 0 {
            if cols == NB_ELTS_V8 as u32 {
                dst[dest..dest + NB_ELTS_V8].copy_from_slice(&src[s..s + NB_ELTS_V8]);
            } else {
                for c in 0..cols as usize {
                    dst[dest + c] = src[s + c];
                }
            }
            dest += stride_width as usize;
            s += 2 * NB_ELTS_V8;
            i -= 1;
        }
        dest = sn as usize * stride_width as usize;
        s = (1 - cas) as usize * NB_ELTS_V8;
        i = dn;
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_v` (openjpeg/src/lib/openjp2/dwt.c:1563).
pub unsafe fn opj_dwt_encode_and_deinterleave_v(
    array: *mut i32,
    tmp: *mut i32,
    height: u32,
    even: bool,
    stride_width: u32,
    cols: u32,
) {
    unsafe {
        let sn = (height + if even { 1 } else { 0 }) >> 1;
        let dn = height - sn;

        opj_dwt_fetch_cols_vertical_pass(
            core::slice::from_raw_parts(
                array,
                (height as usize).saturating_sub(1) * stride_width as usize + cols as usize,
            ),
            core::slice::from_raw_parts_mut(tmp, height as usize * NB_ELTS_V8),
            height,
            stride_width,
            cols,
        );

        if even {
            if height > 1 {
                let mut i = 0;
                while i + 1 < sn {
                    for c in 0..NB_ELTS_V8 {
                        let d = tmp.add(((1 + i * 2) as usize) * NB_ELTS_V8 + c);
                        *d -= (*tmp.add((i as usize * 2) * NB_ELTS_V8 + c)
                            + *tmp.add((((i + 1) * 2) as usize) * NB_ELTS_V8 + c))
                            >> 1;
                    }
                    i += 1;
                }
                if height.is_multiple_of(2) {
                    for c in 0..NB_ELTS_V8 {
                        let d = tmp.add(((1 + i * 2) as usize) * NB_ELTS_V8 + c);
                        *d -= *tmp.add((i as usize * 2) * NB_ELTS_V8 + c);
                    }
                }
                for c in 0..NB_ELTS_V8 {
                    let s = tmp.add(c);
                    *s += (*tmp.add(NB_ELTS_V8 + c) + *tmp.add(NB_ELTS_V8 + c) + 2) >> 2;
                }
                i = 1;
                while i < dn {
                    for c in 0..NB_ELTS_V8 {
                        let s = tmp.add((i as usize * 2) * NB_ELTS_V8 + c);
                        *s += (*tmp.add(((1 + (i - 1) * 2) as usize) * NB_ELTS_V8 + c)
                            + *tmp.add(((1 + i * 2) as usize) * NB_ELTS_V8 + c)
                            + 2)
                            >> 2;
                    }
                    i += 1;
                }
                if (height % 2) == 1 {
                    for c in 0..NB_ELTS_V8 {
                        let s = tmp.add((i as usize * 2) * NB_ELTS_V8 + c);
                        *s += (*tmp.add(((1 + (i - 1) * 2) as usize) * NB_ELTS_V8 + c)
                            + *tmp.add(((1 + (i - 1) * 2) as usize) * NB_ELTS_V8 + c)
                            + 2)
                            >> 2;
                    }
                }
            }
        } else if height == 1 {
            for c in 0..NB_ELTS_V8 {
                *tmp.add(c) *= 2;
            }
        } else {
            for c in 0..NB_ELTS_V8 {
                *tmp.add(c) -= *tmp.add(NB_ELTS_V8 + c);
            }
            let mut i = 1;
            while i < sn {
                for c in 0..NB_ELTS_V8 {
                    let s = tmp.add((i as usize * 2) * NB_ELTS_V8 + c);
                    *s -= (*tmp.add(((1 + i * 2) as usize) * NB_ELTS_V8 + c)
                        + *tmp.add(((1 + (i - 1) * 2) as usize) * NB_ELTS_V8 + c))
                        >> 1;
                }
                i += 1;
            }
            if (height % 2) == 1 {
                for c in 0..NB_ELTS_V8 {
                    let s = tmp.add((i as usize * 2) * NB_ELTS_V8 + c);
                    *s -= *tmp.add(((1 + (i - 1) * 2) as usize) * NB_ELTS_V8 + c);
                }
            }
            i = 0;
            while i + 1 < dn {
                for c in 0..NB_ELTS_V8 {
                    let d = tmp.add(((1 + i * 2) as usize) * NB_ELTS_V8 + c);
                    *d += (*tmp.add((i as usize * 2) * NB_ELTS_V8 + c)
                        + *tmp.add((((i + 1) * 2) as usize) * NB_ELTS_V8 + c)
                        + 2)
                        >> 2;
                }
                i += 1;
            }
            if height.is_multiple_of(2) {
                for c in 0..NB_ELTS_V8 {
                    let d = tmp.add(((1 + i * 2) as usize) * NB_ELTS_V8 + c);
                    *d += (*tmp.add((i as usize * 2) * NB_ELTS_V8 + c)
                        + *tmp.add((i as usize * 2) * NB_ELTS_V8 + c)
                        + 2)
                        >> 2;
                }
            }
        }

        opj_dwt_deinterleave_v_cols(
            core::slice::from_raw_parts(tmp, height as usize * NB_ELTS_V8),
            core::slice::from_raw_parts_mut(
                array,
                (height as usize).saturating_sub(1) * stride_width as usize + cols as usize,
            ),
            dn as i32,
            sn as i32,
            stride_width,
            if even { 0 } else { 1 },
            cols,
        );
    }
}

/// Original C function: `opj_v8dwt_encode_step1` (openjpeg/src/lib/openjp2/dwt.c:1793).
pub fn opj_v8dwt_encode_step1(w: &mut [f32], fw: usize, end: u32, cst: f32) {
    for i in 0..end {
        for c in 0..NB_ELTS_V8 {
            w[fw + i as usize * 2 * NB_ELTS_V8 + c] *= cst;
        }
    }
}

/// Original C function: `opj_v8dwt_encode_step2` (openjpeg/src/lib/openjp2/dwt.c:1816).
pub fn opj_v8dwt_encode_step2(w: &mut [f32], fl: usize, mut fw: usize, end: u32, m: u32, cst: f32) {
    const N: usize = NB_ELTS_V8;
    let imax = end.min(m);
    if imax > 0 {
        for c in 0..N {
            w[fw - N + c] += (w[fl + c] + w[fw + c]) * cst;
        }
        fw += 2 * N;
        let mut i = 1;
        while i < imax {
            for c in 0..N {
                w[fw - N + c] += (w[fw - 2 * N + c] + w[fw + c]) * cst;
            }
            fw += 2 * N;
            i += 1;
        }
    }
    if m < end {
        assert!(m + 1 == end);
        for c in 0..N {
            w[fw - N + c] += (2.0 * w[fw - 2 * N + c]) * cst;
        }
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_v_real` (openjpeg/src/lib/openjp2/dwt.c:1873).
pub unsafe fn opj_dwt_encode_and_deinterleave_v_real(
    array_in: *mut i32,
    tmp_in: *mut i32,
    height: u32,
    even: bool,
    stride_width: u32,
    cols: u32,
) {
    unsafe {
        let array = array_in as *mut f32;
        let tmp = tmp_in as *mut f32;
        let sn = ((height + if even { 1 } else { 0 }) >> 1) as i32;
        let dn = (height - sn as u32) as i32;
        if height == 1 {
            return;
        }

        opj_dwt_fetch_cols_vertical_pass(
            core::slice::from_raw_parts(
                array_in,
                (height as usize).saturating_sub(1) * stride_width as usize + cols as usize,
            ),
            core::slice::from_raw_parts_mut(tmp_in, height as usize * NB_ELTS_V8),
            height,
            stride_width,
            cols,
        );

        let (a, b) = if even {
            (0usize, 1usize)
        } else {
            (1usize, 0usize)
        };
        let tmpw = core::slice::from_raw_parts_mut(tmp, height as usize * NB_ELTS_V8);
        opj_v8dwt_encode_step2(
            tmpw,
            a * NB_ELTS_V8,
            (b + 1) * NB_ELTS_V8,
            dn as u32,
            dn.min(sn - b as i32) as u32,
            OPJ_DWT_ALPHA,
        );
        opj_v8dwt_encode_step2(
            tmpw,
            b * NB_ELTS_V8,
            (a + 1) * NB_ELTS_V8,
            sn as u32,
            sn.min(dn - a as i32) as u32,
            OPJ_DWT_BETA,
        );
        opj_v8dwt_encode_step2(
            tmpw,
            a * NB_ELTS_V8,
            (b + 1) * NB_ELTS_V8,
            dn as u32,
            dn.min(sn - b as i32) as u32,
            OPJ_DWT_GAMMA,
        );
        opj_v8dwt_encode_step2(
            tmpw,
            b * NB_ELTS_V8,
            (a + 1) * NB_ELTS_V8,
            sn as u32,
            sn.min(dn - a as i32) as u32,
            OPJ_DWT_DELTA,
        );
        opj_v8dwt_encode_step1(tmpw, b * NB_ELTS_V8, dn as u32, OPJ_K);
        opj_v8dwt_encode_step1(tmpw, a * NB_ELTS_V8, sn as u32, OPJ_INVK);

        opj_dwt_deinterleave_v_cols(
            core::slice::from_raw_parts(tmp as *const i32, height as usize * NB_ELTS_V8),
            core::slice::from_raw_parts_mut(
                array as *mut i32,
                (height as usize).saturating_sub(1) * stride_width as usize + cols as usize,
            ),
            dn,
            sn,
            stride_width,
            if even { 0 } else { 1 },
            cols,
        );
    }
}

/// Original C function: `opj_dwt_encode_procedure` (openjpeg/src/lib/openjp2/dwt.c:1943).
pub unsafe fn opj_dwt_encode_procedure(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: *mut tcd::opj_tcd_tilecomp,
    p_encode_and_deinterleave_v: opj_encode_and_deinterleave_v_fnptr_type,
    p_encode_and_deinterleave_h_one_row: opj_encode_and_deinterleave_h_one_row_fnptr_type,
) -> Result<(), DwtError> {
    unsafe {
        let w = ((*tilec).x1 - (*tilec).x0) as u32;
        let mut l = (*tilec).numresolutions as i32 - 1;
        let mut l_cur_res = (*tilec).resolutions.add(l as usize);
        let mut l_last_res = l_cur_res.sub(1);
        let num_threads = thread::opj_thread_pool_get_thread_count(tp.map(|tp| tp.as_ref()));
        let tiledp = (*tilec).data;

        let resolutions =
            core::slice::from_raw_parts((*tilec).resolutions, (*tilec).numresolutions as usize);
        let l_data_size = (opj_dwt_max_resolution(resolutions) as usize)
            .checked_mul(NB_ELTS_V8)
            .ok_or(DwtError::BufferSizeOverflow)?;
        let mut bj_storage = vec![0; l_data_size];
        let bj = bj_storage.as_mut_ptr();

        while {
            let old = l;
            l -= 1;
            old != 0
        } {
            let rw = ((*l_cur_res).x1 - (*l_cur_res).x0) as u32;
            let rh = ((*l_cur_res).y1 - (*l_cur_res).y0) as u32;
            let rw1 = ((*l_last_res).x1 - (*l_last_res).x0) as u32;
            let rh1 = ((*l_last_res).y1 - (*l_last_res).y0) as u32;
            let cas_row = (*l_cur_res).x0 & 1;
            let cas_col = (*l_cur_res).y0 & 1;

            let mut sn = rh1 as i32;
            let mut dn = (rh - rh1) as i32;
            if num_threads <= 1 || rw < 2 * NB_ELTS_V8 as u32 {
                let mut j = 0;
                while j + NB_ELTS_V8 as u32 - 1 < rw {
                    p_encode_and_deinterleave_v(
                        tiledp.add(j as usize),
                        bj,
                        rh,
                        cas_col == 0,
                        w,
                        NB_ELTS_V8 as u32,
                    );
                    j += NB_ELTS_V8 as u32;
                }
                if j < rw {
                    p_encode_and_deinterleave_v(
                        tiledp.add(j as usize),
                        bj,
                        rh,
                        cas_col == 0,
                        w,
                        rw - j,
                    );
                }
            } else {
                let mut num_jobs = num_threads as u32;
                if rw < num_jobs {
                    num_jobs = rw;
                }
                let step_j = ((rw / num_jobs) / NB_ELTS_V8 as u32) * NB_ELTS_V8 as u32;
                let mut j = 0;
                while j < num_jobs {
                    let max_j = if j + 1 == num_jobs {
                        rw
                    } else {
                        (j + 1) * step_j
                    };
                    let mut job = Box::new(DwtEncodeVJob {
                        v: DwtLocal {
                            mem: core::ptr::null_mut(),
                            mem_storage: vec![0; l_data_size / size_of::<i32>()],
                            dn,
                            sn,
                            cas: cas_col,
                        },
                        rh,
                        w,
                        tiledp,
                        min_j: j * step_j,
                        max_j,
                        p_encode_and_deinterleave_v,
                    });
                    job.v.mem = job.v.mem_storage.as_mut_ptr();
                    let _ = thread::opj_thread_pool_submit_job(
                        tp.map(|mut tp| tp.as_mut()),
                        opj_dwt_encode_v_func,
                        thread::ThreadJobPayload::DwtEncodeV(job),
                    );
                    j += 1;
                }
                thread::opj_thread_pool_wait_completion(tp.map(|tp| tp.as_ref()), 0);
            }

            sn = rw1 as i32;
            dn = (rw - rw1) as i32;
            if num_threads <= 1 || rh <= 1 {
                let mut j = 0;
                while j < rh {
                    let aj = tiledp.add(j as usize * w as usize);
                    p_encode_and_deinterleave_h_one_row(aj, bj, rw, cas_row == 0);
                    j += 1;
                }
            } else {
                let mut num_jobs = num_threads as u32;
                if rh < num_jobs {
                    num_jobs = rh;
                }
                let step_j = rh / num_jobs;
                let mut j = 0;
                while j < num_jobs {
                    let mut max_j = (j + 1) * step_j;
                    if j == num_jobs - 1 {
                        max_j = rh;
                    }
                    let mut job = Box::new(DwtEncodeHJob {
                        h: DwtLocal {
                            mem: core::ptr::null_mut(),
                            mem_storage: vec![0; l_data_size / size_of::<i32>()],
                            dn,
                            sn,
                            cas: cas_row,
                        },
                        rw,
                        w,
                        tiledp,
                        min_j: j * step_j,
                        max_j,
                        p_function: p_encode_and_deinterleave_h_one_row,
                    });
                    job.h.mem = job.h.mem_storage.as_mut_ptr();
                    let _ = thread::opj_thread_pool_submit_job(
                        tp.map(|mut tp| tp.as_mut()),
                        opj_dwt_encode_h_func,
                        thread::ThreadJobPayload::DwtEncodeH(job),
                    );
                    j += 1;
                }
                thread::opj_thread_pool_wait_completion(tp.map(|tp| tp.as_ref()), 0);
            }

            l_cur_res = l_last_res;
            l_last_res = l_last_res.sub(1);
        }

        Ok(())
    }
}

/// Original C function: `opj_dwt_encode` (openjpeg/src/lib/openjp2/dwt.c:2125).
pub fn opj_dwt_encode(
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
) -> Result<(), DwtError> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    // Safety: opj_dwt_encode_procedure still takes a raw `tilec`; the `&mut`
    // parameter guarantees it is a live, exclusively-borrowed tile component.
    unsafe {
        opj_dwt_encode_procedure(
            thread_pool,
            tilec,
            opj_dwt_encode_and_deinterleave_v,
            opj_dwt_encode_and_deinterleave_h_one_row,
        )
    }
}

/// Original C function: `opj_dwt_decode` (openjpeg/src/lib/openjp2/dwt.c:2136).
pub fn opj_dwt_decode(
    whole_tile_decoding: bool,
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    // Safety: the DWT procedures still take a raw `tilec`; the `&mut` parameter
    // guarantees it is a live, exclusively-borrowed tile component.
    unsafe {
        if whole_tile_decoding {
            opj_dwt_decode_tile(thread_pool, tilec, numres)
        } else {
            opj_dwt_decode_partial_tile(tilec, numres)
        }
    }
}

/// Original C function: `opj_dwt_getnorm` (openjpeg/src/lib/openjp2/dwt.c:2149).
pub fn opj_dwt_getnorm(mut level: u32, orient: u32) -> f64 {
    assert!(orient < 4);
    if orient == 0 && level >= 10 {
        level = 9;
    } else if orient > 0 && level >= 9 {
        level = 8;
    }
    OPJ_DWT_NORMS[orient as usize][level as usize]
}

/// Original C function: `opj_dwt_encode_real` (openjpeg/src/lib/openjp2/dwt.c:2165).
pub fn opj_dwt_encode_real(
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
) -> Result<(), DwtError> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    // Safety: opj_dwt_encode_procedure still takes a raw `tilec`; the `&mut`
    // parameter guarantees it is a live, exclusively-borrowed tile component.
    unsafe {
        opj_dwt_encode_procedure(
            thread_pool,
            tilec,
            opj_dwt_encode_and_deinterleave_v_real,
            opj_dwt_encode_and_deinterleave_h_one_row_real,
        )
    }
}

/// Original C function: `opj_dwt_getnorm_real` (openjpeg/src/lib/openjp2/dwt.c:2176).
pub fn opj_dwt_getnorm_real(mut level: u32, orient: u32) -> f64 {
    assert!(orient < 4);
    if orient == 0 && level >= 10 {
        level = 9;
    } else if orient > 0 && level >= 9 {
        level = 8;
    }
    OPJ_DWT_NORMS_REAL[orient as usize][level as usize]
}

/// Original C function: `opj_dwt_calc_explicit_stepsizes` (openjpeg/src/lib/openjp2/dwt.c:2189).
pub fn opj_dwt_calc_explicit_stepsizes(tccp: &mut j2k::opj_tccp, prec: u32) {
    let numbands = 3 * tccp.numresolutions - 2;
    tccp.stepsizes_storage
        .resize(numbands as usize, j2k::opj_stepsize::default());
    tccp.stepsizes = tccp.stepsizes_storage.as_mut_ptr();
    let mut bandno = 0;
    while bandno < numbands {
        let resno = if bandno == 0 {
            0
        } else {
            ((bandno - 1) / 3) + 1
        };
        let orient = if bandno == 0 {
            0
        } else {
            ((bandno - 1) % 3) + 1
        };
        let level = tccp.numresolutions - 1 - resno;
        let gain = if tccp.qmfbid == 0 {
            0
        } else if orient == 0 {
            0
        } else if orient == 1 || orient == 2 {
            1
        } else {
            2
        };
        let stepsize = if tccp.qntsty == 0 {
            1.0
        } else {
            let norm = opj_dwt_getnorm_real(level, orient);
            ((1u32 << gain) as f64) / norm
        };
        opj_dwt_encode_stepsize(
            (stepsize * 8192.0).floor() as i32,
            (prec + gain) as i32,
            &mut tccp.stepsizes_storage[bandno as usize],
        );
        bandno += 1;
    }
}

/// Original C function: `opj_dwt_max_resolution` (openjpeg/src/lib/openjp2/dwt.c:2216).
pub fn opj_dwt_max_resolution(resolutions: &[tcd::opj_tcd_resolution]) -> u32 {
    resolutions
        .iter()
        .skip(1)
        .map(|resolution| {
            let w = (resolution.x1 - resolution.x0) as u32;
            let h = (resolution.y1 - resolution.y0) as u32;
            w.max(h)
        })
        .max()
        .unwrap_or(0)
}

/// Original C function: `opj_dwt_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c:2242).
pub unsafe fn opj_dwt_decode_h_func(payload: thread::ThreadJobPayload, tls: &mut thread::RustTls) {
    unsafe {
        let _ = tls;
        let thread::ThreadJobPayload::DwtDecodeH(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt_decode_h_func");
        };
        job.h.mem = job.h.mem_storage.as_mut_ptr();
        let mut j = job.min_j;
        while j < job.max_j {
            opj_idwt53_h(&job.h, job.tiledp.add(j as usize * job.w as usize));
            j += 1;
        }
    }
}

/// Original C function: `opj_dwt_decode_v_func` (openjpeg/src/lib/openjp2/dwt.c:2266).
pub unsafe fn opj_dwt_decode_v_func(payload: thread::ThreadJobPayload, tls: &mut thread::RustTls) {
    unsafe {
        let _ = tls;
        let thread::ThreadJobPayload::DwtDecodeV(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt_decode_v_func");
        };
        job.v.mem = job.v.mem_storage.as_mut_ptr();
        let mut j = job.min_j;
        while j + PARALLEL_COLS_53 as u32 <= job.max_j {
            opj_idwt53_v(
                &job.v,
                job.tiledp.add(j as usize),
                job.w as usize,
                PARALLEL_COLS_53 as i32,
            );
            j += PARALLEL_COLS_53 as u32;
        }
        if j < job.max_j {
            opj_idwt53_v(
                &job.v,
                job.tiledp.add(j as usize),
                job.w as usize,
                (job.max_j - j) as i32,
            );
        }
    }
}

/// Original C function: `opj_dwt_decode_tile` (openjpeg/src/lib/openjp2/dwt.c:2290).
pub unsafe fn opj_dwt_decode_tile(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: *mut tcd::opj_tcd_tilecomp,
    mut numres: u32,
) -> Result<(), DwtError> {
    unsafe {
        let mut h = DwtLocal::default();
        let mut v = DwtLocal::default();
        let mut tr = (*tilec).resolutions;
        let mut rw = ((*tr).x1 - (*tr).x0) as u32;
        let mut rh = ((*tr).y1 - (*tr).y0) as u32;
        let w = ((*(*tilec)
            .resolutions
            .add((*tilec).minimum_num_resolutions as usize - 1))
        .x1 - (*(*tilec)
            .resolutions
            .add((*tilec).minimum_num_resolutions as usize - 1))
        .x0) as u32;

        if numres == 1 || w == 0 {
            return Ok(());
        }
        let num_threads = thread::opj_thread_pool_get_thread_count(tp.map(|tp| tp.as_ref()));
        let resolutions = core::slice::from_raw_parts(tr, numres as usize);
        let h_mem_size = (opj_dwt_max_resolution(resolutions) as usize)
            .checked_mul(PARALLEL_COLS_53)
            .ok_or(DwtError::BufferSizeOverflow)?;
        h.mem_storage = vec![0; h_mem_size];
        h.mem = h.mem_storage.as_mut_ptr();
        v.mem = h.mem;

        while {
            numres -= 1;
            numres != 0
        } {
            let tiledp = (*tilec).data;
            tr = tr.add(1);
            h.sn = rw as i32;
            v.sn = rh as i32;
            rw = ((*tr).x1 - (*tr).x0) as u32;
            rh = ((*tr).y1 - (*tr).y0) as u32;
            h.dn = (rw - h.sn as u32) as i32;
            h.cas = (*tr).x0 % 2;

            if num_threads <= 1 || rh <= 1 {
                let mut j = 0;
                while j < rh {
                    opj_idwt53_h(&h, tiledp.add(j as usize * w as usize));
                    j += 1;
                }
            } else {
                let mut num_jobs = num_threads as u32;
                if rh < num_jobs {
                    num_jobs = rh;
                }
                let step_j = rh / num_jobs;
                let mut j = 0;
                while j < num_jobs {
                    let mut max_j = (j + 1) * step_j;
                    if j == num_jobs - 1 {
                        max_j = rh;
                    }
                    let mut job = Box::new(DwtDecodeHJob {
                        h: DwtLocal {
                            mem: core::ptr::null_mut(),
                            mem_storage: vec![0; h_mem_size / size_of::<i32>()],
                            dn: h.dn,
                            sn: h.sn,
                            cas: h.cas,
                        },
                        rw,
                        w,
                        tiledp,
                        min_j: j * step_j,
                        max_j,
                    });
                    job.h.mem = job.h.mem_storage.as_mut_ptr();
                    let _ = thread::opj_thread_pool_submit_job(
                        tp.map(|mut tp| tp.as_mut()),
                        opj_dwt_decode_h_func,
                        thread::ThreadJobPayload::DwtDecodeH(job),
                    );
                    j += 1;
                }
                thread::opj_thread_pool_wait_completion(tp.map(|tp| tp.as_ref()), 0);
            }

            v.dn = (rh - v.sn as u32) as i32;
            v.cas = (*tr).y0 % 2;
            if num_threads <= 1 || rw <= 1 {
                let mut j = 0;
                while j + PARALLEL_COLS_53 as u32 <= rw {
                    opj_idwt53_v(
                        &v,
                        tiledp.add(j as usize),
                        w as usize,
                        PARALLEL_COLS_53 as i32,
                    );
                    j += PARALLEL_COLS_53 as u32;
                }
                if j < rw {
                    opj_idwt53_v(&v, tiledp.add(j as usize), w as usize, (rw - j) as i32);
                }
            } else {
                let mut num_jobs = num_threads as u32;
                if rw < num_jobs {
                    num_jobs = rw;
                }
                let step_j = rw / num_jobs;
                let mut j = 0;
                while j < num_jobs {
                    let mut max_j = (j + 1) * step_j;
                    if j == num_jobs - 1 {
                        max_j = rw;
                    }
                    let mut job = Box::new(DwtDecodeVJob {
                        v: DwtLocal {
                            mem: core::ptr::null_mut(),
                            mem_storage: vec![0; h_mem_size / size_of::<i32>()],
                            dn: v.dn,
                            sn: v.sn,
                            cas: v.cas,
                        },
                        rh,
                        w,
                        tiledp,
                        min_j: j * step_j,
                        max_j,
                    });
                    job.v.mem = job.v.mem_storage.as_mut_ptr();
                    let _ = thread::opj_thread_pool_submit_job(
                        tp.map(|mut tp| tp.as_mut()),
                        opj_dwt_decode_v_func,
                        thread::ThreadJobPayload::DwtDecodeV(job),
                    );
                    j += 1;
                }
                thread::opj_thread_pool_wait_completion(tp.map(|tp| tp.as_ref()), 0);
            }
        }
        Ok(())
    }
}

/// Original C function: `opj_dwt_interleave_partial_h` (openjpeg/src/lib/openjp2/dwt.c:2454).
pub unsafe fn opj_dwt_interleave_partial_h(
    dest: *mut i32,
    cas: i32,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_line: u32,
    sn: u32,
    win_l_x0: u32,
    win_l_x1: u32,
    win_h_x0: u32,
    win_h_x1: u32,
) {
    unsafe {
        let win_l_width = win_l_x1 - win_l_x0;
        let win_h_width = win_h_x1 - win_h_x0;
        let win_l_len = if win_l_width == 0 {
            0
        } else {
            ((win_l_width - 1) * 2 + 1) as usize
        };
        let dest_l = core::slice::from_raw_parts_mut(
            dest.add(cas as usize + 2 * win_l_x0 as usize),
            win_l_len,
        );
        let mut ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            win_l_x0,
            sa_line,
            win_l_x1,
            sa_line + 1,
            dest_l,
            2,
            0,
            true,
        );
        assert!(ret.is_ok());
        let win_h_len = if win_h_width == 0 {
            0
        } else {
            ((win_h_width - 1) * 2 + 1) as usize
        };
        let dest_h = core::slice::from_raw_parts_mut(
            dest.add((1 - cas) as usize + 2 * win_h_x0 as usize),
            win_h_len,
        );
        ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            sn + win_h_x0,
            sa_line,
            sn + win_h_x1,
            sa_line + 1,
            dest_h,
            2,
            0,
            true,
        );
        assert!(ret.is_ok());
    }
}

/// Original C function: `opj_dwt_interleave_partial_v` (openjpeg/src/lib/openjp2/dwt.c:2481).
pub unsafe fn opj_dwt_interleave_partial_v(
    dest: *mut i32,
    cas: i32,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_col: u32,
    nb_cols: u32,
    sn: u32,
    win_l_y0: u32,
    win_l_y1: u32,
    win_h_y0: u32,
    win_h_y1: u32,
) {
    unsafe {
        let win_l_height = win_l_y1 - win_l_y0;
        let win_h_height = win_h_y1 - win_h_y0;
        let win_l_len = if win_l_height == 0 || nb_cols == 0 {
            0
        } else {
            ((win_l_height - 1) * 8 + nb_cols) as usize
        };
        let dest_l = core::slice::from_raw_parts_mut(
            dest.add(cas as usize * 4 + 2 * 4 * win_l_y0 as usize),
            win_l_len,
        );
        let mut ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            sa_col,
            win_l_y0,
            sa_col + nb_cols,
            win_l_y1,
            dest_l,
            1,
            2 * 4,
            true,
        );
        assert!(ret.is_ok());
        let win_h_len = if win_h_height == 0 || nb_cols == 0 {
            0
        } else {
            ((win_h_height - 1) * 8 + nb_cols) as usize
        };
        let dest_h = core::slice::from_raw_parts_mut(
            dest.add((1 - cas) as usize * 4 + 2 * 4 * win_h_y0 as usize),
            win_h_len,
        );
        ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            sa_col,
            sn + win_h_y0,
            sa_col + nb_cols,
            sn + win_h_y1,
            dest_h,
            1,
            2 * 4,
            true,
        );
        assert!(ret.is_ok());
    }
}

/// Original C function: `opj_dwt_decode_partial_1` (openjpeg/src/lib/openjp2/dwt.c:2508).
pub unsafe fn opj_dwt_decode_partial_1(
    a: *mut i32,
    dn: i32,
    sn: i32,
    cas: i32,
    win_l_x0: i32,
    win_l_x1: i32,
    win_h_x0: i32,
    win_h_x1: i32,
) {
    unsafe {
        macro_rules! s {
            ($i:expr) => {
                *a.add(($i as usize) * 2)
            };
        }
        macro_rules! d {
            ($i:expr) => {
                *a.add((1 + ($i as usize) * 2) as usize)
            };
        }
        macro_rules! s_ {
            ($i:expr) => {
                if $i < 0 {
                    *a
                } else if $i >= sn {
                    *a.add(((sn - 1) as usize) * 2)
                } else {
                    *a.add(($i as usize) * 2)
                }
            };
        }
        macro_rules! d_ {
            ($i:expr) => {
                if $i < 0 {
                    *a.add(1)
                } else if $i >= dn {
                    *a.add(1 + ((dn - 1) as usize) * 2)
                } else {
                    *a.add(1 + ($i as usize) * 2)
                }
            };
        }
        macro_rules! ss_ {
            ($i:expr) => {
                if $i < 0 {
                    *a
                } else if $i >= dn {
                    *a.add(((dn - 1) as usize) * 2)
                } else {
                    *a.add(($i as usize) * 2)
                }
            };
        }
        macro_rules! dd_ {
            ($i:expr) => {
                if $i < 0 {
                    *a.add(1)
                } else if $i >= sn {
                    *a.add(1 + ((sn - 1) as usize) * 2)
                } else {
                    *a.add(1 + ($i as usize) * 2)
                }
            };
        }

        if cas == 0 {
            if dn > 0 || sn > 1 {
                let mut i = win_l_x0;
                if i < win_l_x1 {
                    s!(i) -= (d_!(i - 1) + d_!(i) + 2) >> 2;
                    i += 1;
                    let mut i_max = win_l_x1;
                    if i_max > dn {
                        i_max = dn;
                    }
                    while i < i_max {
                        s!(i) -= (d!(i - 1) + d!(i) + 2) >> 2;
                        i += 1;
                    }
                    while i < win_l_x1 {
                        s!(i) -= (d_!(i - 1) + d_!(i) + 2) >> 2;
                        i += 1;
                    }
                }

                i = win_h_x0;
                if i < win_h_x1 {
                    let mut i_max = win_h_x1;
                    if i_max >= sn {
                        i_max = sn - 1;
                    }
                    while i < i_max {
                        d!(i) += (s!(i) + s!(i + 1)) >> 1;
                        i += 1;
                    }
                    while i < win_h_x1 {
                        d!(i) += (s_!(i) + s_!(i + 1)) >> 1;
                        i += 1;
                    }
                }
            }
        } else if sn == 0 && dn == 1 {
            s!(0) /= 2;
        } else {
            let mut i = win_l_x0;
            while i < win_l_x1 {
                d!(i) = d!(i).wrapping_sub(ss_!(i).wrapping_add(ss_!(i + 1)).wrapping_add(2) >> 2);
                i += 1;
            }
            i = win_h_x0;
            while i < win_h_x1 {
                s!(i) = s!(i).wrapping_add(dd_!(i).wrapping_add(dd_!(i - 1)) >> 1);
                i += 1;
            }
        }
    }
}

/// Original C function: `opj_dwt_decode_partial_1_parallel` (openjpeg/src/lib/openjp2/dwt.c:2593).
pub unsafe fn opj_dwt_decode_partial_1_parallel(
    a: *mut i32,
    nb_cols: u32,
    dn: i32,
    sn: i32,
    cas: i32,
    win_l_x0: i32,
    win_l_x1: i32,
    win_h_x0: i32,
    win_h_x1: i32,
) {
    unsafe {
        let _ = nb_cols;
        macro_rules! s_off {
            ($i:expr, $off:expr) => {
                *a.add(($i as usize) * 2 * 4 + $off as usize)
            };
        }
        macro_rules! d_off {
            ($i:expr, $off:expr) => {
                *a.add((1 + ($i as usize) * 2) * 4 + $off as usize)
            };
        }
        macro_rules! s__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    *a.add($off as usize)
                } else if $i >= sn {
                    *a.add(((sn - 1) as usize) * 2 * 4 + $off as usize)
                } else {
                    *a.add(($i as usize) * 2 * 4 + $off as usize)
                }
            };
        }
        macro_rules! d__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    *a.add(4 + $off as usize)
                } else if $i >= dn {
                    *a.add((1 + ((dn - 1) as usize) * 2) * 4 + $off as usize)
                } else {
                    *a.add((1 + ($i as usize) * 2) * 4 + $off as usize)
                }
            };
        }
        macro_rules! ss__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    *a.add($off as usize)
                } else if $i >= dn {
                    *a.add(((dn - 1) as usize) * 2 * 4 + $off as usize)
                } else {
                    *a.add(($i as usize) * 2 * 4 + $off as usize)
                }
            };
        }
        macro_rules! dd__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    *a.add(4 + $off as usize)
                } else if $i >= sn {
                    *a.add((1 + ((sn - 1) as usize) * 2) * 4 + $off as usize)
                } else {
                    *a.add((1 + ($i as usize) * 2) * 4 + $off as usize)
                }
            };
        }

        if cas == 0 {
            if dn > 0 || sn > 1 {
                let mut i = win_l_x0;
                if i < win_l_x1 {
                    for off in 0..4 {
                        s_off!(i, off) -= (d__off!(i - 1, off) + d__off!(i, off) + 2) >> 2;
                    }
                    i += 1;
                    let mut i_max = win_l_x1;
                    if i_max > dn {
                        i_max = dn;
                    }
                    while i < i_max {
                        for off in 0..4 {
                            s_off!(i, off) -= (d_off!(i - 1, off) + d_off!(i, off) + 2) >> 2;
                        }
                        i += 1;
                    }
                    while i < win_l_x1 {
                        for off in 0..4 {
                            s_off!(i, off) -= (d__off!(i - 1, off) + d__off!(i, off) + 2) >> 2;
                        }
                        i += 1;
                    }
                }

                i = win_h_x0;
                if i < win_h_x1 {
                    let mut i_max = win_h_x1;
                    if i_max >= sn {
                        i_max = sn - 1;
                    }
                    while i < i_max {
                        for off in 0..4 {
                            d_off!(i, off) += (s_off!(i, off) + s_off!(i + 1, off)) >> 1;
                        }
                        i += 1;
                    }
                    while i < win_h_x1 {
                        for off in 0..4 {
                            d_off!(i, off) += (s__off!(i, off) + s__off!(i + 1, off)) >> 1;
                        }
                        i += 1;
                    }
                }
            }
        } else if sn == 0 && dn == 1 {
            for off in 0..4 {
                s_off!(0, off) /= 2;
            }
        } else {
            let mut i = win_l_x0;
            while i < win_l_x1 {
                for off in 0..4 {
                    d_off!(i, off) = d_off!(i, off).wrapping_sub(
                        ss__off!(i, off)
                            .wrapping_add(ss__off!(i + 1, off))
                            .wrapping_add(2)
                            >> 2,
                    );
                }
                i += 1;
            }
            i = win_h_x0;
            while i < win_h_x1 {
                for off in 0..4 {
                    s_off!(i, off) = s_off!(i, off)
                        .wrapping_add(dd__off!(i, off).wrapping_add(dd__off!(i - 1, off)) >> 1);
                }
                i += 1;
            }
        }
    }
}

/// Original C function: `opj_dwt_get_band_coordinates` (openjpeg/src/lib/openjp2/dwt.c:2735).
pub fn opj_dwt_get_band_coordinates(
    tilec: &tcd::opj_tcd_tilecomp,
    resno: u32,
    bandno: u32,
    tcx0: u32,
    tcy0: u32,
    tcx1: u32,
    tcy1: u32,
    tbx0: Option<&mut u32>,
    tby0: Option<&mut u32>,
    tbx1: Option<&mut u32>,
    tby1: Option<&mut u32>,
) {
    let nb = if resno == 0 {
        tilec.numresolutions - 1
    } else {
        tilec.numresolutions - resno
    };
    let x0b = bandno & 1;
    let y0b = bandno >> 1;
    let coord = |tc: u32, ob: u32| -> u32 {
        if nb == 0 {
            tc
        } else if tc <= (1u32 << (nb - 1)) * ob {
            0
        } else {
            u64::from(tc - (1u32 << (nb - 1)) * ob).div_ceil(1u64 << nb) as u32
        }
    };
    if let Some(tbx0) = tbx0 {
        *tbx0 = coord(tcx0, x0b);
    }
    if let Some(tby0) = tby0 {
        *tby0 = coord(tcy0, y0b);
    }
    if let Some(tbx1) = tbx1 {
        *tbx1 = coord(tcx1, x0b);
    }
    if let Some(tby1) = tby1 {
        *tby1 = coord(tcy1, y0b);
    }
}

/// Original C function: `opj_dwt_segment_grow` (openjpeg/src/lib/openjp2/dwt.c:2777).
pub fn opj_dwt_segment_grow(filter_width: u32, max_size: u32, start: &mut u32, end: &mut u32) {
    *start = start.saturating_sub(filter_width);
    *end = end.saturating_add(filter_width);
    *end = (*end).min(max_size);
}

/// Original C function: `opj_dwt_init_sparse_array` (openjpeg/src/lib/openjp2/dwt.c:2788).
pub unsafe fn opj_dwt_init_sparse_array(
    tilec: *mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Option<Box<sparse_array::SparseArrayInt32>> {
    unsafe {
        let tr_max = (*tilec).resolutions.add(numres as usize - 1);
        let w = ((*tr_max).x1 - (*tr_max).x0) as u32;
        let h = ((*tr_max).y1 - (*tr_max).y0) as u32;
        let sa = sparse_array::opj_sparse_array_int32_create(w, h, w.min(64), h.min(64));
        let Ok(mut sa) = sa else {
            return None;
        };

        let mut resno = 0;
        while resno < numres {
            let res = (*tilec).resolutions.add(resno as usize);
            let mut bandno = 0;
            while bandno < (*res).numbands {
                let band = (*res).bands.as_mut_ptr().add(bandno as usize);
                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let precinct = (*band).precincts.add(precno as usize);
                    let mut cblkno = 0;
                    while cblkno < (*precinct).cw * (*precinct).ch {
                        let cblk = match (*precinct).cblks {
                            tcd::TcdCblks::Dec(cblks) => cblks.add(cblkno as usize),
                            _ => core::ptr::null_mut(),
                        };
                        if !(*cblk).decoded_data.is_null() {
                            let mut x = ((*cblk).x0 - (*band).x0) as u32;
                            let mut y = ((*cblk).y0 - (*band).y0) as u32;
                            let cblk_w = ((*cblk).x1 - (*cblk).x0) as u32;
                            let cblk_h = ((*cblk).y1 - (*cblk).y0) as u32;
                            if ((*band).bandno & 1) != 0 {
                                let pres = (*tilec).resolutions.add(resno as usize - 1);
                                x += ((*pres).x1 - (*pres).x0) as u32;
                            }
                            if ((*band).bandno & 2) != 0 {
                                let pres = (*tilec).resolutions.add(resno as usize - 1);
                                y += ((*pres).y1 - (*pres).y0) as u32;
                            }
                            let decoded_data = core::slice::from_raw_parts(
                                (*cblk).decoded_data,
                                (cblk_w * cblk_h) as usize,
                            );
                            if sparse_array::opj_sparse_array_int32_write(
                                &mut sa,
                                x,
                                y,
                                x + cblk_w,
                                y + cblk_h,
                                decoded_data,
                                1,
                                cblk_w,
                                true,
                            )
                            .is_err()
                            {
                                return None;
                            }
                        }
                        cblkno += 1;
                    }
                    precno += 1;
                }
                bandno += 1;
            }
            resno += 1;
        }

        Some(sa)
    }
}

/// Original C function: `opj_dwt_decode_partial_tile` (openjpeg/src/lib/openjp2/dwt.c:2844).
pub unsafe fn opj_dwt_decode_partial_tile(
    tilec: *mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    unsafe {
        let mut h = DwtLocal::default();
        let mut v = DwtLocal::default();
        let filter_width = 2u32;
        let mut tr = (*tilec).resolutions;
        let tr_max = (*tilec).resolutions.add(numres as usize - 1);
        let mut rw = ((*tr).x1 - (*tr).x0) as u32;
        let mut rh = ((*tr).y1 - (*tr).y0) as u32;
        let win_tcx0 = (*tilec).win_x0;
        let win_tcy0 = (*tilec).win_y0;
        let win_tcx1 = (*tilec).win_x1;
        let win_tcy1 = (*tilec).win_y1;

        if (*tr_max).x0 == (*tr_max).x1 || (*tr_max).y0 == (*tr_max).y1 {
            return Ok(());
        }

        let sa = opj_dwt_init_sparse_array(tilec, numres);
        let Some(mut sa) = sa else {
            return Err(DwtError::SparseArray);
        };

        if numres == 1 {
            let data_win = core::slice::from_raw_parts_mut(
                (*tilec).data_win,
                (((*tr_max).win_x1 - (*tr_max).win_x0) * ((*tr_max).win_y1 - (*tr_max).win_y0))
                    as usize,
            );
            sparse_array::opj_sparse_array_int32_read(
                &mut sa,
                (*tr_max).win_x0 - (*tr_max).x0 as u32,
                (*tr_max).win_y0 - (*tr_max).y0 as u32,
                (*tr_max).win_x1 - (*tr_max).x0 as u32,
                (*tr_max).win_y1 - (*tr_max).y0 as u32,
                data_win,
                1,
                (*tr_max).win_x1 - (*tr_max).win_x0,
                true,
            )
            .map_err(|_| DwtError::SparseArray)?;
            return Ok(());
        }

        let resolutions = core::slice::from_raw_parts(tr, numres as usize);
        let h_mem_size = (opj_dwt_max_resolution(resolutions) as usize)
            .checked_mul(4)
            .ok_or(DwtError::BufferSizeOverflow)?;
        h.mem_storage = vec![0; h_mem_size];
        h.mem = h.mem_storage.as_mut_ptr();
        v.mem = h.mem;

        let mut resno = 1;
        while resno < numres {
            let mut win_ll_x0 = 0;
            let mut win_ll_y0 = 0;
            let mut win_ll_x1 = 0;
            let mut win_ll_y1 = 0;
            let mut win_hl_x0 = 0;
            let mut win_hl_x1 = 0;
            let mut win_lh_y0 = 0;
            let mut win_lh_y1 = 0;

            tr = tr.add(1);
            h.sn = rw as i32;
            v.sn = rh as i32;

            rw = ((*tr).x1 - (*tr).x0) as u32;
            rh = ((*tr).y1 - (*tr).y0) as u32;

            h.dn = (rw - h.sn as u32) as i32;
            h.cas = (*tr).x0 % 2;
            v.dn = (rh - v.sn as u32) as i32;
            v.cas = (*tr).y0 % 2;

            opj_dwt_get_band_coordinates(
                &*tilec,
                resno,
                0,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                Some(&mut win_ll_x0),
                Some(&mut win_ll_y0),
                Some(&mut win_ll_x1),
                Some(&mut win_ll_y1),
            );
            opj_dwt_get_band_coordinates(
                &*tilec,
                resno,
                1,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                Some(&mut win_hl_x0),
                None,
                Some(&mut win_hl_x1),
                None,
            );
            opj_dwt_get_band_coordinates(
                &*tilec,
                resno,
                2,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                None,
                Some(&mut win_lh_y0),
                None,
                Some(&mut win_lh_y1),
            );

            let tr_ll_x0 = (*tr).bands[1].x0 as u32;
            let tr_ll_y0 = (*tr).bands[0].y0 as u32;
            let tr_hl_x0 = (*tr).bands[0].x0 as u32;
            let tr_lh_y0 = (*tr).bands[1].y0 as u32;

            win_ll_x0 = win_ll_x0.saturating_sub(tr_ll_x0);
            win_ll_y0 = win_ll_y0.saturating_sub(tr_ll_y0);
            win_ll_x1 = win_ll_x1.saturating_sub(tr_ll_x0);
            win_ll_y1 = win_ll_y1.saturating_sub(tr_ll_y0);
            win_hl_x0 = win_hl_x0.saturating_sub(tr_hl_x0);
            win_hl_x1 = win_hl_x1.saturating_sub(tr_hl_x0);
            win_lh_y0 = win_lh_y0.saturating_sub(tr_lh_y0);
            win_lh_y1 = win_lh_y1.saturating_sub(tr_lh_y0);

            opj_dwt_segment_grow(filter_width, h.sn as u32, &mut win_ll_x0, &mut win_ll_x1);
            opj_dwt_segment_grow(filter_width, h.dn as u32, &mut win_hl_x0, &mut win_hl_x1);
            opj_dwt_segment_grow(filter_width, v.sn as u32, &mut win_ll_y0, &mut win_ll_y1);
            opj_dwt_segment_grow(filter_width, v.dn as u32, &mut win_lh_y0, &mut win_lh_y1);

            let (win_tr_x0, win_tr_x1) = if h.cas == 0 {
                (
                    2 * win_ll_x0.min(2 * win_hl_x0 + 1),
                    (2 * win_ll_x1.max(2 * win_hl_x1 + 1)).min(rw),
                )
            } else {
                (
                    2 * win_hl_x0.min(2 * win_ll_x0 + 1),
                    (2 * win_hl_x1.max(2 * win_ll_x1 + 1)).min(rw),
                )
            };
            let (win_tr_y0, win_tr_y1) = if v.cas == 0 {
                (
                    2 * win_ll_y0.min(2 * win_lh_y0 + 1),
                    (2 * win_ll_y1.max(2 * win_lh_y1 + 1)).min(rh),
                )
            } else {
                (
                    2 * win_lh_y0.min(2 * win_ll_y0 + 1),
                    (2 * win_lh_y1.max(2 * win_ll_y1 + 1)).min(rh),
                )
            };

            let mut j = 0;
            while j < rh {
                if (j >= win_ll_y0 && j < win_ll_y1)
                    || (j >= win_lh_y0 + v.sn as u32 && j < win_lh_y1 + v.sn as u32)
                {
                    if win_tr_x1 >= 1 && win_tr_x1 < rw {
                        *h.mem.add((win_tr_x1 - 1) as usize) = 0;
                    }
                    if win_tr_x1 < rw {
                        *h.mem.add(win_tr_x1 as usize) = 0;
                    }
                    opj_dwt_interleave_partial_h(
                        h.mem,
                        h.cas,
                        &mut sa,
                        j,
                        h.sn as u32,
                        win_ll_x0,
                        win_ll_x1,
                        win_hl_x0,
                        win_hl_x1,
                    );
                    opj_dwt_decode_partial_1(
                        h.mem,
                        h.dn,
                        h.sn,
                        h.cas,
                        win_ll_x0 as i32,
                        win_ll_x1 as i32,
                        win_hl_x0 as i32,
                        win_hl_x1 as i32,
                    );
                    let h_row_len = win_tr_x1 - win_tr_x0;
                    let h_row = core::slice::from_raw_parts(
                        h.mem.add(win_tr_x0 as usize),
                        h_row_len as usize,
                    );
                    sparse_array::opj_sparse_array_int32_write(
                        &mut sa,
                        win_tr_x0,
                        j,
                        win_tr_x1,
                        j + 1,
                        h_row,
                        1,
                        0,
                        true,
                    )
                    .map_err(|_| DwtError::SparseArray)?;
                }
                j += 1;
            }

            let mut i = win_tr_x0;
            while i < win_tr_x1 {
                let nb_cols = 4.min(win_tr_x1 - i);
                opj_dwt_interleave_partial_v(
                    v.mem,
                    v.cas,
                    &mut sa,
                    i,
                    nb_cols,
                    v.sn as u32,
                    win_ll_y0,
                    win_ll_y1,
                    win_lh_y0,
                    win_lh_y1,
                );
                opj_dwt_decode_partial_1_parallel(
                    v.mem,
                    nb_cols,
                    v.dn,
                    v.sn,
                    v.cas,
                    win_ll_y0 as i32,
                    win_ll_y1 as i32,
                    win_lh_y0 as i32,
                    win_lh_y1 as i32,
                );
                let v_cols_height = win_tr_y1 - win_tr_y0;
                let v_cols_len = if v_cols_height == 0 || nb_cols == 0 {
                    0
                } else {
                    ((v_cols_height - 1) * 4 + nb_cols) as usize
                };
                let v_cols =
                    core::slice::from_raw_parts(v.mem.add((4 * win_tr_y0) as usize), v_cols_len);
                sparse_array::opj_sparse_array_int32_write(
                    &mut sa,
                    i,
                    win_tr_y0,
                    i + nb_cols,
                    win_tr_y1,
                    v_cols,
                    1,
                    4,
                    true,
                )
                .map_err(|_| DwtError::SparseArray)?;
                i += nb_cols;
            }

            resno += 1;
        }

        let data_win = core::slice::from_raw_parts_mut(
            (*tilec).data_win,
            (((*tr_max).win_x1 - (*tr_max).win_x0) * ((*tr_max).win_y1 - (*tr_max).win_y0))
                as usize,
        );
        sparse_array::opj_sparse_array_int32_read(
            &mut sa,
            (*tr_max).win_x0 - (*tr_max).x0 as u32,
            (*tr_max).win_y0 - (*tr_max).y0 as u32,
            (*tr_max).win_x1 - (*tr_max).x0 as u32,
            (*tr_max).win_y1 - (*tr_max).y0 as u32,
            data_win,
            1,
            (*tr_max).win_x1 - (*tr_max).win_x0,
            true,
        )
        .map_err(|_| DwtError::SparseArray)?;
        Ok(())
    }
}

/// Original C function: `opj_v8dwt_interleave_h` (openjpeg/src/lib/openjp2/dwt.c:3090).
pub unsafe fn opj_v8dwt_interleave_h(
    dwt: *mut V8DwtLocal,
    mut a: *mut f32,
    width: u32,
    remaining_height: u32,
) {
    unsafe {
        let mut bi = (*dwt).wavelet.add((*dwt).cas as usize) as *mut f32;
        let mut x0 = (*dwt).win_l_x0;
        let mut x1 = (*dwt).win_l_x1;

        for _ in 0..2 {
            let mut i = x0;
            while i < x1 {
                let mut j = i;
                let dst = bi.add(i as usize * 2 * NB_ELTS_V8);
                let mut k = 0;
                while k < remaining_height {
                    *dst.add(k as usize) = *a.add(j as usize);
                    j += width;
                    k += 1;
                }
                i += 1;
            }
            bi = (*dwt).wavelet.add((1 - (*dwt).cas) as usize) as *mut f32;
            a = a.add((*dwt).sn as usize);
            x0 = (*dwt).win_h_x0;
            x1 = (*dwt).win_h_x1;
        }
    }
}

/// Original C function: `opj_v8dwt_interleave_partial_h` (openjpeg/src/lib/openjp2/dwt.c:3174).
pub unsafe fn opj_v8dwt_interleave_partial_h(
    dwt: *mut V8DwtLocal,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_line: u32,
    remaining_height: u32,
) {
    unsafe {
        let mut i = 0;
        while i < remaining_height {
            let win_l_width = (*dwt).win_l_x1 - (*dwt).win_l_x0;
            let win_h_width = (*dwt).win_h_x1 - (*dwt).win_h_x0;
            let dest_l_len = if win_l_width == 0 {
                0
            } else {
                ((win_l_width - 1) * 2 * NB_ELTS_V8 as u32 + 1) as usize
            };
            let dest_l = core::slice::from_raw_parts_mut(
                ((*dwt)
                    .wavelet
                    .add((*dwt).cas as usize + 2 * (*dwt).win_l_x0 as usize)
                    as *mut i32)
                    .add(i as usize),
                dest_l_len,
            );
            let mut ret = sparse_array::opj_sparse_array_int32_read(
                sa,
                (*dwt).win_l_x0,
                sa_line + i,
                (*dwt).win_l_x1,
                sa_line + i + 1,
                dest_l,
                2 * NB_ELTS_V8 as u32,
                0,
                true,
            );
            assert!(ret.is_ok());
            let dest_h_len = if win_h_width == 0 {
                0
            } else {
                ((win_h_width - 1) * 2 * NB_ELTS_V8 as u32 + 1) as usize
            };
            let dest_h = core::slice::from_raw_parts_mut(
                ((*dwt)
                    .wavelet
                    .add((1 - (*dwt).cas) as usize + 2 * (*dwt).win_h_x0 as usize)
                    as *mut i32)
                    .add(i as usize),
                dest_h_len,
            );
            ret = sparse_array::opj_sparse_array_int32_read(
                sa,
                (*dwt).sn as u32 + (*dwt).win_h_x0,
                sa_line + i,
                (*dwt).sn as u32 + (*dwt).win_h_x1,
                sa_line + i + 1,
                dest_h,
                2 * NB_ELTS_V8 as u32,
                0,
                true,
            );
            assert!(ret.is_ok());
            i += 1;
        }
    }
}

/// Original C function: `opj_v8dwt_interleave_v` (openjpeg/src/lib/openjp2/dwt.c:3200).
pub unsafe fn opj_v8dwt_interleave_v(
    dwt: *mut V8DwtLocal,
    mut a: *mut f32,
    width: u32,
    nb_elts_read: u32,
) {
    unsafe {
        let mut bi = (*dwt).wavelet.add((*dwt).cas as usize);
        let mut i = (*dwt).win_l_x0;
        while i < (*dwt).win_l_x1 {
            core::ptr::copy_nonoverlapping(
                a.add(i as usize * width as usize),
                (*bi.add(i as usize * 2)).f.as_mut_ptr(),
                nb_elts_read as usize,
            );
            i += 1;
        }
        a = a.add((*dwt).sn as usize * width as usize);
        bi = (*dwt).wavelet.add((1 - (*dwt).cas) as usize);
        i = (*dwt).win_h_x0;
        while i < (*dwt).win_h_x1 {
            core::ptr::copy_nonoverlapping(
                a.add(i as usize * width as usize),
                (*bi.add(i as usize * 2)).f.as_mut_ptr(),
                nb_elts_read as usize,
            );
            i += 1;
        }
    }
}

/// Original C function: `opj_v8dwt_interleave_partial_v` (openjpeg/src/lib/openjp2/dwt.c:3222).
pub unsafe fn opj_v8dwt_interleave_partial_v(
    dwt: *mut V8DwtLocal,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_col: u32,
    nb_elts_read: u32,
) {
    unsafe {
        let win_l_height = (*dwt).win_l_x1 - (*dwt).win_l_x0;
        let win_h_height = (*dwt).win_h_x1 - (*dwt).win_h_x0;
        let dest_l_len = if win_l_height == 0 || nb_elts_read == 0 {
            0
        } else {
            ((win_l_height - 1) * 2 * NB_ELTS_V8 as u32 + nb_elts_read) as usize
        };
        let dest_l = core::slice::from_raw_parts_mut(
            (*dwt)
                .wavelet
                .add((*dwt).cas as usize + 2 * (*dwt).win_l_x0 as usize) as *mut i32,
            dest_l_len,
        );
        let mut ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            sa_col,
            (*dwt).win_l_x0,
            sa_col + nb_elts_read,
            (*dwt).win_l_x1,
            dest_l,
            1,
            2 * NB_ELTS_V8 as u32,
            true,
        );
        assert!(ret.is_ok());
        let dest_h_len = if win_h_height == 0 || nb_elts_read == 0 {
            0
        } else {
            ((win_h_height - 1) * 2 * NB_ELTS_V8 as u32 + nb_elts_read) as usize
        };
        let dest_h = core::slice::from_raw_parts_mut(
            (*dwt)
                .wavelet
                .add((1 - (*dwt).cas) as usize + 2 * (*dwt).win_h_x0 as usize)
                as *mut i32,
            dest_h_len,
        );
        ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            sa_col,
            (*dwt).sn as u32 + (*dwt).win_h_x0,
            sa_col + nb_elts_read,
            (*dwt).sn as u32 + (*dwt).win_h_x1,
            dest_h,
            1,
            2 * NB_ELTS_V8 as u32,
            true,
        );
        assert!(ret.is_ok());
    }
}

// The C SSE/NEON `opj_v8dwt_decode_step{1,2}_{sse,neon}` variants were unused
// scalar-delegating stubs in this translation and have been removed.

/// Original C function: `opj_v8dwt_decode_step1` (openjpeg/src/lib/openjp2/dwt.c:3366).
pub fn opj_v8dwt_decode_step1(w: &mut [V8], off: usize, start: u32, end: u32, c: f32) {
    let mut i = start;
    while i < end {
        let v = &mut w[off + i as usize * 2];
        for j in 0..NB_ELTS_V8 {
            v.f[j] *= c;
        }
        i += 1;
    }
}

/// Original C function: `opj_v8dwt_decode_step2` (openjpeg/src/lib/openjp2/dwt.c:3386).
pub fn opj_v8dwt_decode_step2(
    w: &mut [V8],
    l_off: usize,
    w_off: usize,
    start: u32,
    end: u32,
    m: u32,
    mut c: f32,
) {
    // Indices are in V8 units: each `*mut f32` step of 2*NB_ELTS_V8 == 2 V8s,
    // and `.sub(NB_ELTS_V8)` == the previous V8.
    let mut fl = l_off;
    let mut fw = w_off;
    let imax = end.min(m);
    if start > 0 {
        fw += 2 * start as usize;
        fl = fw - 2;
    }
    let mut i = start;
    while i < imax {
        for j in 0..NB_ELTS_V8 {
            w[fw - 1].f[j] += (w[fl].f[j] + w[fw].f[j]) * c;
        }
        fl = fw;
        fw += 2;
        i += 1;
    }
    if m < end {
        assert!(m + 1 == end);
        c += c;
        for j in 0..NB_ELTS_V8 {
            w[fw - 1].f[j] += w[fl].f[j] * c;
        }
    }
}

/// Original C function: `opj_v8dwt_decode` (openjpeg/src/lib/openjp2/dwt.c:3432).
pub unsafe fn opj_v8dwt_decode(dwt: *mut V8DwtLocal) {
    unsafe {
        let two_inv_k = 1.625_732_4_f32;
        let (dn, sn, cas) = ((*dwt).dn, (*dwt).sn, (*dwt).cas);
        let (win_l_x0, win_l_x1) = ((*dwt).win_l_x0, (*dwt).win_l_x1);
        let (win_h_x0, win_h_x1) = ((*dwt).win_h_x0, (*dwt).win_h_x1);
        let (a, b): (usize, usize) = if cas == 0 {
            if !(dn > 0 || sn > 1) {
                return;
            }
            (0, 1)
        } else {
            if !(sn > 0 || dn > 1) {
                return;
            }
            (1, 0)
        };

        // `wavelet` may alias another local's buffer (e.g. the vertical pass reuses
        // the horizontal buffer), so slice the pointer directly. The interleaved
        // 1-D transform touches indices 0..(dn+sn).
        let w = core::slice::from_raw_parts_mut((*dwt).wavelet, (dn + sn) as usize);
        opj_v8dwt_decode_step1(w, a, win_l_x0, win_l_x1, OPJ_K);
        opj_v8dwt_decode_step1(w, b, win_h_x0, win_h_x1, two_inv_k);
        opj_v8dwt_decode_step2(
            w,
            b,
            a + 1,
            win_l_x0,
            win_l_x1,
            sn.min(dn - a as i32) as u32,
            -OPJ_DWT_DELTA,
        );
        opj_v8dwt_decode_step2(
            w,
            a,
            b + 1,
            win_h_x0,
            win_h_x1,
            dn.min(sn - b as i32) as u32,
            -OPJ_DWT_GAMMA,
        );
        opj_v8dwt_decode_step2(
            w,
            b,
            a + 1,
            win_l_x0,
            win_l_x1,
            sn.min(dn - a as i32) as u32,
            -OPJ_DWT_BETA,
        );
        opj_v8dwt_decode_step2(
            w,
            a,
            b + 1,
            win_h_x0,
            win_h_x1,
            dn.min(sn - b as i32) as u32,
            -OPJ_DWT_ALPHA,
        );
    }
}

/// Original C function: `opj_dwt97_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c:3530).
pub unsafe fn opj_dwt97_decode_h_func(
    payload: thread::ThreadJobPayload,
    tls: &mut thread::RustTls,
) {
    unsafe {
        let _ = tls;
        let thread::ThreadJobPayload::Dwt97DecodeH(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt97_decode_h_func");
        };
        job.h.wavelet = job.h.wavelet_storage.as_mut_ptr();
        let w = job.w;
        assert!((job.nb_rows % NB_ELTS_V8 as u32) == 0);

        let mut aj = job.aj;
        let mut j = 0;
        while j + NB_ELTS_V8 as u32 <= job.nb_rows {
            opj_v8dwt_interleave_h(&mut job.h, aj, job.w, NB_ELTS_V8 as u32);
            opj_v8dwt_decode(&mut job.h);

            let mut k = 0;
            while k < job.rw {
                *aj.add(k as usize) = (*job.h.wavelet.add(k as usize)).f[0];
                *aj.add(k as usize + w as usize) = (*job.h.wavelet.add(k as usize)).f[1];
                *aj.add(k as usize + w as usize * 2) = (*job.h.wavelet.add(k as usize)).f[2];
                *aj.add(k as usize + w as usize * 3) = (*job.h.wavelet.add(k as usize)).f[3];
                k += 1;
            }
            k = 0;
            while k < job.rw {
                *aj.add(k as usize + w as usize * 4) = (*job.h.wavelet.add(k as usize)).f[4];
                *aj.add(k as usize + w as usize * 5) = (*job.h.wavelet.add(k as usize)).f[5];
                *aj.add(k as usize + w as usize * 6) = (*job.h.wavelet.add(k as usize)).f[6];
                *aj.add(k as usize + w as usize * 7) = (*job.h.wavelet.add(k as usize)).f[7];
                k += 1;
            }

            aj = aj.add(w as usize * NB_ELTS_V8);
            j += NB_ELTS_V8 as u32;
        }
    }
}

/// Original C function: `opj_dwt97_decode_v_func` (openjpeg/src/lib/openjp2/dwt.c:3579).
pub unsafe fn opj_dwt97_decode_v_func(
    payload: thread::ThreadJobPayload,
    tls: &mut thread::RustTls,
) {
    unsafe {
        let _ = tls;
        let thread::ThreadJobPayload::Dwt97DecodeV(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt97_decode_v_func");
        };
        job.v.wavelet = job.v.wavelet_storage.as_mut_ptr();
        assert!((job.nb_columns % NB_ELTS_V8 as u32) == 0);

        let mut aj = job.aj;
        let mut j = 0;
        while j + NB_ELTS_V8 as u32 <= job.nb_columns {
            opj_v8dwt_interleave_v(&mut job.v, aj, job.w, NB_ELTS_V8 as u32);
            opj_v8dwt_decode(&mut job.v);

            let mut k = 0;
            while k < job.rh {
                core::ptr::copy_nonoverlapping(
                    job.v.wavelet.add(k as usize) as *const f32,
                    aj.add(k as usize * job.w as usize),
                    NB_ELTS_V8,
                );
                k += 1;
            }
            aj = aj.add(NB_ELTS_V8);
            j += NB_ELTS_V8 as u32;
        }
    }
}

/// Original C function: `opj_dwt_decode_tile_97` (openjpeg/src/lib/openjp2/dwt.c:3612).
pub unsafe fn opj_dwt_decode_tile_97(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: *mut tcd::opj_tcd_tilecomp,
    mut numres: u32,
) -> Result<(), DwtError> {
    unsafe {
        let mut h = V8DwtLocal::default();
        let mut v = V8DwtLocal::default();
        let mut res = (*tilec).resolutions;
        let mut rw = ((*res).x1 - (*res).x0) as u32;
        let mut rh = ((*res).y1 - (*res).y0) as u32;
        let w = ((*(*tilec)
            .resolutions
            .add((*tilec).minimum_num_resolutions as usize - 1))
        .x1 - (*(*tilec)
            .resolutions
            .add((*tilec).minimum_num_resolutions as usize - 1))
        .x0) as u32;
        let num_threads = thread::opj_thread_pool_get_thread_count(tp.map(|tp| tp.as_ref()));

        if numres == 1 {
            return Ok(());
        }

        let resolutions = core::slice::from_raw_parts(res, numres as usize);
        let l_data_size = opj_dwt_max_resolution(resolutions) as usize;
        if l_data_size > usize::MAX / size_of::<V8>() {
            return Err(DwtError::BufferSizeOverflow);
        }
        h.wavelet_storage = vec![V8::default(); l_data_size];
        h.wavelet = h.wavelet_storage.as_mut_ptr();
        v.wavelet = h.wavelet;

        while {
            numres -= 1;
            numres != 0
        } {
            let mut aj = (*tilec).data as *mut f32;
            let mut j;

            h.sn = rw as i32;
            v.sn = rh as i32;
            res = res.add(1);

            rw = ((*res).x1 - (*res).x0) as u32;
            rh = ((*res).y1 - (*res).y0) as u32;

            h.dn = (rw - h.sn as u32) as i32;
            h.cas = (*res).x0 % 2;
            h.win_l_x0 = 0;
            h.win_l_x1 = h.sn as u32;
            h.win_h_x0 = 0;
            h.win_h_x1 = h.dn as u32;

            if num_threads <= 1 || rh < 2 * NB_ELTS_V8 as u32 {
                j = 0;
                while j + (NB_ELTS_V8 as u32 - 1) < rh {
                    opj_v8dwt_interleave_h(&mut h, aj, w, NB_ELTS_V8 as u32);
                    opj_v8dwt_decode(&mut h);

                    let mut k = 0;
                    while k < rw {
                        *aj.add(k as usize) = (*h.wavelet.add(k as usize)).f[0];
                        *aj.add(k as usize + w as usize) = (*h.wavelet.add(k as usize)).f[1];
                        *aj.add(k as usize + w as usize * 2) = (*h.wavelet.add(k as usize)).f[2];
                        *aj.add(k as usize + w as usize * 3) = (*h.wavelet.add(k as usize)).f[3];
                        k += 1;
                    }
                    k = 0;
                    while k < rw {
                        *aj.add(k as usize + w as usize * 4) = (*h.wavelet.add(k as usize)).f[4];
                        *aj.add(k as usize + w as usize * 5) = (*h.wavelet.add(k as usize)).f[5];
                        *aj.add(k as usize + w as usize * 6) = (*h.wavelet.add(k as usize)).f[6];
                        *aj.add(k as usize + w as usize * 7) = (*h.wavelet.add(k as usize)).f[7];
                        k += 1;
                    }

                    aj = aj.add(w as usize * NB_ELTS_V8);
                    j += NB_ELTS_V8 as u32;
                }
            } else {
                let mut num_jobs = num_threads as u32;
                if (rh / NB_ELTS_V8 as u32) < num_jobs {
                    num_jobs = rh / NB_ELTS_V8 as u32;
                }
                let step_j = ((rh / num_jobs) / NB_ELTS_V8 as u32) * NB_ELTS_V8 as u32;
                j = 0;
                while j < num_jobs {
                    let nb_rows = if j + 1 == num_jobs {
                        (rh & !(NB_ELTS_V8 as u32 - 1)) - j * step_j
                    } else {
                        step_j
                    };
                    let mut job = Box::new(Dwt97DecodeHJob {
                        h: V8DwtLocal {
                            wavelet: core::ptr::null_mut(),
                            wavelet_storage: vec![V8::default(); l_data_size],
                            dn: h.dn,
                            sn: h.sn,
                            cas: h.cas,
                            win_l_x0: h.win_l_x0,
                            win_l_x1: h.win_l_x1,
                            win_h_x0: h.win_h_x0,
                            win_h_x1: h.win_h_x1,
                        },
                        rw,
                        w,
                        aj,
                        nb_rows,
                    });
                    job.h.wavelet = job.h.wavelet_storage.as_mut_ptr();
                    aj = aj.add(w as usize * nb_rows as usize);
                    let _ = thread::opj_thread_pool_submit_job(
                        tp.map(|mut tp| tp.as_mut()),
                        opj_dwt97_decode_h_func,
                        thread::ThreadJobPayload::Dwt97DecodeH(job),
                    );
                    j += 1;
                }
                thread::opj_thread_pool_wait_completion(tp.map(|tp| tp.as_ref()), 0);
                j = rh & !(NB_ELTS_V8 as u32 - 1);
            }

            if j < rh {
                opj_v8dwt_interleave_h(&mut h, aj, w, rh - j);
                opj_v8dwt_decode(&mut h);
                let mut k = 0;
                while k < rw {
                    let mut l = 0;
                    while l < rh - j {
                        *aj.add(k as usize + w as usize * l as usize) =
                            (*h.wavelet.add(k as usize)).f[l as usize];
                        l += 1;
                    }
                    k += 1;
                }
            }

            v.dn = (rh - v.sn as u32) as i32;
            v.cas = (*res).y0 % 2;
            v.win_l_x0 = 0;
            v.win_l_x1 = v.sn as u32;
            v.win_h_x0 = 0;
            v.win_h_x1 = v.dn as u32;

            aj = (*tilec).data as *mut f32;
            if num_threads <= 1 || rw < 2 * NB_ELTS_V8 as u32 {
                j = rw;
                while j > NB_ELTS_V8 as u32 - 1 {
                    opj_v8dwt_interleave_v(&mut v, aj, w, NB_ELTS_V8 as u32);
                    opj_v8dwt_decode(&mut v);

                    let mut k = 0;
                    while k < rh {
                        core::ptr::copy_nonoverlapping(
                            v.wavelet.add(k as usize) as *const f32,
                            aj.add(k as usize * w as usize),
                            NB_ELTS_V8,
                        );
                        k += 1;
                    }
                    aj = aj.add(NB_ELTS_V8);
                    j -= NB_ELTS_V8 as u32;
                }
            } else {
                let mut num_jobs = (num_threads as u32) / 2;
                if (rw / NB_ELTS_V8 as u32) < num_jobs {
                    num_jobs = rw / NB_ELTS_V8 as u32;
                }
                let step_j = ((rw / num_jobs) / NB_ELTS_V8 as u32) * NB_ELTS_V8 as u32;
                j = 0;
                while j < num_jobs {
                    let nb_columns = if j + 1 == num_jobs {
                        (rw & !(NB_ELTS_V8 as u32 - 1)) - j * step_j
                    } else {
                        step_j
                    };
                    let mut job = Box::new(Dwt97DecodeVJob {
                        v: V8DwtLocal {
                            wavelet: core::ptr::null_mut(),
                            wavelet_storage: vec![V8::default(); l_data_size],
                            dn: v.dn,
                            sn: v.sn,
                            cas: v.cas,
                            win_l_x0: v.win_l_x0,
                            win_l_x1: v.win_l_x1,
                            win_h_x0: v.win_h_x0,
                            win_h_x1: v.win_h_x1,
                        },
                        rh,
                        w,
                        aj,
                        nb_columns,
                    });
                    job.v.wavelet = job.v.wavelet_storage.as_mut_ptr();
                    aj = aj.add(nb_columns as usize);
                    let _ = thread::opj_thread_pool_submit_job(
                        tp.map(|mut tp| tp.as_mut()),
                        opj_dwt97_decode_v_func,
                        thread::ThreadJobPayload::Dwt97DecodeV(job),
                    );
                    j += 1;
                }
                thread::opj_thread_pool_wait_completion(tp.map(|tp| tp.as_ref()), 0);
            }

            if (rw & (NB_ELTS_V8 as u32 - 1)) != 0 {
                let j = rw & (NB_ELTS_V8 as u32 - 1);
                opj_v8dwt_interleave_v(&mut v, aj, w, j);
                opj_v8dwt_decode(&mut v);

                let mut k = 0;
                while k < rh {
                    core::ptr::copy_nonoverlapping(
                        v.wavelet.add(k as usize) as *const f32,
                        aj.add(k as usize * w as usize),
                        j as usize,
                    );
                    k += 1;
                }
            }
        }

        Ok(())
    }
}

/// Original C function: `opj_dwt_decode_partial_97` (openjpeg/src/lib/openjp2/dwt.c:3835).
pub unsafe fn opj_dwt_decode_partial_97(
    tilec: *mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    unsafe {
        let mut h = V8DwtLocal::default();
        let mut v = V8DwtLocal::default();
        let filter_width = 4u32;
        let mut tr = (*tilec).resolutions;
        let tr_max = (*tilec).resolutions.add(numres as usize - 1);
        let mut rw = ((*tr).x1 - (*tr).x0) as u32;
        let mut rh = ((*tr).y1 - (*tr).y0) as u32;
        let win_tcx0 = (*tilec).win_x0;
        let win_tcy0 = (*tilec).win_y0;
        let win_tcx1 = (*tilec).win_x1;
        let win_tcy1 = (*tilec).win_y1;

        if (*tr_max).x0 == (*tr_max).x1 || (*tr_max).y0 == (*tr_max).y1 {
            return Ok(());
        }

        let sa = opj_dwt_init_sparse_array(tilec, numres);
        let Some(mut sa) = sa else {
            return Err(DwtError::SparseArray);
        };

        if numres == 1 {
            let data_win = core::slice::from_raw_parts_mut(
                (*tilec).data_win,
                (((*tr_max).win_x1 - (*tr_max).win_x0) * ((*tr_max).win_y1 - (*tr_max).win_y0))
                    as usize,
            );
            sparse_array::opj_sparse_array_int32_read(
                &mut sa,
                (*tr_max).win_x0 - (*tr_max).x0 as u32,
                (*tr_max).win_y0 - (*tr_max).y0 as u32,
                (*tr_max).win_x1 - (*tr_max).x0 as u32,
                (*tr_max).win_y1 - (*tr_max).y0 as u32,
                data_win,
                1,
                (*tr_max).win_x1 - (*tr_max).win_x0,
                true,
            )
            .map_err(|_| DwtError::SparseArray)?;
            return Ok(());
        }

        let resolutions = core::slice::from_raw_parts(tr, numres as usize);
        let l_data_size = opj_dwt_max_resolution(resolutions) as usize;
        if l_data_size > usize::MAX / size_of::<V8>() {
            return Err(DwtError::BufferSizeOverflow);
        }
        h.wavelet_storage = vec![V8::default(); l_data_size];
        h.wavelet = h.wavelet_storage.as_mut_ptr();
        v.wavelet = h.wavelet;

        let mut resno = 1;
        while resno < numres {
            let mut win_ll_x0 = 0;
            let mut win_ll_y0 = 0;
            let mut win_ll_x1 = 0;
            let mut win_ll_y1 = 0;
            let mut win_hl_x0 = 0;
            let mut win_hl_x1 = 0;
            let mut win_lh_y0 = 0;
            let mut win_lh_y1 = 0;

            tr = tr.add(1);
            h.sn = rw as i32;
            v.sn = rh as i32;

            rw = ((*tr).x1 - (*tr).x0) as u32;
            rh = ((*tr).y1 - (*tr).y0) as u32;

            h.dn = (rw - h.sn as u32) as i32;
            h.cas = (*tr).x0 % 2;
            v.dn = (rh - v.sn as u32) as i32;
            v.cas = (*tr).y0 % 2;

            opj_dwt_get_band_coordinates(
                &*tilec,
                resno,
                0,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                Some(&mut win_ll_x0),
                Some(&mut win_ll_y0),
                Some(&mut win_ll_x1),
                Some(&mut win_ll_y1),
            );
            opj_dwt_get_band_coordinates(
                &*tilec,
                resno,
                1,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                Some(&mut win_hl_x0),
                None,
                Some(&mut win_hl_x1),
                None,
            );
            opj_dwt_get_band_coordinates(
                &*tilec,
                resno,
                2,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                None,
                Some(&mut win_lh_y0),
                None,
                Some(&mut win_lh_y1),
            );

            let tr_ll_x0 = (*tr).bands[1].x0 as u32;
            let tr_ll_y0 = (*tr).bands[0].y0 as u32;
            let tr_hl_x0 = (*tr).bands[0].x0 as u32;
            let tr_lh_y0 = (*tr).bands[1].y0 as u32;

            win_ll_x0 = win_ll_x0.saturating_sub(tr_ll_x0);
            win_ll_y0 = win_ll_y0.saturating_sub(tr_ll_y0);
            win_ll_x1 = win_ll_x1.saturating_sub(tr_ll_x0);
            win_ll_y1 = win_ll_y1.saturating_sub(tr_ll_y0);
            win_hl_x0 = win_hl_x0.saturating_sub(tr_hl_x0);
            win_hl_x1 = win_hl_x1.saturating_sub(tr_hl_x0);
            win_lh_y0 = win_lh_y0.saturating_sub(tr_lh_y0);
            win_lh_y1 = win_lh_y1.saturating_sub(tr_lh_y0);

            opj_dwt_segment_grow(filter_width, h.sn as u32, &mut win_ll_x0, &mut win_ll_x1);
            opj_dwt_segment_grow(filter_width, h.dn as u32, &mut win_hl_x0, &mut win_hl_x1);
            opj_dwt_segment_grow(filter_width, v.sn as u32, &mut win_ll_y0, &mut win_ll_y1);
            opj_dwt_segment_grow(filter_width, v.dn as u32, &mut win_lh_y0, &mut win_lh_y1);

            let (win_tr_x0, win_tr_x1) = if h.cas == 0 {
                (
                    2 * win_ll_x0.min(2 * win_hl_x0 + 1),
                    (2 * win_ll_x1.max(2 * win_hl_x1 + 1)).min(rw),
                )
            } else {
                (
                    2 * win_hl_x0.min(2 * win_ll_x0 + 1),
                    (2 * win_hl_x1.max(2 * win_ll_x1 + 1)).min(rw),
                )
            };
            let (win_tr_y0, win_tr_y1) = if v.cas == 0 {
                (
                    2 * win_ll_y0.min(2 * win_lh_y0 + 1),
                    (2 * win_ll_y1.max(2 * win_lh_y1 + 1)).min(rh),
                )
            } else {
                (
                    2 * win_lh_y0.min(2 * win_ll_y0 + 1),
                    (2 * win_lh_y1.max(2 * win_ll_y1 + 1)).min(rh),
                )
            };

            h.win_l_x0 = win_ll_x0;
            h.win_l_x1 = win_ll_x1;
            h.win_h_x0 = win_hl_x0;
            h.win_h_x1 = win_hl_x1;

            let mut j = 0;
            while j + (NB_ELTS_V8 as u32 - 1) < rh {
                if (j + (NB_ELTS_V8 as u32 - 1) >= win_ll_y0 && j < win_ll_y1)
                    || (j + (NB_ELTS_V8 as u32 - 1) >= win_lh_y0 + v.sn as u32
                        && j < win_lh_y1 + v.sn as u32)
                {
                    opj_v8dwt_interleave_partial_h(
                        &mut h,
                        &mut sa,
                        j,
                        (NB_ELTS_V8 as u32).min(rh - j),
                    );
                    opj_v8dwt_decode(&mut h);
                    let h_wavelet_width = win_tr_x1 - win_tr_x0;
                    let h_wavelet_height = NB_ELTS_V8 as u32;
                    let h_wavelet_len = if h_wavelet_width == 0 || h_wavelet_height == 0 {
                        0
                    } else {
                        ((h_wavelet_height - 1) + (h_wavelet_width - 1) * NB_ELTS_V8 as u32 + 1)
                            as usize
                    };
                    let h_wavelet = core::slice::from_raw_parts(
                        (*h.wavelet.add(win_tr_x0 as usize)).f.as_ptr() as *const i32,
                        h_wavelet_len,
                    );
                    sparse_array::opj_sparse_array_int32_write(
                        &mut sa,
                        win_tr_x0,
                        j,
                        win_tr_x1,
                        j + NB_ELTS_V8 as u32,
                        h_wavelet,
                        NB_ELTS_V8 as u32,
                        1,
                        true,
                    )
                    .map_err(|_| DwtError::SparseArray)?;
                }
                j += NB_ELTS_V8 as u32;
            }

            if j < rh
                && ((j + (NB_ELTS_V8 as u32 - 1) >= win_ll_y0 && j < win_ll_y1)
                    || (j + (NB_ELTS_V8 as u32 - 1) >= win_lh_y0 + v.sn as u32
                        && j < win_lh_y1 + v.sn as u32))
            {
                opj_v8dwt_interleave_partial_h(&mut h, &mut sa, j, rh - j);
                opj_v8dwt_decode(&mut h);
                let remaining = rh - j;
                let h_wavelet_width = win_tr_x1 - win_tr_x0;
                let h_wavelet_len = if h_wavelet_width == 0 || remaining == 0 {
                    0
                } else {
                    ((remaining - 1) + (h_wavelet_width - 1) * NB_ELTS_V8 as u32 + 1) as usize
                };
                let h_wavelet = core::slice::from_raw_parts(
                    (*h.wavelet.add(win_tr_x0 as usize)).f.as_ptr() as *const i32,
                    h_wavelet_len,
                );
                sparse_array::opj_sparse_array_int32_write(
                    &mut sa,
                    win_tr_x0,
                    j,
                    win_tr_x1,
                    rh,
                    h_wavelet,
                    NB_ELTS_V8 as u32,
                    1,
                    true,
                )
                .map_err(|_| DwtError::SparseArray)?;
            }

            v.win_l_x0 = win_ll_y0;
            v.win_l_x1 = win_ll_y1;
            v.win_h_x0 = win_lh_y0;
            v.win_h_x1 = win_lh_y1;

            j = win_tr_x0;
            while j < win_tr_x1 {
                let nb_elts = (NB_ELTS_V8 as u32).min(win_tr_x1 - j);
                opj_v8dwt_interleave_partial_v(&mut v, &mut sa, j, nb_elts);
                opj_v8dwt_decode(&mut v);

                let v_wavelet_height = win_tr_y1 - win_tr_y0;
                let v_wavelet_len = if v_wavelet_height == 0 || nb_elts == 0 {
                    0
                } else {
                    ((v_wavelet_height - 1) * NB_ELTS_V8 as u32 + nb_elts) as usize
                };
                let v_wavelet = core::slice::from_raw_parts(
                    (*h.wavelet.add(win_tr_y0 as usize)).f.as_ptr() as *const i32,
                    v_wavelet_len,
                );
                sparse_array::opj_sparse_array_int32_write(
                    &mut sa,
                    j,
                    win_tr_y0,
                    j + nb_elts,
                    win_tr_y1,
                    v_wavelet,
                    1,
                    NB_ELTS_V8 as u32,
                    true,
                )
                .map_err(|_| DwtError::SparseArray)?;
                j += NB_ELTS_V8 as u32;
            }

            resno += 1;
        }

        let data_win = core::slice::from_raw_parts_mut(
            (*tilec).data_win,
            (((*tr_max).win_x1 - (*tr_max).win_x0) * ((*tr_max).win_y1 - (*tr_max).win_y0))
                as usize,
        );
        sparse_array::opj_sparse_array_int32_read(
            &mut sa,
            (*tr_max).win_x0 - (*tr_max).x0 as u32,
            (*tr_max).win_y0 - (*tr_max).y0 as u32,
            (*tr_max).win_x1 - (*tr_max).x0 as u32,
            (*tr_max).win_y1 - (*tr_max).y0 as u32,
            data_win,
            1,
            (*tr_max).win_x1 - (*tr_max).win_x0,
            true,
        )
        .map_err(|_| DwtError::SparseArray)?;
        Ok(())
    }
}

/// Original C function: `opj_dwt_decode_real` (openjpeg/src/lib/openjp2/dwt.c:4070).
pub fn opj_dwt_decode_real(
    whole_tile_decoding: bool,
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    // Safety: the 9/7 DWT procedures still take a raw `tilec`; the `&mut`
    // parameter guarantees it is a live, exclusively-borrowed tile component.
    unsafe {
        if whole_tile_decoding {
            opj_dwt_decode_tile_97(thread_pool, tilec, numres)
        } else {
            opj_dwt_decode_partial_97(tilec, numres)
        }
    }
}
