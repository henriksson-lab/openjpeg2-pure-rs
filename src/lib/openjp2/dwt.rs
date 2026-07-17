use super::*;
use core::mem::size_of;

// Translation scaffold for OpenJPEG core module `dwt`.

const NB_ELTS_V8: usize = 8;
const PARALLEL_COLS_53: usize = 8;

const OPJ_DWT_ALPHA: f32 = -1.586134342;
const OPJ_DWT_BETA: f32 = -0.052980118;
const OPJ_DWT_GAMMA: f32 = 0.882911075;
const OPJ_DWT_DELTA: f32 = 0.443506852;
const OPJ_K: f32 = 1.230174105;
const OPJ_INVK: f32 = 1.0 / 1.230174105;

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

#[derive(Clone, Copy, Debug, Default)]
pub struct dwt_local {
    /// C type: `OPJ_INT32 *`
    pub mem: *mut i32,
    /// C type: `OPJ_INT32`
    pub dn: i32,
    /// C type: `OPJ_INT32`
    pub sn: i32,
    /// C type: `OPJ_INT32`
    pub cas: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct v8dwt_local {
    /// C type: `opj_v8_t *`
    pub wavelet: *mut opj_v8_t,
    /// C type: `OPJ_INT32`
    pub dn: i32,
    /// C type: `OPJ_INT32`
    pub sn: i32,
    /// C type: `OPJ_INT32`
    pub cas: i32,
    /// C type: `OPJ_UINT32`
    pub win_l_x0: u32,
    /// C type: `OPJ_UINT32`
    pub win_l_x1: u32,
    /// C type: `OPJ_UINT32`
    pub win_h_x0: u32,
    /// C type: `OPJ_UINT32`
    pub win_h_x1: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_v8_t {
    pub f: [f32; NB_ELTS_V8],
}

pub type opj_encode_and_deinterleave_v_fnptr_type = unsafe fn(
    *mut core::ffi::c_void,
    *mut core::ffi::c_void,
    OPJ_UINT32,
    OPJ_BOOL,
    OPJ_UINT32,
    OPJ_UINT32,
);
pub type opj_encode_and_deinterleave_h_one_row_fnptr_type =
    unsafe fn(*mut core::ffi::c_void, *mut core::ffi::c_void, OPJ_UINT32, OPJ_BOOL);

#[derive(Clone, Copy, Debug)]
pub struct opj_dwt_encode_h_job {
    pub h: dwt_local,
    pub rw: OPJ_UINT32,
    pub w: OPJ_UINT32,
    pub tiledp: *mut OPJ_INT32,
    pub min_j: OPJ_UINT32,
    pub max_j: OPJ_UINT32,
    pub p_function: opj_encode_and_deinterleave_h_one_row_fnptr_type,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_dwt_encode_v_job {
    pub v: dwt_local,
    pub rh: OPJ_UINT32,
    pub w: OPJ_UINT32,
    pub tiledp: *mut OPJ_INT32,
    pub min_j: OPJ_UINT32,
    pub max_j: OPJ_UINT32,
    pub p_encode_and_deinterleave_v: opj_encode_and_deinterleave_v_fnptr_type,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_dwt_decode_h_job {
    pub h: dwt_local,
    pub rw: OPJ_UINT32,
    pub w: OPJ_UINT32,
    pub tiledp: *mut OPJ_INT32,
    pub min_j: OPJ_UINT32,
    pub max_j: OPJ_UINT32,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_dwt_decode_v_job {
    pub v: dwt_local,
    pub rh: OPJ_UINT32,
    pub w: OPJ_UINT32,
    pub tiledp: *mut OPJ_INT32,
    pub min_j: OPJ_UINT32,
    pub max_j: OPJ_UINT32,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_dwt97_decode_h_job {
    pub h: v8dwt_local,
    pub rw: OPJ_UINT32,
    pub w: OPJ_UINT32,
    pub aj: *mut OPJ_FLOAT32,
    pub nb_rows: OPJ_UINT32,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_dwt97_decode_v_job {
    pub v: v8dwt_local,
    pub rh: OPJ_UINT32,
    pub w: OPJ_UINT32,
    pub aj: *mut OPJ_FLOAT32,
    pub nb_columns: OPJ_UINT32,
}

/// Original C function: `opj_dwt_deinterleave_h` (openjpeg/src/lib/openjp2/dwt.c:231).
pub unsafe fn opj_dwt_deinterleave_h(a: *const i32, b: *mut i32, dn: i32, sn: i32, cas: i32) {
    let mut l_dest = b;
    let mut l_src = a.add(cas as usize);
    for _ in 0..sn {
        *l_dest = *l_src;
        l_dest = l_dest.add(1);
        l_src = l_src.add(2);
    }

    l_dest = b.add(sn as usize);
    l_src = a.add((1 - cas) as usize);
    for _ in 0..dn {
        *l_dest = *l_src;
        l_dest = l_dest.add(1);
        l_src = l_src.add(2);
    }
}

/// Original C function: `opj_dwt_interleave_h` (openjpeg/src/lib/openjp2/dwt.c:258).
pub unsafe fn opj_dwt_interleave_h(h: *const dwt_local, a: *mut i32) {
    let h = &*h;
    let mut ai = a;
    let mut bi = h.mem.add(h.cas as usize);
    let mut i = h.sn;
    while i != 0 {
        *bi = *ai;
        ai = ai.add(1);
        bi = bi.add(2);
        i -= 1;
    }
    ai = a.add(h.sn as usize);
    bi = h.mem.add((1 - h.cas) as usize);
    i = h.dn;
    while i != 0 {
        *bi = *ai;
        ai = ai.add(1);
        bi = bi.add(2);
        i -= 1;
    }
}

/// Original C function: `opj_dwt_interleave_v` (openjpeg/src/lib/openjp2/dwt.c:279).
pub unsafe fn opj_dwt_interleave_v(v: *const dwt_local, a: *mut i32, x: i32) {
    let v = &*v;
    let mut ai = a;
    let mut bi = v.mem.add(v.cas as usize);
    let mut i = v.sn;
    while i != 0 {
        *bi = *ai;
        bi = bi.add(2);
        ai = ai.add(x as usize);
        i -= 1;
    }
    ai = a.add((v.sn * x) as usize);
    bi = v.mem.add((1 - v.cas) as usize);
    i = v.dn;
    while i != 0 {
        *bi = *ai;
        bi = bi.add(2);
        ai = ai.add(x as usize);
        i -= 1;
    }
}

/// Original C function: `opj_dwt_decode_1_` (openjpeg/src/lib/openjp2/dwt.c:305).
pub unsafe fn opj_dwt_decode_1_(a: *mut i32, dn: i32, sn: i32, cas: i32) {
    if cas == 0 {
        if dn > 0 || sn > 1 {
            for i in 0..sn {
                let dm1 = if i - 1 < 0 {
                    *a.add(1)
                } else {
                    *a.add((1 + (i - 1) * 2) as usize)
                };
                let d = if i >= dn {
                    *a.add((1 + (dn - 1) * 2) as usize)
                } else {
                    *a.add((1 + i * 2) as usize)
                };
                *a.add((i * 2) as usize) -= (dm1 + d + 2) >> 2;
            }
            for i in 0..dn {
                let s0 = if i >= sn {
                    *a.add(((sn - 1) * 2) as usize)
                } else {
                    *a.add((i * 2) as usize)
                };
                let s1 = if i + 1 >= sn {
                    *a.add(((sn - 1) * 2) as usize)
                } else {
                    *a.add(((i + 1) * 2) as usize)
                };
                *a.add((1 + i * 2) as usize) += (s0 + s1) >> 1;
            }
        }
    } else if sn == 0 && dn == 1 {
        *a /= 2;
    } else {
        for i in 0..sn {
            let s0 = if i >= dn {
                *a.add(((dn - 1) * 2) as usize)
            } else {
                *a.add((i * 2) as usize)
            };
            let s1 = if i + 1 >= dn {
                *a.add(((dn - 1) * 2) as usize)
            } else {
                *a.add(((i + 1) * 2) as usize)
            };
            *a.add((1 + i * 2) as usize) -= (s0 + s1 + 2) >> 2;
        }
        for i in 0..dn {
            let d0 = if i >= sn {
                *a.add((1 + (sn - 1) * 2) as usize)
            } else {
                *a.add((1 + i * 2) as usize)
            };
            let dm1 = if i - 1 < 0 {
                *a.add(1)
            } else {
                *a.add((1 + (i - 1) * 2) as usize)
            };
            *a.add((i * 2) as usize) += (d0 + dm1) >> 1;
        }
    }
}

/// Original C function: `opj_dwt_decode_1` (openjpeg/src/lib/openjp2/dwt.c:333).
pub unsafe fn opj_dwt_decode_1(v: *const dwt_local) {
    let v = &*v;
    opj_dwt_decode_1_(v.mem, v.dn, v.sn, v.cas);
}

/// Original C function: `loop_short_sse` (openjpeg/src/lib/openjp2/dwt.c:341).
pub unsafe fn loop_short_sse(
    len: i32,
    lf_ptr: *mut *const i32,
    hf_ptr: *mut *const i32,
    out_ptr: *mut *mut i32,
    prev_even: *mut i32,
) -> i32 {
    let batch = (len - 2) / 8;
    for _ in 0..batch {
        let lf = *lf_ptr;
        let hf = *hf_ptr;
        let out = *out_ptr;
        let mut evens = [0i32; 4];
        let mut odds = [0i32; 4];
        for k in 0..4 {
            evens[k] = *lf.add(k + 1) - ((*hf.add(k) + *hf.add(k + 1) + 2) >> 2);
            let even_m1 = if k == 0 { *prev_even } else { evens[k - 1] };
            odds[k] = *hf.add(k) + ((even_m1 + evens[k]) >> 1);
            *out.add(2 * k) = even_m1;
            *out.add(2 * k + 1) = odds[k];
        }
        *prev_even = evens[3];
        *out_ptr = out.add(8);
        *lf_ptr = lf.add(4);
        *hf_ptr = hf.add(4);
    }
    batch
}

/// Original C function: `opj_idwt53_h_cas0` (openjpeg/src/lib/openjp2/dwt.c:386).
pub unsafe fn opj_idwt53_h_cas0(tmp: *mut i32, sn: i32, len: i32, tiledp: *mut i32) {
    let in_even = tiledp;
    let in_odd = tiledp.add(sn as usize);
    assert!(len > 1);

    let mut s1n = *in_even;
    let mut d1n = *in_odd;
    let mut s0n = s1n - ((d1n + 1) >> 1);
    let mut i = 0;
    let mut j = 1;
    while i < len - 3 {
        let d1c = d1n;
        let s0c = s0n;
        s1n = *in_even.add(j as usize);
        d1n = *in_odd.add(j as usize);
        s0n = s1n - ((d1c + d1n + 2) >> 2);
        *tmp.add(i as usize) = s0c;
        *tmp.add((i + 1) as usize) = opj_intmath::opj_int_add_no_overflow(
            d1c,
            opj_intmath::opj_int_add_no_overflow(s0c, s0n) >> 1,
        );
        i += 2;
        j += 1;
    }

    *tmp.add(i as usize) = s0n;
    if (len & 1) != 0 {
        *tmp.add((len - 1) as usize) = *in_even.add(((len - 1) / 2) as usize) - ((d1n + 1) >> 1);
        *tmp.add((len - 2) as usize) = d1n + ((s0n + *tmp.add((len - 1) as usize)) >> 1);
    } else {
        *tmp.add((len - 1) as usize) = d1n + s0n;
    }
    core::ptr::copy_nonoverlapping(tmp, tiledp, len as usize);
}

/// Original C function: `opj_idwt53_h_cas1` (openjpeg/src/lib/openjp2/dwt.c:595).
pub unsafe fn opj_idwt53_h_cas1(tmp: *mut i32, sn: i32, len: i32, tiledp: *mut i32) {
    let in_even = tiledp.add(sn as usize);
    let in_odd = tiledp;
    assert!(len > 2);

    let mut s1 = *in_even.add(1);
    let mut dc = *in_odd - ((*in_even + s1 + 2) >> 2);
    *tmp = *in_even + dc;

    let mut i = 1;
    let mut j = 1;
    while i < len - 2 - if (len & 1) == 0 { 1 } else { 0 } {
        let s2 = *in_even.add((j + 1) as usize);
        let dn = *in_odd.add(j as usize) - ((s1 + s2 + 2) >> 2);
        *tmp.add(i as usize) = dc;
        *tmp.add((i + 1) as usize) = opj_intmath::opj_int_add_no_overflow(
            s1,
            opj_intmath::opj_int_add_no_overflow(dn, dc) >> 1,
        );
        dc = dn;
        s1 = s2;
        i += 2;
        j += 1;
    }

    *tmp.add(i as usize) = dc;
    if (len & 1) == 0 {
        let dn = *in_odd.add((len / 2 - 1) as usize) - ((s1 + 1) >> 1);
        *tmp.add((len - 2) as usize) = s1 + ((dn + dc) >> 1);
        *tmp.add((len - 1) as usize) = dn;
    } else {
        *tmp.add((len - 1) as usize) = s1 + dc;
    }
    core::ptr::copy_nonoverlapping(tmp, tiledp, len as usize);
}

/// Original C function: `opj_idwt53_h` (openjpeg/src/lib/openjp2/dwt.c:671).
pub unsafe fn opj_idwt53_h(dwt: *const dwt_local, tiledp: *mut i32) {
    let dwt = &*dwt;
    let sn = dwt.sn;
    let len = sn + dwt.dn;
    if dwt.cas == 0 {
        if len > 1 {
            opj_idwt53_h_cas0(dwt.mem, sn, len, tiledp);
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
        opj_idwt53_h_cas1(dwt.mem, sn, len, tiledp);
    }
}

/// Original C function: `opj_idwt53_v_final_memcpy` (openjpeg/src/lib/openjp2/dwt.c:751).
pub unsafe fn opj_idwt53_v_final_memcpy(
    tiledp_col: *mut i32,
    tmp: *const i32,
    len: i32,
    stride: usize,
) {
    for i in 0..len {
        for c in 0..PARALLEL_COLS_53 {
            *tiledp_col.add(i as usize * stride + c) = *tmp.add(PARALLEL_COLS_53 * i as usize + c);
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
    for c in 0..PARALLEL_COLS_53 {
        opj_idwt3_v_cas0(
            tmp.add(c * len as usize),
            sn,
            len,
            tiledp_col.add(c),
            stride,
        );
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
    for c in 0..PARALLEL_COLS_53 {
        opj_idwt3_v_cas1(
            tmp.add(c * len as usize),
            sn,
            len,
            tiledp_col.add(c),
            stride,
        );
    }
}

/// Original C function: `opj_idwt3_v_cas0` (openjpeg/src/lib/openjp2/dwt.c:998).
pub unsafe fn opj_idwt3_v_cas0(
    tmp: *mut i32,
    sn: i32,
    len: i32,
    tiledp_col: *mut i32,
    stride: usize,
) {
    assert!(len > 1);
    let mut s1n = *tiledp_col;
    let mut d1n = *tiledp_col.add(sn as usize * stride);
    let mut s0n = s1n - ((d1n + 1) >> 1);

    let mut i = 0;
    let mut j = 0;
    while i < len - 3 {
        let d1c = d1n;
        let s0c = s0n;
        s1n = *tiledp_col.add((j + 1) as usize * stride);
        d1n = *tiledp_col.add((sn + j + 1) as usize * stride);
        s0n = opj_intmath::opj_int_sub_no_overflow(
            s1n,
            opj_intmath::opj_int_add_no_overflow(opj_intmath::opj_int_add_no_overflow(d1c, d1n), 2)
                >> 2,
        );
        *tmp.add(i as usize) = s0c;
        *tmp.add((i + 1) as usize) = opj_intmath::opj_int_add_no_overflow(
            d1c,
            opj_intmath::opj_int_add_no_overflow(s0c, s0n) >> 1,
        );
        i += 2;
        j += 1;
    }

    *tmp.add(i as usize) = s0n;
    if (len & 1) != 0 {
        *tmp.add((len - 1) as usize) =
            *tiledp_col.add(((len - 1) / 2) as usize * stride) - ((d1n + 1) >> 1);
        *tmp.add((len - 2) as usize) = d1n + ((s0n + *tmp.add((len - 1) as usize)) >> 1);
    } else {
        *tmp.add((len - 1) as usize) = d1n + s0n;
    }

    for i in 0..len {
        *tiledp_col.add(i as usize * stride) = *tmp.add(i as usize);
    }
}

/// Original C function: `opj_idwt3_v_cas1` (openjpeg/src/lib/openjp2/dwt.c:1050).
pub unsafe fn opj_idwt3_v_cas1(
    tmp: *mut i32,
    sn: i32,
    len: i32,
    tiledp_col: *mut i32,
    stride: usize,
) {
    let in_even = tiledp_col.add(sn as usize * stride);
    let in_odd = tiledp_col;
    assert!(len > 2);

    let mut s1 = *in_even.add(stride);
    let mut dc = *in_odd - ((*in_even + s1 + 2) >> 2);
    *tmp = *in_even + dc;

    let mut i = 1;
    let mut j = 1;
    while i < len - 2 - if (len & 1) == 0 { 1 } else { 0 } {
        let s2 = *in_even.add((j + 1) as usize * stride);
        let dn = *in_odd.add(j as usize * stride) - ((s1 + s2 + 2) >> 2);
        *tmp.add(i as usize) = dc;
        *tmp.add((i + 1) as usize) = s1 + ((dn + dc) >> 1);
        dc = dn;
        s1 = s2;
        i += 2;
        j += 1;
    }
    *tmp.add(i as usize) = dc;
    if (len & 1) == 0 {
        let dn = *in_odd.add((len / 2 - 1) as usize * stride) - ((s1 + 1) >> 1);
        *tmp.add((len - 2) as usize) = s1 + ((dn + dc) >> 1);
        *tmp.add((len - 1) as usize) = dn;
    } else {
        *tmp.add((len - 1) as usize) = s1 + dc;
    }

    for i in 0..len {
        *tiledp_col.add(i as usize * stride) = *tmp.add(i as usize);
    }
}

/// Original C function: `opj_idwt53_v` (openjpeg/src/lib/openjp2/dwt.c:1099).
pub unsafe fn opj_idwt53_v(
    dwt: *const dwt_local,
    mut tiledp_col: *mut i32,
    stride: usize,
    nb_cols: i32,
) {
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
                opj_idwt3_v_cas0(dwt.mem, sn, len, tiledp_col, stride);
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
                opj_idwt3_v_cas1(dwt.mem, sn, len, tiledp_col, stride);
                tiledp_col = tiledp_col.add(1);
            }
        }
    }
}

/// Original C function: `opj_dwt_encode_step1` (openjpeg/src/lib/openjp2/dwt.c:1183).
pub unsafe fn opj_dwt_encode_step1(mut fw: *mut f32, end: u32, c: f32) {
    for _ in 0..end {
        *fw *= c;
        fw = fw.add(2);
    }
}

/// Original C function: `opj_dwt_encode_step1_combined` (openjpeg/src/lib/openjp2/dwt.c:1194).
pub unsafe fn opj_dwt_encode_step1_combined(
    mut fw: *mut f32,
    iters_c1: u32,
    iters_c2: u32,
    c1: f32,
    c2: f32,
) {
    let mut i = 0;
    let iters_common = opj_intmath::opj_uint_min(iters_c1, iters_c2);
    assert!((iters_c1 as i32 - iters_c2 as i32).abs() <= 1);
    while i + 3 < iters_common {
        *fw.add(0) *= c1;
        *fw.add(1) *= c2;
        *fw.add(2) *= c1;
        *fw.add(3) *= c2;
        *fw.add(4) *= c1;
        *fw.add(5) *= c2;
        *fw.add(6) *= c1;
        *fw.add(7) *= c2;
        fw = fw.add(8);
        i += 4;
    }
    while i < iters_common {
        *fw.add(0) *= c1;
        *fw.add(1) *= c2;
        fw = fw.add(2);
        i += 1;
    }
    if i < iters_c1 {
        *fw *= c1;
    } else if i < iters_c2 {
        *fw.add(1) *= c2;
    }
}

/// Original C function: `opj_dwt_encode_step2` (openjpeg/src/lib/openjp2/dwt.c:1235).
pub unsafe fn opj_dwt_encode_step2(fl: *mut f32, mut fw: *mut f32, end: u32, m: u32, c: f32) {
    let imax = opj_intmath::opj_uint_min(end, m);
    if imax > 0 {
        *fw.offset(-1) += (*fl + *fw) * c;
        fw = fw.add(2);
        let mut i = 1;
        while i + 3 < imax {
            *fw.offset(-1) += (*fw.offset(-2) + *fw.add(0)) * c;
            *fw.add(1) += (*fw.add(0) + *fw.add(2)) * c;
            *fw.add(3) += (*fw.add(2) + *fw.add(4)) * c;
            *fw.add(5) += (*fw.add(4) + *fw.add(6)) * c;
            fw = fw.add(8);
            i += 4;
        }
        while i < imax {
            *fw.offset(-1) += (*fw.offset(-2) + *fw.add(0)) * c;
            fw = fw.add(2);
            i += 1;
        }
    }
    if m < end {
        assert!(m + 1 == end);
        *fw.offset(-1) += (2.0 * *fw.offset(-2)) * c;
    }
}

/// Original C function: `opj_dwt_encode_1_real` (openjpeg/src/lib/openjp2/dwt.c:1264).
pub unsafe fn opj_dwt_encode_1_real(a_in: *mut core::ffi::c_void, dn: i32, sn: i32, cas: i32) {
    let w = a_in as *mut f32;
    assert!(dn + sn > 1);
    let (a, b) = if cas == 0 {
        (0usize, 1usize)
    } else {
        (1usize, 0usize)
    };
    opj_dwt_encode_step2(
        w.add(a),
        w.add(b + 1),
        dn as u32,
        opj_intmath::opj_int_min(dn, sn - b as i32) as u32,
        OPJ_DWT_ALPHA,
    );
    opj_dwt_encode_step2(
        w.add(b),
        w.add(a + 1),
        sn as u32,
        opj_intmath::opj_int_min(sn, dn - a as i32) as u32,
        OPJ_DWT_BETA,
    );
    opj_dwt_encode_step2(
        w.add(a),
        w.add(b + 1),
        dn as u32,
        opj_intmath::opj_int_min(dn, sn - b as i32) as u32,
        OPJ_DWT_GAMMA,
    );
    opj_dwt_encode_step2(
        w.add(b),
        w.add(a + 1),
        sn as u32,
        opj_intmath::opj_int_min(sn, dn - a as i32) as u32,
        OPJ_DWT_DELTA,
    );
    if a == 0 {
        opj_dwt_encode_step1_combined(w, sn as u32, dn as u32, OPJ_INVK, OPJ_K);
    } else {
        opj_dwt_encode_step1_combined(w, dn as u32, sn as u32, OPJ_K, OPJ_INVK);
    }
}

/// Original C function: `opj_dwt_encode_stepsize` (openjpeg/src/lib/openjp2/dwt.c:1315).
pub unsafe fn opj_dwt_encode_stepsize(
    stepsize: i32,
    numbps: i32,
    bandno_stepsize: *mut j2k::opj_stepsize,
) {
    let p = opj_intmath::opj_int_floorlog2(stepsize) - 13;
    let n = 11 - opj_intmath::opj_int_floorlog2(stepsize);
    (*bandno_stepsize).mant = (if n < 0 { stepsize >> -n } else { stepsize << n }) & 0x7ff;
    (*bandno_stepsize).expn = numbps - p;
}

/// Original C function: `opj_dwt_encode_and_deinterleave_h_one_row` (openjpeg/src/lib/openjp2/dwt.c:1332).
pub unsafe fn opj_dwt_encode_and_deinterleave_h_one_row(
    row_in: *mut core::ffi::c_void,
    tmp_in: *mut core::ffi::c_void,
    width: u32,
    even: i32,
) {
    let row = row_in as *mut i32;
    let tmp = tmp_in as *mut i32;
    let sn = ((width + if even != 0 { 1 } else { 0 }) >> 1) as i32;
    let dn = (width - sn as u32) as i32;

    if even != 0 {
        if width > 1 {
            let mut i = 0;
            while i < sn - 1 {
                *tmp.add((sn + i) as usize) = *row.add((2 * i + 1) as usize)
                    - ((*row.add((2 * i) as usize) + *row.add((2 * (i + 1)) as usize)) >> 1);
                i += 1;
            }
            if (width % 2) == 0 {
                *tmp.add((sn + i) as usize) =
                    *row.add((2 * i + 1) as usize) - *row.add((2 * i) as usize);
            }
            *row.add(0) += (*tmp.add(sn as usize) + *tmp.add(sn as usize) + 2) >> 2;
            i = 1;
            while i < dn {
                *row.add(i as usize) = *row.add((2 * i) as usize)
                    + ((*tmp.add((sn + i - 1) as usize) + *tmp.add((sn + i) as usize) + 2) >> 2);
                i += 1;
            }
            if (width % 2) == 1 {
                *row.add(i as usize) = *row.add((2 * i) as usize)
                    + ((*tmp.add((sn + i - 1) as usize) + *tmp.add((sn + i - 1) as usize) + 2)
                        >> 2);
            }
            core::ptr::copy_nonoverlapping(tmp.add(sn as usize), row.add(sn as usize), dn as usize);
        }
    } else if width == 1 {
        *row *= 2;
    } else {
        let mut i = 1;
        *tmp.add(sn as usize) = *row - *row.add(1);
        while i < sn {
            *tmp.add((sn + i) as usize) = *row.add((2 * i) as usize)
                - ((*row.add((2 * i + 1) as usize) + *row.add((2 * (i - 1) + 1) as usize)) >> 1);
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
        if (width % 2) == 0 {
            *row.add(i as usize) = *row.add((2 * i + 1) as usize)
                + ((*tmp.add((sn + i) as usize) + *tmp.add((sn + i) as usize) + 2) >> 2);
        }
        core::ptr::copy_nonoverlapping(tmp.add(sn as usize), row.add(sn as usize), dn as usize);
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_h_one_row_real` (openjpeg/src/lib/openjp2/dwt.c:1386).
pub unsafe fn opj_dwt_encode_and_deinterleave_h_one_row_real(
    row_in: *mut core::ffi::c_void,
    tmp_in: *mut core::ffi::c_void,
    width: u32,
    even: i32,
) {
    let row = row_in as *mut f32;
    let tmp = tmp_in as *mut f32;
    let sn = ((width + if even != 0 { 1 } else { 0 }) >> 1) as i32;
    let dn = (width - sn as u32) as i32;
    if width == 1 {
        return;
    }
    core::ptr::copy_nonoverlapping(row, tmp, width as usize);
    opj_dwt_encode_1_real(
        tmp as *mut core::ffi::c_void,
        dn,
        sn,
        if even != 0 { 0 } else { 1 },
    );
    opj_dwt_deinterleave_h(
        tmp as *const i32,
        row as *mut i32,
        dn,
        sn,
        if even != 0 { 0 } else { 1 },
    );
}

/// Original C function: `opj_dwt_encode_h_func` (openjpeg/src/lib/openjp2/dwt.c:1416).
pub unsafe fn opj_dwt_encode_h_func(user_data: *mut core::ffi::c_void, tls: OpjStubField) {
    let _ = tls;
    let job = user_data as *mut opj_dwt_encode_h_job;
    let mut j = (*job).min_j;
    while j < (*job).max_j {
        let aj = (*job).tiledp.add(j as usize * (*job).w as usize);
        ((*job).p_function)(
            aj as *mut core::ffi::c_void,
            (*job).h.mem as *mut core::ffi::c_void,
            (*job).rw,
            if (*job).h.cas == 0 { 1 } else { 0 },
        );
        j += 1;
    }

    opj_malloc::opj_aligned_free((*job).h.mem as OpjStubField);
    opj_malloc::opj_free(job as OpjStubField);
}

/// Original C function: `opj_dwt_encode_v_func` (openjpeg/src/lib/openjp2/dwt.c:1443).
pub unsafe fn opj_dwt_encode_v_func(user_data: *mut core::ffi::c_void, tls: OpjStubField) {
    let _ = tls;
    let job = user_data as *mut opj_dwt_encode_v_job;
    let mut j = (*job).min_j;
    while j + NB_ELTS_V8 as OPJ_UINT32 - 1 < (*job).max_j {
        ((*job).p_encode_and_deinterleave_v)(
            (*job).tiledp.add(j as usize) as *mut core::ffi::c_void,
            (*job).v.mem as *mut core::ffi::c_void,
            (*job).rh,
            if (*job).v.cas == 0 { 1 } else { 0 },
            (*job).w,
            NB_ELTS_V8 as OPJ_UINT32,
        );
        j += NB_ELTS_V8 as OPJ_UINT32;
    }
    if j < (*job).max_j {
        ((*job).p_encode_and_deinterleave_v)(
            (*job).tiledp.add(j as usize) as *mut core::ffi::c_void,
            (*job).v.mem as *mut core::ffi::c_void,
            (*job).rh,
            if (*job).v.cas == 0 { 1 } else { 0 },
            (*job).w,
            (*job).max_j - j,
        );
    }

    opj_malloc::opj_aligned_free((*job).v.mem as OpjStubField);
    opj_malloc::opj_free(job as OpjStubField);
}

/// Original C function: `opj_dwt_fetch_cols_vertical_pass` (openjpeg/src/lib/openjp2/dwt.c:1473).
pub unsafe fn opj_dwt_fetch_cols_vertical_pass(
    array_in: *const core::ffi::c_void,
    tmp_out: *mut core::ffi::c_void,
    height: u32,
    stride_width: u32,
    cols: u32,
) {
    let array = array_in as *const i32;
    let tmp = tmp_out as *mut i32;
    if cols == NB_ELTS_V8 as u32 {
        for k in 0..height {
            core::ptr::copy_nonoverlapping(
                array.add(k as usize * stride_width as usize),
                tmp.add(NB_ELTS_V8 * k as usize),
                NB_ELTS_V8,
            );
        }
    } else {
        for k in 0..height {
            let mut c = 0;
            while c < cols {
                *tmp.add(NB_ELTS_V8 * k as usize + c as usize) =
                    *array.add(c as usize + k as usize * stride_width as usize);
                c += 1;
            }
            while c < NB_ELTS_V8 as u32 {
                *tmp.add(NB_ELTS_V8 * k as usize + c as usize) = 0;
                c += 1;
            }
        }
    }
}

/// Original C function: `opj_dwt_deinterleave_v_cols` (openjpeg/src/lib/openjp2/dwt.c:1505).
pub unsafe fn opj_dwt_deinterleave_v_cols(
    src: *const i32,
    dst: *mut i32,
    dn: i32,
    sn: i32,
    stride_width: u32,
    cas: i32,
    cols: u32,
) {
    let mut i = sn;
    let mut l_dest = dst;
    let mut l_src = src.add(cas as usize * NB_ELTS_V8);

    for _ in 0..2 {
        while i != 0 {
            if cols == NB_ELTS_V8 as u32 {
                core::ptr::copy_nonoverlapping(l_src, l_dest, NB_ELTS_V8);
            } else {
                let mut c = 0;
                while c < cols {
                    *l_dest.add(c as usize) = *l_src.add(c as usize);
                    c += 1;
                }
            }
            l_dest = l_dest.add(stride_width as usize);
            l_src = l_src.add(2 * NB_ELTS_V8);
            i -= 1;
        }
        l_dest = dst.add(sn as usize * stride_width as usize);
        l_src = src.add((1 - cas) as usize * NB_ELTS_V8);
        i = dn;
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_v` (openjpeg/src/lib/openjp2/dwt.c:1563).
pub unsafe fn opj_dwt_encode_and_deinterleave_v(
    array_in: *mut core::ffi::c_void,
    tmp_in: *mut core::ffi::c_void,
    height: u32,
    even: i32,
    stride_width: u32,
    cols: u32,
) {
    let array = array_in as *mut i32;
    let tmp = tmp_in as *mut i32;
    let sn = (height + if even != 0 { 1 } else { 0 }) >> 1;
    let dn = height - sn;

    opj_dwt_fetch_cols_vertical_pass(array_in, tmp_in, height, stride_width, cols);

    if even != 0 {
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
            if (height % 2) == 0 {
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
        if (height % 2) == 0 {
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
        tmp,
        array,
        dn as i32,
        sn as i32,
        stride_width,
        if even != 0 { 0 } else { 1 },
        cols,
    );
}

/// Original C function: `opj_v8dwt_encode_step1` (openjpeg/src/lib/openjp2/dwt.c:1793).
pub unsafe fn opj_v8dwt_encode_step1(fw: *mut f32, end: u32, cst: f32) {
    for i in 0..end {
        for c in 0..NB_ELTS_V8 {
            *fw.add(i as usize * 2 * NB_ELTS_V8 + c) *= cst;
        }
    }
}

/// Original C function: `opj_v8dwt_encode_step2` (openjpeg/src/lib/openjp2/dwt.c:1816).
pub unsafe fn opj_v8dwt_encode_step2(fl: *mut f32, mut fw: *mut f32, end: u32, m: u32, cst: f32) {
    let imax = opj_intmath::opj_uint_min(end, m);
    if imax > 0 {
        for c in 0..NB_ELTS_V8 {
            *fw.offset(-(NB_ELTS_V8 as isize)).add(c) += (*fl.add(c) + *fw.add(c)) * cst;
        }
        fw = fw.add(2 * NB_ELTS_V8);
        let mut i = 1;
        while i < imax {
            for c in 0..NB_ELTS_V8 {
                *fw.offset(-(NB_ELTS_V8 as isize)).add(c) +=
                    (*fw.offset(-((2 * NB_ELTS_V8) as isize)).add(c) + *fw.add(c)) * cst;
            }
            fw = fw.add(2 * NB_ELTS_V8);
            i += 1;
        }
    }
    if m < end {
        assert!(m + 1 == end);
        for c in 0..NB_ELTS_V8 {
            *fw.offset(-(NB_ELTS_V8 as isize)).add(c) +=
                (2.0 * *fw.offset(-((2 * NB_ELTS_V8) as isize)).add(c)) * cst;
        }
    }
}

/// Original C function: `opj_dwt_encode_and_deinterleave_v_real` (openjpeg/src/lib/openjp2/dwt.c:1873).
pub unsafe fn opj_dwt_encode_and_deinterleave_v_real(
    array_in: *mut core::ffi::c_void,
    tmp_in: *mut core::ffi::c_void,
    height: u32,
    even: i32,
    stride_width: u32,
    cols: u32,
) {
    let array = array_in as *mut f32;
    let tmp = tmp_in as *mut f32;
    let sn = ((height + if even != 0 { 1 } else { 0 }) >> 1) as i32;
    let dn = (height - sn as u32) as i32;
    if height == 1 {
        return;
    }

    opj_dwt_fetch_cols_vertical_pass(array_in, tmp_in, height, stride_width, cols);

    let (a, b) = if even != 0 {
        (0usize, 1usize)
    } else {
        (1usize, 0usize)
    };
    opj_v8dwt_encode_step2(
        tmp.add(a * NB_ELTS_V8),
        tmp.add((b + 1) * NB_ELTS_V8),
        dn as u32,
        opj_intmath::opj_int_min(dn, sn - b as i32) as u32,
        OPJ_DWT_ALPHA,
    );
    opj_v8dwt_encode_step2(
        tmp.add(b * NB_ELTS_V8),
        tmp.add((a + 1) * NB_ELTS_V8),
        sn as u32,
        opj_intmath::opj_int_min(sn, dn - a as i32) as u32,
        OPJ_DWT_BETA,
    );
    opj_v8dwt_encode_step2(
        tmp.add(a * NB_ELTS_V8),
        tmp.add((b + 1) * NB_ELTS_V8),
        dn as u32,
        opj_intmath::opj_int_min(dn, sn - b as i32) as u32,
        OPJ_DWT_GAMMA,
    );
    opj_v8dwt_encode_step2(
        tmp.add(b * NB_ELTS_V8),
        tmp.add((a + 1) * NB_ELTS_V8),
        sn as u32,
        opj_intmath::opj_int_min(sn, dn - a as i32) as u32,
        OPJ_DWT_DELTA,
    );
    opj_v8dwt_encode_step1(tmp.add(b * NB_ELTS_V8), dn as u32, OPJ_K);
    opj_v8dwt_encode_step1(tmp.add(a * NB_ELTS_V8), sn as u32, OPJ_INVK);

    opj_dwt_deinterleave_v_cols(
        tmp as *const i32,
        array as *mut i32,
        dn,
        sn,
        stride_width,
        if even != 0 { 0 } else { 1 },
        cols,
    );
}

/// Original C function: `opj_dwt_encode_procedure` (openjpeg/src/lib/openjp2/dwt.c:1943).
pub unsafe fn opj_dwt_encode_procedure(
    tp: OpjStubField,
    tilec: *mut tcd::opj_tcd_tilecomp,
    p_encode_and_deinterleave_v: opj_encode_and_deinterleave_v_fnptr_type,
    p_encode_and_deinterleave_h_one_row: opj_encode_and_deinterleave_h_one_row_fnptr_type,
) -> i32 {
    let w = ((*tilec).x1 - (*tilec).x0) as OPJ_UINT32;
    let mut l = (*tilec).numresolutions as OPJ_INT32 - 1;
    let mut l_cur_res = (*tilec).resolutions.add(l as usize);
    let mut l_last_res = l_cur_res.sub(1);
    let num_threads = thread::opj_thread_pool_get_thread_count(tp);
    let tiledp = (*tilec).data;

    let mut l_data_size =
        opj_dwt_max_resolution((*tilec).resolutions, (*tilec).numresolutions) as usize;
    if l_data_size > usize::MAX / (NB_ELTS_V8 * size_of::<OPJ_INT32>()) {
        return 0;
    }
    l_data_size *= NB_ELTS_V8 * size_of::<OPJ_INT32>();
    let bj = opj_malloc::opj_aligned_32_malloc(l_data_size) as *mut OPJ_INT32;
    if l_data_size != 0 && bj.is_null() {
        return 0;
    }

    while {
        let old = l;
        l -= 1;
        old != 0
    } {
        let rw = ((*l_cur_res).x1 - (*l_cur_res).x0) as OPJ_UINT32;
        let rh = ((*l_cur_res).y1 - (*l_cur_res).y0) as OPJ_UINT32;
        let rw1 = ((*l_last_res).x1 - (*l_last_res).x0) as OPJ_UINT32;
        let rh1 = ((*l_last_res).y1 - (*l_last_res).y0) as OPJ_UINT32;
        let cas_row = (*l_cur_res).x0 & 1;
        let cas_col = (*l_cur_res).y0 & 1;

        let mut sn = rh1 as OPJ_INT32;
        let mut dn = (rh - rh1) as OPJ_INT32;
        if num_threads <= 1 || rw < 2 * NB_ELTS_V8 as OPJ_UINT32 {
            let mut j = 0;
            while j + NB_ELTS_V8 as OPJ_UINT32 - 1 < rw {
                p_encode_and_deinterleave_v(
                    tiledp.add(j as usize) as *mut core::ffi::c_void,
                    bj as *mut core::ffi::c_void,
                    rh,
                    (cas_col == 0) as i32,
                    w,
                    NB_ELTS_V8 as OPJ_UINT32,
                );
                j += NB_ELTS_V8 as OPJ_UINT32;
            }
            if j < rw {
                p_encode_and_deinterleave_v(
                    tiledp.add(j as usize) as *mut core::ffi::c_void,
                    bj as *mut core::ffi::c_void,
                    rh,
                    (cas_col == 0) as i32,
                    w,
                    rw - j,
                );
            }
        } else {
            let mut num_jobs = num_threads as OPJ_UINT32;
            if rw < num_jobs {
                num_jobs = rw;
            }
            let step_j = ((rw / num_jobs) / NB_ELTS_V8 as OPJ_UINT32) * NB_ELTS_V8 as OPJ_UINT32;
            let mut j = 0;
            while j < num_jobs {
                let job = opj_malloc::opj_malloc(size_of::<opj_dwt_encode_v_job>())
                    as *mut opj_dwt_encode_v_job;
                if job.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_aligned_free(bj as OpjStubField);
                    return 0;
                }
                (*job).v.mem = opj_malloc::opj_aligned_32_malloc(l_data_size) as *mut OPJ_INT32;
                if (*job).v.mem.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_free(job as OpjStubField);
                    opj_malloc::opj_aligned_free(bj as OpjStubField);
                    return 0;
                }
                (*job).v.dn = dn;
                (*job).v.sn = sn;
                (*job).v.cas = cas_col;
                (*job).rh = rh;
                (*job).w = w;
                (*job).tiledp = tiledp;
                (*job).min_j = j * step_j;
                (*job).max_j = if j + 1 == num_jobs {
                    rw
                } else {
                    (j + 1) * step_j
                };
                (*job).p_encode_and_deinterleave_v = p_encode_and_deinterleave_v;
                thread::opj_thread_pool_submit_job(
                    tp,
                    opj_dwt_encode_v_func as OpjStubField,
                    job as OpjStubField,
                );
                j += 1;
            }
            thread::opj_thread_pool_wait_completion(tp, 0);
        }

        sn = rw1 as OPJ_INT32;
        dn = (rw - rw1) as OPJ_INT32;
        if num_threads <= 1 || rh <= 1 {
            let mut j = 0;
            while j < rh {
                let aj = tiledp.add(j as usize * w as usize);
                p_encode_and_deinterleave_h_one_row(
                    aj as *mut core::ffi::c_void,
                    bj as *mut core::ffi::c_void,
                    rw,
                    if cas_row == 0 { 1 } else { 0 },
                );
                j += 1;
            }
        } else {
            let mut num_jobs = num_threads as OPJ_UINT32;
            if rh < num_jobs {
                num_jobs = rh;
            }
            let step_j = rh / num_jobs;
            let mut j = 0;
            while j < num_jobs {
                let job = opj_malloc::opj_malloc(size_of::<opj_dwt_encode_h_job>())
                    as *mut opj_dwt_encode_h_job;
                if job.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_aligned_free(bj as OpjStubField);
                    return 0;
                }
                (*job).h.mem = opj_malloc::opj_aligned_32_malloc(l_data_size) as *mut OPJ_INT32;
                if (*job).h.mem.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_free(job as OpjStubField);
                    opj_malloc::opj_aligned_free(bj as OpjStubField);
                    return 0;
                }
                (*job).h.dn = dn;
                (*job).h.sn = sn;
                (*job).h.cas = cas_row;
                (*job).rw = rw;
                (*job).w = w;
                (*job).tiledp = tiledp;
                (*job).min_j = j * step_j;
                (*job).max_j = (j + 1) * step_j;
                if j == num_jobs - 1 {
                    (*job).max_j = rh;
                }
                (*job).p_function = p_encode_and_deinterleave_h_one_row;
                thread::opj_thread_pool_submit_job(
                    tp,
                    opj_dwt_encode_h_func as OpjStubField,
                    job as OpjStubField,
                );
                j += 1;
            }
            thread::opj_thread_pool_wait_completion(tp, 0);
        }

        l_cur_res = l_last_res;
        l_last_res = l_last_res.sub(1);
    }

    opj_malloc::opj_aligned_free(bj as OpjStubField);
    1
}

/// Original C function: `opj_dwt_encode` (openjpeg/src/lib/openjp2/dwt.c:2125).
pub unsafe fn opj_dwt_encode(p_tcd: *mut tcd::opj_tcd, tilec: *mut tcd::opj_tcd_tilecomp) -> i32 {
    opj_dwt_encode_procedure(
        (*p_tcd).thread_pool,
        tilec,
        opj_dwt_encode_and_deinterleave_v,
        opj_dwt_encode_and_deinterleave_h_one_row,
    )
}

/// Original C function: `opj_dwt_decode` (openjpeg/src/lib/openjp2/dwt.c:2136).
pub unsafe fn opj_dwt_decode(
    p_tcd: *mut tcd::opj_tcd,
    tilec: *mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> i32 {
    if (*p_tcd).whole_tile_decoding != 0 {
        opj_dwt_decode_tile((*p_tcd).thread_pool, tilec, numres)
    } else {
        opj_dwt_decode_partial_tile(tilec, numres)
    }
}

/// Original C function: `opj_dwt_getnorm` (openjpeg/src/lib/openjp2/dwt.c:2149).
pub unsafe fn opj_dwt_getnorm(mut level: u32, orient: u32) -> f64 {
    assert!(orient < 4);
    if orient == 0 && level >= 10 {
        level = 9;
    } else if orient > 0 && level >= 9 {
        level = 8;
    }
    OPJ_DWT_NORMS[orient as usize][level as usize]
}

/// Original C function: `opj_dwt_encode_real` (openjpeg/src/lib/openjp2/dwt.c:2165).
pub unsafe fn opj_dwt_encode_real(
    p_tcd: *mut tcd::opj_tcd,
    tilec: *mut tcd::opj_tcd_tilecomp,
) -> i32 {
    opj_dwt_encode_procedure(
        (*p_tcd).thread_pool,
        tilec,
        opj_dwt_encode_and_deinterleave_v_real,
        opj_dwt_encode_and_deinterleave_h_one_row_real,
    )
}

/// Original C function: `opj_dwt_getnorm_real` (openjpeg/src/lib/openjp2/dwt.c:2176).
pub unsafe fn opj_dwt_getnorm_real(mut level: u32, orient: u32) -> f64 {
    assert!(orient < 4);
    if orient == 0 && level >= 10 {
        level = 9;
    } else if orient > 0 && level >= 9 {
        level = 8;
    }
    OPJ_DWT_NORMS_REAL[orient as usize][level as usize]
}

/// Original C function: `opj_dwt_calc_explicit_stepsizes` (openjpeg/src/lib/openjp2/dwt.c:2189).
pub unsafe fn opj_dwt_calc_explicit_stepsizes(tccp: *mut j2k::opj_tccp, prec: u32) {
    let numbands = 3 * (*tccp).numresolutions - 2;
    let stepsizes = (*tccp).stepsizes as *mut j2k::opj_stepsize;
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
        let level = (*tccp).numresolutions - 1 - resno;
        let gain = if (*tccp).qmfbid == 0 {
            0
        } else if orient == 0 {
            0
        } else if orient == 1 || orient == 2 {
            1
        } else {
            2
        };
        let stepsize = if (*tccp).qntsty == 0 {
            1.0
        } else {
            let norm = opj_dwt_getnorm_real(level, orient);
            ((1u32 << gain) as f64) / norm
        };
        opj_dwt_encode_stepsize(
            (stepsize * 8192.0).floor() as i32,
            (prec + gain) as i32,
            stepsizes.add(bandno as usize),
        );
        bandno += 1;
    }
}

/// Original C function: `opj_dwt_max_resolution` (openjpeg/src/lib/openjp2/dwt.c:2216).
pub unsafe fn opj_dwt_max_resolution(r: *mut tcd::opj_tcd_resolution, mut i: u32) -> u32 {
    let mut r = r;
    let mut mr = 0;
    while {
        i -= 1;
        i != 0
    } {
        r = r.add(1);
        let mut w = ((*r).x1 - (*r).x0) as OPJ_UINT32;
        if mr < w {
            mr = w;
        }
        w = ((*r).y1 - (*r).y0) as OPJ_UINT32;
        if mr < w {
            mr = w;
        }
    }
    mr
}

/// Original C function: `opj_dwt_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c:2242).
pub unsafe fn opj_dwt_decode_h_func(user_data: *mut core::ffi::c_void, tls: OpjStubField) {
    let _ = tls;
    let job = user_data as *mut opj_dwt_decode_h_job;
    let mut j = (*job).min_j;
    while j < (*job).max_j {
        opj_idwt53_h(&(*job).h, (*job).tiledp.add(j as usize * (*job).w as usize));
        j += 1;
    }
    opj_malloc::opj_aligned_free((*job).h.mem as OpjStubField);
    opj_malloc::opj_free(job as OpjStubField);
}

/// Original C function: `opj_dwt_decode_v_func` (openjpeg/src/lib/openjp2/dwt.c:2266).
pub unsafe fn opj_dwt_decode_v_func(user_data: *mut core::ffi::c_void, tls: OpjStubField) {
    let _ = tls;
    let job = user_data as *mut opj_dwt_decode_v_job;
    let mut j = (*job).min_j;
    while j + PARALLEL_COLS_53 as OPJ_UINT32 <= (*job).max_j {
        opj_idwt53_v(
            &(*job).v,
            (*job).tiledp.add(j as usize),
            (*job).w as usize,
            PARALLEL_COLS_53 as OPJ_INT32,
        );
        j += PARALLEL_COLS_53 as OPJ_UINT32;
    }
    if j < (*job).max_j {
        opj_idwt53_v(
            &(*job).v,
            (*job).tiledp.add(j as usize),
            (*job).w as usize,
            ((*job).max_j - j) as OPJ_INT32,
        );
    }
    opj_malloc::opj_aligned_free((*job).v.mem as OpjStubField);
    opj_malloc::opj_free(job as OpjStubField);
}

/// Original C function: `opj_dwt_decode_tile` (openjpeg/src/lib/openjp2/dwt.c:2290).
pub unsafe fn opj_dwt_decode_tile(
    tp: OpjStubField,
    tilec: *mut tcd::opj_tcd_tilecomp,
    mut numres: u32,
) -> i32 {
    let mut h = dwt_local::default();
    let mut v = dwt_local::default();
    let mut tr = (*tilec).resolutions;
    let mut rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
    let mut rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
    let w = ((*(*tilec)
        .resolutions
        .add((*tilec).minimum_num_resolutions as usize - 1))
    .x1 - (*(*tilec)
        .resolutions
        .add((*tilec).minimum_num_resolutions as usize - 1))
    .x0) as OPJ_UINT32;

    if numres == 1 || w == 0 {
        return 1;
    }
    let num_threads = thread::opj_thread_pool_get_thread_count(tp);
    let mut h_mem_size = opj_dwt_max_resolution(tr, numres) as usize;
    if h_mem_size > usize::MAX / PARALLEL_COLS_53 / size_of::<OPJ_INT32>() {
        return 0;
    }
    h_mem_size *= PARALLEL_COLS_53 * size_of::<OPJ_INT32>();
    h.mem = opj_malloc::opj_aligned_32_malloc(h_mem_size) as *mut OPJ_INT32;
    if h.mem.is_null() {
        return 0;
    }
    v.mem = h.mem;

    while {
        numres -= 1;
        numres != 0
    } {
        let tiledp = (*tilec).data;
        tr = tr.add(1);
        h.sn = rw as OPJ_INT32;
        v.sn = rh as OPJ_INT32;
        rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
        rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
        h.dn = (rw - h.sn as OPJ_UINT32) as OPJ_INT32;
        h.cas = (*tr).x0 % 2;

        if num_threads <= 1 || rh <= 1 {
            let mut j = 0;
            while j < rh {
                opj_idwt53_h(&h, tiledp.add(j as usize * w as usize));
                j += 1;
            }
        } else {
            let mut num_jobs = num_threads as OPJ_UINT32;
            if rh < num_jobs {
                num_jobs = rh;
            }
            let step_j = rh / num_jobs;
            let mut j = 0;
            while j < num_jobs {
                let job = opj_malloc::opj_malloc(size_of::<opj_dwt_decode_h_job>())
                    as *mut opj_dwt_decode_h_job;
                if job.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_aligned_free(h.mem as OpjStubField);
                    return 0;
                }
                (*job).h = h;
                (*job).rw = rw;
                (*job).w = w;
                (*job).tiledp = tiledp;
                (*job).min_j = j * step_j;
                (*job).max_j = (j + 1) * step_j;
                if j == num_jobs - 1 {
                    (*job).max_j = rh;
                }
                (*job).h.mem = opj_malloc::opj_aligned_32_malloc(h_mem_size) as *mut OPJ_INT32;
                if (*job).h.mem.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_free(job as OpjStubField);
                    opj_malloc::opj_aligned_free(h.mem as OpjStubField);
                    return 0;
                }
                thread::opj_thread_pool_submit_job(
                    tp,
                    opj_dwt_decode_h_func as OpjStubField,
                    job as OpjStubField,
                );
                j += 1;
            }
            thread::opj_thread_pool_wait_completion(tp, 0);
        }

        v.dn = (rh - v.sn as OPJ_UINT32) as OPJ_INT32;
        v.cas = (*tr).y0 % 2;
        if num_threads <= 1 || rw <= 1 {
            let mut j = 0;
            while j + PARALLEL_COLS_53 as OPJ_UINT32 <= rw {
                opj_idwt53_v(
                    &v,
                    tiledp.add(j as usize),
                    w as usize,
                    PARALLEL_COLS_53 as i32,
                );
                j += PARALLEL_COLS_53 as OPJ_UINT32;
            }
            if j < rw {
                opj_idwt53_v(
                    &v,
                    tiledp.add(j as usize),
                    w as usize,
                    (rw - j) as OPJ_INT32,
                );
            }
        } else {
            let mut num_jobs = num_threads as OPJ_UINT32;
            if rw < num_jobs {
                num_jobs = rw;
            }
            let step_j = rw / num_jobs;
            let mut j = 0;
            while j < num_jobs {
                let job = opj_malloc::opj_malloc(size_of::<opj_dwt_decode_v_job>())
                    as *mut opj_dwt_decode_v_job;
                if job.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_aligned_free(v.mem as OpjStubField);
                    return 0;
                }
                (*job).v = v;
                (*job).rh = rh;
                (*job).w = w;
                (*job).tiledp = tiledp;
                (*job).min_j = j * step_j;
                (*job).max_j = (j + 1) * step_j;
                if j == num_jobs - 1 {
                    (*job).max_j = rw;
                }
                (*job).v.mem = opj_malloc::opj_aligned_32_malloc(h_mem_size) as *mut OPJ_INT32;
                if (*job).v.mem.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_free(job as OpjStubField);
                    opj_malloc::opj_aligned_free(v.mem as OpjStubField);
                    return 0;
                }
                thread::opj_thread_pool_submit_job(
                    tp,
                    opj_dwt_decode_v_func as OpjStubField,
                    job as OpjStubField,
                );
                j += 1;
            }
            thread::opj_thread_pool_wait_completion(tp, 0);
        }
    }
    opj_malloc::opj_aligned_free(h.mem as OpjStubField);
    1
}

/// Original C function: `opj_dwt_interleave_partial_h` (openjpeg/src/lib/openjp2/dwt.c:2454).
pub unsafe fn opj_dwt_interleave_partial_h(
    dest: *mut OPJ_INT32,
    cas: i32,
    sa: OpjStubField,
    sa_line: u32,
    sn: u32,
    win_l_x0: u32,
    win_l_x1: u32,
    win_h_x0: u32,
    win_h_x1: u32,
) {
    let mut ret = sparse_array::opj_sparse_array_int32_read(
        sa,
        win_l_x0,
        sa_line,
        win_l_x1,
        sa_line + 1,
        dest.add(cas as usize + 2 * win_l_x0 as usize) as OpjStubField,
        2,
        0,
        1,
    );
    assert!(ret != 0);
    ret = sparse_array::opj_sparse_array_int32_read(
        sa,
        sn + win_h_x0,
        sa_line,
        sn + win_h_x1,
        sa_line + 1,
        dest.add((1 - cas) as usize + 2 * win_h_x0 as usize) as OpjStubField,
        2,
        0,
        1,
    );
    assert!(ret != 0);
}

/// Original C function: `opj_dwt_interleave_partial_v` (openjpeg/src/lib/openjp2/dwt.c:2481).
pub unsafe fn opj_dwt_interleave_partial_v(
    dest: *mut OPJ_INT32,
    cas: i32,
    sa: OpjStubField,
    sa_col: u32,
    nb_cols: u32,
    sn: u32,
    win_l_y0: u32,
    win_l_y1: u32,
    win_h_y0: u32,
    win_h_y1: u32,
) {
    let mut ret = sparse_array::opj_sparse_array_int32_read(
        sa,
        sa_col,
        win_l_y0,
        sa_col + nb_cols,
        win_l_y1,
        dest.add(cas as usize * 4 + 2 * 4 * win_l_y0 as usize) as OpjStubField,
        1,
        2 * 4,
        1,
    );
    assert!(ret != 0);
    ret = sparse_array::opj_sparse_array_int32_read(
        sa,
        sa_col,
        sn + win_h_y0,
        sa_col + nb_cols,
        sn + win_h_y1,
        dest.add((1 - cas) as usize * 4 + 2 * 4 * win_h_y0 as usize) as OpjStubField,
        1,
        2 * 4,
        1,
    );
    assert!(ret != 0);
}

/// Original C function: `opj_dwt_decode_partial_1` (openjpeg/src/lib/openjp2/dwt.c:2508).
pub unsafe fn opj_dwt_decode_partial_1(
    a: *mut OPJ_INT32,
    dn: i32,
    sn: i32,
    cas: i32,
    win_l_x0: i32,
    win_l_x1: i32,
    win_h_x0: i32,
    win_h_x1: i32,
) {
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
            d!(i) = opj_intmath::opj_int_sub_no_overflow(
                d!(i),
                opj_intmath::opj_int_add_no_overflow(
                    opj_intmath::opj_int_add_no_overflow(ss_!(i), ss_!(i + 1)),
                    2,
                ) >> 2,
            );
            i += 1;
        }
        i = win_h_x0;
        while i < win_h_x1 {
            s!(i) = opj_intmath::opj_int_add_no_overflow(
                s!(i),
                opj_intmath::opj_int_add_no_overflow(dd_!(i), dd_!(i - 1)) >> 1,
            );
            i += 1;
        }
    }
}

/// Original C function: `opj_dwt_decode_partial_1_parallel` (openjpeg/src/lib/openjp2/dwt.c:2593).
pub unsafe fn opj_dwt_decode_partial_1_parallel(
    a: *mut OPJ_INT32,
    nb_cols: u32,
    dn: i32,
    sn: i32,
    cas: i32,
    win_l_x0: i32,
    win_l_x1: i32,
    win_h_x0: i32,
    win_h_x1: i32,
) {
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
                d_off!(i, off) = opj_intmath::opj_int_sub_no_overflow(
                    d_off!(i, off),
                    opj_intmath::opj_int_add_no_overflow(
                        opj_intmath::opj_int_add_no_overflow(
                            ss__off!(i, off),
                            ss__off!(i + 1, off),
                        ),
                        2,
                    ) >> 2,
                );
            }
            i += 1;
        }
        i = win_h_x0;
        while i < win_h_x1 {
            for off in 0..4 {
                s_off!(i, off) = opj_intmath::opj_int_add_no_overflow(
                    s_off!(i, off),
                    opj_intmath::opj_int_add_no_overflow(dd__off!(i, off), dd__off!(i - 1, off))
                        >> 1,
                );
            }
            i += 1;
        }
    }
}

