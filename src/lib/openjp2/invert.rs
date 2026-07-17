use super::*;
use core::mem::size_of;
use core::ptr;

// Translation scaffold for OpenJPEG core module `invert`.

/// Original C function: `opj_matrix_inversion_f` (openjpeg/src/lib/openjp2/invert.c:70).
pub unsafe fn opj_matrix_inversion_f(
    p_src_matrix: *mut f32,
    p_dest_matrix: *mut f32,
    nb_compo: u32,
) -> i32 {
    let l_permutation_size = nb_compo.wrapping_mul(size_of::<u32>() as u32);
    let l_swap_size = nb_compo.wrapping_mul(size_of::<f32>() as u32);
    let l_total_size = l_permutation_size.wrapping_add(3u32.wrapping_mul(l_swap_size));

    let l_data = opj_malloc::opj_malloc(l_total_size as usize) as *mut u8;
    if l_data.is_null() {
        return 0;
    }
    let l_permutations = l_data as *mut u32;
    let l_double_data = l_data.add(l_permutation_size as usize) as *mut f32;
    ptr::write_bytes(l_permutations as *mut u8, 0, l_permutation_size as usize);

    if opj_lup_decompose(p_src_matrix, l_permutations, l_double_data, nb_compo) == 0 {
        opj_malloc::opj_free(l_data as OpjStubField);
        return 0;
    }

    opj_lup_invert(
        p_src_matrix,
        p_dest_matrix,
        nb_compo,
        l_permutations,
        l_double_data,
        l_double_data.add(nb_compo as usize),
        l_double_data.add((2 * nb_compo) as usize),
    );
    opj_malloc::opj_free(l_data as OpjStubField);

    1
}

/// Original C function: `opj_lupDecompose` (openjpeg/src/lib/openjp2/invert.c:107).
pub unsafe fn opj_lup_decompose(
    matrix: *mut f32,
    permutations: *mut u32,
    p_swap_area: *mut f32,
    nb_compo: u32,
) -> i32 {
    let mut tmp_permutations = permutations;
    let mut k2: u32 = 0;
    let mut l_tmp_matrix = matrix;
    let l_last_colum = nb_compo - 1;
    let l_swap_size = nb_compo.wrapping_mul(size_of::<f32>() as u32);
    let mut offset: u32 = 1;
    let mut l_stride = nb_compo - 1;

    let mut i: u32 = 0;
    while i < nb_compo {
        *tmp_permutations = i;
        tmp_permutations = tmp_permutations.add(1);
        i += 1;
    }

    tmp_permutations = permutations;
    let mut k: u32 = 0;
    while k < l_last_colum {
        let mut p = 0.0f32;
        let mut l_column_matrix = l_tmp_matrix.add(k as usize);

        i = k;
        while i < nb_compo {
            let temp = if *l_column_matrix > 0.0 {
                *l_column_matrix
            } else {
                -*l_column_matrix
            };
            if temp > p {
                p = temp;
                k2 = i;
            }
            l_column_matrix = l_column_matrix.add(nb_compo as usize);
            i += 1;
        }

        if p == 0.0 {
            return 0;
        }

        if k2 != k {
            let dst_permutations = tmp_permutations.add((k2 - k) as usize);
            let t = *tmp_permutations;
            *tmp_permutations = *dst_permutations;
            *dst_permutations = t;

            l_column_matrix = l_tmp_matrix.add(((k2 - k) * nb_compo) as usize);
            ptr::copy_nonoverlapping(l_column_matrix, p_swap_area, nb_compo as usize);
            ptr::copy(l_tmp_matrix, l_column_matrix, nb_compo as usize);
            ptr::copy_nonoverlapping(p_swap_area, l_tmp_matrix, nb_compo as usize);
            let _ = l_swap_size;
        }

        let mut l_dest_matrix = l_tmp_matrix.add(k as usize);
        l_column_matrix = l_dest_matrix.add(nb_compo as usize);
        let temp = *l_dest_matrix;
        l_dest_matrix = l_dest_matrix.add(1);

        i = offset;
        while i < nb_compo {
            p = *l_column_matrix / temp;
            *l_column_matrix = p;
            l_column_matrix = l_column_matrix.add(1);

            let mut j = offset;
            while j < nb_compo {
                *l_column_matrix -= p * *l_dest_matrix;
                l_column_matrix = l_column_matrix.add(1);
                l_dest_matrix = l_dest_matrix.add(1);
                j += 1;
            }
            l_dest_matrix = l_dest_matrix.sub(l_stride as usize);
            l_column_matrix = l_column_matrix.add(k as usize);
            i += 1;
        }

        offset += 1;
        l_stride -= 1;
        l_tmp_matrix = l_tmp_matrix.add(nb_compo as usize);
        tmp_permutations = tmp_permutations.add(1);
        k += 1;
    }
    1
}

