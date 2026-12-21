//! Multi-component (colour) transforms: reversible RCT and irreversible ICT.
//!
//! Translated from the OpenJPEG core module `mct`.

// Translation scaffold for OpenJPEG core module `mct`.

pub static OPJ_MCT_NORMS: [f64; 3] = [1.732, 0.8292, 0.8292];
pub static OPJ_MCT_NORMS_REAL: [f64; 3] = [1.732, 1.805, 1.573];

/// Errors returned by multi-component transform operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MctError {
    NoComponents,
    /// A coefficient matrix or component buffer is shorter than required.
    InvalidSize,
}

/// Truncates the three component slices to their common length. The SIMD
/// kernels index all three planes with `c0.len()`, so unequal lengths would
/// otherwise read/write out of bounds (UB) in release builds.
fn common3<'a, T>(
    c0: &'a mut [T],
    c1: &'a mut [T],
    c2: &'a mut [T],
) -> (&'a mut [T], &'a mut [T], &'a mut [T]) {
    let n = c0.len().min(c1.len()).min(c2.len());
    (&mut c0[..n], &mut c1[..n], &mut c2[..n])
}

/// Original C function: `opj_mct_get_mct_norms` (openjpeg/src/lib/openjp2/mct.c:62).
pub fn opj_mct_get_mct_norms() -> &'static [f64; 3] {
    &OPJ_MCT_NORMS
}

/// Original C function: `opj_mct_get_mct_norms_real` (openjpeg/src/lib/openjp2/mct.c:67).
pub fn opj_mct_get_mct_norms_real() -> &'static [f64; 3] {
    &OPJ_MCT_NORMS_REAL
}

/// Original C function: `opj_mct_encode` (openjpeg/src/lib/openjp2/mct.c:76).
///
/// Dispatches to an SSE2 kernel when available (bit-exact with the scalar path:
/// pure integer add/sub/arithmetic-shift), matching the C reference which is
/// itself SSE2 on any x86-64 build.
pub fn opj_mct_encode(c0: &mut [i32], c1: &mut [i32], c2: &mut [i32]) {
    let (c0, c1, c2) = common3(c0, c1, c2);
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("sse2") {
        // Safety: sse2 confirmed present.
        unsafe { x86_simd::mct_encode_sse2(c0, c1, c2) };
        return;
    }
    mct_encode_scalar(c0, c1, c2);
}

fn mct_encode_scalar(c0: &mut [i32], c1: &mut [i32], c2: &mut [i32]) {
    for ((r, g), b) in c0.iter_mut().zip(c1.iter_mut()).zip(c2.iter_mut()) {
        let (rr, gg, bb) = (*r, *g, *b);
        *r = rr.wrapping_add(gg.wrapping_mul(2)).wrapping_add(bb) >> 2;
        *g = bb.wrapping_sub(gg);
        *b = rr.wrapping_sub(gg);
    }
}

/// Original C function: `opj_mct_decode` (openjpeg/src/lib/openjp2/mct.c:145).
pub fn opj_mct_decode(c0: &mut [i32], c1: &mut [i32], c2: &mut [i32]) {
    let (c0, c1, c2) = common3(c0, c1, c2);
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("sse2") {
        // Safety: sse2 confirmed present.
        unsafe { x86_simd::mct_decode_sse2(c0, c1, c2) };
        return;
    }
    mct_decode_scalar(c0, c1, c2);
}

fn mct_decode_scalar(c0: &mut [i32], c1: &mut [i32], c2: &mut [i32]) {
    for ((y, u), v) in c0.iter_mut().zip(c1.iter_mut()).zip(c2.iter_mut()) {
        let (yy, uu, vv) = (*y, *u, *v);
        let g = yy.wrapping_sub(uu.wrapping_add(vv) >> 2);
        *y = vv.wrapping_add(g);
        *u = g;
        *v = uu.wrapping_add(g);
    }
}

/// Original C function: `opj_mct_getnorm` (openjpeg/src/lib/openjp2/mct.c:204).
///
/// Panics if `compno >= 3` (the RCT only has three components).
pub fn opj_mct_getnorm(compno: u32) -> f64 {
    OPJ_MCT_NORMS[compno as usize]
}