/// Original C function: `opj_dwt_get_band_coordinates` (openjpeg/src/lib/openjp2/dwt.c:2735).
pub unsafe fn opj_dwt_get_band_coordinates(
    tilec: *mut tcd::opj_tcd_tilecomp,
    resno: u32,
    bandno: u32,
    tcx0: u32,
    tcy0: u32,
    tcx1: u32,
    tcy1: u32,
    tbx0: *mut u32,
    tby0: *mut u32,
    tbx1: *mut u32,
    tby1: *mut u32,
) {
    let nb = if resno == 0 {
        (*tilec).numresolutions - 1
    } else {
        (*tilec).numresolutions - resno
    };
    let x0b = bandno & 1;
    let y0b = bandno >> 1;
    if !tbx0.is_null() {
        *tbx0 = if nb == 0 {
            tcx0
        } else if tcx0 <= (1u32 << (nb - 1)) * x0b {
            0
        } else {
            opj_intmath::opj_uint_ceildivpow2(tcx0 - (1u32 << (nb - 1)) * x0b, nb)
        };
    }
    if !tby0.is_null() {
        *tby0 = if nb == 0 {
            tcy0
        } else if tcy0 <= (1u32 << (nb - 1)) * y0b {
            0
        } else {
            opj_intmath::opj_uint_ceildivpow2(tcy0 - (1u32 << (nb - 1)) * y0b, nb)
        };
    }
    if !tbx1.is_null() {
        *tbx1 = if nb == 0 {
            tcx1
        } else if tcx1 <= (1u32 << (nb - 1)) * x0b {
            0
        } else {
            opj_intmath::opj_uint_ceildivpow2(tcx1 - (1u32 << (nb - 1)) * x0b, nb)
        };
    }
    if !tby1.is_null() {
        *tby1 = if nb == 0 {
            tcy1
        } else if tcy1 <= (1u32 << (nb - 1)) * y0b {
            0
        } else {
            opj_intmath::opj_uint_ceildivpow2(tcy1 - (1u32 << (nb - 1)) * y0b, nb)
        };
    }
}

