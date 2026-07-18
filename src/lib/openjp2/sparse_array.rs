use super::*;
use core::ptr;

// Translation scaffold for OpenJPEG core module `sparse_array`.

#[derive(Debug, Default)]
pub struct SparseArrayInt32 {
    /// C type: `u32`
    pub width: u32,
    /// C type: `u32`
    pub height: u32,
    /// C type: `u32`
    pub block_width: u32,
    /// C type: `u32`
    pub block_height: u32,
    /// C type: `u32`
    pub block_count_hor: u32,
    /// C type: `u32`
    pub block_count_ver: u32,
    /// C type: `i32 **`
    pub data_blocks: Vec<Option<Vec<i32>>>,
}

/// Original C function: `opj_sparse_array_int32_create` (openjpeg/src/lib/openjp2/sparse_array.c:45).
pub unsafe fn opj_sparse_array_int32_create(
    width: u32,
    height: u32,
    block_width: u32,
    block_height: u32,
) -> Option<Box<SparseArrayInt32>> {
    if width == 0 || height == 0 || block_width == 0 || block_height == 0 {
        return None;
    }
    if block_width > u32::MAX / block_height / core::mem::size_of::<i32>() as u32 {
        return None;
    }

    let block_count_hor = opj_intmath::opj_uint_ceildiv(width, block_width);
    let block_count_ver = opj_intmath::opj_uint_ceildiv(height, block_height);
    if block_count_hor > u32::MAX / block_count_ver {
        return None;
    }

    Some(Box::new(SparseArrayInt32 {
        width,
        height,
        block_width,
        block_height,
        block_count_hor,
        block_count_ver,
        data_blocks: vec![None; (block_count_hor as usize) * (block_count_ver as usize)],
    }))
}