/// ICT coefficients (C `opj_mct_encode_real`).
const YR: f32 = 0.299;
const YG: f32 = 0.587;
const YB: f32 = 0.114;
const UR: f32 = -0.16875;
const UG: f32 = -0.331260;
const UB: f32 = 0.5;
const VR: f32 = 0.5;
const VG: f32 = -0.41869;
const VB: f32 = -0.08131;

/// Original C function: `opj_mct_encode_real` (openjpeg/src/lib/openjp2/mct.c:212).
///
/// Bit-exact with the reference build. OpenJPEG's CMake adds `-ffast-math`
/// to Release builds, and GCC then reassociates the three-term sums, so the
/// effective evaluation order is not the one written in mct.c and differs
/// between the C function's SSE body (whole groups of 8 samples, counted
/// from the start of the call) and its scalar tail (the last `n % 8`):
///
/// - body: `y = (g*YG + b*YB) + r*YR`, same shape for `u` and `v`;
/// - tail: `y = (r*YR + g*YG) + b*YB`, `u = (r*UR + b*UB) + g*UG`,
///   `v = (g*VG + b*VB) + r*VR`.
///
/// The source order (`((r*YR)+(g*YG))+(b*YB)`) differs from it in the last
/// bit of many samples, which changes the distortion estimates driving rate
/// allocation (and occasionally a quantized coefficient). Callers must pass
/// the whole tile-component in one call, as C does, for the body/tail split
/// to line up.
pub fn opj_mct_encode_real(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
    let (c0, c1, c2) = common3(c0, c1, c2);
    let body = c0.len() & !7;
    let (b0, t0) = c0.split_at_mut(body);
    let (b1, t1) = c1.split_at_mut(body);
    let (b2, t2) = c2.split_at_mut(body);
    mct_encode_real_body(b0, b1, b2);
    mct_encode_real_tail(t0, t1, t2);
}

fn mct_encode_real_body(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("sse") {
        // Safety: sse confirmed present; the three slices have equal length
        // (`common3` + equal split points).
        unsafe { x86_simd::mct_encode_real_sse(c0, c1, c2) };
        return;
    }
    mct_encode_real_body_scalar(c0, c1, c2);
}

fn mct_encode_real_body_scalar(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
    for ((r, g), b) in c0.iter_mut().zip(c1.iter_mut()).zip(c2.iter_mut()) {
        let (rr, gg, bb) = (*r, *g, *b);
        *r = (gg * YG + bb * YB) + rr * YR;
        *g = (gg * UG + bb * UB) + rr * UR;
        *b = (gg * VG + bb * VB) + rr * VR;
    }
}

fn mct_encode_real_tail(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
    for ((r, g), b) in c0.iter_mut().zip(c1.iter_mut()).zip(c2.iter_mut()) {
        let (rr, gg, bb) = (*r, *g, *b);
        *r = (rr * YR + gg * YG) + bb * YB;
        *g = (rr * UR + bb * UB) + gg * UG;
        *b = (gg * VG + bb * VB) + rr * VR;
    }
}

/// Original C function: `opj_mct_decode_real` (openjpeg/src/lib/openjp2/mct.c:282).
///
/// Bit-exact with the reference build: with `-ffast-math` (see
/// [`opj_mct_encode_real`]) GCC evaluates the green term of both the SSE body
/// and the scalar tail as `y - (u*0.34413 + v*0.71414)` instead of the
/// source's `(y - u*0.34413) - v*0.71414`.
pub fn opj_mct_decode_real(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
    let (c0, c1, c2) = common3(c0, c1, c2);
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("sse") {
        // Safety: sse confirmed present.
        unsafe { x86_simd::mct_decode_real_sse(c0, c1, c2) };
        return;
    }
    mct_decode_real_scalar(c0, c1, c2);
}