/// Original C function: `opj_dwt_segment_grow` (openjpeg/src/lib/openjp2/dwt.c:2777).
pub unsafe fn opj_dwt_segment_grow(
    filter_width: u32,
    max_size: u32,
    start: *mut u32,
    end: *mut u32,
) {
    *start = opj_intmath::opj_uint_subs(*start, filter_width);
    *end = opj_intmath::opj_uint_adds(*end, filter_width);
    *end = opj_intmath::opj_uint_min(*end, max_size);
}

/// Original C function: `opj_dwt_init_sparse_array` (openjpeg/src/lib/openjp2/dwt.c:2788).
pub unsafe fn opj_dwt_init_sparse_array(
    tilec: *mut tcd::opj_tcd_tilecomp,
    numres: u32,
) -> OpjStubField {
    let tr_max = (*tilec).resolutions.add(numres as usize - 1);
    let w = ((*tr_max).x1 - (*tr_max).x0) as OPJ_UINT32;
    let h = ((*tr_max).y1 - (*tr_max).y0) as OPJ_UINT32;
    let sa = sparse_array::opj_sparse_array_int32_create(
        w,
        h,
        opj_intmath::opj_uint_min(w, 64),
        opj_intmath::opj_uint_min(h, 64),
    );
    if sa == 0 {
        return 0;
    }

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
                    let cblk =
                        ((*precinct).cblks as *mut tcd::opj_tcd_cblk_dec).add(cblkno as usize);
                    if !(*cblk).decoded_data.is_null() {
                        let mut x = ((*cblk).x0 - (*band).x0) as OPJ_UINT32;
                        let mut y = ((*cblk).y0 - (*band).y0) as OPJ_UINT32;
                        let cblk_w = ((*cblk).x1 - (*cblk).x0) as OPJ_UINT32;
                        let cblk_h = ((*cblk).y1 - (*cblk).y0) as OPJ_UINT32;
                        if ((*band).bandno & 1) != 0 {
                            let pres = (*tilec).resolutions.add(resno as usize - 1);
                            x += ((*pres).x1 - (*pres).x0) as OPJ_UINT32;
                        }
                        if ((*band).bandno & 2) != 0 {
                            let pres = (*tilec).resolutions.add(resno as usize - 1);
                            y += ((*pres).y1 - (*pres).y0) as OPJ_UINT32;
                        }
                        if sparse_array::opj_sparse_array_int32_write(
                            sa,
                            x,
                            y,
                            x + cblk_w,
                            y + cblk_h,
                            (*cblk).decoded_data as OpjStubField,
                            1,
                            cblk_w,
                            1,
                        ) == 0
                        {
                            sparse_array::opj_sparse_array_int32_free(sa);
                            return 0;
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

    sa
}

/// Original C function: `opj_dwt_decode_partial_tile` (openjpeg/src/lib/openjp2/dwt.c:2844).
pub unsafe fn opj_dwt_decode_partial_tile(tilec: *mut tcd::opj_tcd_tilecomp, numres: u32) -> i32 {
    let mut h = dwt_local::default();
    let mut v = dwt_local::default();
    let filter_width = 2u32;
    let mut tr = (*tilec).resolutions;
    let tr_max = (*tilec).resolutions.add(numres as usize - 1);
    let mut rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
    let mut rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
    let win_tcx0 = (*tilec).win_x0;
    let win_tcy0 = (*tilec).win_y0;
    let win_tcx1 = (*tilec).win_x1;
    let win_tcy1 = (*tilec).win_y1;

    if (*tr_max).x0 == (*tr_max).x1 || (*tr_max).y0 == (*tr_max).y1 {
        return 1;
    }

    let sa = opj_dwt_init_sparse_array(tilec, numres);
    if sa == 0 {
        return 0;
    }

    if numres == 1 {
        let ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            (*tr_max).win_x0 - (*tr_max).x0 as OPJ_UINT32,
            (*tr_max).win_y0 - (*tr_max).y0 as OPJ_UINT32,
            (*tr_max).win_x1 - (*tr_max).x0 as OPJ_UINT32,
            (*tr_max).win_y1 - (*tr_max).y0 as OPJ_UINT32,
            (*tilec).data_win as OpjStubField,
            1,
            (*tr_max).win_x1 - (*tr_max).win_x0,
            1,
        );
        assert!(ret != 0);
        sparse_array::opj_sparse_array_int32_free(sa);
        return 1;
    }

    let mut h_mem_size = opj_dwt_max_resolution(tr, numres) as usize;
    if h_mem_size > usize::MAX / (4 * size_of::<OPJ_INT32>()) {
        sparse_array::opj_sparse_array_int32_free(sa);
        return 0;
    }
    h_mem_size *= 4 * size_of::<OPJ_INT32>();
    h.mem = opj_malloc::opj_aligned_32_malloc(h_mem_size) as *mut OPJ_INT32;
    if h.mem.is_null() {
        sparse_array::opj_sparse_array_int32_free(sa);
        return 0;
    }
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
        h.sn = rw as OPJ_INT32;
        v.sn = rh as OPJ_INT32;

        rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
        rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;

        h.dn = (rw - h.sn as OPJ_UINT32) as OPJ_INT32;
        h.cas = (*tr).x0 % 2;
        v.dn = (rh - v.sn as OPJ_UINT32) as OPJ_INT32;
        v.cas = (*tr).y0 % 2;

        opj_dwt_get_band_coordinates(
            tilec,
            resno,
            0,
            win_tcx0,
            win_tcy0,
            win_tcx1,
            win_tcy1,
            &mut win_ll_x0,
            &mut win_ll_y0,
            &mut win_ll_x1,
            &mut win_ll_y1,
        );
        opj_dwt_get_band_coordinates(
            tilec,
            resno,
            1,
            win_tcx0,
            win_tcy0,
            win_tcx1,
            win_tcy1,
            &mut win_hl_x0,
            core::ptr::null_mut(),
            &mut win_hl_x1,
            core::ptr::null_mut(),
        );
        opj_dwt_get_band_coordinates(
            tilec,
            resno,
            2,
            win_tcx0,
            win_tcy0,
            win_tcx1,
            win_tcy1,
            core::ptr::null_mut(),
            &mut win_lh_y0,
            core::ptr::null_mut(),
            &mut win_lh_y1,
        );

        let tr_ll_x0 = (*tr).bands[1].x0 as OPJ_UINT32;
        let tr_ll_y0 = (*tr).bands[0].y0 as OPJ_UINT32;
        let tr_hl_x0 = (*tr).bands[0].x0 as OPJ_UINT32;
        let tr_lh_y0 = (*tr).bands[1].y0 as OPJ_UINT32;

        win_ll_x0 = opj_intmath::opj_uint_subs(win_ll_x0, tr_ll_x0);
        win_ll_y0 = opj_intmath::opj_uint_subs(win_ll_y0, tr_ll_y0);
        win_ll_x1 = opj_intmath::opj_uint_subs(win_ll_x1, tr_ll_x0);
        win_ll_y1 = opj_intmath::opj_uint_subs(win_ll_y1, tr_ll_y0);
        win_hl_x0 = opj_intmath::opj_uint_subs(win_hl_x0, tr_hl_x0);
        win_hl_x1 = opj_intmath::opj_uint_subs(win_hl_x1, tr_hl_x0);
        win_lh_y0 = opj_intmath::opj_uint_subs(win_lh_y0, tr_lh_y0);
        win_lh_y1 = opj_intmath::opj_uint_subs(win_lh_y1, tr_lh_y0);

        opj_dwt_segment_grow(
            filter_width,
            h.sn as OPJ_UINT32,
            &mut win_ll_x0,
            &mut win_ll_x1,
        );
        opj_dwt_segment_grow(
            filter_width,
            h.dn as OPJ_UINT32,
            &mut win_hl_x0,
            &mut win_hl_x1,
        );
        opj_dwt_segment_grow(
            filter_width,
            v.sn as OPJ_UINT32,
            &mut win_ll_y0,
            &mut win_ll_y1,
        );
        opj_dwt_segment_grow(
            filter_width,
            v.dn as OPJ_UINT32,
            &mut win_lh_y0,
            &mut win_lh_y1,
        );

        let (win_tr_x0, win_tr_x1) = if h.cas == 0 {
            (
                opj_intmath::opj_uint_min(2 * win_ll_x0, 2 * win_hl_x0 + 1),
                opj_intmath::opj_uint_min(
                    opj_intmath::opj_uint_max(2 * win_ll_x1, 2 * win_hl_x1 + 1),
                    rw,
                ),
            )
        } else {
            (
                opj_intmath::opj_uint_min(2 * win_hl_x0, 2 * win_ll_x0 + 1),
                opj_intmath::opj_uint_min(
                    opj_intmath::opj_uint_max(2 * win_hl_x1, 2 * win_ll_x1 + 1),
                    rw,
                ),
            )
        };
        let (win_tr_y0, win_tr_y1) = if v.cas == 0 {
            (
                opj_intmath::opj_uint_min(2 * win_ll_y0, 2 * win_lh_y0 + 1),
                opj_intmath::opj_uint_min(
                    opj_intmath::opj_uint_max(2 * win_ll_y1, 2 * win_lh_y1 + 1),
                    rh,
                ),
            )
        } else {
            (
                opj_intmath::opj_uint_min(2 * win_lh_y0, 2 * win_ll_y0 + 1),
                opj_intmath::opj_uint_min(
                    opj_intmath::opj_uint_max(2 * win_lh_y1, 2 * win_ll_y1 + 1),
                    rh,
                ),
            )
        };

        let mut j = 0;
        while j < rh {
            if (j >= win_ll_y0 && j < win_ll_y1)
                || (j >= win_lh_y0 + v.sn as OPJ_UINT32 && j < win_lh_y1 + v.sn as OPJ_UINT32)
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
                    sa,
                    j,
                    h.sn as OPJ_UINT32,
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
                    win_ll_x0 as OPJ_INT32,
                    win_ll_x1 as OPJ_INT32,
                    win_hl_x0 as OPJ_INT32,
                    win_hl_x1 as OPJ_INT32,
                );
                if sparse_array::opj_sparse_array_int32_write(
                    sa,
                    win_tr_x0,
                    j,
                    win_tr_x1,
                    j + 1,
                    h.mem.add(win_tr_x0 as usize) as OpjStubField,
                    1,
                    0,
                    1,
                ) == 0
                {
                    sparse_array::opj_sparse_array_int32_free(sa);
                    opj_malloc::opj_aligned_free(h.mem as OpjStubField);
                    return 0;
                }
            }
            j += 1;
        }

        let mut i = win_tr_x0;
        while i < win_tr_x1 {
            let nb_cols = opj_intmath::opj_uint_min(4, win_tr_x1 - i);
            opj_dwt_interleave_partial_v(
                v.mem,
                v.cas,
                sa,
                i,
                nb_cols,
                v.sn as OPJ_UINT32,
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
                win_ll_y0 as OPJ_INT32,
                win_ll_y1 as OPJ_INT32,
                win_lh_y0 as OPJ_INT32,
                win_lh_y1 as OPJ_INT32,
            );
            if sparse_array::opj_sparse_array_int32_write(
                sa,
                i,
                win_tr_y0,
                i + nb_cols,
                win_tr_y1,
                v.mem.add((4 * win_tr_y0) as usize) as OpjStubField,
                1,
                4,
                1,
            ) == 0
            {
                sparse_array::opj_sparse_array_int32_free(sa);
                opj_malloc::opj_aligned_free(h.mem as OpjStubField);
                return 0;
            }
            i += nb_cols;
        }

        resno += 1;
    }
    opj_malloc::opj_aligned_free(h.mem as OpjStubField);

    let ret = sparse_array::opj_sparse_array_int32_read(
        sa,
        (*tr_max).win_x0 - (*tr_max).x0 as OPJ_UINT32,
        (*tr_max).win_y0 - (*tr_max).y0 as OPJ_UINT32,
        (*tr_max).win_x1 - (*tr_max).x0 as OPJ_UINT32,
        (*tr_max).win_y1 - (*tr_max).y0 as OPJ_UINT32,
        (*tilec).data_win as OpjStubField,
        1,
        (*tr_max).win_x1 - (*tr_max).win_x0,
        1,
    );
    assert!(ret != 0);
    sparse_array::opj_sparse_array_int32_free(sa);
    1
}

