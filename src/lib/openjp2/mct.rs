use super::*;
// Translation scaffold for OpenJPEG core module `mct`.

pub static OPJ_MCT_NORMS: [f64; 3] = [1.732, 0.8292, 0.8292];
pub static OPJ_MCT_NORMS_REAL: [f64; 3] = [1.732, 1.805, 1.573];

/// Original C function: `opj_mct_get_mct_norms` (openjpeg/src/lib/openjp2/mct.c:62).
pub unsafe fn opj_mct_get_mct_norms() -> *const f64 {
    OPJ_MCT_NORMS.as_ptr()
}

/// Original C function: `opj_mct_get_mct_norms_real` (openjpeg/src/lib/openjp2/mct.c:67).
pub unsafe fn opj_mct_get_mct_norms_real() -> *const f64 {
    OPJ_MCT_NORMS_REAL.as_ptr()
}

/// Original C function: `opj_mct_encode` (openjpeg/src/lib/openjp2/mct.c:76).
pub unsafe fn opj_mct_encode(c0: *mut i32, c1: *mut i32, c2: *mut i32, n: usize) {
    let mut i = 0usize;
    let len = n;
    while i < len {
        let r = *c0.add(i);
        let g = *c1.add(i);
        let b = *c2.add(i);
        let y = r.wrapping_add(g.wrapping_mul(2)).wrapping_add(b) >> 2;
        let u = b.wrapping_sub(g);
        let v = r.wrapping_sub(g);
        *c0.add(i) = y;
        *c1.add(i) = u;
        *c2.add(i) = v;
        i += 1;
    }
}

/// Original C function: `opj_mct_encode` (openjpeg/src/lib/openjp2/mct.c:118).
pub unsafe fn opj_mct_encode_line_118(c0: *mut i32, c1: *mut i32, c2: *mut i32, n: usize) {
    let mut i = 0usize;
    let len = n;
    while i < len {
        let r = *c0.add(i);
        let g = *c1.add(i);
        let b = *c2.add(i);
        let y = r.wrapping_add(g.wrapping_mul(2)).wrapping_add(b) >> 2;
        let u = b.wrapping_sub(g);
        let v = r.wrapping_sub(g);
        *c0.add(i) = y;
        *c1.add(i) = u;
        *c2.add(i) = v;
        i += 1;
    }
}

/// Original C function: `opj_mct_decode` (openjpeg/src/lib/openjp2/mct.c:145).
pub unsafe fn opj_mct_decode(c0: *mut i32, c1: *mut i32, c2: *mut i32, n: usize) {
    let mut i = 0usize;
    while i < n {
        let y = *c0.add(i);
        let u = *c1.add(i);
        let v = *c2.add(i);
        let g = y.wrapping_sub(u.wrapping_add(v) >> 2);
        let r = v.wrapping_add(g);
        let b = u.wrapping_add(g);
        *c0.add(i) = r;
        *c1.add(i) = g;
        *c2.add(i) = b;
        i += 1;
    }
}

/// Original C function: `opj_mct_decode` (openjpeg/src/lib/openjp2/mct.c:180).
pub unsafe fn opj_mct_decode_line_180(c0: *mut i32, c1: *mut i32, c2: *mut i32, n: usize) {
    let mut i = 0usize;
    while i < n {
        let y = *c0.add(i);
        let u = *c1.add(i);
        let v = *c2.add(i);
        let g = y.wrapping_sub(u.wrapping_add(v) >> 2);
        let r = v.wrapping_add(g);
        let b = u.wrapping_add(g);
        *c0.add(i) = r;
        *c1.add(i) = g;
        *c2.add(i) = b;
        i += 1;
    }
}

/// Original C function: `opj_mct_getnorm` (openjpeg/src/lib/openjp2/mct.c:204).
pub unsafe fn opj_mct_getnorm(compno: u32) -> f64 {
    OPJ_MCT_NORMS[compno as usize]
}

/// Original C function: `opj_mct_encode_real` (openjpeg/src/lib/openjp2/mct.c:212).
pub unsafe fn opj_mct_encode_real(c0: *mut f32, c1: *mut f32, c2: *mut f32, n: usize) {
    let mut i = 0usize;
    while i < n {
        let r = *c0.add(i);
        let g = *c1.add(i);
        let b = *c2.add(i);
        let y = 0.299f32 * r + 0.587f32 * g + 0.114f32 * b;
        let u = -0.16875f32 * r - 0.331260f32 * g + 0.5f32 * b;
        let v = 0.5f32 * r - 0.41869f32 * g - 0.08131f32 * b;
        *c0.add(i) = y;
        *c1.add(i) = u;
        *c2.add(i) = v;
        i += 1;
    }
}