fn mct_decode_real_scalar(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
    for ((y, u), v) in c0.iter_mut().zip(c1.iter_mut()).zip(c2.iter_mut()) {
        let (yy, uu, vv) = (*y, *u, *v);
        *y = yy + (vv * 1.402f32);
        *u = yy - ((uu * 0.34413f32) + (vv * 0.71414f32));
        *v = yy + (uu * 1.772f32);
    }
}

/// Original C function: `opj_mct_getnorm_real` (openjpeg/src/lib/openjp2/mct.c:343).
pub fn opj_mct_getnorm_real(compno: u32) -> f64 {
    OPJ_MCT_NORMS_REAL[compno as usize]
}

/// Original C function: `opj_mct_encode_custom` (openjpeg/src/lib/openjp2/mct.c:349).
pub fn opj_mct_encode_custom(
    p_coding_data: &[f32],
    p_data: &mut [&mut [i32]],
    n: usize,
) -> Result<(), MctError> {
    let p_nb_comp = p_data.len();
    let l_multiplicator: u32 = 1 << 13;

    if p_nb_comp == 0 {
        Err(MctError::NoComponents)
    } else {
        let l_nb_mat_coeff = p_nb_comp
            .checked_mul(p_nb_comp)
            .ok_or(MctError::InvalidSize)?;
        if p_coding_data.len() < l_nb_mat_coeff || p_data.iter().any(|c| c.len() < n) {
            return Err(MctError::InvalidSize);
        }

        let mut l_current_data = vec![0i32; p_nb_comp];
        let mut l_current_matrix = vec![0i32; l_nb_mat_coeff];
        let mut i = 0usize;
        while i < l_nb_mat_coeff {
            l_current_matrix[i] = (p_coding_data[i] * l_multiplicator as f32) as i32;
            i += 1;
        }

        i = 0;
        while i < n {
            let mut j = 0usize;
            while j < p_nb_comp {
                l_current_data[j] = p_data[j][i];
                j += 1;
            }

            j = 0;
            while j < p_nb_comp {
                let mut transformed_value = 0i32;
                let mut k = 0usize;
                while k < p_nb_comp {
                    // C `opj_int_fix_mul`: the range assert is debug-only there and
                    // the result is truncated to 32 bits in release builds. The
                    // product of two i32 plus 4096 always fits in i64.
                    let temp = i64::from(l_current_matrix[j * p_nb_comp + k])
                        * i64::from(l_current_data[k])
                        + 4096;
                    transformed_value = transformed_value.wrapping_add((temp >> 13) as i32);
                    k += 1;
                }
                p_data[j][i] = transformed_value;
                j += 1;
            }
            i += 1;
        }

        Ok(())
    }
}

/// Original C function: `opj_mct_decode_custom` (openjpeg/src/lib/openjp2/mct.c:403).
pub fn opj_mct_decode_custom(
    p_decoding_data: &[f32],
    p_data: &mut [&mut [f32]],
    n: usize,
) -> Result<(), MctError> {
    let p_nb_comp = p_data.len();

    if p_nb_comp == 0 {
        Err(MctError::NoComponents)
    } else {
        let l_nb_mat_coeff = p_nb_comp
            .checked_mul(p_nb_comp)
            .ok_or(MctError::InvalidSize)?;
        if p_decoding_data.len() < l_nb_mat_coeff || p_data.iter().any(|c| c.len() < n) {
            return Err(MctError::InvalidSize);
        }

        let mut l_current_data = vec![0.0f32; p_nb_comp];
        let mut l_current_result = vec![0.0f32; p_nb_comp];
        let mut i = 0usize;
        while i < n {
            let mut j = 0usize;
            while j < p_nb_comp {
                l_current_data[j] = p_data[j][i];
                j += 1;
            }
            j = 0;
            while j < p_nb_comp {
                l_current_result[j] = 0.0;
                let mut k = 0usize;
                while k < p_nb_comp {
                    l_current_result[j] += p_decoding_data[j * p_nb_comp + k] * l_current_data[k];
                    k += 1;
                }
                p_data[j][i] = l_current_result[j];
                j += 1;
            }
            i += 1;
        }

        Ok(())
    }
}

