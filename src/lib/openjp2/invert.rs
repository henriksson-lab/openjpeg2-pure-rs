// Translation scaffold for OpenJPEG core module `invert`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvertError {
    SingularMatrix,
}

/// Original C function: `opj_matrix_inversion_f` (openjpeg/src/lib/openjp2/invert.c:70).
pub fn opj_matrix_inversion_f(
    p_src_matrix: &mut [f32],
    p_dest_matrix: &mut [f32],
    nb_compo: usize,
) -> Result<(), InvertError> {
    let matrix_len = nb_compo * nb_compo;
    assert!(p_src_matrix.len() >= matrix_len);
    assert!(p_dest_matrix.len() >= matrix_len);

    let mut l_permutations_storage = vec![0usize; nb_compo];
    let mut l_double_data_storage = vec![0.0f32; 3usize.wrapping_mul(nb_compo)];
    {
        let (l_swap_area, _) = l_double_data_storage.split_at_mut(nb_compo);
        opj_lup_decompose(
            p_src_matrix,
            &mut l_permutations_storage,
            l_swap_area,
            nb_compo,
        )?;
    }

    let (l_src_temp, l_remaining_data) = l_double_data_storage.split_at_mut(nb_compo);
    let (l_dest_temp, l_swap_area) = l_remaining_data.split_at_mut(nb_compo);

    opj_lup_invert(
        p_src_matrix,
        p_dest_matrix,
        nb_compo,
        &l_permutations_storage,
        l_src_temp,
        l_dest_temp,
        l_swap_area,
    );

    Ok(())
}

/// Original C function: `opj_lupDecompose` (openjpeg/src/lib/openjp2/invert.c:107).
pub fn opj_lup_decompose(
    matrix: &mut [f32],
    permutations: &mut [usize],
    p_swap_area: &mut [f32],
    nb_compo: usize,
) -> Result<(), InvertError> {
    let matrix_len = nb_compo * nb_compo;
    assert!(matrix.len() >= matrix_len);
    assert!(permutations.len() >= nb_compo);
    assert!(p_swap_area.len() >= nb_compo);

    for (i, permutation) in permutations.iter_mut().take(nb_compo).enumerate() {
        *permutation = i;
    }

    for k in 0..nb_compo.saturating_sub(1) {
        let mut p = 0.0f32;
        let mut k2 = k;

        for i in k..nb_compo {
            let value = matrix[i * nb_compo + k];
            let temp = value.abs();
            if temp > p {
                p = temp;
                k2 = i;
            }
        }

        if p == 0.0 {
            return Err(InvertError::SingularMatrix);
        }

        if k2 != k {
            permutations.swap(k, k2);

            let current_row = k * nb_compo;
            let pivot_row = k2 * nb_compo;
            p_swap_area[..nb_compo].copy_from_slice(&matrix[pivot_row..pivot_row + nb_compo]);
            matrix.copy_within(current_row..current_row + nb_compo, pivot_row);
            matrix[current_row..current_row + nb_compo].copy_from_slice(&p_swap_area[..nb_compo]);
        }

        let temp = matrix[k * nb_compo + k];
        for i in (k + 1)..nb_compo {
            p = matrix[i * nb_compo + k] / temp;
            matrix[i * nb_compo + k] = p;

            for j in (k + 1)..nb_compo {
                matrix[i * nb_compo + j] -= p * matrix[k * nb_compo + j];
            }
        }
    }
    Ok(())
}

/// Original C function: `opj_lupSolve` (openjpeg/src/lib/openjp2/invert.c:208).
pub fn opj_lup_solve(
    p_result: &mut [f32],
    p_matrix: &[f32],
    p_vector: &[f32],
    p_permutations: &[usize],
    nb_compo: usize,
    p_intermediate_data: &mut [f32],
) {
    let matrix_len = nb_compo * nb_compo;
    assert!(p_result.len() >= nb_compo);
    assert!(p_matrix.len() >= matrix_len);
    assert!(p_vector.len() >= nb_compo);
    assert!(p_permutations.len() >= nb_compo);
    assert!(p_intermediate_data.len() >= nb_compo);

    for i in 0..nb_compo {
        let mut sum = 0.0f32;
        for j in 0..i {
            sum += p_matrix[i * nb_compo + j] * p_intermediate_data[j];
        }
        p_intermediate_data[i] = p_vector[p_permutations[i]] - sum;
    }

    for k in (0..nb_compo).rev() {
        let mut sum = 0.0f32;
        for j in (k + 1)..nb_compo {
            sum += p_matrix[k * nb_compo + j] * p_result[j];
        }
        p_result[k] = (p_intermediate_data[k] - sum) / p_matrix[k * nb_compo + k];
    }
}

/// Original C function: `opj_lupInvert` (openjpeg/src/lib/openjp2/invert.c:269).
pub fn opj_lup_invert(
    p_src_matrix: &[f32],
    p_dest_matrix: &mut [f32],
    nb_compo: usize,
    p_permutations: &[usize],
    p_src_temp: &mut [f32],
    p_dest_temp: &mut [f32],
    p_swap_area: &mut [f32],
) {
    let matrix_len = nb_compo * nb_compo;
    assert!(p_src_matrix.len() >= matrix_len);
    assert!(p_dest_matrix.len() >= matrix_len);
    assert!(p_permutations.len() >= nb_compo);
    assert!(p_src_temp.len() >= nb_compo);
    assert!(p_dest_temp.len() >= nb_compo);
    assert!(p_swap_area.len() >= nb_compo);

    for j in 0..nb_compo {
        p_src_temp[..nb_compo].fill(0.0);
        p_src_temp[j] = 1.0;
        opj_lup_solve(
            p_dest_temp,
            p_src_matrix,
            p_src_temp,
            p_permutations,
            nb_compo,
            p_swap_area,
        );

        for i in 0..nb_compo {
            p_dest_matrix[i * nb_compo + j] = p_dest_temp[i];
        }
    }
}
