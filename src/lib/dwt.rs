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
    ///
    /// KEPT (cannot be replaced by `mem_storage`): this raw pointer does NOT
    /// always alias its own `mem_storage`. In the non-threaded 2D 5-3 paths the
    /// vertical pass reuses the horizontal pass's scratch via `v.mem = h.mem`
    /// (see `opj_dwt_decode_tile`), so `v.mem`
    /// points into a *different* `DwtLocal`'s `mem_storage` while `v.mem_storage`
    /// is left empty. `opj_idwt53_v` reads scratch through this pointer for that
    /// reason. Only the thread-pool jobs self-alias (`mem = mem_storage.as_mut_ptr()`).
    pub mem: *mut i32,
    pub mem_storage: Vec<i32>,
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
}

/// Floating-point 9-7 wavelet vector workspace and active window bounds.
#[derive(Clone, Debug, Default)]
pub struct V8DwtLocal {
    ///
    /// KEPT (cannot be replaced by `wavelet_storage`): same aliasing shape as
    /// `DwtLocal::mem`. In the non-threaded 9-7 paths the vertical pass reuses
    /// the horizontal pass's scratch via `v.wavelet = h.wavelet`, so `v.wavelet`
    /// points into another `V8DwtLocal`'s `wavelet_storage` while
    /// `v.wavelet_storage` is left empty. Only the thread-pool jobs self-alias.
    pub wavelet: *mut V8,
    pub wavelet_storage: Vec<V8>,
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
    pub win_l_x0: u32,
    pub win_l_x1: u32,
    pub win_h_x0: u32,
    pub win_h_x1: u32,
}

/// Fixed-width vector of 9-7 wavelet coefficients.
#[derive(Clone, Copy, Debug, Default)]
pub struct V8 {
    pub f: [f32; NB_ELTS_V8],
}

pub type opj_encode_and_deinterleave_v_fnptr_type = fn(&mut [i32], &mut [i32], u32, bool, u32, u32);
pub type opj_encode_and_deinterleave_h_one_row_fnptr_type = fn(&mut [i32], &mut [i32], u32, bool);

/// Horizontal 5-3 DWT encode job executed by the thread pool.
#[derive(Debug)]
pub struct DwtEncodeHJob {
    pub h: DwtLocal,
    pub rw: u32,
    pub w: u32,
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`,
    /// owned by the tcd — NOT a local `_storage`. Set from `(*tilec).data`, so it
    /// can never be expressed as this job's own owned Vec.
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
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`,
    /// owned by the tcd — NOT a local `_storage`. Set from `(*tilec).data`, so it
    /// can never be expressed as this job's own owned Vec.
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
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`,
    /// owned by the tcd — NOT a local `_storage`. Set from `(*tilec).data`, so it
    /// can never be expressed as this job's own owned Vec.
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
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`,
    /// owned by the tcd — NOT a local `_storage`. Set from `(*tilec).data`, so it
    /// can never be expressed as this job's own owned Vec.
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
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`
    /// (as f32), owned by the tcd — NOT a local `_storage`. `aj_len` records the
    /// in-bounds span, so this can never be expressed as this job's own Vec.
    pub aj: *mut f32,
    /// Number of f32 elements from `aj` to the end of the component buffer.
    pub aj_len: usize,
    pub nb_rows: u32,
}

/// Vertical 9-7 DWT decode job executed over vectorized columns.
#[derive(Debug)]
pub struct Dwt97DecodeVJob {
    pub v: V8DwtLocal,
    pub rh: u32,
    pub w: u32,
    /// KEPT: borrows into the tile-component sample buffer `(*tilec).data`
    /// (as f32), owned by the tcd — NOT a local `_storage`. `aj_len` records the
    /// in-bounds span, so this can never be expressed as this job's own Vec.
    pub aj: *mut f32,
    /// Number of f32 elements from `aj` to the end of the component buffer.
    pub aj_len: usize,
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
///
/// Thin dispatcher: prefers the AVX-512 / AVX2 kernels when available, otherwise
/// falls through to the bit-exact scalar reference. The horizontal reversible
/// 5/3 inverse lifting is data-parallel (each output depends only on input
/// samples plus adjacent evens), so the kernels vectorise the recurrence
/// directly; the head/tail boundary elements are handled with scalar code.
pub fn opj_idwt53_h_cas0(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if std::is_x86_feature_detected!("avx512f") {
            unsafe {
                x86_simd::idwt53_h_cas0_avx512(tmp, sn, len, tiledp);
            }
            return;
        }
        if std::is_x86_feature_detected!("avx2") {
            unsafe {
                x86_simd::idwt53_h_cas0_avx2(tmp, sn, len, tiledp);
            }
            return;
        }
    }
    opj_idwt53_h_cas0_scalar(tmp, sn, len, tiledp);
}

/// Scalar reference for `opj_idwt53_h_cas0`; the SIMD kernels are bit-exact with
/// this. Original C function: `opj_idwt53_h_cas0` (openjpeg/src/lib/openjp2/dwt.c:386, `#else` branch).
pub fn opj_idwt53_h_cas0_scalar(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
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
pub fn opj_idwt53_h(dwt: &mut DwtLocal, tiledp: &mut [i32]) {
    let sn = dwt.sn;
    let len = sn + dwt.dn;
    if dwt.cas == 0 {
        if len > 1 {
            opj_idwt53_h_cas0(
                &mut dwt.mem_storage[..len as usize],
                sn,
                len,
                &mut tiledp[..len as usize],
            );
        }
    } else if len == 1 {
        tiledp[0] /= 2;
    } else if len == 2 {
        let in_even = tiledp[sn as usize];
        let in_odd = tiledp[0];
        dwt.mem_storage[1] = in_odd - ((in_even + 1) >> 1);
        dwt.mem_storage[0] = in_even + dwt.mem_storage[1];
        tiledp[..len as usize].copy_from_slice(&dwt.mem_storage[..len as usize]);
    } else if len > 2 {
        opj_idwt53_h_cas1(
            &mut dwt.mem_storage[..len as usize],
            sn,
            len,
            &mut tiledp[..len as usize],
        );
    }
}

/// Original C function: `opj_idwt53_v_cas0_mcols_SIMD` (openjpeg/src/lib/openjp2/dwt.c:773).
///
/// Dispatches to an SSE2 kernel (pure integer add/sub/arithmetic-shift, bit-exact
/// with the scalar per-column path) when available; otherwise the scalar loop.
pub fn opj_idwt53_v_cas0_mcols_simd(
    tmp: &mut [i32],
    sn: i32,
    len: i32,
    tiledp_col: &mut [i32],
    stride: usize,
) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("sse2") {
        // Safety: sse2 confirmed present.
        unsafe { x86_simd::idwt53_v_cas0_mcols_sse2(tmp, sn, len, tiledp_col, stride) };
        return;
    }
    idwt53_v_cas0_mcols_scalar(tmp, sn, len, tiledp_col, stride);
}

fn idwt53_v_cas0_mcols_scalar(
    tmp: &mut [i32],
    sn: i32,
    len: i32,
    tiledp_col: &mut [i32],
    stride: usize,
) {
    for c in 0..PARALLEL_COLS_53 {
        opj_idwt3_v_cas0(
            &mut tmp[c * len as usize..(c + 1) * len as usize],
            sn,
            len,
            &mut tiledp_col[c..c + (len as usize - 1) * stride + 1],
            stride,
        );
    }
}

/// Original C function: `opj_idwt53_v_cas1_mcols_SIMD` (openjpeg/src/lib/openjp2/dwt.c:880).
///
/// Dispatches to an SSE2 kernel (bit-exact with the scalar per-column path) when
/// available; otherwise the scalar loop.
pub fn opj_idwt53_v_cas1_mcols_simd(
    tmp: &mut [i32],
    sn: i32,
    len: i32,
    tiledp_col: &mut [i32],
    stride: usize,
) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("sse2") {
        // Safety: sse2 confirmed present.
        unsafe { x86_simd::idwt53_v_cas1_mcols_sse2(tmp, sn, len, tiledp_col, stride) };
        return;
    }
    idwt53_v_cas1_mcols_scalar(tmp, sn, len, tiledp_col, stride);
}

