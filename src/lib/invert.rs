//! Small-matrix LU inversion used by the custom multi-component transform.
//!
//! Translated from the OpenJPEG core module `invert`.

// Translation scaffold for OpenJPEG core module `invert`.

/// Errors returned by matrix inversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvertError {
    SingularMatrix,
}

/// Original C function: `opj_matrix_inversion_f` (openjpeg/src/lib/openjp2/invert.c:70).
pub fn opj_matrix_inversion_f(
    src_matrix: &mut [f32],
    dest_matrix: &mut [f32],
    nb_compo: usize,
) -> Result<(), InvertError> {
    let matrix_len = nb_compo * nb_compo;
    debug_assert!(src_matrix.len() >= matrix_len);
    debug_assert!(dest_matrix.len() >= matrix_len);

    let src_matrix = &mut src_matrix[..matrix_len];
    let dest_matrix = &mut dest_matrix[..matrix_len];
    let mut permutations = vec![0usize; nb_compo];

    opj_lup_decompose(src_matrix, &mut permutations, nb_compo)?;

    let mut double_data = vec![0.0f32; 3 * nb_compo];
    let (src_temp, remaining_data) = double_data.split_at_mut(nb_compo);
    let (dest_temp, intermediate_data) = remaining_data.split_at_mut(nb_compo);

    opj_lup_invert(
        src_matrix,
        dest_matrix,
        nb_compo,
        &permutations,
        src_temp,
        dest_temp,
        intermediate_data,
    );

    Ok(())
}

/// Original C function: `opj_lupDecompose` (openjpeg/src/lib/openjp2/invert.c:107).
pub fn opj_lup_decompose(
    matrix: &mut [f32],
    permutations: &mut [usize],
    nb_compo: usize,
) -> Result<(), InvertError> {
    let matrix_len = nb_compo * nb_compo;
    debug_assert!(matrix.len() >= matrix_len);
    debug_assert!(permutations.len() >= nb_compo);

    let matrix = &mut matrix[..matrix_len];
    let permutations = &mut permutations[..nb_compo];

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
            for offset in 0..nb_compo {
                matrix.swap(current_row + offset, pivot_row + offset);
            }
        }

        let pivot = matrix[k * nb_compo + k];
        for i in (k + 1)..nb_compo {
            let factor = matrix[i * nb_compo + k] / pivot;
            matrix[i * nb_compo + k] = factor;

            for j in (k + 1)..nb_compo {
                matrix[i * nb_compo + j] -= factor * matrix[k * nb_compo + j];
            }
        }
    }
    Ok(())
}

/// Original C function: `opj_lupSolve` (openjpeg/src/lib/openjp2/invert.c:208).
pub fn opj_lup_solve(
    result: &mut [f32],
    matrix: &[f32],
    vector: &[f32],
    permutations: &[usize],
    nb_compo: usize,
    intermediate_data: &mut [f32],
) {
    let matrix_len = nb_compo * nb_compo;
    debug_assert!(result.len() >= nb_compo);
    debug_assert!(matrix.len() >= matrix_len);
    debug_assert!(vector.len() >= nb_compo);
    debug_assert!(permutations.len() >= nb_compo);
    debug_assert!(intermediate_data.len() >= nb_compo);

    let result = &mut result[..nb_compo];
    let matrix = &matrix[..matrix_len];
    let vector = &vector[..nb_compo];
    let permutations = &permutations[..nb_compo];
    let intermediate_data = &mut intermediate_data[..nb_compo];

    for i in 0..nb_compo {
        let row = &matrix[i * nb_compo..(i + 1) * nb_compo];
        let sum: f32 = row[..i]
            .iter()
            .zip(&intermediate_data[..i])
            .map(|(matrix_value, intermediate_value)| matrix_value * intermediate_value)
            .sum();
        intermediate_data[i] = vector[permutations[i]] - sum;
    }

    for k in (0..nb_compo).rev() {
        let row = &matrix[k * nb_compo..(k + 1) * nb_compo];
        let sum: f32 = row[k + 1..]
            .iter()
            .zip(&result[k + 1..])
            .map(|(matrix_value, result_value)| matrix_value * result_value)
            .sum();
        result[k] = (intermediate_data[k] - sum) / row[k];
    }
}

/// Original C function: `opj_lupInvert` (openjpeg/src/lib/openjp2/invert.c:269).
pub fn opj_lup_invert(
    src_matrix: &[f32],
    dest_matrix: &mut [f32],
    nb_compo: usize,
    permutations: &[usize],
    src_temp: &mut [f32],
    dest_temp: &mut [f32],
    intermediate_data: &mut [f32],
) {
    let matrix_len = nb_compo * nb_compo;
    debug_assert!(src_matrix.len() >= matrix_len);
    debug_assert!(dest_matrix.len() >= matrix_len);
    debug_assert!(permutations.len() >= nb_compo);
    debug_assert!(src_temp.len() >= nb_compo);
    debug_assert!(dest_temp.len() >= nb_compo);
    debug_assert!(intermediate_data.len() >= nb_compo);

    let src_matrix = &src_matrix[..matrix_len];
    let dest_matrix = &mut dest_matrix[..matrix_len];
    let permutations = &permutations[..nb_compo];
    let src_temp = &mut src_temp[..nb_compo];
    let dest_temp = &mut dest_temp[..nb_compo];
    let intermediate_data = &mut intermediate_data[..nb_compo];

    for j in 0..nb_compo {
        src_temp.fill(0.0);
        src_temp[j] = 1.0;
        opj_lup_solve(
            dest_temp,
            src_matrix,
            src_temp,
            permutations,
            nb_compo,
            intermediate_data,
        );

        for (i, result) in dest_temp.iter().enumerate() {
            dest_matrix[i * nb_compo + j] = *result;
        }
    }
}