/// Original C function: `opj_v8dwt_interleave_h` (openjpeg/src/lib/openjp2/dwt.c:3090).
pub unsafe fn opj_v8dwt_interleave_h(
    dwt: *mut v8dwt_local,
    mut a: *mut OPJ_FLOAT32,
    width: u32,
    remaining_height: u32,
) {
    let mut bi = (*dwt).wavelet.add((*dwt).cas as usize) as *mut OPJ_FLOAT32;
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
        bi = (*dwt).wavelet.add((1 - (*dwt).cas) as usize) as *mut OPJ_FLOAT32;
        a = a.add((*dwt).sn as usize);
        x0 = (*dwt).win_h_x0;
        x1 = (*dwt).win_h_x1;
    }
}

/// Original C function: `opj_v8dwt_interleave_partial_h` (openjpeg/src/lib/openjp2/dwt.c:3174).
pub unsafe fn opj_v8dwt_interleave_partial_h(
    dwt: *mut v8dwt_local,
    sa: OpjStubField,
    sa_line: u32,
    remaining_height: u32,
) {
    let mut i = 0;
    while i < remaining_height {
        let mut ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            (*dwt).win_l_x0,
            sa_line + i,
            (*dwt).win_l_x1,
            sa_line + i + 1,
            ((*dwt)
                .wavelet
                .add((*dwt).cas as usize + 2 * (*dwt).win_l_x0 as usize)
                as *mut OPJ_INT32)
                .add(i as usize) as OpjStubField,
            2 * NB_ELTS_V8 as u32,
            0,
            1,
        );
        assert!(ret != 0);
        ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            (*dwt).sn as OPJ_UINT32 + (*dwt).win_h_x0,
            sa_line + i,
            (*dwt).sn as OPJ_UINT32 + (*dwt).win_h_x1,
            sa_line + i + 1,
            ((*dwt)
                .wavelet
                .add((1 - (*dwt).cas) as usize + 2 * (*dwt).win_h_x0 as usize)
                as *mut OPJ_INT32)
                .add(i as usize) as OpjStubField,
            2 * NB_ELTS_V8 as u32,
            0,
            1,
        );
        assert!(ret != 0);
        i += 1;
    }
}