fn idwt53_v_cas1_mcols_scalar(
    tmp: &mut [i32],
    sn: i32,
    len: i32,
    tiledp_col: &mut [i32],
    stride: usize,
) {
    for c in 0..PARALLEL_COLS_53 {
        opj_idwt3_v_cas1(
            &mut tmp[c * len as usize..(c + 1) * len as usize],
            sn,
            len,
            &mut tiledp_col[c..c + (len as usize - 1) * stride + 1],
            stride,
        );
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
pub fn opj_idwt53_v(dwt: &DwtLocal, tiledp_col: &mut [i32], stride: usize, nb_cols: i32) {
    let sn = dwt.sn;
    let len = sn + dwt.dn;
    let col_span = |c: usize| c..c + (len as usize - 1) * stride + 1;
    // `dwt.mem` is the shared DWT scratch (in the non-threaded path v.mem aliases
    // h.mem, so it is NOT dwt.mem_storage) — access it via the raw pointer.
    if dwt.cas == 0 {
        if len > 1 && nb_cols == PARALLEL_COLS_53 as i32 {
            // Safety: dwt.mem is the shared scratch, sized for PARALLEL_COLS_53 columns.
            let tmp = unsafe {
                core::slice::from_raw_parts_mut(dwt.mem, PARALLEL_COLS_53 * len as usize)
            };
            opj_idwt53_v_cas0_mcols_simd(tmp, sn, len, tiledp_col, stride);
            return;
        }
        if len > 1 {
            let mem = unsafe { core::slice::from_raw_parts_mut(dwt.mem, len as usize) };
            for c in 0..nb_cols as usize {
                opj_idwt3_v_cas0(mem, sn, len, &mut tiledp_col[col_span(c)], stride);
            }
        }
    } else {
        if len == 1 {
            for c in 0..nb_cols as usize {
                tiledp_col[c] /= 2;
            }
            return;
        }
        if len == 2 {
            let mem = unsafe { core::slice::from_raw_parts_mut(dwt.mem, len as usize) };
            for c in 0..nb_cols as usize {
                let in_even = tiledp_col[c + sn as usize * stride];
                let in_odd = tiledp_col[c];
                mem[1] = in_odd - ((in_even + 1) >> 1);
                mem[0] = in_even + mem[1];
                for i in 0..len as usize {
                    tiledp_col[c + i * stride] = mem[i];
                }
            }
            return;
        }
        if len > 2 && nb_cols == PARALLEL_COLS_53 as i32 {
            // Safety: dwt.mem is the shared scratch, sized for PARALLEL_COLS_53 columns.
            let tmp = unsafe {
                core::slice::from_raw_parts_mut(dwt.mem, PARALLEL_COLS_53 * len as usize)
            };
            opj_idwt53_v_cas1_mcols_simd(tmp, sn, len, tiledp_col, stride);
            return;
        }
        if len > 2 {
            let mem = unsafe { core::slice::from_raw_parts_mut(dwt.mem, len as usize) };
            for c in 0..nb_cols as usize {
                opj_idwt3_v_cas1(mem, sn, len, &mut tiledp_col[col_span(c)], stride);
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
pub fn opj_dwt_encode_and_deinterleave_h_one_row(
    row: &mut [i32],
    tmp: &mut [i32],
    width: u32,
    even: bool,
) {
    let sn = ((width + if even { 1 } else { 0 }) >> 1) as i32;
    let dn = (width - sn as u32) as i32;

    if even {
        if width > 1 {
            let mut i = 0;
            while i < sn - 1 {
                tmp[(sn + i) as usize] = row[(2 * i + 1) as usize]
                    - ((row[(2 * i) as usize] + row[(2 * (i + 1)) as usize]) >> 1);
                i += 1;
            }
            if width.is_multiple_of(2) {
                tmp[(sn + i) as usize] = row[(2 * i + 1) as usize] - row[(2 * i) as usize];
            }
            row[0] += (tmp[sn as usize] + tmp[sn as usize] + 2) >> 2;
            i = 1;
            while i < dn {
                row[i as usize] = row[(2 * i) as usize]
                    + ((tmp[(sn + i - 1) as usize] + tmp[(sn + i) as usize] + 2) >> 2);
                i += 1;
            }
            if (width % 2) == 1 {
                row[i as usize] = row[(2 * i) as usize]
                    + ((tmp[(sn + i - 1) as usize] + tmp[(sn + i - 1) as usize] + 2) >> 2);
            }
            let s = sn as usize;
            row[s..s + dn as usize].copy_from_slice(&tmp[s..s + dn as usize]);
        }
    } else if width == 1 {
        row[0] *= 2;
    } else {
        let mut i = 1;
        tmp[sn as usize] = row[0] - row[1];
        while i < sn {
            tmp[(sn + i) as usize] = row[(2 * i) as usize]
                - ((row[(2 * i + 1) as usize] + row[(2 * (i - 1) + 1) as usize]) >> 1);
            i += 1;
        }
        if (width % 2) == 1 {
            tmp[(sn + i) as usize] = row[(2 * i) as usize] - row[(2 * (i - 1) + 1) as usize];
        }

        i = 0;
        while i < dn - 1 {
            row[i as usize] = row[(2 * i + 1) as usize]
                + ((tmp[(sn + i) as usize] + tmp[(sn + i + 1) as usize] + 2) >> 2);
            i += 1;
        }
        if width.is_multiple_of(2) {
            row[i as usize] = row[(2 * i + 1) as usize]
                + ((tmp[(sn + i) as usize] + tmp[(sn + i) as usize] + 2) >> 2);
        }
        let s = sn as usize;
        row[s..s + dn as usize].copy_from_slice(&tmp[s..s + dn as usize]);
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_h_one_row_real` (openjpeg/src/lib/openjp2/dwt.c:1386).
pub fn opj_dwt_encode_and_deinterleave_h_one_row_real(
    row_in: &mut [i32],
    tmp_in: &mut [i32],
    width: u32,
    even: bool,
) {
    let sn = ((width + if even { 1 } else { 0 }) >> 1) as i32;
    let dn = (width - sn as u32) as i32;
    if width == 1 {
        return;
    }
    let w = width as usize;
    // Bit-copy row -> tmp (f32 copy == i32 copy of the same bits).
    tmp_in[..w].copy_from_slice(&row_in[..w]);
    {
        // Reinterpret the i32 scratch as f32 for the lifting (same size/align);
        // deinterleave below reads it back through the i32 view.
        let tmpf = unsafe { core::slice::from_raw_parts_mut(tmp_in.as_mut_ptr().cast::<f32>(), w) };
        opj_dwt_encode_1_real(tmpf, dn, sn, if even { 0 } else { 1 });
    }
    opj_dwt_deinterleave_h(
        &tmp_in[..w],
        &mut row_in[..w],
        dn,
        sn,
        if even { 0 } else { 1 },
    );
}

/// Original C function: `opj_dwt_encode_h_func` (openjpeg/src/lib/openjp2/dwt.c:1416).
pub fn opj_dwt_encode_h_func(payload: thread::ThreadJobPayload, _tls: &mut thread::RustTls) {
    unsafe {
        let thread::ThreadJobPayload::DwtEncodeH(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt_encode_h_fun");
        };
        job.h.mem = job.h.mem_storage.as_mut_ptr();
        let (rw, w) = (job.rw, job.w);
        let cas0 = job.h.cas == 0;
        let f = job.p_function;
        let mut j = job.min_j;
        while j < job.max_j {
            let aj = core::slice::from_raw_parts_mut(
                job.tiledp.add(j as usize * w as usize),
                rw as usize,
            );
            f(aj, &mut job.h.mem_storage, rw, cas0);
            j += 1;
        }
    }
}

/// Original C function: `opj_dwt_encode_v_func` (openjpeg/src/lib/openjp2/dwt.c:1443).
pub fn opj_dwt_encode_v_func(payload: thread::ThreadJobPayload, _tls: &mut thread::RustTls) {
    unsafe {
        let thread::ThreadJobPayload::DwtEncodeV(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt_encode_v_fun");
        };
        job.v.mem = job.v.mem_storage.as_mut_ptr();
        let (rh, w) = (job.rh, job.w);
        let cas0 = job.v.cas == 0;
        let f = job.p_encode_and_deinterleave_v;
        // Exact extent the encode touches: (height-1) rows of stride `w` plus `cols`.
        let alen = |cols: u32| (rh as usize).saturating_sub(1) * w as usize + cols as usize;
        let mut j = job.min_j;
        while j + NB_ELTS_V8 as u32 - 1 < job.max_j {
            let arr = core::slice::from_raw_parts_mut(
                job.tiledp.add(j as usize),
                alen(NB_ELTS_V8 as u32),
            );
            f(arr, &mut job.v.mem_storage, rh, cas0, w, NB_ELTS_V8 as u32);
            j += NB_ELTS_V8 as u32;
        }
        if j < job.max_j {
            let cols = job.max_j - j;
            let arr = core::slice::from_raw_parts_mut(job.tiledp.add(j as usize), alen(cols));
            f(arr, &mut job.v.mem_storage, rh, cas0, w, cols);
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
pub fn opj_dwt_encode_and_deinterleave_v(
    array: &mut [i32],
    tmp: &mut [i32],
    height: u32,
    even: bool,
    stride_width: u32,
    cols: u32,
) {
    const N: usize = NB_ELTS_V8;
    let sn = (height + if even { 1 } else { 0 }) >> 1;
    let dn = height - sn;
    let array_len = (height as usize).saturating_sub(1) * stride_width as usize + cols as usize;
    let tmp_len = height as usize * N;

    opj_dwt_fetch_cols_vertical_pass(
        &array[..array_len],
        &mut tmp[..tmp_len],
        height,
        stride_width,
        cols,
    );

    if even {
        if height > 1 {
            let mut i = 0;
            while i + 1 < sn {
                for c in 0..N {
                    let d = ((1 + i * 2) as usize) * N + c;
                    let rhs = (tmp[(i as usize * 2) * N + c]
                        + tmp[(((i + 1) * 2) as usize) * N + c])
                        >> 1;
                    tmp[d] -= rhs;
                }
                i += 1;
            }
            if height.is_multiple_of(2) {
                for c in 0..N {
                    let d = ((1 + i * 2) as usize) * N + c;
                    let rhs = tmp[(i as usize * 2) * N + c];
                    tmp[d] -= rhs;
                }
            }
            for c in 0..N {
                let rhs = (tmp[N + c] + tmp[N + c] + 2) >> 2;
                tmp[c] += rhs;
            }
            i = 1;
            while i < dn {
                for c in 0..N {
                    let s = (i as usize * 2) * N + c;
                    let rhs = (tmp[((1 + (i - 1) * 2) as usize) * N + c]
                        + tmp[((1 + i * 2) as usize) * N + c]
                        + 2)
                        >> 2;
                    tmp[s] += rhs;
                }
                i += 1;
            }
            if (height % 2) == 1 {
                for c in 0..N {
                    let s = (i as usize * 2) * N + c;
                    let rhs = (tmp[((1 + (i - 1) * 2) as usize) * N + c]
                        + tmp[((1 + (i - 1) * 2) as usize) * N + c]
                        + 2)
                        >> 2;
                    tmp[s] += rhs;
                }
            }
        }
    } else if height == 1 {
        for c in 0..N {
            tmp[c] *= 2;
        }
    } else {
        for c in 0..N {
            let rhs = tmp[N + c];
            tmp[c] -= rhs;
        }
        let mut i = 1;
        while i < sn {
            for c in 0..N {
                let s = (i as usize * 2) * N + c;
                let rhs = (tmp[((1 + i * 2) as usize) * N + c]
                    + tmp[((1 + (i - 1) * 2) as usize) * N + c])
                    >> 1;
                tmp[s] -= rhs;
            }
            i += 1;
        }
        if (height % 2) == 1 {
            for c in 0..N {
                let s = (i as usize * 2) * N + c;
                let rhs = tmp[((1 + (i - 1) * 2) as usize) * N + c];
                tmp[s] -= rhs;
            }
        }
        i = 0;
        while i + 1 < dn {
            for c in 0..N {
                let d = ((1 + i * 2) as usize) * N + c;
                let rhs =
                    (tmp[(i as usize * 2) * N + c] + tmp[(((i + 1) * 2) as usize) * N + c] + 2)
                        >> 2;
                tmp[d] += rhs;
            }
            i += 1;
        }
        if height.is_multiple_of(2) {
            for c in 0..N {
                let d = ((1 + i * 2) as usize) * N + c;
                let rhs = (tmp[(i as usize * 2) * N + c] + tmp[(i as usize * 2) * N + c] + 2) >> 2;
                tmp[d] += rhs;
            }
        }
    }

    opj_dwt_deinterleave_v_cols(
        &tmp[..tmp_len],
        &mut array[..array_len],
        dn as i32,
        sn as i32,
        stride_width,
        if even { 0 } else { 1 },
        cols,
    );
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
pub fn opj_dwt_encode_and_deinterleave_v_real(
    array_in: &mut [i32],
    tmp_in: &mut [i32],
    height: u32,
    even: bool,
    stride_width: u32,
    cols: u32,
) {
    let sn = ((height + if even { 1 } else { 0 }) >> 1) as i32;
    let dn = (height - sn as u32) as i32;
    if height == 1 {
        return;
    }
    let array_len = (height as usize).saturating_sub(1) * stride_width as usize + cols as usize;
    let tmp_len = height as usize * NB_ELTS_V8;

    opj_dwt_fetch_cols_vertical_pass(
        &array_in[..array_len],
        &mut tmp_in[..tmp_len],
        height,
        stride_width,
        cols,
    );

    {
        let (a, b) = if even {
            (0usize, 1usize)
        } else {
            (1usize, 0usize)
        };
        // Reinterpret the i32 scratch as f32 for the lifting: same size/align,
        // and the deinterleave below reads it back through the i32 view. The
        // f32 view aliases tmp_in but is used only within this block.
        let tmpw =
            unsafe { core::slice::from_raw_parts_mut(tmp_in.as_mut_ptr().cast::<f32>(), tmp_len) };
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
    }

    opj_dwt_deinterleave_v_cols(
        &tmp_in[..tmp_len],
        &mut array_in[..array_len],
        dn,
        sn,
        stride_width,
        if even { 0 } else { 1 },
        cols,
    );
}

/// Original C function: `opj_dwt_encode_procedure` (openjpeg/src/lib/openjp2/dwt.c:1943).
pub fn opj_dwt_encode_procedure(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    p_encode_and_deinterleave_v: opj_encode_and_deinterleave_v_fnptr_type,
    p_encode_and_deinterleave_h_one_row: opj_encode_and_deinterleave_h_one_row_fnptr_type,
) -> Result<(), DwtError> {
    // The `&mut` param guarantees `tilec` is live and exclusively borrowed; the
    // body below still walks it (and its raw `data` buffer) via raw pointers.
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    unsafe {
        let w = ((*tilec).x1 - (*tilec).x0) as u32;
        let mut l = (*tilec).numresolutions as i32 - 1;
        let mut l_cur_res = (*tilec).resolutions_storage.as_mut_ptr().add(l as usize);
        let mut l_last_res = l_cur_res.sub(1);
        let num_threads = thread::opj_thread_pool_get_thread_count(tp.map(|tp| tp.as_ref()));
        let tiledp = (*tilec).data;

        let resolutions = core::slice::from_raw_parts(
            (*tilec).resolutions_storage.as_mut_ptr(),
            (*tilec).numresolutions as usize,
        );
        let l_data_size = (opj_dwt_max_resolution(resolutions) as usize)
            .checked_mul(NB_ELTS_V8)
            .ok_or(DwtError::BufferSizeOverflow)?;
        let mut bj_storage = vec![0; l_data_size];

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
                let alen = |cols: u32| (rh as usize).saturating_sub(1) * w as usize + cols as usize;
                let mut j = 0;
                while j + NB_ELTS_V8 as u32 - 1 < rw {
                    let arr = core::slice::from_raw_parts_mut(
                        tiledp.add(j as usize),
                        alen(NB_ELTS_V8 as u32),
                    );
                    p_encode_and_deinterleave_v(
                        arr,
                        &mut bj_storage,
                        rh,
                        cas_col == 0,
                        w,
                        NB_ELTS_V8 as u32,
                    );
                    j += NB_ELTS_V8 as u32;
                }
                if j < rw {
                    let cols = rw - j;
                    let arr = core::slice::from_raw_parts_mut(tiledp.add(j as usize), alen(cols));
                    p_encode_and_deinterleave_v(arr, &mut bj_storage, rh, cas_col == 0, w, cols);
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
                            mem_storage: vec![0; l_data_size],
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
                    let aj = core::slice::from_raw_parts_mut(
                        tiledp.add(j as usize * w as usize),
                        rw as usize,
                    );
                    p_encode_and_deinterleave_h_one_row(aj, &mut bj_storage, rw, cas_row == 0);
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
                            mem_storage: vec![0; l_data_size],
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
    opj_dwt_encode_procedure(
        thread_pool,
        tilec,
        opj_dwt_encode_and_deinterleave_v,
        opj_dwt_encode_and_deinterleave_h_one_row,
    )
}

/// Original C function: `opj_dwt_decode` (openjpeg/src/lib/openjp2/dwt.c:2136).
pub fn opj_dwt_decode(
    whole_tile_decoding: bool,
    thread_pool: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    if whole_tile_decoding {
        opj_dwt_decode_tile(thread_pool, tilec, numres)
    } else {
        opj_dwt_decode_partial_tile(tilec, numres)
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
    opj_dwt_encode_procedure(
        thread_pool,
        tilec,
        opj_dwt_encode_and_deinterleave_v_real,
        opj_dwt_encode_and_deinterleave_h_one_row_real,
    )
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
pub fn opj_dwt_decode_h_func(payload: thread::ThreadJobPayload, _tls: &mut thread::RustTls) {
    unsafe {
        let thread::ThreadJobPayload::DwtDecodeH(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt_decode_h_fun");
        };
        job.h.mem = job.h.mem_storage.as_mut_ptr();
        let w = job.w as usize;
        let tiledp = core::slice::from_raw_parts_mut(job.tiledp, job.max_j as usize * w);
        let mut j = job.min_j as usize;
        while j < job.max_j as usize {
            opj_idwt53_h(&mut job.h, &mut tiledp[j * w..(j + 1) * w]);
            j += 1;
        }
    }
}

/// Original C function: `opj_dwt_decode_v_func` (openjpeg/src/lib/openjp2/dwt.c:2266).
pub fn opj_dwt_decode_v_func(payload: thread::ThreadJobPayload, _tls: &mut thread::RustTls) {
    unsafe {
        let thread::ThreadJobPayload::DwtDecodeV(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt_decode_v_fun");
        };
        job.v.mem = job.v.mem_storage.as_mut_ptr();
        let w = job.w as usize;
        let len = (job.v.sn + job.v.dn) as usize;
        let tiledp = core::slice::from_raw_parts_mut(job.tiledp, len * w);
        let mut j = job.min_j as usize;
        while j + PARALLEL_COLS_53 <= job.max_j as usize {
            opj_idwt53_v(&job.v, &mut tiledp[j..], w, PARALLEL_COLS_53 as i32);
            j += PARALLEL_COLS_53;
        }
        if j < job.max_j as usize {
            opj_idwt53_v(&job.v, &mut tiledp[j..], w, (job.max_j as usize - j) as i32);
        }
    }
}

/// Original C function: `opj_dwt_decode_tile` (openjpeg/src/lib/openjp2/dwt.c:2290).
pub fn opj_dwt_decode_tile(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    mut numres: u32,
) -> Result<(), DwtError> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    unsafe {
        let mut h = DwtLocal::default();
        let mut v = DwtLocal::default();
        let mut tr = (*tilec).resolutions_storage.as_mut_ptr();
        let mut rw = ((*tr).x1 - (*tr).x0) as u32;
        let mut rh = ((*tr).y1 - (*tr).y0) as u32;
        let w = ((*(*tilec)
            .resolutions_storage
            .as_mut_ptr()
            .add((*tilec).minimum_num_resolutions as usize - 1))
        .x1 - (*(*tilec)
            .resolutions_storage
            .as_mut_ptr()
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
                let w_us = w as usize;
                let tiledp_slice = core::slice::from_raw_parts_mut(tiledp, rh as usize * w_us);
                let mut j = 0usize;
                while j < rh as usize {
                    opj_idwt53_h(&mut h, &mut tiledp_slice[j * w_us..(j + 1) * w_us]);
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
                            mem_storage: vec![0; h_mem_size],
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
                let w_us = w as usize;
                let len = (v.sn + v.dn) as usize;
                let tiledp_v = core::slice::from_raw_parts_mut(tiledp, len * w_us);
                let mut j = 0usize;
                while j + PARALLEL_COLS_53 <= rw as usize {
                    opj_idwt53_v(&v, &mut tiledp_v[j..], w_us, PARALLEL_COLS_53 as i32);
                    j += PARALLEL_COLS_53;
                }
                if j < rw as usize {
                    opj_idwt53_v(&v, &mut tiledp_v[j..], w_us, (rw as usize - j) as i32);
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
                            mem_storage: vec![0; h_mem_size],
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
pub fn opj_dwt_interleave_partial_h(
    dest: &mut [i32],
    cas: i32,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_line: u32,
    sn: u32,
    win_l_x0: u32,
    win_l_x1: u32,
    win_h_x0: u32,
    win_h_x1: u32,
) {
    let win_l_width = win_l_x1 - win_l_x0;
    let win_h_width = win_h_x1 - win_h_x0;
    let win_l_len = if win_l_width == 0 {
        0
    } else {
        ((win_l_width - 1) * 2 + 1) as usize
    };
    // dest_l / dest_h are disjoint (even/odd interleaved) sub-ranges used one
    // after the other, so scoped &mut sub-slices suffice.
    let l_off = cas as usize + 2 * win_l_x0 as usize;
    let dest_l = &mut dest[l_off..l_off + win_l_len];
    let mut ret = sa.read(win_l_x0, sa_line, win_l_x1, sa_line + 1, dest_l, 2, 0, true);
    assert!(ret.is_ok());
    let win_h_len = if win_h_width == 0 {
        0
    } else {
        ((win_h_width - 1) * 2 + 1) as usize
    };
    let h_off = (1 - cas) as usize + 2 * win_h_x0 as usize;
    let dest_h = &mut dest[h_off..h_off + win_h_len];
    ret = sa.read(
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

/// Original C function: `opj_dwt_interleave_partial_v` (openjpeg/src/lib/openjp2/dwt.c:2481).
pub fn opj_dwt_interleave_partial_v(
    dest: &mut [i32],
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
    let win_l_height = win_l_y1 - win_l_y0;
    let win_h_height = win_h_y1 - win_h_y0;
    let win_l_len = if win_l_height == 0 || nb_cols == 0 {
        0
    } else {
        ((win_l_height - 1) * 8 + nb_cols) as usize
    };
    let l_off = cas as usize * 4 + 2 * 4 * win_l_y0 as usize;
    let dest_l = &mut dest[l_off..l_off + win_l_len];
    let mut ret = sa.read(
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
    let h_off = (1 - cas) as usize * 4 + 2 * 4 * win_h_y0 as usize;
    let dest_h = &mut dest[h_off..h_off + win_h_len];
    ret = sa.read(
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

/// Original C function: `opj_dwt_decode_partial_1` (openjpeg/src/lib/openjp2/dwt.c:2508).
pub fn opj_dwt_decode_partial_1(
    a: &mut [i32],
    dn: i32,
    sn: i32,
    cas: i32,
    win_l_x0: i32,
    win_l_x1: i32,
    win_h_x0: i32,
    win_h_x1: i32,
) {
    {
        macro_rules! s {
            ($i:expr) => {
                a[($i as usize) * 2]
            };
        }
        macro_rules! d {
            ($i:expr) => {
                a[1 + ($i as usize) * 2]
            };
        }
        macro_rules! s_ {
            ($i:expr) => {
                if $i < 0 {
                    a[0]
                } else if $i >= sn {
                    a[((sn - 1) as usize) * 2]
                } else {
                    a[($i as usize) * 2]
                }
            };
        }
        macro_rules! d_ {
            ($i:expr) => {
                if $i < 0 {
                    a[1]
                } else if $i >= dn {
                    a[1 + ((dn - 1) as usize) * 2]
                } else {
                    a[1 + ($i as usize) * 2]
                }
            };
        }
        macro_rules! ss_ {
            ($i:expr) => {
                if $i < 0 {
                    a[0]
                } else if $i >= dn {
                    a[((dn - 1) as usize) * 2]
                } else {
                    a[($i as usize) * 2]
                }
            };
        }
        macro_rules! dd_ {
            ($i:expr) => {
                if $i < 0 {
                    a[1]
                } else if $i >= sn {
                    a[1 + ((sn - 1) as usize) * 2]
                } else {
                    a[1 + ($i as usize) * 2]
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
pub fn opj_dwt_decode_partial_1_parallel(
    a: &mut [i32],
    nb_cols: u32,
    dn: i32,
    sn: i32,
    cas: i32,
    win_l_x0: i32,
    win_l_x1: i32,
    win_h_x0: i32,
    win_h_x1: i32,
) {
    {
        let _ = nb_cols;
        macro_rules! s_off {
            ($i:expr, $off:expr) => {
                a[($i as usize) * 2 * 4 + $off as usize]
            };
        }
        macro_rules! d_off {
            ($i:expr, $off:expr) => {
                a[(1 + ($i as usize) * 2) * 4 + $off as usize]
            };
        }
        macro_rules! s__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    a[$off as usize]
                } else if $i >= sn {
                    a[((sn - 1) as usize) * 2 * 4 + $off as usize]
                } else {
                    a[($i as usize) * 2 * 4 + $off as usize]
                }
            };
        }
        macro_rules! d__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    a[4 + $off as usize]
                } else if $i >= dn {
                    a[(1 + ((dn - 1) as usize) * 2) * 4 + $off as usize]
                } else {
                    a[(1 + ($i as usize) * 2) * 4 + $off as usize]
                }
            };
        }
        macro_rules! ss__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    a[$off as usize]
                } else if $i >= dn {
                    a[((dn - 1) as usize) * 2 * 4 + $off as usize]
                } else {
                    a[($i as usize) * 2 * 4 + $off as usize]
                }
            };
        }
        macro_rules! dd__off {
            ($i:expr, $off:expr) => {
                if $i < 0 {
                    a[4 + $off as usize]
                } else if $i >= sn {
                    a[(1 + ((sn - 1) as usize) * 2) * 4 + $off as usize]
                } else {
                    a[(1 + ($i as usize) * 2) * 4 + $off as usize]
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
pub fn opj_dwt_init_sparse_array(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Option<Box<sparse_array::SparseArrayInt32>> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    unsafe {
        let tr_max = (*tilec)
            .resolutions_storage
            .as_mut_ptr()
            .add(numres as usize - 1);
        let w = ((*tr_max).x1 - (*tr_max).x0) as u32;
        let h = ((*tr_max).y1 - (*tr_max).y0) as u32;
        let sa = sparse_array::SparseArrayInt32::create(w, h, w.min(64), h.min(64));
        let Ok(mut sa) = sa else {
            return None;
        };

        let mut resno = 0;
        while resno < numres {
            let res = (*tilec)
                .resolutions_storage
                .as_mut_ptr()
                .add(resno as usize);
            let mut bandno = 0;
            while bandno < (*res).numbands {
                let band = (*res).bands.as_mut_ptr().add(bandno as usize);
                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let precinct = (*band).precincts_storage.as_mut_ptr().add(precno as usize);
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
                                let pres = (*tilec)
                                    .resolutions_storage
                                    .as_mut_ptr()
                                    .add(resno as usize - 1);
                                x += ((*pres).x1 - (*pres).x0) as u32;
                            }
                            if ((*band).bandno & 2) != 0 {
                                let pres = (*tilec)
                                    .resolutions_storage
                                    .as_mut_ptr()
                                    .add(resno as usize - 1);
                                y += ((*pres).y1 - (*pres).y0) as u32;
                            }
                            let decoded_data = core::slice::from_raw_parts(
                                (*cblk).decoded_data,
                                (cblk_w * cblk_h) as usize,
                            );
                            if sa
                                .write(x, y, x + cblk_w, y + cblk_h, decoded_data, 1, cblk_w, true)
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
pub fn opj_dwt_decode_partial_tile(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    unsafe {
        let mut h = DwtLocal::default();
        let mut v = DwtLocal::default();
        let filter_width = 2u32;
        let mut tr = (*tilec).resolutions_storage.as_mut_ptr();
        let tr_max = (*tilec)
            .resolutions_storage
            .as_mut_ptr()
            .add(numres as usize - 1);
        let mut rw = ((*tr).x1 - (*tr).x0) as u32;
        let mut rh = ((*tr).y1 - (*tr).y0) as u32;
        let win_tcx0 = (*tilec).win_x0;
        let win_tcy0 = (*tilec).win_y0;
        let win_tcx1 = (*tilec).win_x1;
        let win_tcy1 = (*tilec).win_y1;

        if (*tr_max).x0 == (*tr_max).x1 || (*tr_max).y0 == (*tr_max).y1 {
            return Ok(());
        }

        let sa = opj_dwt_init_sparse_array(&mut *tilec, numres);
        let Some(mut sa) = sa else {
            return Err(DwtError::SparseArray);
        };

        if numres == 1 {
            let data_win = core::slice::from_raw_parts_mut(
                (*tilec).data_win,
                (((*tr_max).win_x1 - (*tr_max).win_x0) * ((*tr_max).win_y1 - (*tr_max).win_y0))
                    as usize,
            );
            sa.read(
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
        // The horizontal and vertical passes run sequentially. Both must
        // access the same allocation, including the four-column vertical pass.
        let mut scratch = vec![0; h_mem_size];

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
                    (2 * win_ll_x0).min(2 * win_hl_x0 + 1),
                    ((2 * win_ll_x1).max(2 * win_hl_x1 + 1)).min(rw),
                )
            } else {
                (
                    (2 * win_hl_x0).min(2 * win_ll_x0 + 1),
                    ((2 * win_hl_x1).max(2 * win_ll_x1 + 1)).min(rw),
                )
            };
            let (win_tr_y0, win_tr_y1) = if v.cas == 0 {
                (
                    (2 * win_ll_y0).min(2 * win_lh_y0 + 1),
                    ((2 * win_ll_y1).max(2 * win_lh_y1 + 1)).min(rh),
                )
            } else {
                (
                    (2 * win_lh_y0).min(2 * win_ll_y0 + 1),
                    ((2 * win_lh_y1).max(2 * win_ll_y1 + 1)).min(rh),
                )
            };

            let mut j = 0;
            while j < rh {
                if (j >= win_ll_y0 && j < win_ll_y1)
                    || (j >= win_lh_y0 + v.sn as u32 && j < win_lh_y1 + v.sn as u32)
                {
                    if win_tr_x1 >= 1 && win_tr_x1 < rw {
                        scratch[(win_tr_x1 - 1) as usize] = 0;
                    }
                    if win_tr_x1 < rw {
                        scratch[win_tr_x1 as usize] = 0;
                    }
                    opj_dwt_interleave_partial_h(
                        &mut scratch,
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
                        &mut scratch,
                        h.dn,
                        h.sn,
                        h.cas,
                        win_ll_x0 as i32,
                        win_ll_x1 as i32,
                        win_hl_x0 as i32,
                        win_hl_x1 as i32,
                    );
                    let h_row = &scratch[win_tr_x0 as usize..win_tr_x1 as usize];
                    sa.write(win_tr_x0, j, win_tr_x1, j + 1, h_row, 1, 0, true)
                        .map_err(|_| DwtError::SparseArray)?;
                }
                j += 1;
            }

            let mut i = win_tr_x0;
            while i < win_tr_x1 {
                let nb_cols = 4.min(win_tr_x1 - i);
                opj_dwt_interleave_partial_v(
                    &mut scratch,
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
                    &mut scratch,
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
                let start = 4 * win_tr_y0 as usize;
                let v_cols = &scratch[start..start + v_cols_len];
                sa.write(i, win_tr_y0, i + nb_cols, win_tr_y1, v_cols, 1, 4, true)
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
        sa.read(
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
pub fn opj_v8dwt_interleave_h(dwt: &mut V8DwtLocal, a: &[f32], width: u32, remaining_height: u32) {
    // `dwt.wavelet` is a codec-owned scratch buffer accessed via raw pointer
    // (its length is guaranteed by construction); `a` is now a checked slice.
    let dwt: *mut V8DwtLocal = dwt;
    unsafe {
        // Select each subband from the original slice. On odd widths the
        // low-pass band has one more sample than the high-pass band.
        let cas = (*dwt).cas as usize;
        for (parity, a, x0, x1) in [
            (cas, a, (*dwt).win_l_x0, (*dwt).win_l_x1),
            (
                1 - cas,
                &a[(*dwt).sn as usize..],
                (*dwt).win_h_x0,
                (*dwt).win_h_x1,
            ),
        ] {
            let bi = (*dwt).wavelet.add(parity) as *mut f32;
            if remaining_height >= NB_ELTS_V8 as u32 {
                // Fast path: exactly NB_ELTS_V8 (=8) rows, the common case. This
                // is an 8x8 transpose (strided column loads -> contiguous
                // wavelet stores). Done with SSE so the compiler keeps xmm
                // codegen; the scalar loop gets auto-widened by LLVM into an
                // AVX-512 gather that downclocks the core (the C reference stays
                // at SSE). Byte-identical to the scalar transpose.
                #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
                let done = if std::is_x86_feature_detected!("sse") {
                    x86_simd::interleave_h_pass_sse(
                        bi,
                        a.as_ptr(),
                        a.len(),
                        width as usize,
                        x0,
                        x1,
                    );
                    true
                } else {
                    false
                };
                #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
                let done = false;
                if !done {
                    let mut i = x0;
                    while i < x1 {
                        let mut j = i as usize;
                        let dst = bi.add(i as usize * 2 * NB_ELTS_V8);
                        for k in 0..NB_ELTS_V8 {
                            *dst.add(k) = a[j];
                            j += width as usize;
                        }
                        i += 1;
                    }
                }
            } else {
                let mut i = x0;
                while i < x1 {
                    let mut j = i as usize;
                    let dst = bi.add(i as usize * 2 * NB_ELTS_V8);
                    for k in 0..remaining_height as usize {
                        *dst.add(k) = a[j];
                        j += width as usize;
                    }
                    i += 1;
                }
            }
        }
    }
}

/// Original C function: `opj_v8dwt_interleave_partial_h` (openjpeg/src/lib/openjp2/dwt.c:3174).
pub fn opj_v8dwt_interleave_partial_h(
    dwt: &mut V8DwtLocal,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_line: u32,
    remaining_height: u32,
) {
    unsafe {
        let dwt: *mut V8DwtLocal = dwt;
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
            let mut ret = sa.read(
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
            ret = sa.read(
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
pub fn opj_v8dwt_interleave_v(dwt: &mut V8DwtLocal, a: &[f32], width: u32, nb_elts_read: u32) {
    // `dwt.wavelet` is codec-owned scratch (raw, length guaranteed by
    // construction); `a` is a checked slice sub-sliced for each copy.
    let dwt: *mut V8DwtLocal = dwt;
    let nb = nb_elts_read as usize;
    unsafe {
        let mut bi = (*dwt).wavelet.add((*dwt).cas as usize);
        let mut i = (*dwt).win_l_x0;
        while i < (*dwt).win_l_x1 {
            let base = i as usize * width as usize;
            core::ptr::copy_nonoverlapping(
                a[base..base + nb].as_ptr(),
                (*bi.add(i as usize * 2)).f.as_mut_ptr(),
                nb,
            );
            i += 1;
        }
        let a = &a[(*dwt).sn as usize * width as usize..];
        bi = (*dwt).wavelet.add((1 - (*dwt).cas) as usize);
        i = (*dwt).win_h_x0;
        while i < (*dwt).win_h_x1 {
            let base = i as usize * width as usize;
            core::ptr::copy_nonoverlapping(
                a[base..base + nb].as_ptr(),
                (*bi.add(i as usize * 2)).f.as_mut_ptr(),
                nb,
            );
            i += 1;
        }
    }
}

/// Original C function: `opj_v8dwt_interleave_partial_v` (openjpeg/src/lib/openjp2/dwt.c:3222).
pub fn opj_v8dwt_interleave_partial_v(
    dwt: &mut V8DwtLocal,
    sa: &mut sparse_array::SparseArrayInt32,
    sa_col: u32,
    nb_elts_read: u32,
) {
    unsafe {
        let dwt: *mut V8DwtLocal = dwt;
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
        let mut ret = sa.read(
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
        ret = sa.read(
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
///
/// The `_sse` path (openjpeg `opj_v8dwt_decode_step1_sse`) vectorises the two
/// `__m128` halves of each `V8`; it is bit-identical to the scalar multiply.
pub fn opj_v8dwt_decode_step1(w: &mut [V8], off: usize, start: u32, end: u32, c: f32) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("sse") {
        // Safety: sse confirmed present.
        unsafe { x86_simd::v8dwt_decode_step1_sse(w, off, start, end, c) };
        return;
    }
    opj_v8dwt_decode_step1_scalar(w, off, start, end, c);
}

fn opj_v8dwt_decode_step1_scalar(w: &mut [V8], off: usize, start: u32, end: u32, c: f32) {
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
///
/// The `_sse` path (openjpeg `opj_v8dwt_decode_step2_sse`) keeps the exact scalar
/// operation order (`(l + w) * c` then add, no FMA), so it is bit-identical.
pub fn opj_v8dwt_decode_step2(
    w: &mut [V8],
    l_off: usize,
    w_off: usize,
    start: u32,
    end: u32,
    m: u32,
    c: f32,
) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("sse") {
        // Safety: sse confirmed present.
        unsafe { x86_simd::v8dwt_decode_step2_sse(w, l_off, w_off, start, end, m, c) };
        return;
    }
    opj_v8dwt_decode_step2_scalar(w, l_off, w_off, start, end, m, c);
}

fn opj_v8dwt_decode_step2_scalar(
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
pub fn opj_v8dwt_decode(dwt: &mut V8DwtLocal) {
    unsafe {
        let dwt: *mut V8DwtLocal = dwt;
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

/// 9/7 horizontal deinterleave write-back: scatter the 8-wide `wavelet` scratch
/// into 8 consecutive tile rows of stride `w` (`rw` columns each). Dispatches to
/// an SSE transpose to keep xmm codegen; the plain scalar loop is auto-widened
/// by LLVM into an AVX-512 scatter that downclocks the core. Byte-identical
/// either way (pure data movement). `aj` and `wavelet` never overlap.
///
/// # Safety
/// `aj` must be writable for 8 rows of stride `w` covering `rw` columns, and
/// `wavelet` readable for `rw` `V8` elements.
#[inline]
unsafe fn opj_dwt97_deinterleave_h_writeback(
    aj: *mut f32,
    wavelet: *const V8,
    rw: usize,
    w: usize,
) {
    unsafe {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            if std::is_x86_feature_detected!("sse") {
                x86_simd::deinterleave_h_writeback_sse(aj, wavelet, rw, w);
                return;
            }
        }
        let mut k = 0usize;
        while k < rw {
            let v = &*wavelet.add(k);
            for lane in 0..NB_ELTS_V8 {
                *aj.add(k + lane * w) = v.f[lane];
            }
            k += 1;
        }
    }
}

/// Original C function: `opj_dwt97_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c:3530).
pub fn opj_dwt97_decode_h_func(payload: thread::ThreadJobPayload, _tls: &mut thread::RustTls) {
    unsafe {
        let thread::ThreadJobPayload::Dwt97DecodeH(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt97_decode_h_fun");
        };
        job.h.wavelet = job.h.wavelet_storage.as_mut_ptr();
        let w = job.w;
        assert!((job.nb_rows % NB_ELTS_V8 as u32) == 0);

        let mut aj = job.aj;
        let mut j = 0;
        while j + NB_ELTS_V8 as u32 <= job.nb_rows {
            let off = aj.offset_from(job.aj) as usize;
            let a = core::slice::from_raw_parts(aj as *const f32, job.aj_len - off);
            opj_v8dwt_interleave_h(&mut job.h, a, job.w, NB_ELTS_V8 as u32);
            opj_v8dwt_decode(&mut job.h);

            opj_dwt97_deinterleave_h_writeback(aj, job.h.wavelet, job.rw as usize, w as usize);

            aj = aj.add(w as usize * NB_ELTS_V8);
            j += NB_ELTS_V8 as u32;
        }
    }
}

/// Original C function: `opj_dwt97_decode_v_func` (openjpeg/src/lib/openjp2/dwt.c:3579).
pub fn opj_dwt97_decode_v_func(payload: thread::ThreadJobPayload, _tls: &mut thread::RustTls) {
    unsafe {
        let thread::ThreadJobPayload::Dwt97DecodeV(mut job) = payload else {
            panic!("unexpected thread job payload for opj_dwt97_decode_v_fun");
        };
        job.v.wavelet = job.v.wavelet_storage.as_mut_ptr();
        assert!((job.nb_columns % NB_ELTS_V8 as u32) == 0);

        let mut aj = job.aj;
        let mut j = 0;
        while j + NB_ELTS_V8 as u32 <= job.nb_columns {
            let off = aj.offset_from(job.aj) as usize;
            let a = core::slice::from_raw_parts(aj as *const f32, job.aj_len - off);
            opj_v8dwt_interleave_v(&mut job.v, a, job.w, NB_ELTS_V8 as u32);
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
pub fn opj_dwt_decode_tile_97(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tilec: &mut tcd::opj_tcd_tilecomp,
    mut numres: u32,
) -> Result<(), DwtError> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    unsafe {
        let mut h = V8DwtLocal::default();
        let mut v = V8DwtLocal::default();
        let mut res = (*tilec).resolutions_storage.as_mut_ptr();
        let mut rw = ((*res).x1 - (*res).x0) as u32;
        let mut rh = ((*res).y1 - (*res).y0) as u32;
        let w = ((*(*tilec)
            .resolutions_storage
            .as_mut_ptr()
            .add((*tilec).minimum_num_resolutions as usize - 1))
        .x1 - (*(*tilec)
            .resolutions_storage
            .as_mut_ptr()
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

        // The tile-component data buffer, as f32, and its exact element count.
        // `aj` always points into it; interleave reads a sub-slice to the end
        // via `a_slice!(aj)` (all reads were in-bounds of this buffer in C).
        let a_base = (*tilec).data as *const f32;
        let data_len = (*tilec).data_storage.len();
        macro_rules! a_slice {
            ($aj:expr) => {{
                let off = ($aj as *const f32).offset_from(a_base) as usize;
                core::slice::from_raw_parts($aj as *const f32, data_len - off)
            }};
        }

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
                    opj_v8dwt_interleave_h(&mut h, a_slice!(aj), w, NB_ELTS_V8 as u32);
                    opj_v8dwt_decode(&mut h);

                    opj_dwt97_deinterleave_h_writeback(aj, h.wavelet, rw as usize, w as usize);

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
                        aj_len: data_len - (aj as *const f32).offset_from(a_base) as usize,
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
                opj_v8dwt_interleave_h(&mut h, a_slice!(aj), w, rh - j);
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
                    opj_v8dwt_interleave_v(&mut v, a_slice!(aj), w, NB_ELTS_V8 as u32);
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
                        aj_len: data_len - (aj as *const f32).offset_from(a_base) as usize,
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
                opj_v8dwt_interleave_v(&mut v, a_slice!(aj), w, j);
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
pub fn opj_dwt_decode_partial_97(
    tilec: &mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> Result<(), DwtError> {
    let tilec: *mut tcd::opj_tcd_tilecomp = tilec;
    unsafe {
        let mut h = V8DwtLocal::default();
        let mut v = V8DwtLocal::default();
        let filter_width = 4u32;
        let mut tr = (*tilec).resolutions_storage.as_mut_ptr();
        let tr_max = (*tilec)
            .resolutions_storage
            .as_mut_ptr()
            .add(numres as usize - 1);
        let mut rw = ((*tr).x1 - (*tr).x0) as u32;
        let mut rh = ((*tr).y1 - (*tr).y0) as u32;
        let win_tcx0 = (*tilec).win_x0;
        let win_tcy0 = (*tilec).win_y0;
        let win_tcx1 = (*tilec).win_x1;
        let win_tcy1 = (*tilec).win_y1;

        if (*tr_max).x0 == (*tr_max).x1 || (*tr_max).y0 == (*tr_max).y1 {
            return Ok(());
        }

        let sa = opj_dwt_init_sparse_array(&mut *tilec, numres);
        let Some(mut sa) = sa else {
            return Err(DwtError::SparseArray);
        };

        if numres == 1 {
            let data_win = core::slice::from_raw_parts_mut(
                (*tilec).data_win,
                (((*tr_max).win_x1 - (*tr_max).win_x0) * ((*tr_max).win_y1 - (*tr_max).win_y0))
                    as usize,
            );
            sa.read(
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
                    (2 * win_ll_x0).min(2 * win_hl_x0 + 1),
                    ((2 * win_ll_x1).max(2 * win_hl_x1 + 1)).min(rw),
                )
            } else {
                (
                    (2 * win_hl_x0).min(2 * win_ll_x0 + 1),
                    ((2 * win_hl_x1).max(2 * win_ll_x1 + 1)).min(rw),
                )
            };
            let (win_tr_y0, win_tr_y1) = if v.cas == 0 {
                (
                    (2 * win_ll_y0).min(2 * win_lh_y0 + 1),
                    ((2 * win_ll_y1).max(2 * win_lh_y1 + 1)).min(rh),
                )
            } else {
                (
                    (2 * win_lh_y0).min(2 * win_ll_y0 + 1),
                    ((2 * win_lh_y1).max(2 * win_ll_y1 + 1)).min(rh),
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
                    sa.write(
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
                sa.write(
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
                sa.write(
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
        sa.read(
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
    if whole_tile_decoding {
        opj_dwt_decode_tile_97(thread_pool, tilec, numres)
    } else {
        opj_dwt_decode_partial_97(tilec, numres)
    }
}

/// x86 SSE/SSE2 kernels for the vertical 5/3 inverse DWT and the 9/7 float
/// lifting steps.
///
/// Straight translations of the OpenJPEG intrinsic paths (dwt.c), using
/// unaligned load/store since the DWT scratch / tile buffers are not 16-byte
/// aligned here. The 5/3 kernels are pure integer add/sub/arithmetic-shift, so
/// they are bit-exact with the scalar per-column path. The 9/7 kernels vectorise
/// the two `__m128` halves of each `V8` keeping the exact scalar operation order
/// (no FMA), so they are bit-exact with the scalar lifting too. Raw-pointer and
/// intrinsic ops sit in explicit `unsafe` blocks (the crate enforces
/// `deny(unsafe_op_in_unsafe_fn)`).
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod x86_simd {
    use super::{NB_ELTS_V8, PARALLEL_COLS_53, V8};
    #[cfg(target_arch = "x86")]
    use core::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::*;

    /// `s - ((a + b + 2) >> 2)` — vectorised `SUB(s, SAR(ADD3(a, b, two), 2))`.
    #[target_feature(enable = "sse2")]
    #[inline]
    unsafe fn sub_sar2(s: __m128i, a: __m128i, b: __m128i, two: __m128i) -> __m128i {
        _mm_sub_epi32(
            s,
            _mm_srai_epi32(_mm_add_epi32(_mm_add_epi32(a, b), two), 2),
        )
    }

    /// Vertical inverse 5/3 for `PARALLEL_COLS_53` columns, top-most on even
    /// coordinate. Original: `opj_idwt53_v_cas0_mcols_SIMD` (SSE2 path).
    #[target_feature(enable = "sse2")]
    pub unsafe fn idwt53_v_cas0_mcols_sse2(
        tmp: &mut [i32],
        sn: i32,
        len: i32,
        tiledp_col: &mut [i32],
        stride: usize,
    ) {
        assert!(len > 1);
        let sn = sn as usize;
        let len = len as usize;
        let base = tiledp_col.as_mut_ptr();
        let tp = tmp.as_mut_ptr();
        // in_even = &tiledp_col[0]; in_odd = &tiledp_col[sn * stride]
        let odd = sn * stride;
        unsafe {
            let two = _mm_set1_epi32(2);
            let ld = |off: usize| _mm_loadu_si128(base.add(off) as *const __m128i);
            let st = |off: usize, v: __m128i| _mm_storeu_si128(tp.add(off) as *mut __m128i, v);

            let mut s1n_0 = ld(0);
            let mut s1n_1 = ld(4);
            let mut d1n_0 = ld(odd);
            let mut d1n_1 = ld(odd + 4);
            let mut s0n_0 = sub_sar2(s1n_0, d1n_0, d1n_0, two);
            let mut s0n_1 = sub_sar2(s1n_1, d1n_1, d1n_1, two);

            let mut i = 0usize;
            let mut j = 1usize;
            while i + 3 < len {
                let d1c_0 = d1n_0;
                let s0c_0 = s0n_0;
                let d1c_1 = d1n_1;
                let s0c_1 = s0n_1;

                s1n_0 = ld(j * stride);
                s1n_1 = ld(j * stride + 4);
                d1n_0 = ld(odd + j * stride);
                d1n_1 = ld(odd + j * stride + 4);
                s0n_0 = sub_sar2(s1n_0, d1c_0, d1n_0, two);
                s0n_1 = sub_sar2(s1n_1, d1c_1, d1n_1, two);

                st(PARALLEL_COLS_53 * i, s0c_0);
                st(PARALLEL_COLS_53 * i + 4, s0c_1);
                st(
                    PARALLEL_COLS_53 * (i + 1),
                    _mm_add_epi32(d1c_0, _mm_srai_epi32(_mm_add_epi32(s0c_0, s0n_0), 1)),
                );
                st(
                    PARALLEL_COLS_53 * (i + 1) + 4,
                    _mm_add_epi32(d1c_1, _mm_srai_epi32(_mm_add_epi32(s0c_1, s0n_1), 1)),
                );
                i += 2;
                j += 1;
            }

            st(PARALLEL_COLS_53 * i, s0n_0);
            st(PARALLEL_COLS_53 * i + 4, s0n_1);

            if len & 1 != 0 {
                let s = ((len - 1) / 2) * stride;
                let t0 = sub_sar2(ld(s), d1n_0, d1n_0, two);
                st(PARALLEL_COLS_53 * (len - 1), t0);
                st(
                    PARALLEL_COLS_53 * (len - 2),
                    _mm_add_epi32(d1n_0, _mm_srai_epi32(_mm_add_epi32(s0n_0, t0), 1)),
                );
                let t1 = sub_sar2(ld(s + 4), d1n_1, d1n_1, two);
                st(PARALLEL_COLS_53 * (len - 1) + 4, t1);
                st(
                    PARALLEL_COLS_53 * (len - 2) + 4,
                    _mm_add_epi32(d1n_1, _mm_srai_epi32(_mm_add_epi32(s0n_1, t1), 1)),
                );
            } else {
                st(PARALLEL_COLS_53 * (len - 1), _mm_add_epi32(d1n_0, s0n_0));
                st(
                    PARALLEL_COLS_53 * (len - 1) + 4,
                    _mm_add_epi32(d1n_1, s0n_1),
                );
            }

            idwt53_v_final_memcpy(base, tp, len, stride);
        }
    }

    /// Vertical inverse 5/3 for `PARALLEL_COLS_53` columns, top-most on odd
    /// coordinate. Original: `opj_idwt53_v_cas1_mcols_SIMD` (SSE2 path).
    #[target_feature(enable = "sse2")]
    pub unsafe fn idwt53_v_cas1_mcols_sse2(
        tmp: &mut [i32],
        sn: i32,
        len: i32,
        tiledp_col: &mut [i32],
        stride: usize,
    ) {
        assert!(len > 2);
        let sn = sn as usize;
        let len = len as usize;
        let base = tiledp_col.as_mut_ptr();
        let tp = tmp.as_mut_ptr();
        // in_even = &tiledp_col[sn * stride]; in_odd = &tiledp_col[0]
        let even = sn * stride;
        unsafe {
            let two = _mm_set1_epi32(2);
            let ld = |off: usize| _mm_loadu_si128(base.add(off) as *const __m128i);
            let st = |off: usize, v: __m128i| _mm_storeu_si128(tp.add(off) as *mut __m128i, v);

            let mut s1_0 = ld(even + stride);
            let mut dc_0 = sub_sar2(ld(0), ld(even), s1_0, two);
            st(0, _mm_add_epi32(ld(even), dc_0));
            let mut s1_1 = ld(even + stride + 4);
            let mut dc_1 = sub_sar2(ld(4), ld(even + 4), s1_1, two);
            st(4, _mm_add_epi32(ld(even + 4), dc_1));

            let extra = if len & 1 == 0 { 1usize } else { 0 };
            let mut i = 1usize;
            let mut j = 1usize;
            while i + 2 + extra < len {
                let s2_0 = ld(even + (j + 1) * stride);
                let s2_1 = ld(even + (j + 1) * stride + 4);
                let dn_0 = sub_sar2(ld(j * stride), s1_0, s2_0, two);
                let dn_1 = sub_sar2(ld(j * stride + 4), s1_1, s2_1, two);

                st(PARALLEL_COLS_53 * i, dc_0);
                st(PARALLEL_COLS_53 * i + 4, dc_1);
                st(
                    PARALLEL_COLS_53 * (i + 1),
                    _mm_add_epi32(s1_0, _mm_srai_epi32(_mm_add_epi32(dn_0, dc_0), 1)),
                );
                st(
                    PARALLEL_COLS_53 * (i + 1) + 4,
                    _mm_add_epi32(s1_1, _mm_srai_epi32(_mm_add_epi32(dn_1, dc_1), 1)),
                );
                dc_0 = dn_0;
                s1_0 = s2_0;
                dc_1 = dn_1;
                s1_1 = s2_1;
                i += 2;
                j += 1;
            }
            st(PARALLEL_COLS_53 * i, dc_0);
            st(PARALLEL_COLS_53 * i + 4, dc_1);

            if len & 1 == 0 {
                let s = (len / 2 - 1) * stride;
                let dn_0 = sub_sar2(ld(s), s1_0, s1_0, two);
                let dn_1 = sub_sar2(ld(s + 4), s1_1, s1_1, two);
                st(
                    PARALLEL_COLS_53 * (len - 2),
                    _mm_add_epi32(s1_0, _mm_srai_epi32(_mm_add_epi32(dn_0, dc_0), 1)),
                );
                st(
                    PARALLEL_COLS_53 * (len - 2) + 4,
                    _mm_add_epi32(s1_1, _mm_srai_epi32(_mm_add_epi32(dn_1, dc_1), 1)),
                );
                st(PARALLEL_COLS_53 * (len - 1), dn_0);
                st(PARALLEL_COLS_53 * (len - 1) + 4, dn_1);
            } else {
                st(PARALLEL_COLS_53 * (len - 1), _mm_add_epi32(s1_0, dc_0));
                st(PARALLEL_COLS_53 * (len - 1) + 4, _mm_add_epi32(s1_1, dc_1));
            }

            idwt53_v_final_memcpy(base, tp, len, stride);
        }
    }

    /// Store the row-major `tmp` scratch back to the strided tile columns.
    /// Original: `opj_idwt53_v_final_memcpy`.
    #[target_feature(enable = "sse2")]
    #[inline]
    unsafe fn idwt53_v_final_memcpy(base: *mut i32, tp: *const i32, len: usize, stride: usize) {
        unsafe {
            for r in 0..len {
                _mm_storeu_si128(
                    base.add(r * stride) as *mut __m128i,
                    _mm_loadu_si128(tp.add(PARALLEL_COLS_53 * r) as *const __m128i),
                );
                _mm_storeu_si128(
                    base.add(r * stride + 4) as *mut __m128i,
                    _mm_loadu_si128(tp.add(PARALLEL_COLS_53 * r + 4) as *const __m128i),
                );
            }
        }
    }

    /// 9/7 inverse lifting step 1 (scaling). Original: `opj_v8dwt_decode_step1_sse`.
    #[target_feature(enable = "sse")]
    pub unsafe fn v8dwt_decode_step1_sse(w: &mut [V8], off: usize, start: u32, end: u32, c: f32) {
        let base = w.as_mut_ptr();
        unsafe {
            let vc = _mm_set1_ps(c);
            let mut i = start;
            while i < end {
                let p = (*base.add(off + i as usize * 2)).f.as_mut_ptr();
                _mm_storeu_ps(p, _mm_mul_ps(_mm_loadu_ps(p), vc));
                _mm_storeu_ps(p.add(4), _mm_mul_ps(_mm_loadu_ps(p.add(4)), vc));
                i += 1;
            }
        }
    }

    /// 9/7 inverse lifting step 2. Original: `opj_v8dwt_decode_step2_sse`.
    #[target_feature(enable = "sse")]
    pub unsafe fn v8dwt_decode_step2_sse(
        w: &mut [V8],
        l_off: usize,
        w_off: usize,
        start: u32,
        end: u32,
        m: u32,
        mut c: f32,
    ) {
        debug_assert_eq!(NB_ELTS_V8, 8);
        let base = w.as_mut_ptr();
        let mut fl = l_off;
        let mut fw = w_off;
        let imax = end.min(m);
        if start > 0 {
            fw += 2 * start as usize;
            fl = fw - 2;
        }
        unsafe {
            let mut vc = _mm_set1_ps(c);
            let mut i = start;
            while i < imax {
                let pl = (*base.add(fl)).f.as_ptr();
                let pw = (*base.add(fw)).f.as_ptr();
                let pwm1 = (*base.add(fw - 1)).f.as_mut_ptr();
                let r0 = _mm_add_ps(
                    _mm_loadu_ps(pwm1),
                    _mm_mul_ps(_mm_add_ps(_mm_loadu_ps(pl), _mm_loadu_ps(pw)), vc),
                );
                _mm_storeu_ps(pwm1, r0);
                let r1 = _mm_add_ps(
                    _mm_loadu_ps(pwm1.add(4)),
                    _mm_mul_ps(
                        _mm_add_ps(_mm_loadu_ps(pl.add(4)), _mm_loadu_ps(pw.add(4))),
                        vc,
                    ),
                );
                _mm_storeu_ps(pwm1.add(4), r1);
                fl = fw;
                fw += 2;
                i += 1;
            }
            if m < end {
                assert!(m + 1 == end);
                c += c;
                vc = _mm_set1_ps(c);
                let pl = (*base.add(fl)).f.as_ptr();
                let pwm1 = (*base.add(fw - 1)).f.as_mut_ptr();
                let r0 = _mm_add_ps(_mm_loadu_ps(pwm1), _mm_mul_ps(_mm_loadu_ps(pl), vc));
                _mm_storeu_ps(pwm1, r0);
                let r1 = _mm_add_ps(
                    _mm_loadu_ps(pwm1.add(4)),
                    _mm_mul_ps(_mm_loadu_ps(pl.add(4)), vc),
                );
                _mm_storeu_ps(pwm1.add(4), r1);
            }
        }
    }

    /// In-register 4x4 `f32` transpose (SSE), used by the 9/7 horizontal
    /// deinterleave write-back. Pure shuffles — no arithmetic.
    #[target_feature(enable = "sse")]
    #[inline]
    unsafe fn transpose4(
        r0: __m128,
        r1: __m128,
        r2: __m128,
        r3: __m128,
    ) -> (__m128, __m128, __m128, __m128) {
        let t0 = _mm_unpacklo_ps(r0, r1);
        let t1 = _mm_unpackhi_ps(r0, r1);
        let t2 = _mm_unpacklo_ps(r2, r3);
        let t3 = _mm_unpackhi_ps(r2, r3);
        (
            _mm_movelh_ps(t0, t2),
            _mm_movehl_ps(t2, t0),
            _mm_movelh_ps(t1, t3),
            _mm_movehl_ps(t3, t1),
        )
    }

    /// Transpose the 8-wide `wavelet` scratch back into 8 consecutive tile rows
    /// of stride `w`, writing `rw` columns. SSE (128-bit) so the compiler keeps
    /// xmm codegen — the equivalent scalar loop gets auto-widened by LLVM into
    /// an AVX-512 scatter that downclocks the core (the C reference stays at
    /// SSE). Pure data movement, byte-identical to the scalar write-back.
    /// `aj` (tile data) and `wavelet` (scratch) never overlap.
    /// Original: the write-back loops of `opj_dwt_decode_tile_97` /
    /// `opj_dwt97_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c).
    #[target_feature(enable = "sse")]
    pub unsafe fn deinterleave_h_writeback_sse(
        aj: *mut f32,
        wavelet: *const V8,
        rw: usize,
        w: usize,
    ) {
        unsafe {
            let wf = wavelet as *const f32; // NB_ELTS_V8 floats per V8
            let mut k = 0usize;
            while k + 4 <= rw {
                let base = wf.add(k * NB_ELTS_V8);
                // low 4 lanes (f[0..4]) of the 4 consecutive columns -> rows 0..4
                let (a0, a1, a2, a3) = transpose4(
                    _mm_loadu_ps(base),
                    _mm_loadu_ps(base.add(NB_ELTS_V8)),
                    _mm_loadu_ps(base.add(2 * NB_ELTS_V8)),
                    _mm_loadu_ps(base.add(3 * NB_ELTS_V8)),
                );
                _mm_storeu_ps(aj.add(k), a0);
                _mm_storeu_ps(aj.add(k + w), a1);
                _mm_storeu_ps(aj.add(k + 2 * w), a2);
                _mm_storeu_ps(aj.add(k + 3 * w), a3);
                // high 4 lanes (f[4..8]) -> rows 4..8
                let (b0, b1, b2, b3) = transpose4(
                    _mm_loadu_ps(base.add(4)),
                    _mm_loadu_ps(base.add(NB_ELTS_V8 + 4)),
                    _mm_loadu_ps(base.add(2 * NB_ELTS_V8 + 4)),
                    _mm_loadu_ps(base.add(3 * NB_ELTS_V8 + 4)),
                );
                _mm_storeu_ps(aj.add(k + 4 * w), b0);
                _mm_storeu_ps(aj.add(k + 5 * w), b1);
                _mm_storeu_ps(aj.add(k + 6 * w), b2);
                _mm_storeu_ps(aj.add(k + 7 * w), b3);
                k += 4;
            }
            while k < rw {
                let v = &*wavelet.add(k);
                for lane in 0..NB_ELTS_V8 {
                    *aj.add(k + lane * w) = v.f[lane];
                }
                k += 1;
            }
        }
    }

    /// Transpose one 8x8 block for the 9/7 horizontal interleave: 8 strided
    /// column loads at columns `i..i+8` (each row a `width` apart) into the
    /// contiguous 8-wide `wavelet` slots `bi + (i+c)*2*NB_ELTS_V8`. SSE only.
    #[target_feature(enable = "sse")]
    #[inline]
    unsafe fn interleave_h_block(bi: *mut f32, a: *const f32, i: usize, width: usize) {
        unsafe {
            // 8 rows (k=0..8), each 8 columns (i..i+8), split lo/hi halves.
            let lo = |k: usize| _mm_loadu_ps(a.add(i + k * width));
            let hi = |k: usize| _mm_loadu_ps(a.add(i + k * width + 4));
            let (l00, l01, l02, l03) = transpose4(lo(0), lo(1), lo(2), lo(3));
            let (l40, l41, l42, l43) = transpose4(lo(4), lo(5), lo(6), lo(7));
            let (h00, h01, h02, h03) = transpose4(hi(0), hi(1), hi(2), hi(3));
            let (h40, h41, h42, h43) = transpose4(hi(4), hi(5), hi(6), hi(7));
            let d = |c: usize| bi.add((i + c) * 2 * NB_ELTS_V8);
            // columns i+0..i+4 come from the low halves
            _mm_storeu_ps(d(0), l00);
            _mm_storeu_ps(d(0).add(4), l40);
            _mm_storeu_ps(d(1), l01);
            _mm_storeu_ps(d(1).add(4), l41);
            _mm_storeu_ps(d(2), l02);
            _mm_storeu_ps(d(2).add(4), l42);
            _mm_storeu_ps(d(3), l03);
            _mm_storeu_ps(d(3).add(4), l43);
            // columns i+4..i+8 come from the high halves
            _mm_storeu_ps(d(4), h00);
            _mm_storeu_ps(d(4).add(4), h40);
            _mm_storeu_ps(d(5), h01);
            _mm_storeu_ps(d(5).add(4), h41);
            _mm_storeu_ps(d(6), h02);
            _mm_storeu_ps(d(6).add(4), h42);
            _mm_storeu_ps(d(7), h03);
            _mm_storeu_ps(d(7).add(4), h43);
        }
    }

    /// 9/7 horizontal interleave (fast path), one band. Transposes the tile row
    /// data — strided column loads (stride `width`) into the contiguous 8-wide
    /// `wavelet` slots. SSE (128-bit) so the compiler keeps xmm codegen instead
    /// of widening the strided load into an AVX-512 gather (which downclocks the
    /// core; the C reference stays at SSE). Pure data movement — byte-identical
    /// to the scalar interleave. The trailing `< 8` columns are covered by a
    /// final block that overlaps the previous one (re-copying identical values —
    /// idempotent), which keeps the whole band gather-free; bands narrower than
    /// 8 columns fall back to a fully-unrolled scalar copy. `alen` is `a`'s
    /// length in `f32`; reads are bounded exactly as the scalar path.
    /// Original: the fast path of `opj_v8dwt_interleave_h`
    /// (openjpeg/src/lib/openjp2/dwt.c).
    #[target_feature(enable = "sse")]
    pub unsafe fn interleave_h_pass_sse(
        bi: *mut f32,
        a: *const f32,
        alen: usize,
        width: usize,
        x0: u32,
        x1: u32,
    ) {
        unsafe {
            let _ = alen; // reads are bounded identically to the scalar loop
            let start = x0 as usize;
            let end = x1 as usize;
            if end - start >= NB_ELTS_V8 {
                let mut i = start;
                while i + NB_ELTS_V8 <= end {
                    interleave_h_block(bi, a, i, width);
                    i += NB_ELTS_V8;
                }
                // Trailing columns: one final block ending at `end`, overlapping
                // the previous block. Re-copies some columns with identical
                // values (interleave is a pure copy), so it stays byte-exact and
                // avoids a strided scalar tail that LLVM would gather.
                if i < end {
                    interleave_h_block(bi, a, end - NB_ELTS_V8, width);
                }
            } else {
                // Band narrower than 8 columns (smallest resolutions): rare and
                // cheap. Fully-unrolled per-column scalar copy.
                for c in start..end {
                    let dst = bi.add(c * 2 * NB_ELTS_V8);
                    let s = a.add(c);
                    *dst = *s;
                    *dst.add(1) = *s.add(width);
                    *dst.add(2) = *s.add(2 * width);
                    *dst.add(3) = *s.add(3 * width);
                    *dst.add(4) = *s.add(4 * width);
                    *dst.add(5) = *s.add(5 * width);
                    *dst.add(6) = *s.add(6 * width);
                    *dst.add(7) = *s.add(7 * width);
                }
            }
        }
    }

    /// Horizontal inverse 5/3, top-most sample on an even coordinate (`cas0`),
    /// AVX-512 kernel. Bit-exact with `super::opj_idwt53_h_cas0_scalar`.
    /// Original: `opj_idwt53_h_cas0` (AVX512F path).
    #[target_feature(enable = "avx512f")]
    pub unsafe fn idwt53_h_cas0_avx512(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
        assert!(len > 1);
        let sn = sn as usize;
        let len = len as usize;
        // in_even = &tiledp[0]; in_odd = &tiledp[sn]
        let in_even = tiledp.as_ptr();
        let out = tmp.as_mut_ptr();
        unsafe {
            let in_odd = in_even.add(sn);
            let two = _mm512_set1_epi32(2);
            // even_m1 = [prev_even, even[0..14]]
            let permutevar_mask = _mm512_setr_epi32(
                0x10, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c,
                0x0d, 0x0e,
            );
            let store1_perm = _mm512_setr_epi64(0x00, 0x01, 0x08, 0x09, 0x02, 0x03, 0x0a, 0x0b);
            let store2_perm = _mm512_setr_epi64(0x04, 0x05, 0x0c, 0x0d, 0x06, 0x07, 0x0e, 0x0f);

            let mut prev_even = *in_even - ((*in_odd + 1) >> 1);

            let simd_batch = (len - 2) / 32;
            let mut ie = 0usize; // in_even offset
            let mut io = 0usize; // in_odd offset
            let mut op = 0usize; // out offset

            for _ in 0..simd_batch {
                let lf = _mm512_loadu_si512(in_even.add(ie + 1) as *const __m512i);
                let hf1 = _mm512_loadu_si512(in_odd.add(io) as *const __m512i);
                let hf2 = _mm512_loadu_si512(in_odd.add(io + 1) as *const __m512i);

                // even[k] = in_even[ie+1+k] - ((in_odd[io+k] + in_odd[io+1+k] + 2) >> 2)
                let mut even = _mm512_add_epi32(hf1, hf2);
                even = _mm512_add_epi32(even, two);
                even = _mm512_srai_epi32(even, 2);
                even = _mm512_sub_epi32(lf, even);

                // Next batch's prev_even == even lane 15 (recomputed scalarly).
                let next_even = *in_even.add(ie + 16)
                    - ((*in_odd.add(io + 15) + *in_odd.add(io + 16) + 2) >> 2);

                let duplicate = _mm512_set1_epi32(prev_even);
                let even_m1 = _mm512_permutex2var_epi32(even, permutevar_mask, duplicate);

                // odd[k] = in_odd[io+k] + ((even_m1[k] + even[k]) >> 1)
                let mut odd = _mm512_add_epi32(even_m1, even);
                odd = _mm512_srai_epi32(odd, 1);
                odd = _mm512_add_epi32(odd, hf1);

                let unpack1 = _mm512_unpacklo_epi32(even_m1, odd);
                let unpack2 = _mm512_unpackhi_epi32(even_m1, odd);
                let store1 = _mm512_permutex2var_epi64(unpack1, store1_perm, unpack2);
                let store2 = _mm512_permutex2var_epi64(unpack1, store2_perm, unpack2);

                _mm512_storeu_si512(out.add(op) as *mut __m512i, store1);
                _mm512_storeu_si512(out.add(op + 16) as *mut __m512i, store2);

                prev_even = next_even;
                op += 32;
                ie += 16;
                io += 16;
            }

            *out.add(op) = prev_even;
            let mut j = simd_batch * 32 + 1;
            while j < len - 2 {
                *out.add(op + 2) =
                    *in_even.add(ie + 1) - ((*in_odd.add(io) + *in_odd.add(io + 1) + 2) >> 2);
                *out.add(op + 1) = *in_odd.add(io) + ((*out.add(op) + *out.add(op + 2)) >> 1);
                ie += 1;
                io += 1;
                op += 2;
                j += 2;
            }
            if len & 1 != 0 {
                *out.add(op + 2) = *in_even.add(ie + 1) - ((*in_odd.add(io) + 1) >> 1);
                *out.add(op + 1) = *in_odd.add(io) + ((*out.add(op) + *out.add(op + 2)) >> 1);
            } else {
                *out.add(op + 1) = *in_odd.add(io) + *out.add(op);
            }
        }
        tiledp[..len].copy_from_slice(&tmp[..len]);
    }

    /// Horizontal inverse 5/3, top-most sample on an even coordinate (`cas0`),
    /// AVX2 kernel. Bit-exact with `super::opj_idwt53_h_cas0_scalar`.
    /// Original: `opj_idwt53_h_cas0` (AVX2 path).
    #[target_feature(enable = "avx2")]
    pub unsafe fn idwt53_h_cas0_avx2(tmp: &mut [i32], sn: i32, len: i32, tiledp: &mut [i32]) {
        assert!(len > 1);
        let sn = sn as usize;
        let len = len as usize;
        // in_even = &tiledp[0]; in_odd = &tiledp[sn]
        let in_even = tiledp.as_ptr();
        let out = tmp.as_mut_ptr();
        unsafe {
            let in_odd = in_even.add(sn);
            let two = _mm256_set1_epi32(2);
            // even_m1 = [prev_even, even[0..6]]
            let perm_move_right = _mm256_setr_epi32(0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06);

            let mut prev_even = *in_even - ((*in_odd + 1) >> 1);

            let simd_batch = (len - 2) / 16;
            let mut ie = 0usize;
            let mut io = 0usize;
            let mut op = 0usize;

            for _ in 0..simd_batch {
                let lf = _mm256_loadu_si256(in_even.add(ie + 1) as *const __m256i);
                let hf1 = _mm256_loadu_si256(in_odd.add(io) as *const __m256i);
                let hf2 = _mm256_loadu_si256(in_odd.add(io + 1) as *const __m256i);

                let mut even = _mm256_add_epi32(hf1, hf2);
                even = _mm256_add_epi32(even, two);
                even = _mm256_srai_epi32(even, 2);
                even = _mm256_sub_epi32(lf, even);

                // Next batch's prev_even == even lane 7 (recomputed scalarly).
                let next_even =
                    *in_even.add(ie + 8) - ((*in_odd.add(io + 7) + *in_odd.add(io + 8) + 2) >> 2);

                let mut even_m1 = _mm256_permutevar8x32_epi32(even, perm_move_right);
                even_m1 = _mm256_blend_epi32(even_m1, _mm256_set1_epi32(prev_even), 1 << 0);

                let mut odd = _mm256_add_epi32(even_m1, even);
                odd = _mm256_srai_epi32(odd, 1);
                odd = _mm256_add_epi32(odd, hf1);

                let unpack1 = _mm256_unpacklo_epi32(even_m1, odd);
                let unpack2 = _mm256_unpackhi_epi32(even_m1, odd);

                _mm_storeu_si128(out.add(op) as *mut __m128i, _mm256_castsi256_si128(unpack1));
                _mm_storeu_si128(
                    out.add(op + 4) as *mut __m128i,
                    _mm256_castsi256_si128(unpack2),
                );
                _mm_storeu_si128(
                    out.add(op + 8) as *mut __m128i,
                    _mm256_extracti128_si256(unpack1, 0x1),
                );
                _mm_storeu_si128(
                    out.add(op + 12) as *mut __m128i,
                    _mm256_extracti128_si256(unpack2, 0x1),
                );

                prev_even = next_even;
                op += 16;
                ie += 8;
                io += 8;
            }

            *out.add(op) = prev_even;
            let mut j = simd_batch * 16 + 1;
            while j < len - 2 {
                *out.add(op + 2) =
                    *in_even.add(ie + 1) - ((*in_odd.add(io) + *in_odd.add(io + 1) + 2) >> 2);
                *out.add(op + 1) = *in_odd.add(io) + ((*out.add(op) + *out.add(op + 2)) >> 1);
                ie += 1;
                io += 1;
                op += 2;
                j += 2;
            }
            if len & 1 != 0 {
                *out.add(op + 2) = *in_even.add(ie + 1) - ((*in_odd.add(io) + 1) >> 1);
                *out.add(op + 1) = *in_odd.add(io) + ((*out.add(op) + *out.add(op + 2)) >> 1);
            } else {
                *out.add(op + 1) = *in_odd.add(io) + *out.add(op);
            }
        }
        tiledp[..len].copy_from_slice(&tmp[..len]);
    }
}

#[cfg(all(test, any(target_arch = "x86", target_arch = "x86_64")))]
mod simd_tests {
    use super::*;

    // Deterministic pseudo-random stream (LCG).
    fn lcg(seed: &mut u64) -> i32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 33) as i32
    }

    fn lcg_i(seed: &mut u64, range: i32) -> i32 {
        lcg(seed).rem_euclid(range) - range / 2
    }

    fn lcg_f(seed: &mut u64) -> f32 {
        lcg(seed) as f32 / 4096.0
    }

    // For a 5/3 vertical transform of `len` samples with the given `cas`, the
    // standard split into low (sn) / high (dn) counts.
    fn split(len: i32, cas: i32) -> (i32, i32) {
        if cas == 0 {
            ((len + 1) / 2, len / 2)
        } else {
            (len / 2, (len + 1) / 2)
        }
    }

    #[test]
    fn idwt53_v_cas0_mcols_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse2") {
            return;
        }
        let stride = PARALLEL_COLS_53 + 5; // non-trivial stride, > 8 columns
        for len in [2i32, 3, 4, 5, 6, 7, 8, 9, 16, 17, 33, 64, 65] {
            let (sn, _dn) = split(len, 0);
            let rows = (len as usize + 2) * stride + PARALLEL_COLS_53;
            let mut seed = 0xC0FFEE ^ (len as u64);
            let src: Vec<i32> = (0..rows).map(|_| lcg_i(&mut seed, 1 << 20)).collect();

            let mut a = src.clone();
            let mut b = src.clone();
            let mut tmp_a = vec![0i32; PARALLEL_COLS_53 * len as usize];
            let mut tmp_b = vec![0i32; PARALLEL_COLS_53 * len as usize];

            idwt53_v_cas0_mcols_scalar(&mut tmp_a, sn, len, &mut a, stride);
            unsafe {
                x86_simd::idwt53_v_cas0_mcols_sse2(&mut tmp_b, sn, len, &mut b, stride);
            }
            assert_eq!(a, b, "cas0 len={len}");
        }
    }

    #[test]
    fn idwt53_v_cas1_mcols_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse2") {
            return;
        }
        let stride = PARALLEL_COLS_53 + 5;
        for len in [3i32, 4, 5, 6, 7, 8, 9, 16, 17, 33, 64, 65] {
            let (sn, _dn) = split(len, 1);
            let rows = (len as usize + 2) * stride + PARALLEL_COLS_53;
            let mut seed = 0xBADC0DE ^ (len as u64);
            let src: Vec<i32> = (0..rows).map(|_| lcg_i(&mut seed, 1 << 20)).collect();

            let mut a = src.clone();
            let mut b = src.clone();
            let mut tmp_a = vec![0i32; PARALLEL_COLS_53 * len as usize];
            let mut tmp_b = vec![0i32; PARALLEL_COLS_53 * len as usize];

            idwt53_v_cas1_mcols_scalar(&mut tmp_a, sn, len, &mut a, stride);
            unsafe {
                x86_simd::idwt53_v_cas1_mcols_sse2(&mut tmp_b, sn, len, &mut b, stride);
            }
            assert_eq!(a, b, "cas1 len={len}");
        }
    }

    fn bits(w: &[V8]) -> Vec<u32> {
        w.iter()
            .flat_map(|v| v.f.iter().map(|x| x.to_bits()))
            .collect()
    }

    #[test]
    fn v8dwt_decode_step1_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        for n in [2usize, 3, 4, 8, 16, 33] {
            for (start, end) in [(0u32, n as u32), (1, n as u32), (0, (n as u32).min(1))] {
                if end > n as u32 {
                    continue;
                }
                let mut seed = 0x1357 ^ (n as u64) ^ ((start as u64) << 20) ^ ((end as u64) << 40);
                let total = 2 * n; // off=0, up to index 2*(end-1)
                let src: Vec<V8> = (0..total)
                    .map(|_| {
                        let mut f = [0f32; NB_ELTS_V8];
                        for x in &mut f {
                            *x = lcg_f(&mut seed);
                        }
                        V8 { f }
                    })
                    .collect();
                let c = lcg_f(&mut seed);
                let mut a = src.clone();
                let mut b = src.clone();
                opj_v8dwt_decode_step1_scalar(&mut a, 0, start, end, c);
                unsafe {
                    x86_simd::v8dwt_decode_step1_sse(&mut b, 0, start, end, c);
                }
                assert_eq!(bits(&a), bits(&b), "step1 n={n} start={start} end={end}");
            }
        }
    }

    #[test]
    fn v8dwt_decode_step2_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        // Cover: start==0 and start>0; m>=end (no tail) and m<end (doubling tail).
        for n in [3usize, 4, 5, 8, 16] {
            let cases: &[(usize, usize, u32, u32, u32)] = &[
                // (l_off, w_off, start, end, m)
                (0, 2, 0, n as u32, n as u32),
                (0, 2, 0, n as u32, (n as u32).saturating_sub(1)),
                (0, 2, 1, n as u32, n as u32),
                (1, 1, 0, (n as u32).saturating_sub(1), n as u32),
                (1, 3, 2, n as u32, n as u32),
            ];
            for &(l_off, w_off, start, end, m) in cases {
                // Buffer must cover the largest V8 index touched:
                // fw reaches w_off + 2*end (writes fw-1). Size generously.
                let total = w_off + 2 * end as usize + 4;
                let mut seed = 0x2468
                    ^ (n as u64)
                    ^ ((w_off as u64) << 8)
                    ^ ((start as u64) << 24)
                    ^ ((end as u64) << 36)
                    ^ ((m as u64) << 48);
                let src: Vec<V8> = (0..total)
                    .map(|_| {
                        let mut f = [0f32; NB_ELTS_V8];
                        for x in &mut f {
                            *x = lcg_f(&mut seed);
                        }
                        V8 { f }
                    })
                    .collect();
                let c = lcg_f(&mut seed);
                let mut a = src.clone();
                let mut b = src.clone();
                opj_v8dwt_decode_step2_scalar(&mut a, l_off, w_off, start, end, m, c);
                unsafe {
                    x86_simd::v8dwt_decode_step2_sse(&mut b, l_off, w_off, start, end, m, c);
                }
                assert_eq!(
                    bits(&a),
                    bits(&b),
                    "step2 n={n} l={l_off} w={w_off} start={start} end={end} m={m}"
                );
            }
        }
    }

    // Lengths spanning small/odd/even and the AVX2 (16) / AVX-512 (32) vector +
    // tail boundaries.
    const H_CAS0_LENS: [i32; 18] = [
        2, 3, 4, 5, 7, 8, 15, 16, 17, 31, 32, 33, 64, 65, 127, 128, 129, 200,
    ];

    // Build a deterministic tiledp buffer for a cas0 horizontal transform of
    // `len` samples: sn even samples followed by dn odd samples.
    fn h_cas0_input(len: i32, seed0: u64) -> (i32, Vec<i32>) {
        let sn = (len + 1) / 2; // cas0 split
        let dn = len / 2;
        let mut seed = seed0 ^ (len as u64);
        let buf: Vec<i32> = (0..(sn + dn) as usize)
            .map(|_| lcg_i(&mut seed, 1 << 20))
            .collect();
        (sn, buf)
    }

    #[test]
    fn idwt53_h_cas0_avx512_matches_scalar() {
        if !std::is_x86_feature_detected!("avx512f") {
            return;
        }
        for &len in &H_CAS0_LENS {
            let (sn, src) = h_cas0_input(len, 0xA5A5_1234);
            let mut a = src.clone();
            let mut b = src.clone();
            let mut tmp_a = vec![0i32; len as usize];
            let mut tmp_b = vec![0i32; len as usize];
            opj_idwt53_h_cas0_scalar(&mut tmp_a, sn, len, &mut a);
            unsafe {
                x86_simd::idwt53_h_cas0_avx512(&mut tmp_b, sn, len, &mut b);
            }
            assert_eq!(a, b, "avx512 h_cas0 len={len}");
        }
    }

    #[test]
    fn idwt53_h_cas0_avx2_matches_scalar() {
        if !std::is_x86_feature_detected!("avx2") {
            return;
        }
        for &len in &H_CAS0_LENS {
            let (sn, src) = h_cas0_input(len, 0x5A5A_9876);
            let mut a = src.clone();
            let mut b = src.clone();
            let mut tmp_a = vec![0i32; len as usize];
            let mut tmp_b = vec![0i32; len as usize];
            opj_idwt53_h_cas0_scalar(&mut tmp_a, sn, len, &mut a);
            unsafe {
                x86_simd::idwt53_h_cas0_avx2(&mut tmp_b, sn, len, &mut b);
            }
            assert_eq!(a, b, "avx2 h_cas0 len={len}");
        }
    }

    #[test]
    fn interleave_h_pass_sse_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        // width = row stride; x1 = band width (columns), always <= width.
        for width in [8usize, 13, 64] {
            for x1u in [1usize, 3, 7, 8, 9, 15, 16, 17, 40] {
                if x1u > width {
                    continue;
                }
                let x0 = 0u32;
                let x1 = x1u as u32;
                let alen = x1u + 8 * width; // covers every strided read
                let mut seed = 0x1234u64 ^ ((width as u64) << 8) ^ x1u as u64;
                let a: Vec<f32> = (0..alen).map(|_| lcg_f(&mut seed)).collect();
                let bufn = x1u * 2 * NB_ELTS_V8 + NB_ELTS_V8;
                let mut bi_scalar = vec![f32::NAN; bufn];
                let mut bi_sse = vec![f32::NAN; bufn];
                for i in x0 as usize..x1u {
                    let dst = i * 2 * NB_ELTS_V8;
                    let mut j = i;
                    for k in 0..NB_ELTS_V8 {
                        bi_scalar[dst + k] = a[j];
                        j += width;
                    }
                }
                unsafe {
                    x86_simd::interleave_h_pass_sse(
                        bi_sse.as_mut_ptr(),
                        a.as_ptr(),
                        alen,
                        width,
                        x0,
                        x1,
                    );
                }
                for i in x0 as usize..x1u {
                    let dst = i * 2 * NB_ELTS_V8;
                    assert_eq!(
                        bi_scalar[dst..dst + NB_ELTS_V8],
                        bi_sse[dst..dst + NB_ELTS_V8],
                        "interleave width={width} x1={x1u} col={i}"
                    );
                }
            }
        }
    }

    #[test]
    fn deinterleave_h_writeback_sse_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        // w = row stride; rw = columns written, always <= w (so k+lane*w is unique).
        for w in [8usize, 13, 64] {
            for rw in [1usize, 3, 4, 7, 8, 9, 16, 17, 40] {
                if rw > w {
                    continue;
                }
                let mut seed = 0x99u64 ^ ((w as u64) << 8) ^ rw as u64;
                let wav: Vec<V8> = (0..rw)
                    .map(|_| {
                        let mut f = [0f32; NB_ELTS_V8];
                        for x in f.iter_mut() {
                            *x = lcg_f(&mut seed);
                        }
                        V8 { f }
                    })
                    .collect();
                let ajlen = 7 * w + rw + NB_ELTS_V8;
                let mut aj_scalar = vec![f32::NAN; ajlen];
                let mut aj_sse = vec![f32::NAN; ajlen];
                for k in 0..rw {
                    for lane in 0..NB_ELTS_V8 {
                        aj_scalar[k + lane * w] = wav[k].f[lane];
                    }
                }
                unsafe {
                    x86_simd::deinterleave_h_writeback_sse(
                        aj_sse.as_mut_ptr(),
                        wav.as_ptr(),
                        rw,
                        w,
                    );
                }
                for k in 0..rw {
                    for lane in 0..NB_ELTS_V8 {
                        let idx = k + lane * w;
                        assert_eq!(
                            aj_scalar[idx], aj_sse[idx],
                            "writeback w={w} rw={rw} k={k} lane={lane}"
                        );
                    }
                }
            }
        }
    }
}
