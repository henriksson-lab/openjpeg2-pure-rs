// Translation scaffold for OpenJPEG core module `mct`.

pub static OPJ_MCT_NORMS: [f64; 3] = [1.732, 0.8292, 0.8292];
pub static OPJ_MCT_NORMS_REAL: [f64; 3] = [1.732, 1.805, 1.573];

/// Errors returned by multi-component transform operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MctError {
    NoComponents,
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
pub fn opj_mct_encode(c0: &mut [i32], c1: &mut [i32], c2: &mut [i32]) {
    debug_assert_eq!(c0.len(), c1.len());
    debug_assert_eq!(c0.len(), c2.len());
    let mut i = 0usize;
    let len = c0.len();
    while i < len {
        let r = c0[i];
        let g = c1[i];
        let b = c2[i];
        let y = r.wrapping_add(g.wrapping_mul(2)).wrapping_add(b) >> 2;
        let u = b.wrapping_sub(g);
        let v = r.wrapping_sub(g);
        c0[i] = y;
        c1[i] = u;
        c2[i] = v;
        i += 1;
    }
}

/// Original C function: `opj_mct_decode` (openjpeg/src/lib/openjp2/mct.c:145).
pub fn opj_mct_decode(c0: &mut [i32], c1: &mut [i32], c2: &mut [i32]) {
    debug_assert_eq!(c0.len(), c1.len());
    debug_assert_eq!(c0.len(), c2.len());
    let mut i = 0usize;
    while i < c0.len() {
        let y = c0[i];
        let u = c1[i];
        let v = c2[i];
        let g = y.wrapping_sub(u.wrapping_add(v) >> 2);
        let r = v.wrapping_add(g);
        let b = u.wrapping_add(g);
        c0[i] = r;
        c1[i] = g;
        c2[i] = b;
        i += 1;
    }
}

/// Original C function: `opj_mct_getnorm` (openjpeg/src/lib/openjp2/mct.c:204).
pub fn opj_mct_getnorm(compno: u32) -> f64 {
    OPJ_MCT_NORMS[compno as usize]
}

/// Original C function: `opj_mct_encode_real` (openjpeg/src/lib/openjp2/mct.c:212).
pub fn opj_mct_encode_real(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
    debug_assert_eq!(c0.len(), c1.len());
    debug_assert_eq!(c0.len(), c2.len());
    let mut i = 0usize;
    while i < c0.len() {
        let r = c0[i];
        let g = c1[i];
        let b = c2[i];
        let y = 0.299f32 * r + 0.587f32 * g + 0.114f32 * b;
        let u = -0.16875f32 * r - 0.331260f32 * g + 0.5f32 * b;
        let v = 0.5f32 * r - 0.41869f32 * g - 0.08131f32 * b;
        c0[i] = y;
        c1[i] = u;
        c2[i] = v;
        i += 1;
    }
}

/// Original C function: `opj_mct_decode_real` (openjpeg/src/lib/openjp2/mct.c:282).
pub fn opj_mct_decode_real(c0: &mut [f32], c1: &mut [f32], c2: &mut [f32]) {
    debug_assert_eq!(c0.len(), c1.len());
    debug_assert_eq!(c0.len(), c2.len());
    let mut i = 0usize;
    while i < c0.len() {
        let y = c0[i];
        let u = c1[i];
        let v = c2[i];
        let r = y + (v * 1.402f32);
        let g = y - (u * 0.34413f32) - (v * 0.71414f32);
        let b = y + (u * 1.772f32);
        c0[i] = r;
        c1[i] = g;
        c2[i] = b;
        i += 1;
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
    let l_nb_mat_coeff = p_nb_comp * p_nb_comp;
    let l_multiplicator: u32 = 1 << 13;

    if p_nb_comp == 0 {
        Err(MctError::NoComponents)
    } else {
        assert!(p_coding_data.len() >= l_nb_mat_coeff);
        for component in p_data.iter() {
            assert!(component.len() >= n);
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
                    let temp = i64::from(l_current_matrix[j * p_nb_comp + k])
                        * i64::from(l_current_data[k])
                        + 4096;
                    assert!((temp >> 13) <= i64::from(i32::MAX));
                    assert!((temp >> 13) >= i64::from(i32::MIN));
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
        assert!(p_decoding_data.len() >= p_nb_comp * p_nb_comp);
        for component in p_data.iter() {
            assert!(component.len() >= n);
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
    debug_assert!(p_norms.len() >= p_nb_comps as usize);
    debug_assert!(p_matrix.len() >= p_nb_comps as usize * p_nb_comps as usize);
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