/// Original C function: `opj_v8dwt_interleave_v` (openjpeg/src/lib/openjp2/dwt.c:3200).
pub unsafe fn opj_v8dwt_interleave_v(
    dwt: *mut v8dwt_local,
    mut a: *mut OPJ_FLOAT32,
    width: u32,
    nb_elts_read: u32,
) {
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

/// Original C function: `opj_v8dwt_interleave_partial_v` (openjpeg/src/lib/openjp2/dwt.c:3222).
pub unsafe fn opj_v8dwt_interleave_partial_v(
    dwt: *mut v8dwt_local,
    sa: OpjStubField,
    sa_col: u32,
    nb_elts_read: u32,
) {
    let mut ret = sparse_array::opj_sparse_array_int32_read(
        sa,
        sa_col,
        (*dwt).win_l_x0,
        sa_col + nb_elts_read,
        (*dwt).win_l_x1,
        (*dwt)
            .wavelet
            .add((*dwt).cas as usize + 2 * (*dwt).win_l_x0 as usize) as OpjStubField,
        1,
        2 * NB_ELTS_V8 as u32,
        1,
    );
    assert!(ret != 0);
    ret = sparse_array::opj_sparse_array_int32_read(
        sa,
        sa_col,
        (*dwt).sn as OPJ_UINT32 + (*dwt).win_h_x0,
        sa_col + nb_elts_read,
        (*dwt).sn as OPJ_UINT32 + (*dwt).win_h_x1,
        (*dwt)
            .wavelet
            .add((1 - (*dwt).cas) as usize + 2 * (*dwt).win_h_x0 as usize) as OpjStubField,
        1,
        2 * NB_ELTS_V8 as u32,
        1,
    );
    assert!(ret != 0);
}

/// Original C function: `opj_v8dwt_decode_step1_sse` (openjpeg/src/lib/openjp2/dwt.c:3245).
pub unsafe fn opj_v8dwt_decode_step1_sse(w: *mut opj_v8_t, start: u32, end: u32, c: f32) {
    opj_v8dwt_decode_step1(w, start, end, c);
}

/// Original C function: `opj_v8dwt_decode_step2_sse` (openjpeg/src/lib/openjp2/dwt.c:3261).
pub unsafe fn opj_v8dwt_decode_step2_sse(
    l: *mut opj_v8_t,
    w: *mut opj_v8_t,
    start: u32,
    end: u32,
    m: u32,
    c: f32,
) {
    opj_v8dwt_decode_step2(l, w, start, end, m, c);
}

/// Original C function: `opj_v8dwt_decode_step1_neon` (openjpeg/src/lib/openjp2/dwt.c:3300).
pub unsafe fn opj_v8dwt_decode_step1_neon(w: *mut opj_v8_t, start: u32, end: u32, c: f32) {
    let fw = w as *mut OPJ_FLOAT32;
    let mut i = start;
    while i < end {
        let base = i as usize * 2 * NB_ELTS_V8;
        let mut j = 0;
        while j < NB_ELTS_V8 {
            *fw.add(base + j) *= c;
            j += 1;
        }
        i += 1;
    }
}

/// Original C function: `opj_v8dwt_decode_step2_neon` (openjpeg/src/lib/openjp2/dwt.c:3318).
pub unsafe fn opj_v8dwt_decode_step2_neon(
    l: *mut opj_v8_t,
    w: *mut opj_v8_t,
    start: u32,
    end: u32,
    m: u32,
    c: f32,
) {
    opj_v8dwt_decode_step2(l, w, start, end, m, c);
}

/// Original C function: `opj_v8dwt_decode_step1` (openjpeg/src/lib/openjp2/dwt.c:3366).
pub unsafe fn opj_v8dwt_decode_step1(w: *mut opj_v8_t, start: u32, end: u32, c: f32) {
    let fw = w as *mut OPJ_FLOAT32;
    let mut i = start;
    while i < end {
        let base = i as usize * 2 * NB_ELTS_V8;
        let mut j = 0;
        while j < NB_ELTS_V8 {
            *fw.add(base + j) *= c;
            j += 1;
        }
        i += 1;
    }
}

/// Original C function: `opj_v8dwt_decode_step2` (openjpeg/src/lib/openjp2/dwt.c:3386).
pub unsafe fn opj_v8dwt_decode_step2(
    l: *mut opj_v8_t,
    w: *mut opj_v8_t,
    start: u32,
    end: u32,
    m: u32,
    mut c: f32,
) {
    let mut fl = l as *mut OPJ_FLOAT32;
    let mut fw = w as *mut OPJ_FLOAT32;
    let imax = opj_intmath::opj_uint_min(end, m);
    if start > 0 {
        fw = fw.add(2 * NB_ELTS_V8 * start as usize);
        fl = fw.sub(2 * NB_ELTS_V8);
    }
    let mut i = start;
    while i < imax {
        let mut j = 0;
        while j < NB_ELTS_V8 {
            *fw.sub(NB_ELTS_V8).add(j) += (*fl.add(j) + *fw.add(j)) * c;
            j += 1;
        }
        fl = fw;
        fw = fw.add(2 * NB_ELTS_V8);
        i += 1;
    }
    if m < end {
        assert!(m + 1 == end);
        c += c;
        let mut j = 0;
        while j < NB_ELTS_V8 {
            *fw.sub(NB_ELTS_V8).add(j) += *fl.add(j) * c;
            j += 1;
        }
    }
}

/// Original C function: `opj_v8dwt_decode` (openjpeg/src/lib/openjp2/dwt.c:3432).
pub unsafe fn opj_v8dwt_decode(dwt: *mut v8dwt_local) {
    let two_inv_k = 1.625732422f32;
    let (a, b) = if (*dwt).cas == 0 {
        if !((*dwt).dn > 0 || (*dwt).sn > 1) {
            return;
        }
        (0isize, 1isize)
    } else {
        if !((*dwt).sn > 0 || (*dwt).dn > 1) {
            return;
        }
        (1isize, 0isize)
    };

    opj_v8dwt_decode_step1(
        (*dwt).wavelet.offset(a),
        (*dwt).win_l_x0,
        (*dwt).win_l_x1,
        OPJ_K,
    );
    opj_v8dwt_decode_step1(
        (*dwt).wavelet.offset(b),
        (*dwt).win_h_x0,
        (*dwt).win_h_x1,
        two_inv_k,
    );
    opj_v8dwt_decode_step2(
        (*dwt).wavelet.offset(b),
        (*dwt).wavelet.offset(a + 1),
        (*dwt).win_l_x0,
        (*dwt).win_l_x1,
        opj_intmath::opj_int_min((*dwt).sn, (*dwt).dn - a as i32) as OPJ_UINT32,
        -OPJ_DWT_DELTA,
    );
    opj_v8dwt_decode_step2(
        (*dwt).wavelet.offset(a),
        (*dwt).wavelet.offset(b + 1),
        (*dwt).win_h_x0,
        (*dwt).win_h_x1,
        opj_intmath::opj_int_min((*dwt).dn, (*dwt).sn - b as i32) as OPJ_UINT32,
        -OPJ_DWT_GAMMA,
    );
    opj_v8dwt_decode_step2(
        (*dwt).wavelet.offset(b),
        (*dwt).wavelet.offset(a + 1),
        (*dwt).win_l_x0,
        (*dwt).win_l_x1,
        opj_intmath::opj_int_min((*dwt).sn, (*dwt).dn - a as i32) as OPJ_UINT32,
        -OPJ_DWT_BETA,
    );
    opj_v8dwt_decode_step2(
        (*dwt).wavelet.offset(a),
        (*dwt).wavelet.offset(b + 1),
        (*dwt).win_h_x0,
        (*dwt).win_h_x1,
        opj_intmath::opj_int_min((*dwt).dn, (*dwt).sn - b as i32) as OPJ_UINT32,
        -OPJ_DWT_ALPHA,
    );
}

/// Original C function: `opj_dwt97_decode_h_func` (openjpeg/src/lib/openjp2/dwt.c:3530).
pub unsafe fn opj_dwt97_decode_h_func(user_data: *mut core::ffi::c_void, tls: OpjStubField) {
    let _ = tls;
    let job = user_data as *mut opj_dwt97_decode_h_job;
    let w = (*job).w;
    assert!(((*job).nb_rows % NB_ELTS_V8 as OPJ_UINT32) == 0);

    let mut aj = (*job).aj;
    let mut j = 0;
    while j + NB_ELTS_V8 as OPJ_UINT32 <= (*job).nb_rows {
        opj_v8dwt_interleave_h(&mut (*job).h, aj, (*job).w, NB_ELTS_V8 as OPJ_UINT32);
        opj_v8dwt_decode(&mut (*job).h);

        let mut k = 0;
        while k < (*job).rw {
            *aj.add(k as usize) = (*(*job).h.wavelet.add(k as usize)).f[0];
            *aj.add(k as usize + w as usize) = (*(*job).h.wavelet.add(k as usize)).f[1];
            *aj.add(k as usize + w as usize * 2) = (*(*job).h.wavelet.add(k as usize)).f[2];
            *aj.add(k as usize + w as usize * 3) = (*(*job).h.wavelet.add(k as usize)).f[3];
            k += 1;
        }
        k = 0;
        while k < (*job).rw {
            *aj.add(k as usize + w as usize * 4) = (*(*job).h.wavelet.add(k as usize)).f[4];
            *aj.add(k as usize + w as usize * 5) = (*(*job).h.wavelet.add(k as usize)).f[5];
            *aj.add(k as usize + w as usize * 6) = (*(*job).h.wavelet.add(k as usize)).f[6];
            *aj.add(k as usize + w as usize * 7) = (*(*job).h.wavelet.add(k as usize)).f[7];
            k += 1;
        }

        aj = aj.add(w as usize * NB_ELTS_V8);
        j += NB_ELTS_V8 as OPJ_UINT32;
    }

    opj_malloc::opj_aligned_free((*job).h.wavelet as OpjStubField);
    opj_malloc::opj_free(job as OpjStubField);
}

/// Original C function: `opj_dwt97_decode_v_func` (openjpeg/src/lib/openjp2/dwt.c:3579).
pub unsafe fn opj_dwt97_decode_v_func(user_data: *mut core::ffi::c_void, tls: OpjStubField) {
    let _ = tls;
    let job = user_data as *mut opj_dwt97_decode_v_job;
    assert!(((*job).nb_columns % NB_ELTS_V8 as OPJ_UINT32) == 0);

    let mut aj = (*job).aj;
    let mut j = 0;
    while j + NB_ELTS_V8 as OPJ_UINT32 <= (*job).nb_columns {
        opj_v8dwt_interleave_v(&mut (*job).v, aj, (*job).w, NB_ELTS_V8 as OPJ_UINT32);
        opj_v8dwt_decode(&mut (*job).v);

        let mut k = 0;
        while k < (*job).rh {
            core::ptr::copy_nonoverlapping(
                (*job).v.wavelet.add(k as usize) as *const OPJ_FLOAT32,
                aj.add(k as usize * (*job).w as usize),
                NB_ELTS_V8,
            );
            k += 1;
        }
        aj = aj.add(NB_ELTS_V8);
        j += NB_ELTS_V8 as OPJ_UINT32;
    }

    opj_malloc::opj_aligned_free((*job).v.wavelet as OpjStubField);
    opj_malloc::opj_free(job as OpjStubField);
}

/// Original C function: `opj_dwt_decode_tile_97` (openjpeg/src/lib/openjp2/dwt.c:3612).
pub unsafe fn opj_dwt_decode_tile_97(
    tp: OpjStubField,
    tilec: OpjStubField,
    mut numres: u32,
) -> i32 {
    let tilec = tilec as *mut tcd::opj_tcd_tilecomp;
    let mut h = v8dwt_local::default();
    let mut v = v8dwt_local::default();
    let mut res = (*tilec).resolutions;
    let mut rw = ((*res).x1 - (*res).x0) as OPJ_UINT32;
    let mut rh = ((*res).y1 - (*res).y0) as OPJ_UINT32;
    let w = ((*(*tilec)
        .resolutions
        .add((*tilec).minimum_num_resolutions as usize - 1))
    .x1 - (*(*tilec)
        .resolutions
        .add((*tilec).minimum_num_resolutions as usize - 1))
    .x0) as OPJ_UINT32;
    let num_threads = thread::opj_thread_pool_get_thread_count(tp);

    if numres == 1 {
        return 1;
    }

    let l_data_size = opj_dwt_max_resolution(res, numres) as usize;
    if l_data_size > usize::MAX / size_of::<opj_v8_t>() {
        return 0;
    }
    let l_data_size_bytes = l_data_size * size_of::<opj_v8_t>();
    h.wavelet = opj_malloc::opj_aligned_malloc(l_data_size_bytes) as *mut opj_v8_t;
    if h.wavelet.is_null() {
        return 0;
    }
    v.wavelet = h.wavelet;

    while {
        numres -= 1;
        numres != 0
    } {
        let mut aj = (*tilec).data as *mut OPJ_FLOAT32;
        let mut j;

        h.sn = rw as OPJ_INT32;
        v.sn = rh as OPJ_INT32;
        res = res.add(1);

        rw = ((*res).x1 - (*res).x0) as OPJ_UINT32;
        rh = ((*res).y1 - (*res).y0) as OPJ_UINT32;

        h.dn = (rw - h.sn as OPJ_UINT32) as OPJ_INT32;
        h.cas = (*res).x0 % 2;
        h.win_l_x0 = 0;
        h.win_l_x1 = h.sn as OPJ_UINT32;
        h.win_h_x0 = 0;
        h.win_h_x1 = h.dn as OPJ_UINT32;

        if num_threads <= 1 || rh < 2 * NB_ELTS_V8 as OPJ_UINT32 {
            j = 0;
            while j + (NB_ELTS_V8 as OPJ_UINT32 - 1) < rh {
                opj_v8dwt_interleave_h(&mut h, aj, w, NB_ELTS_V8 as OPJ_UINT32);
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
                j += NB_ELTS_V8 as OPJ_UINT32;
            }
        } else {
            let mut num_jobs = num_threads as OPJ_UINT32;
            if (rh / NB_ELTS_V8 as OPJ_UINT32) < num_jobs {
                num_jobs = rh / NB_ELTS_V8 as OPJ_UINT32;
            }
            let step_j = ((rh / num_jobs) / NB_ELTS_V8 as OPJ_UINT32) * NB_ELTS_V8 as OPJ_UINT32;
            j = 0;
            while j < num_jobs {
                let job = opj_malloc::opj_malloc(size_of::<opj_dwt97_decode_h_job>())
                    as *mut opj_dwt97_decode_h_job;
                if job.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
                    return 0;
                }
                (*job).h.wavelet =
                    opj_malloc::opj_aligned_malloc(l_data_size_bytes) as *mut opj_v8_t;
                if (*job).h.wavelet.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_free(job as OpjStubField);
                    opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
                    return 0;
                }
                (*job).h.dn = h.dn;
                (*job).h.sn = h.sn;
                (*job).h.cas = h.cas;
                (*job).h.win_l_x0 = h.win_l_x0;
                (*job).h.win_l_x1 = h.win_l_x1;
                (*job).h.win_h_x0 = h.win_h_x0;
                (*job).h.win_h_x1 = h.win_h_x1;
                (*job).rw = rw;
                (*job).w = w;
                (*job).aj = aj;
                (*job).nb_rows = if j + 1 == num_jobs {
                    (rh & !(NB_ELTS_V8 as OPJ_UINT32 - 1)) - j * step_j
                } else {
                    step_j
                };
                aj = aj.add(w as usize * (*job).nb_rows as usize);
                thread::opj_thread_pool_submit_job(
                    tp,
                    opj_dwt97_decode_h_func as OpjStubField,
                    job as OpjStubField,
                );
                j += 1;
            }
            thread::opj_thread_pool_wait_completion(tp, 0);
            j = rh & !(NB_ELTS_V8 as OPJ_UINT32 - 1);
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

        v.dn = (rh - v.sn as OPJ_UINT32) as OPJ_INT32;
        v.cas = (*res).y0 % 2;
        v.win_l_x0 = 0;
        v.win_l_x1 = v.sn as OPJ_UINT32;
        v.win_h_x0 = 0;
        v.win_h_x1 = v.dn as OPJ_UINT32;

        aj = (*tilec).data as *mut OPJ_FLOAT32;
        if num_threads <= 1 || rw < 2 * NB_ELTS_V8 as OPJ_UINT32 {
            j = rw;
            while j > NB_ELTS_V8 as OPJ_UINT32 - 1 {
                opj_v8dwt_interleave_v(&mut v, aj, w, NB_ELTS_V8 as OPJ_UINT32);
                opj_v8dwt_decode(&mut v);

                let mut k = 0;
                while k < rh {
                    core::ptr::copy_nonoverlapping(
                        v.wavelet.add(k as usize) as *const OPJ_FLOAT32,
                        aj.add(k as usize * w as usize),
                        NB_ELTS_V8,
                    );
                    k += 1;
                }
                aj = aj.add(NB_ELTS_V8);
                j -= NB_ELTS_V8 as OPJ_UINT32;
            }
        } else {
            let mut num_jobs = opj_intmath::opj_uint_max((num_threads as OPJ_UINT32) / 2, 2);
            if (rw / NB_ELTS_V8 as OPJ_UINT32) < num_jobs {
                num_jobs = rw / NB_ELTS_V8 as OPJ_UINT32;
            }
            let step_j = ((rw / num_jobs) / NB_ELTS_V8 as OPJ_UINT32) * NB_ELTS_V8 as OPJ_UINT32;
            j = 0;
            while j < num_jobs {
                let job = opj_malloc::opj_malloc(size_of::<opj_dwt97_decode_v_job>())
                    as *mut opj_dwt97_decode_v_job;
                if job.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
                    return 0;
                }
                (*job).v.wavelet =
                    opj_malloc::opj_aligned_malloc(l_data_size_bytes) as *mut opj_v8_t;
                if (*job).v.wavelet.is_null() {
                    thread::opj_thread_pool_wait_completion(tp, 0);
                    opj_malloc::opj_free(job as OpjStubField);
                    opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
                    return 0;
                }
                (*job).v.dn = v.dn;
                (*job).v.sn = v.sn;
                (*job).v.cas = v.cas;
                (*job).v.win_l_x0 = v.win_l_x0;
                (*job).v.win_l_x1 = v.win_l_x1;
                (*job).v.win_h_x0 = v.win_h_x0;
                (*job).v.win_h_x1 = v.win_h_x1;
                (*job).rh = rh;
                (*job).w = w;
                (*job).aj = aj;
                (*job).nb_columns = if j + 1 == num_jobs {
                    (rw & !(NB_ELTS_V8 as OPJ_UINT32 - 1)) - j * step_j
                } else {
                    step_j
                };
                aj = aj.add((*job).nb_columns as usize);
                thread::opj_thread_pool_submit_job(
                    tp,
                    opj_dwt97_decode_v_func as OpjStubField,
                    job as OpjStubField,
                );
                j += 1;
            }
            thread::opj_thread_pool_wait_completion(tp, 0);
        }

        if (rw & (NB_ELTS_V8 as OPJ_UINT32 - 1)) != 0 {
            let j = rw & (NB_ELTS_V8 as OPJ_UINT32 - 1);
            opj_v8dwt_interleave_v(&mut v, aj, w, j);
            opj_v8dwt_decode(&mut v);

            let mut k = 0;
            while k < rh {
                core::ptr::copy_nonoverlapping(
                    v.wavelet.add(k as usize) as *const OPJ_FLOAT32,
                    aj.add(k as usize * w as usize),
                    j as usize,
                );
                k += 1;
            }
        }
    }

    opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
    1
}