/// Original C function: `opj_lupSolve` (openjpeg/src/lib/openjp2/invert.c:208).
pub unsafe fn opj_lup_solve(
    p_result: *mut f32,
    p_matrix: *mut f32,
    p_vector: *mut f32,
    p_permutations: *mut u32,
    nb_compo: u32,
    p_intermediate_data: *mut f32,
) {
    let l_stride = nb_compo + 1;
    let mut l_line_matrix = p_matrix;
    let mut l_begin_ptr = p_result.add((nb_compo - 1) as usize);
    let mut l_intermediate_ptr = p_intermediate_data;
    let mut l_generated_data = p_intermediate_data.add((nb_compo - 1) as usize);
    let mut l_current_permutation_ptr = p_permutations;

    let mut i: u32 = 0;
    while i < nb_compo {
        let mut sum = 0.0f32;
        let mut l_current_ptr = p_intermediate_data;
        let mut l_tmp_matrix = l_line_matrix;
        let mut j: u32 = 1;
        while j <= i {
            sum += *l_tmp_matrix * *l_current_ptr;
            l_tmp_matrix = l_tmp_matrix.add(1);
            l_current_ptr = l_current_ptr.add(1);
            j += 1;
        }
        *l_intermediate_ptr = *p_vector.add(*l_current_permutation_ptr as usize) - sum;
        l_intermediate_ptr = l_intermediate_ptr.add(1);
        l_current_permutation_ptr = l_current_permutation_ptr.add(1);
        l_line_matrix = l_line_matrix.add(nb_compo as usize);
        i += 1;
    }

    l_line_matrix = p_matrix.add((nb_compo * nb_compo - 1) as usize);
    let mut l_dest_ptr = p_result.add(nb_compo as usize);

    assert!(nb_compo != 0);
    let mut k = nb_compo as i32 - 1;
    while k != -1 {
        let mut sum = 0.0f32;
        let mut l_tmp_matrix = l_line_matrix;
        let u = *l_tmp_matrix;
        l_tmp_matrix = l_tmp_matrix.add(1);
        let mut l_current_ptr = l_dest_ptr;
        l_dest_ptr = l_dest_ptr.sub(1);
        let mut j = (k + 1) as u32;
        while j < nb_compo {
            sum += *l_tmp_matrix * *l_current_ptr;
            l_tmp_matrix = l_tmp_matrix.add(1);
            l_current_ptr = l_current_ptr.add(1);
            j += 1;
        }
        *l_begin_ptr = (*l_generated_data - sum) / u;
        l_begin_ptr = l_begin_ptr.sub(1);
        l_generated_data = l_generated_data.sub(1);
        l_line_matrix = l_line_matrix.sub(l_stride as usize);
        k -= 1;
    }
}

/// Original C function: `opj_lupInvert` (openjpeg/src/lib/openjp2/invert.c:269).
pub unsafe fn opj_lup_invert(
    p_src_matrix: *mut f32,
    p_dest_matrix: *mut f32,
    nb_compo: u32,
    p_permutations: *mut u32,
    p_src_temp: *mut f32,
    p_dest_temp: *mut f32,
    p_swap_area: *mut f32,
) {
    let mut l_line_matrix = p_dest_matrix;
    let l_swap_size = nb_compo.wrapping_mul(size_of::<f32>() as u32);

    let mut j: u32 = 0;
    while j < nb_compo {
        let mut l_current_ptr = l_line_matrix;
        l_line_matrix = l_line_matrix.add(1);
        ptr::write_bytes(p_src_temp as *mut u8, 0, l_swap_size as usize);
        *p_src_temp.add(j as usize) = 1.0;
        opj_lup_solve(
            p_dest_temp,
            p_src_matrix,
            p_src_temp,
            p_permutations,
            nb_compo,
            p_swap_area,
        );

        let mut i: u32 = 0;
        while i < nb_compo {
            *l_current_ptr = *p_dest_temp.add(i as usize);
            l_current_ptr = l_current_ptr.add(nb_compo as usize);
            i += 1;
        }
        j += 1;
    }
}