/// Original C function: `opj_calculate_norms` (openjpeg/src/lib/openjp2/mct.c:444).
pub fn opj_calculate_norms(p_norms: &mut [f64], p_nb_comps: u32, p_matrix: &[f32]) {
    // Never index past either buffer (release builds skip the debug_asserts).
    if p_norms.len() < p_nb_comps as usize
        || (p_nb_comps as usize)
            .checked_mul(p_nb_comps as usize)
            .is_none_or(|n| p_matrix.len() < n)
    {
        return;
    }
    let mut i = 0usize;
    while i < p_nb_comps as usize {
        p_norms[i] = 0.0;
        let mut l_index = i;

        let mut j = 0usize;
        while j < p_nb_comps as usize {
            let l_current_value = p_matrix[l_index];
            l_index += p_nb_comps as usize;
            p_norms[i] += (l_current_value as f64) * (l_current_value as f64);
            j += 1;
        }
        p_norms[i] = p_norms[i].sqrt();
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unequal_plane_lengths_are_truncated_not_ub() {
        let mut c0 = vec![10i32; 9];
        let mut c1 = vec![20i32; 5];
        let mut c2 = vec![30i32; 7];
        opj_mct_decode(&mut c0, &mut c1, &mut c2);
        assert_eq!(&c0[5..], &[10; 4]);
        assert_eq!(&c2[5..], &[30; 2]);
        let mut f0 = vec![1.0f32; 3];
        let mut f1 = vec![1.0f32; 8];
        let mut f2 = vec![1.0f32; 8];
        opj_mct_encode_real(&mut f0, &mut f1, &mut f2);
        assert_eq!(&f1[3..], &[1.0; 5]);
    }

    #[test]
    fn custom_mct_validates_sizes() {
        let m = [1.0f32; 9];
        let mut a = vec![1.0f32; 4];
        let mut b = vec![1.0f32; 4];
        let mut c = vec![1.0f32; 3];
        {
            let mut d: Vec<&mut [f32]> = vec![&mut a, &mut b, &mut c];
            assert_eq!(opj_mct_decode_custom(&m, &mut d, 4), Err(MctError::InvalidSize));
            assert_eq!(opj_mct_decode_custom(&m[..8], &mut d, 3), Err(MctError::InvalidSize));
            assert_eq!(opj_mct_decode_custom(&m, &mut d, 3), Ok(()));
        }
        assert_eq!(a[0], 3.0);
        let mut d: Vec<&mut [f32]> = Vec::new();
        assert_eq!(opj_mct_decode_custom(&m, &mut d, 3), Err(MctError::NoComponents));

        // Encode: extreme values must not panic (C truncates in release).
        let big = [1.0e6f32; 4];
        let mut x = vec![i32::MAX; 2];
        let mut y = vec![i32::MIN; 2];
        let mut e: Vec<&mut [i32]> = vec![&mut x, &mut y];
        assert_eq!(opj_mct_encode_custom(&big, &mut e, 2), Ok(()));
        assert_eq!(opj_mct_encode_custom(&big, &mut e, 3), Err(MctError::InvalidSize));
    }

    #[test]
    fn calculate_norms_short_buffers_do_not_panic() {
        let mut norms = [0.0f64; 2];
        opj_calculate_norms(&mut norms, 3, &[1.0; 9]);
        opj_calculate_norms(&mut norms, 2, &[3.0, 0.0, 4.0, 0.0]);
        assert_eq!(norms, [5.0, 0.0]);
    }

    /// A cheap deterministic pseudo-random sequence (no rand dependency).
    fn lcg(seed: &mut u32) -> i32 {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*seed >> 8) as i32
    }

    #[test]
    fn reversible_mct_round_trips_exactly() {
        // The JPEG2000 reversible colour transform (RCT) is exactly invertible.
        let mut seed = 0x1234_5678;
        for &range in &[256i32, 4096, 65536] {
            let n = 500;
            let orig: Vec<[i32; 3]> = (0..n)
                .map(|_| {
                    [
                        lcg(&mut seed).rem_euclid(range),
                        lcg(&mut seed).rem_euclid(range),
                        lcg(&mut seed).rem_euclid(range),
                    ]
                })
                .collect();
            let mut c0: Vec<i32> = orig.iter().map(|p| p[0]).collect();
            let mut c1: Vec<i32> = orig.iter().map(|p| p[1]).collect();
            let mut c2: Vec<i32> = orig.iter().map(|p| p[2]).collect();

            opj_mct_encode(&mut c0, &mut c1, &mut c2);
            opj_mct_decode(&mut c0, &mut c1, &mut c2);

            for (i, p) in orig.iter().enumerate() {
                assert_eq!(
                    [c0[i], c1[i], c2[i]],
                    *p,
                    "RCT round-trip mismatch at {i} (range {range})"
                );
            }
        }
    }

    #[test]
    fn reversible_mct_encode_matches_spec() {
        // One hand-computed sample: r=100, g=150, b=200.
        let (mut c0, mut c1, mut c2) = (vec![100], vec![150], vec![200]);
        opj_mct_encode(&mut c0, &mut c1, &mut c2);
        // y = (r + 2g + b) >> 2 = (100 + 300 + 200) >> 2 = 150
        // u = b - g = 50 ; v = r - g = -50
        assert_eq!((c0[0], c1[0], c2[0]), (150, 50, -50));
    }

    /// Pins the irreversible MCT to the reference C build (OpenJPEG 2.5.2,
    /// Release / `-ffast-math`, x86-64): hash of the f32 bit patterns after
    /// one 1003-sample call (125 SSE groups of 8 + a 3-sample scalar tail),
    /// computed with the same generator and hash in C.
    #[test]
    fn irreversible_mct_matches_reference_build() {
        for (decode, want) in [(false, 2497252387u32), (true, 2961716367)] {
            let n = 1003;
            let (mut a, mut b, mut c) = (vec![0f32; n], vec![0f32; n], vec![0f32; n]);
            let mut s: u32 = 12345;
            let mut next = |scale: f32| {
                s = s.wrapping_mul(1103515245).wrapping_add(12345);
                ((s >> 16) as i32 % 4096 - 2048) as f32 * scale
            };
            for i in 0..n {
                a[i] = next(0.37);
                b[i] = next(0.53);
                c[i] = next(0.71);
            }
            if decode {
                opj_mct_decode_real(&mut a, &mut b, &mut c);
            } else {
                opj_mct_encode_real(&mut a, &mut b, &mut c);
            }
            let mut h: u32 = 0;
            for i in 0..n {
                for v in [a[i], b[i], c[i]] {
                    h = h.wrapping_mul(31).wrapping_add(v.to_bits());
                }
            }
            assert_eq!(h, want, "decode={decode}");
        }
    }

    #[test]
    fn irreversible_mct_round_trips_approximately() {
        // The float YCbCr transform is only approximately invertible.
        let mut seed = 0x9e37_79b9;
        let n = 300;
        let orig: Vec<[f32; 3]> = (0..n)
            .map(|_| {
                [
                    (lcg(&mut seed).rem_euclid(256)) as f32,
                    (lcg(&mut seed).rem_euclid(256)) as f32,
                    (lcg(&mut seed).rem_euclid(256)) as f32,
                ]
            })
            .collect();
        let mut c0: Vec<f32> = orig.iter().map(|p| p[0]).collect();
        let mut c1: Vec<f32> = orig.iter().map(|p| p[1]).collect();
        let mut c2: Vec<f32> = orig.iter().map(|p| p[2]).collect();

        opj_mct_encode_real(&mut c0, &mut c1, &mut c2);
        opj_mct_decode_real(&mut c0, &mut c1, &mut c2);

        for (i, p) in orig.iter().enumerate() {
            for c in 0..3 {
                let got = [c0[i], c1[i], c2[i]][c];
                assert!(
                    (got - p[c]).abs() < 1e-2,
                    "irreversible MCT drift at {i},{c}: {got} vs {}",
                    p[c]
                );
            }
        }
    }
}