/// Original C function: `opj_dwt_decode_partial_97` (openjpeg/src/lib/openjp2/dwt.c:3835).
pub unsafe fn opj_dwt_decode_partial_97(tilec: OpjStubField, numres: u32) -> i32 {
    let tilec = tilec as *mut tcd::opj_tcd_tilecomp;
    let mut h = v8dwt_local::default();
    let mut v = v8dwt_local::default();
    let filter_width = 4u32;
    let mut tr = (*tilec).resolutions;
    let tr_max = (*tilec).resolutions.add(numres as usize - 1);
    let mut rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
    let mut rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
    let win_tcx0 = (*tilec).win_x0;
    let win_tcy0 = (*tilec).win_y0;
    let win_tcx1 = (*tilec).win_x1;
    let win_tcy1 = (*tilec).win_y1;

    if (*tr_max).x0 == (*tr_max).x1 || (*tr_max).y0 == (*tr_max).y1 {
        return 1;
    }

    let sa = opj_dwt_init_sparse_array(tilec, numres);
    if sa == 0 {
        return 0;
    }

    if numres == 1 {
        let ret = sparse_array::opj_sparse_array_int32_read(
            sa,
            (*tr_max).win_x0 - (*tr_max).x0 as OPJ_UINT32,
            (*tr_max).win_y0 - (*tr_max).y0 as OPJ_UINT32,
            (*tr_max).win_x1 - (*tr_max).x0 as OPJ_UINT32,
            (*tr_max).win_y1 - (*tr_max).y0 as OPJ_UINT32,
            (*tilec).data_win as OpjStubField,
            1,
            (*tr_max).win_x1 - (*tr_max).win_x0,
            1,
        );
        assert!(ret != 0);
        sparse_array::opj_sparse_array_int32_free(sa);
        return 1;
    }

    let l_data_size = opj_dwt_max_resolution(tr, numres) as usize;
    if l_data_size > usize::MAX / size_of::<opj_v8_t>() {
        sparse_array::opj_sparse_array_int32_free(sa);
        return 0;
    }
    let l_data_size_bytes = l_data_size * size_of::<opj_v8_t>();
    h.wavelet = opj_malloc::opj_aligned_malloc(l_data_size_bytes) as *mut opj_v8_t;
    if h.wavelet.is_null() {
        sparse_array::opj_sparse_array_int32_free(sa);
        return 0;
    }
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
        h.sn = rw as OPJ_INT32;
        v.sn = rh as OPJ_INT32;

        rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
        rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;

        h.dn = (rw - h.sn as OPJ_UINT32) as OPJ_INT32;
        h.cas = (*tr).x0 % 2;
        v.dn = (rh - v.sn as OPJ_UINT32) as OPJ_INT32;
        v.cas = (*tr).y0 % 2;

        opj_dwt_get_band_coordinates(
            tilec,
            resno,
            0,
            win_tcx0,
            win_tcy0,
            win_tcx1,
            win_tcy1,
            &mut win_ll_x0,
            &mut win_ll_y0,
            &mut win_ll_x1,
            &mut win_ll_y1,
        );
        opj_dwt_get_band_coordinates(
            tilec,
            resno,
            1,
            win_tcx0,
            win_tcy0,
            win_tcx1,
            win_tcy1,
            &mut win_hl_x0,
            core::ptr::null_mut(),
            &mut win_hl_x1,
            core::ptr::null_mut(),
        );
        opj_dwt_get_band_coordinates(
            tilec,
            resno,
            2,
            win_tcx0,
            win_tcy0,
            win_tcx1,
            win_tcy1,
            core::ptr::null_mut(),
            &mut win_lh_y0,
            core::ptr::null_mut(),
            &mut win_lh_y1,
        );

        let tr_ll_x0 = (*tr).bands[1].x0 as OPJ_UINT32;
        let tr_ll_y0 = (*tr).bands[0].y0 as OPJ_UINT32;
        let tr_hl_x0 = (*tr).bands[0].x0 as OPJ_UINT32;
        let tr_lh_y0 = (*tr).bands[1].y0 as OPJ_UINT32;

        win_ll_x0 = opj_intmath::opj_uint_subs(win_ll_x0, tr_ll_x0);
        win_ll_y0 = opj_intmath::opj_uint_subs(win_ll_y0, tr_ll_y0);
        win_ll_x1 = opj_intmath::opj_uint_subs(win_ll_x1, tr_ll_x0);
        win_ll_y1 = opj_intmath::opj_uint_subs(win_ll_y1, tr_ll_y0);
        win_hl_x0 = opj_intmath::opj_uint_subs(win_hl_x0, tr_hl_x0);
        win_hl_x1 = opj_intmath::opj_uint_subs(win_hl_x1, tr_hl_x0);
        win_lh_y0 = opj_intmath::opj_uint_subs(win_lh_y0, tr_lh_y0);
        win_lh_y1 = opj_intmath::opj_uint_subs(win_lh_y1, tr_lh_y0);

        opj_dwt_segment_grow(
            filter_width,
            h.sn as OPJ_UINT32,
            &mut win_ll_x0,
            &mut win_ll_x1,
        );
        opj_dwt_segment_grow(
            filter_width,
            h.dn as OPJ_UINT32,
            &mut win_hl_x0,
            &mut win_hl_x1,
        );
        opj_dwt_segment_grow(
            filter_width,
            v.sn as OPJ_UINT32,
            &mut win_ll_y0,
            &mut win_ll_y1,
        );
        opj_dwt_segment_grow(
            filter_width,
            v.dn as OPJ_UINT32,
            &mut win_lh_y0,
            &mut win_lh_y1,
        );

        let (win_tr_x0, win_tr_x1) = if h.cas == 0 {
            (
                opj_intmath::opj_uint_min(2 * win_ll_x0, 2 * win_hl_x0 + 1),
                opj_intmath::opj_uint_min(
                    opj_intmath::opj_uint_max(2 * win_ll_x1, 2 * win_hl_x1 + 1),
                    rw,
                ),
            )
        } else {
            (
                opj_intmath::opj_uint_min(2 * win_hl_x0, 2 * win_ll_x0 + 1),
                opj_intmath::opj_uint_min(
                    opj_intmath::opj_uint_max(2 * win_hl_x1, 2 * win_ll_x1 + 1),
                    rw,
                ),
            )
        };
        let (win_tr_y0, win_tr_y1) = if v.cas == 0 {
            (
                opj_intmath::opj_uint_min(2 * win_ll_y0, 2 * win_lh_y0 + 1),
                opj_intmath::opj_uint_min(
                    opj_intmath::opj_uint_max(2 * win_ll_y1, 2 * win_lh_y1 + 1),
                    rh,
                ),
            )
        } else {
            (
                opj_intmath::opj_uint_min(2 * win_lh_y0, 2 * win_ll_y0 + 1),
                opj_intmath::opj_uint_min(
                    opj_intmath::opj_uint_max(2 * win_lh_y1, 2 * win_ll_y1 + 1),
                    rh,
                ),
            )
        };

        h.win_l_x0 = win_ll_x0;
        h.win_l_x1 = win_ll_x1;
        h.win_h_x0 = win_hl_x0;
        h.win_h_x1 = win_hl_x1;

        let mut j = 0;
        while j + (NB_ELTS_V8 as OPJ_UINT32 - 1) < rh {
            if (j + (NB_ELTS_V8 as OPJ_UINT32 - 1) >= win_ll_y0 && j < win_ll_y1)
                || (j + (NB_ELTS_V8 as OPJ_UINT32 - 1) >= win_lh_y0 + v.sn as OPJ_UINT32
                    && j < win_lh_y1 + v.sn as OPJ_UINT32)
            {
                opj_v8dwt_interleave_partial_h(
                    &mut h,
                    sa,
                    j,
                    opj_intmath::opj_uint_min(NB_ELTS_V8 as OPJ_UINT32, rh - j),
                );
                opj_v8dwt_decode(&mut h);
                if sparse_array::opj_sparse_array_int32_write(
                    sa,
                    win_tr_x0,
                    j,
                    win_tr_x1,
                    j + NB_ELTS_V8 as OPJ_UINT32,
                    (*h.wavelet.add(win_tr_x0 as usize)).f.as_mut_ptr() as OpjStubField,
                    NB_ELTS_V8 as OPJ_UINT32,
                    1,
                    1,
                ) == 0
                {
                    sparse_array::opj_sparse_array_int32_free(sa);
                    opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
                    return 0;
                }
            }
            j += NB_ELTS_V8 as OPJ_UINT32;
        }

        if j < rh
            && ((j + (NB_ELTS_V8 as OPJ_UINT32 - 1) >= win_ll_y0 && j < win_ll_y1)
                || (j + (NB_ELTS_V8 as OPJ_UINT32 - 1) >= win_lh_y0 + v.sn as OPJ_UINT32
                    && j < win_lh_y1 + v.sn as OPJ_UINT32))
        {
            opj_v8dwt_interleave_partial_h(&mut h, sa, j, rh - j);
            opj_v8dwt_decode(&mut h);
            if sparse_array::opj_sparse_array_int32_write(
                sa,
                win_tr_x0,
                j,
                win_tr_x1,
                rh,
                (*h.wavelet.add(win_tr_x0 as usize)).f.as_mut_ptr() as OpjStubField,
                NB_ELTS_V8 as OPJ_UINT32,
                1,
                1,
            ) == 0
            {
                sparse_array::opj_sparse_array_int32_free(sa);
                opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
                return 0;
            }
        }

        v.win_l_x0 = win_ll_y0;
        v.win_l_x1 = win_ll_y1;
        v.win_h_x0 = win_lh_y0;
        v.win_h_x1 = win_lh_y1;

        j = win_tr_x0;
        while j < win_tr_x1 {
            let nb_elts = opj_intmath::opj_uint_min(NB_ELTS_V8 as OPJ_UINT32, win_tr_x1 - j);
            opj_v8dwt_interleave_partial_v(&mut v, sa, j, nb_elts);
            opj_v8dwt_decode(&mut v);

            if sparse_array::opj_sparse_array_int32_write(
                sa,
                j,
                win_tr_y0,
                j + nb_elts,
                win_tr_y1,
                (*h.wavelet.add(win_tr_y0 as usize)).f.as_mut_ptr() as OpjStubField,
                1,
                NB_ELTS_V8 as OPJ_UINT32,
                1,
            ) == 0
            {
                sparse_array::opj_sparse_array_int32_free(sa);
                opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
                return 0;
            }
            j += NB_ELTS_V8 as OPJ_UINT32;
        }

        resno += 1;
    }

    let ret = sparse_array::opj_sparse_array_int32_read(
        sa,
        (*tr_max).win_x0 - (*tr_max).x0 as OPJ_UINT32,
        (*tr_max).win_y0 - (*tr_max).y0 as OPJ_UINT32,
        (*tr_max).win_x1 - (*tr_max).x0 as OPJ_UINT32,
        (*tr_max).win_y1 - (*tr_max).y0 as OPJ_UINT32,
        (*tilec).data_win as OpjStubField,
        1,
        (*tr_max).win_x1 - (*tr_max).win_x0,
        1,
    );
    assert!(ret != 0);
    sparse_array::opj_sparse_array_int32_free(sa);
    opj_malloc::opj_aligned_free(h.wavelet as OpjStubField);
    1
}

/// Original C function: `opj_dwt_decode_real` (openjpeg/src/lib/openjp2/dwt.c:4070).
pub unsafe fn opj_dwt_decode_real(p_tcd: OpjStubField, tilec: OpjStubField, numres: u32) -> i32 {
    let p_tcd = p_tcd as *mut tcd::opj_tcd;
    if (*p_tcd).whole_tile_decoding != 0 {
        opj_dwt_decode_tile_97((*p_tcd).thread_pool, tilec, numres)
    } else {
        opj_dwt_decode_partial_97(tilec, numres)
    }
}