/// Original C function: `opj_sparse_array_is_region_valid` (openjpeg/src/lib/openjp2/sparse_array.c:95).
pub unsafe fn opj_sparse_array_is_region_valid(
    sa: &SparseArrayInt32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> bool {
    !(x0 >= sa.width || x1 <= x0 || x1 > sa.width || y0 >= sa.height || y1 <= y0 || y1 > sa.height)
}

/// Original C function: `opj_sparse_array_int32_read_or_write` (openjpeg/src/lib/openjp2/sparse_array.c:105).
pub unsafe fn opj_sparse_array_int32_read_or_write(
    sa: &mut SparseArrayInt32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    buf: *mut i32,
    buf_col_stride: u32,
    buf_line_stride: u32,
    forgiving: bool,
    is_read_op: bool,
) -> bool {
    let mut y: u32;
    let mut block_y: u32;
    let block_width = sa.block_width;

    if !opj_sparse_array_is_region_valid(sa, x0, y0, x1, y1) {
        return forgiving;
    }

    block_y = y0 / sa.block_height;
    y = y0;
    while y < y1 {
        let mut x: u32;
        let mut block_x: u32;
        let block_y_offset: u32;
        let mut y_incr = if y == y0 {
            sa.block_height - (y0 % sa.block_height)
        } else {
            sa.block_height
        };
        block_y_offset = sa.block_height - y_incr;
        y_incr = opj_intmath::opj_uint_min(y_incr, y1 - y);
        block_x = x0 / block_width;
        x = x0;
        while x < x1 {
            let mut j: u32;
            let block_x_offset: u32;
            let block_index = (block_y as usize) * (sa.block_count_hor as usize) + block_x as usize;
            let data_block = &mut sa.data_blocks[block_index];
            let mut src_block = match data_block {
                Some(block) => block.as_mut_ptr(),
                None => ptr::null_mut(),
            };

            let mut x_incr = if x == x0 {
                block_width - (x0 % block_width)
            } else {
                block_width
            };
            block_x_offset = block_width - x_incr;
            x_incr = opj_intmath::opj_uint_min(x_incr, x1 - x);

            if is_read_op {
                if src_block.is_null() {
                    let mut dest_ptr = buf.add(
                        ((y - y0) as usize) * (buf_line_stride as usize)
                            + ((x - x0) as usize) * (buf_col_stride as usize),
                    );
                    if buf_col_stride == 1 {
                        j = 0;
                        while j < y_incr {
                            ptr::write_bytes(dest_ptr, 0, x_incr as usize);
                            dest_ptr = dest_ptr.add(buf_line_stride as usize);
                            j += 1;
                        }
                    } else {
                        j = 0;
                        while j < y_incr {
                            let mut k = 0u32;
                            while k < x_incr {
                                *dest_ptr.add((k * buf_col_stride) as usize) = 0;
                                k += 1;
                            }
                            dest_ptr = dest_ptr.add(buf_line_stride as usize);
                            j += 1;
                        }
                    }
                } else {
                    let mut src_ptr = src_block.add(
                        (block_y_offset as usize) * (block_width as usize)
                            + block_x_offset as usize,
                    );
                    if buf_col_stride == 1 {
                        let mut dest_ptr = buf.add(
                            ((y - y0) as usize) * (buf_line_stride as usize)
                                + ((x - x0) as usize) * (buf_col_stride as usize),
                        );
                        if x_incr == 4 {
                            j = 0;
                            while j < y_incr {
                                ptr::copy_nonoverlapping(src_ptr, dest_ptr, x_incr as usize);
                                dest_ptr = dest_ptr.add(buf_line_stride as usize);
                                src_ptr = src_ptr.add(block_width as usize);
                                j += 1;
                            }
                        } else {
                            j = 0;
                            while j < y_incr {
                                ptr::copy_nonoverlapping(src_ptr, dest_ptr, x_incr as usize);
                                dest_ptr = dest_ptr.add(buf_line_stride as usize);
                                src_ptr = src_ptr.add(block_width as usize);
                                j += 1;
                            }
                        }
                    } else {
                        let mut dest_ptr = buf.add(
                            ((y - y0) as usize) * (buf_line_stride as usize)
                                + ((x - x0) as usize) * (buf_col_stride as usize),
                        );
                        if x_incr == 1 {
                            j = 0;
                            while j < y_incr {
                                *dest_ptr = *src_ptr;
                                dest_ptr = dest_ptr.add(buf_line_stride as usize);
                                src_ptr = src_ptr.add(block_width as usize);
                                j += 1;
                            }
                        } else if y_incr == 1 && buf_col_stride == 2 {
                            let mut k = 0u32;
                            while k < (x_incr & !3u32) {
                                *dest_ptr.add((k * buf_col_stride) as usize) =
                                    *src_ptr.add(k as usize);
                                *dest_ptr.add(((k + 1) * buf_col_stride) as usize) =
                                    *src_ptr.add((k + 1) as usize);
                                *dest_ptr.add(((k + 2) * buf_col_stride) as usize) =
                                    *src_ptr.add((k + 2) as usize);
                                *dest_ptr.add(((k + 3) * buf_col_stride) as usize) =
                                    *src_ptr.add((k + 3) as usize);
                                k += 4;
                            }
                            while k < x_incr {
                                *dest_ptr.add((k * buf_col_stride) as usize) =
                                    *src_ptr.add(k as usize);
                                k += 1;
                            }
                        } else if x_incr >= 8 && buf_col_stride == 8 {
                            j = 0;
                            while j < y_incr {
                                let mut k = 0u32;
                                while k < (x_incr & !3u32) {
                                    *dest_ptr.add((k * buf_col_stride) as usize) =
                                        *src_ptr.add(k as usize);
                                    *dest_ptr.add(((k + 1) * buf_col_stride) as usize) =
                                        *src_ptr.add((k + 1) as usize);
                                    *dest_ptr.add(((k + 2) * buf_col_stride) as usize) =
                                        *src_ptr.add((k + 2) as usize);
                                    *dest_ptr.add(((k + 3) * buf_col_stride) as usize) =
                                        *src_ptr.add((k + 3) as usize);
                                    k += 4;
                                }
                                while k < x_incr {
                                    *dest_ptr.add((k * buf_col_stride) as usize) =
                                        *src_ptr.add(k as usize);
                                    k += 1;
                                }
                                dest_ptr = dest_ptr.add(buf_line_stride as usize);
                                src_ptr = src_ptr.add(block_width as usize);
                                j += 1;
                            }
                        } else {
                            j = 0;
                            while j < y_incr {
                                let mut k = 0u32;
                                while k < x_incr {
                                    *dest_ptr.add((k * buf_col_stride) as usize) =
                                        *src_ptr.add(k as usize);
                                    k += 1;
                                }
                                dest_ptr = dest_ptr.add(buf_line_stride as usize);
                                src_ptr = src_ptr.add(block_width as usize);
                                j += 1;
                            }
                        }
                    }
                }
            } else {
                if src_block.is_null() {
                    *data_block = Some(vec![
                        0;
                        (sa.block_width as usize) * (sa.block_height as usize)
                    ]);
                    src_block = data_block.as_mut().unwrap().as_mut_ptr();
                }

                if buf_col_stride == 1 {
                    let mut dest_ptr = src_block.add(
                        (block_y_offset as usize) * (block_width as usize)
                            + block_x_offset as usize,
                    );
                    let mut src_ptr = buf.add(
                        ((y - y0) as usize) * (buf_line_stride as usize)
                            + ((x - x0) as usize) * (buf_col_stride as usize),
                    );
                    if x_incr == 4 {
                        j = 0;
                        while j < y_incr {
                            ptr::copy_nonoverlapping(src_ptr, dest_ptr, x_incr as usize);
                            dest_ptr = dest_ptr.add(block_width as usize);
                            src_ptr = src_ptr.add(buf_line_stride as usize);
                            j += 1;
                        }
                    } else {
                        j = 0;
                        while j < y_incr {
                            ptr::copy_nonoverlapping(src_ptr, dest_ptr, x_incr as usize);
                            dest_ptr = dest_ptr.add(block_width as usize);
                            src_ptr = src_ptr.add(buf_line_stride as usize);
                            j += 1;
                        }
                    }
                } else {
                    let mut dest_ptr = src_block.add(
                        (block_y_offset as usize) * (block_width as usize)
                            + block_x_offset as usize,
                    );
                    let mut src_ptr = buf.add(
                        ((y - y0) as usize) * (buf_line_stride as usize)
                            + ((x - x0) as usize) * (buf_col_stride as usize),
                    );
                    if x_incr == 1 {
                        j = 0;
                        while j < y_incr {
                            *dest_ptr = *src_ptr;
                            src_ptr = src_ptr.add(buf_line_stride as usize);
                            dest_ptr = dest_ptr.add(block_width as usize);
                            j += 1;
                        }
                    } else if x_incr >= 8 && buf_col_stride == 8 {
                        j = 0;
                        while j < y_incr {
                            let mut k = 0u32;
                            while k < (x_incr & !3u32) {
                                *dest_ptr.add(k as usize) =
                                    *src_ptr.add((k * buf_col_stride) as usize);
                                *dest_ptr.add((k + 1) as usize) =
                                    *src_ptr.add(((k + 1) * buf_col_stride) as usize);
                                *dest_ptr.add((k + 2) as usize) =
                                    *src_ptr.add(((k + 2) * buf_col_stride) as usize);
                                *dest_ptr.add((k + 3) as usize) =
                                    *src_ptr.add(((k + 3) * buf_col_stride) as usize);
                                k += 4;
                            }
                            while k < x_incr {
                                *dest_ptr.add(k as usize) =
                                    *src_ptr.add((k * buf_col_stride) as usize);
                                k += 1;
                            }
                            src_ptr = src_ptr.add(buf_line_stride as usize);
                            dest_ptr = dest_ptr.add(block_width as usize);
                            j += 1;
                        }
                    } else {
                        j = 0;
                        while j < y_incr {
                            let mut k = 0u32;
                            while k < x_incr {
                                *dest_ptr.add(k as usize) =
                                    *src_ptr.add((k * buf_col_stride) as usize);
                                k += 1;
                            }
                            src_ptr = src_ptr.add(buf_line_stride as usize);
                            dest_ptr = dest_ptr.add(block_width as usize);
                            j += 1;
                        }
                    }
                }
            }

            block_x += 1;
            x += x_incr;
        }

        block_y += 1;
        y += y_incr;
    }

    true
}

/// Original C function: `opj_sparse_array_int32_read` (openjpeg/src/lib/openjp2/sparse_array.c:311).
pub unsafe fn opj_sparse_array_int32_read(
    sa: &mut SparseArrayInt32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    dest: *mut i32,
    dest_col_stride: u32,
    dest_line_stride: u32,
    forgiving: bool,
) -> bool {
    opj_sparse_array_int32_read_or_write(
        sa,
        x0,
        y0,
        x1,
        y1,
        dest,
        dest_col_stride,
        dest_line_stride,
        forgiving,
        true,
    )
}

/// Original C function: `opj_sparse_array_int32_write` (openjpeg/src/lib/openjp2/sparse_array.c:330).
pub unsafe fn opj_sparse_array_int32_write(
    sa: &mut SparseArrayInt32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    src: *mut i32,
    src_col_stride: u32,
    src_line_stride: u32,
    forgiving: bool,
) -> bool {
    opj_sparse_array_int32_read_or_write(
        sa,
        x0,
        y0,
        x1,
        y1,
        src,
        src_col_stride,
        src_line_stride,
        forgiving,
        false,
    )
}