/// x86 SSE/SSE2 kernels for the reversible and irreversible MCT.
///
/// Straight translations of the OpenJPEG intrinsic paths (mct.c), using
/// unaligned load/store since the tile buffers are not 16-byte aligned here. The
/// scalar tail handles `len % 4`. Integer kernels are bit-exact with scalar by
/// construction; the float kernels keep the scalar operation order (no FMA), so
/// they are bit-exact too. Raw-pointer ops sit in explicit `unsafe` blocks
/// (the crate enforces `deny(unsafe_op_in_unsafe_fn)`).
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod x86_simd {
    #[cfg(target_arch = "x86")]
    use core::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::*;

    /// Forward reversible MCT (RCT). Original: `opj_mct_encode` SSE2 path.
    ///
    /// # Safety
    ///
    /// SSE2 must be available. `c1.len()` and `c2.len()` must be at least
    /// `c0.len()` (the kernel processes `c0.len()` samples of each, unchecked).
    #[target_feature(enable = "sse2")]
    pub unsafe fn mct_encode_sse2(c0: &mut [i32], c1: &mut [i32], c2: &mut [i32]) {
        let len = c0.len();
        let n4 = len & !3;
        let (p0, p1, p2) = (c0.as_mut_ptr(), c1.as_mut_ptr(), c2.as_mut_ptr());
        let mut i = 0usize;
        unsafe {
            while i < n4 {
                let r = _mm_loadu_si128(p0.add(i) as *const __m128i);
                let g = _mm_loadu_si128(p1.add(i) as *const __m128i);
                let b = _mm_loadu_si128(p2.add(i) as *const __m128i);
                let mut y = _mm_add_epi32(g, g);
                y = _mm_add_epi32(y, b);
                y = _mm_add_epi32(y, r);
                y = _mm_srai_epi32(y, 2);
                let u = _mm_sub_epi32(b, g);
                let v = _mm_sub_epi32(r, g);
                _mm_storeu_si128(p0.add(i) as *mut __m128i, y);
                _mm_storeu_si128(p1.add(i) as *mut __m128i, u);
                _mm_storeu_si128(p2.add(i) as *mut __m128i, v);
                i += 4;
            }
        }
        while i < len {
            let (r, g, b) = (c0[i], c1[i], c2[i]);
            c0[i] = r.wrapping_add(g.wrapping_mul(2)).wrapping_add(b) >> 2;
            c1[i] = b.wrapping_sub(g);
            c2[i] = r.wrapping_sub(g);
            i += 1;
        }
    }

    /// Inverse reversible MCT (RCT). Original: `opj_mct_decode` SSE2 path.
    ///
    /// # Safety
    ///
    /// SSE2 must be available. `c1.len()` and `c2.len()` must be at least
    /// `c0.len()` (the kernel processes `c0.len()` samples of each, unchecked).
    #[target_feature(enable = "sse2")]
    pub unsafe fn mct_decode_sse2(c0: &mut [i32], c1: &mut [i32], c2: &mut [i32]) {
        let len = c0.len();
        let n4 = len & !3;
        let (p0, p1, p2) = (c0.as_mut_ptr(), c1.as_mut_ptr(), c2.as_mut_ptr());
        let mut i = 0usize;
        unsafe {
            while i < n4 {
                let y = _mm_loadu_si128(p0.add(i) as *const __m128i);
                let u = _mm_loadu_si128(p1.add(i) as *const __m128i);
                let v = _mm_loadu_si128(p2.add(i) as *const __m128i);
                let g = _mm_sub_epi32(y, _mm_srai_epi32(_mm_add_epi32(u, v), 2));
                let r = _mm_add_epi32(v, g);
                let b = _mm_add_epi32(u, g);
                _mm_storeu_si128(p0.add(i) as *mut __m128i, r);
                _mm_storeu_si128(p1.add(i) as *mut __m128i, g);
                _mm_storeu_si128(p2.add(i) as *mut __m128i, b);
                i += 4;
            }
        }
        while i < len {
            let (y, u, v) = (c0[i], c1[i], c2[i]);
            let g = y.wrapping_sub(u.wrapping_add(v) >> 2);
            c0[i] = v.wrapping_add(g);
            c1[i] = g;
            c2[i] = u.wrapping_add(g);
            i += 1;
        }
    }

    /// Forward irreversible MCT (ICT), body order of the reference build (see
    /// `opj_mct_encode_real`): `(g*G + b*B) + r*R` for all three outputs.
    /// Original: `opj_mct_encode_real` SSE path.
    ///
    /// # Safety
    ///
    /// SSE must be available. `c1.len()` and `c2.len()` must be at least
    /// `c0.len()` (the kernel processes `c0.len()` samples of each, unchecked).
    #[target_feature(enable = "sse")]
    pub unsafe fn mct_encode_real_sse(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
        use super::{UB, UG, UR, VB, VG, VR, YB, YG, YR};
        let (yr, yg, yb) = (_mm_set1_ps(YR), _mm_set1_ps(YG), _mm_set1_ps(YB));
        let (ur, ug, ub) = (_mm_set1_ps(UR), _mm_set1_ps(UG), _mm_set1_ps(UB));
        let (vr, vg, vb) = (_mm_set1_ps(VR), _mm_set1_ps(VG), _mm_set1_ps(VB));
        let len = c0.len();
        let n4 = len & !3;
        let (p0, p1, p2) = (c0.as_mut_ptr(), c1.as_mut_ptr(), c2.as_mut_ptr());
        let mut i = 0usize;
        unsafe {
            while i < n4 {
                let r = _mm_loadu_ps(p0.add(i));
                let g = _mm_loadu_ps(p1.add(i));
                let b = _mm_loadu_ps(p2.add(i));
                let y = _mm_add_ps(
                    _mm_add_ps(_mm_mul_ps(g, yg), _mm_mul_ps(b, yb)),
                    _mm_mul_ps(r, yr),
                );
                let u = _mm_add_ps(
                    _mm_add_ps(_mm_mul_ps(g, ug), _mm_mul_ps(b, ub)),
                    _mm_mul_ps(r, ur),
                );
                let v = _mm_add_ps(
                    _mm_add_ps(_mm_mul_ps(g, vg), _mm_mul_ps(b, vb)),
                    _mm_mul_ps(r, vr),
                );
                _mm_storeu_ps(p0.add(i), y);
                _mm_storeu_ps(p1.add(i), u);
                _mm_storeu_ps(p2.add(i), v);
                i += 4;
            }
        }
        while i < len {
            let (r, g, b) = (c0[i], c1[i], c2[i]);
            c0[i] = (g * YG + b * YB) + r * YR;
            c1[i] = (g * UG + b * UB) + r * UR;
            c2[i] = (g * VG + b * VB) + r * VR;
            i += 1;
        }
    }

    /// Inverse irreversible MCT (ICT). Original: `opj_mct_decode_real` SSE path.
    ///
    /// # Safety
    ///
    /// SSE must be available. `c1.len()` and `c2.len()` must be at least
    /// `c0.len()` (the kernel processes `c0.len()` samples of each, unchecked).
    #[target_feature(enable = "sse")]
    pub unsafe fn mct_decode_real_sse(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
        let (vrv, vgu, vgv, vbu) = (
            _mm_set1_ps(1.402),
            _mm_set1_ps(0.34413),
            _mm_set1_ps(0.71414),
            _mm_set1_ps(1.772),
        );
        let len = c0.len();
        let n4 = len & !3;
        let (p0, p1, p2) = (c0.as_mut_ptr(), c1.as_mut_ptr(), c2.as_mut_ptr());
        let mut i = 0usize;
        unsafe {
            while i < n4 {
                let y = _mm_loadu_ps(p0.add(i));
                let u = _mm_loadu_ps(p1.add(i));
                let v = _mm_loadu_ps(p2.add(i));
                let r = _mm_add_ps(y, _mm_mul_ps(v, vrv));
                let g = _mm_sub_ps(y, _mm_add_ps(_mm_mul_ps(u, vgu), _mm_mul_ps(v, vgv)));
                let b = _mm_add_ps(y, _mm_mul_ps(u, vbu));
                _mm_storeu_ps(p0.add(i), r);
                _mm_storeu_ps(p1.add(i), g);
                _mm_storeu_ps(p2.add(i), b);
                i += 4;
            }
        }
        while i < len {
            let (y, u, v) = (c0[i], c1[i], c2[i]);
            c0[i] = y + (v * 1.402);
            c1[i] = y - ((u * 0.34413) + (v * 0.71414));
            c2[i] = y + (u * 1.772);
            i += 1;
        }
    }
}

