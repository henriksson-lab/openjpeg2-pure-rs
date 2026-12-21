//! Small-matrix LU inversion used by the custom multi-component transform.
//!
//! Translated from the OpenJPEG core module `invert`.

// Translation scaffold for OpenJPEG core module `invert`.

/// Errors returned by matrix inversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvertError {
    SingularMatrix,
    /// `nb_compo * nb_compo` overflows or a buffer is shorter than required.
    InvalidSize,
}

/// Returns `nb_compo * nb_compo`, or `InvalidSize` on overflow.
fn matrix_len(nb_compo: usize) -> Result<usize, InvertError> {
    nb_compo
        .checked_mul(nb_compo)
        .ok_or(InvertError::InvalidSize)
}

/// Original C function: `opj_matrix_inversion_f` (openjpeg/src/lib/openjp2/invert.c:70).
pub fn opj_matrix_inversion_f(
    src_matrix: &mut [f32],
    dest_matrix: &mut [f32],
    nb_compo: usize,
) -> Result<(), InvertError> {
    let matrix_len = matrix_len(nb_compo)?;
    if src_matrix.len() < matrix_len || dest_matrix.len() < matrix_len {
        return Err(InvertError::InvalidSize);
    }

    let src_matrix = &mut src_matrix[..matrix_len];
    let dest_matrix = &mut dest_matrix[..matrix_len];
    let mut permutations = vec![0usize; nb_compo];

    opj_lup_decompose(src_matrix, &mut permutations, nb_compo)?;

    // 3 * nb_compo cannot overflow: nb_compo * nb_compo did not (nb_compo >= 3)
    // or nb_compo < 3.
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
    let matrix_len = matrix_len(nb_compo)?;
    if matrix.len() < matrix_len || permutations.len() < nb_compo {
        return Err(InvertError::InvalidSize);
    }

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
    // The C code only checks the pivots of the first n-1 columns; a zero (or
    // NaN) last pivot would make opj_lupSolve divide by zero and yield an
    // inf/NaN "inverse". Treat it as singular as well.
    if nb_compo > 0 {
        let last = matrix[matrix_len - 1];
        if last == 0.0 || last.is_nan() {
            return Err(InvertError::SingularMatrix);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverts_3x3() {
        let mut m = [2.0f32, 0.0, 0.0, 0.0, 4.0, 0.0, 1.0, 0.0, 1.0];
        let orig = m;
        let mut inv = [0.0f32; 9];
        opj_matrix_inversion_f(&mut m, &mut inv, 3).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                let v: f32 = (0..3).map(|k| orig[i * 3 + k] * inv[k * 3 + j]).sum();
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((v - want).abs() < 1e-5, "{i},{j}: {v}");
            }
        }
    }

    #[test]
    fn rejects_singular_and_bad_sizes() {
        let mut inv = [0.0f32; 9];
        let mut zero_col = [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        assert_eq!(
            opj_matrix_inversion_f(&mut zero_col, &mut inv, 3),
            Err(InvertError::SingularMatrix)
        );
        // Singular only in the last pivot (previously produced inf/NaN).
        let mut last = [1.0f32, 2.0, 3.0, 2.0, 4.0, 7.0, 3.0, 6.0, 10.0];
        assert_eq!(
            opj_matrix_inversion_f(&mut last, &mut inv, 3),
            Err(InvertError::SingularMatrix)
        );
        let mut nan = [f32::NAN];
        assert_eq!(
            opj_matrix_inversion_f(&mut nan, &mut inv, 1),
            Err(InvertError::SingularMatrix)
        );
        let mut short = [1.0f32; 8];
        assert_eq!(
            opj_matrix_inversion_f(&mut short, &mut inv, 3),
            Err(InvertError::InvalidSize)
        );
        assert_eq!(
            opj_matrix_inversion_f(&mut short, &mut inv, usize::MAX),
            Err(InvertError::InvalidSize)
        );
        assert_eq!(opj_matrix_inversion_f(&mut [], &mut [], 0), Ok(()));
    }
}