/// Original C function: `opj_mct_decode_real` (openjpeg/src/lib/openjp2/mct.c:282).
pub unsafe fn opj_mct_decode_real(c0: *mut f32, c1: *mut f32, c2: *mut f32, n: usize) {
    let mut i = 0usize;
    while i < n {
        let y = *c0.add(i);
        let u = *c1.add(i);
        let v = *c2.add(i);
        let r = y + (v * 1.402f32);
        let g = y - (u * 0.34413f32) - (v * 0.71414f32);
        let b = y + (u * 1.772f32);
        *c0.add(i) = r;
        *c1.add(i) = g;
        *c2.add(i) = b;
        i += 1;
    }
}

/// Original C function: `opj_mct_getnorm_real` (openjpeg/src/lib/openjp2/mct.c:343).
pub unsafe fn opj_mct_getnorm_real(compno: u32) -> f64 {
    OPJ_MCT_NORMS_REAL[compno as usize]
}

/// Original C function: `opj_mct_encode_custom` (openjpeg/src/lib/openjp2/mct.c:349).
pub unsafe fn opj_mct_encode_custom(
    p_coding_data: *mut u8,
    n: usize,
    p_data: *mut *mut u8,
    p_nb_comp: u32,
    is_signed: u32,
) -> bool {
    let mut l_mct = p_coding_data as *mut f32;
    let l_nb_mat_coeff = p_nb_comp.wrapping_mul(p_nb_comp);
    let l_data = p_data as *mut *mut i32;
    let l_multiplicator: u32 = 1 << 13;

    let _ = is_signed;

    if p_nb_comp == 0 {
        return false;
    }
    let mut l_current_storage = vec![0i32; p_nb_comp as usize + l_nb_mat_coeff as usize];
    let l_current_data = l_current_storage.as_mut_ptr();

    let l_current_matrix = l_current_data.add(p_nb_comp as usize);

    let mut i = 0usize;
    while i < l_nb_mat_coeff as usize {
        *l_current_matrix.add(i) = (*l_mct * l_multiplicator as f32) as i32;
        l_mct = l_mct.add(1);
        i += 1;
    }

    i = 0;
    while i < n {
        let mut l_mct_ptr = l_current_matrix;
        let mut j = 0usize;
        while j < p_nb_comp as usize {
            l_current_data.add(j).write(**l_data.add(j));
            j += 1;
        }

        j = 0;
        while j < p_nb_comp as usize {
            let data_slot = l_data.add(j);
            **data_slot = 0;
            let mut k = 0usize;
            while k < p_nb_comp as usize {
                **data_slot = (**data_slot).wrapping_add(opj_intmath::opj_int_fix_mul(
                    *l_mct_ptr,
                    *l_current_data.add(k),
                ));
                l_mct_ptr = l_mct_ptr.add(1);
                k += 1;
            }
            *data_slot = (*data_slot).add(1);
            j += 1;
        }
        i += 1;
    }

    true
}

/// Original C function: `opj_mct_decode_custom` (openjpeg/src/lib/openjp2/mct.c:403).
pub unsafe fn opj_mct_decode_custom(
    p_decoding_data: *mut u8,
    n: usize,
    p_data: *mut *mut u8,
    p_nb_comp: u32,
    is_signed: u32,
) -> bool {
    let l_data = p_data as *mut *mut f32;

    let _ = is_signed;

    if p_nb_comp == 0 {
        return false;
    }
    let mut l_current_storage = vec![0.0f32; 2 * p_nb_comp as usize];
    let l_current_data = l_current_storage.as_mut_ptr();
    let l_current_result = l_current_data.add(p_nb_comp as usize);

    let mut i = 0usize;
    while i < n {
        let mut l_mct = p_decoding_data as *mut f32;
        let mut j = 0usize;
        while j < p_nb_comp as usize {
            l_current_data.add(j).write(**l_data.add(j));
            j += 1;
        }
        j = 0;
        while j < p_nb_comp as usize {
            *l_current_result.add(j) = 0.0;
            let mut k = 0usize;
            while k < p_nb_comp as usize {
                *l_current_result.add(j) += *l_mct * *l_current_data.add(k);
                l_mct = l_mct.add(1);
                k += 1;
            }
            let data_slot = l_data.add(j);
            **data_slot = *l_current_result.add(j);
            *data_slot = (*data_slot).add(1);
            j += 1;
        }
        i += 1;
    }

    true
}

/// Original C function: `opj_calculate_norms` (openjpeg/src/lib/openjp2/mct.c:444).
pub unsafe fn opj_calculate_norms(p_norms: *mut f64, p_nb_comps: u32, p_matrix: *mut f32) {
    let l_norms = p_norms;
    let l_matrix = p_matrix;

    let mut i = 0usize;
    while i < p_nb_comps as usize {
        *l_norms.add(i) = 0.0;
        let mut l_index = i;

        let mut j = 0usize;
        while j < p_nb_comps as usize {
            let l_current_value = *l_matrix.add(l_index);
            l_index += p_nb_comps as usize;
            *l_norms.add(i) += (l_current_value as f64) * (l_current_value as f64);
            j += 1;
        }
        *l_norms.add(i) = (*l_norms.add(i)).sqrt();
        i += 1;
    }
}