#[cfg(all(test, any(target_arch = "x86", target_arch = "x86_64")))]
mod simd_tests {
    use super::*;

    // Deterministic pseudo-random i32 stream (LCG); lengths cover the SIMD body
    // plus every possible scalar-tail remainder (len % 4 in 0..=3).
    fn lcg(seed: &mut u64) -> i32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 33) as i32
    }

    #[test]
    fn mct_int_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse2") {
            return;
        }
        for len in [0usize, 1, 2, 3, 4, 5, 7, 8, 15, 33, 257] {
            let mut s = 0x1234_5678u64;
            let g0: Vec<i32> = (0..len).map(|_| lcg(&mut s) >> 8).collect();
            let g1: Vec<i32> = (0..len).map(|_| lcg(&mut s) >> 8).collect();
            let g2: Vec<i32> = (0..len).map(|_| lcg(&mut s) >> 8).collect();
            for (name, f_scalar, f_simd) in [
                (
                    "encode",
                    mct_encode_scalar as fn(&mut [i32], &mut [i32], &mut [i32]),
                    opj_mct_encode as fn(&mut [i32], &mut [i32], &mut [i32]),
                ),
                ("decode", mct_decode_scalar, opj_mct_decode),
            ] {
                let (mut a0, mut a1, mut a2) = (g0.clone(), g1.clone(), g2.clone());
                let (mut b0, mut b1, mut b2) = (g0.clone(), g1.clone(), g2.clone());
                f_scalar(&mut a0, &mut a1, &mut a2);
                f_simd(&mut b0, &mut b1, &mut b2); // dispatches to SSE2
                assert_eq!(a0, b0, "{name} c0 len={len}");
                assert_eq!(a1, b1, "{name} c1 len={len}");
                assert_eq!(a2, b2, "{name} c2 len={len}");
            }
        }
    }

    #[test]
    fn mct_real_simd_matches_scalar() {
        if !std::is_x86_feature_detected!("sse") {
            return;
        }
        for len in [0usize, 1, 2, 3, 4, 5, 7, 8, 15, 33, 257] {
            let mut s = 0x9e37_79b9u64;
            let g0: Vec<f32> = (0..len).map(|_| lcg(&mut s) as f32 / 1024.0).collect();
            let g1: Vec<f32> = (0..len).map(|_| lcg(&mut s) as f32 / 1024.0).collect();
            let g2: Vec<f32> = (0..len).map(|_| lcg(&mut s) as f32 / 1024.0).collect();
            for (name, f_scalar, f_simd) in [
                (
                    "encode_real",
                    mct_encode_real_body_scalar as fn(&mut [f32], &mut [f32], &mut [f32]),
                    mct_encode_real_body as fn(&mut [f32], &mut [f32], &mut [f32]),
                ),
                ("decode_real", mct_decode_real_scalar, opj_mct_decode_real),
            ] {
                let (mut a0, mut a1, mut a2) = (g0.clone(), g1.clone(), g2.clone());
                let (mut b0, mut b1, mut b2) = (g0.clone(), g1.clone(), g2.clone());
                f_scalar(&mut a0, &mut a1, &mut a2);
                f_simd(&mut b0, &mut b1, &mut b2); // dispatches to SSE
                                                   // bit-exact: same op order, no FMA
                assert_eq!(
                    a0.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
                    b0.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
                    "{name} c0 len={len}"
                );
                assert_eq!(
                    a1.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
                    b1.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
                    "{name} c1 len={len}"
                );
                assert_eq!(
                    a2.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
                    b2.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
                    "{name} c2 len={len}"
                );
            }
        }
    }
}
