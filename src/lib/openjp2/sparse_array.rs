use super::*;
use core::mem::size_of;
use core::ptr;

// Translation scaffold for OpenJPEG core module `sparse_array`.

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_sparse_array_int32 {
    /// C type: `OPJ_UINT32`
    pub width: u32,
    /// C type: `OPJ_UINT32`
    pub height: u32,
    /// C type: `OPJ_UINT32`
    pub block_width: u32,
    /// C type: `OPJ_UINT32`
    pub block_height: u32,
    /// C type: `OPJ_UINT32`
    pub block_count_hor: u32,
    /// C type: `OPJ_UINT32`
    pub block_count_ver: u32,
    /// C type: `OPJ_INT32 **`
    pub data_blocks: *mut *mut OPJ_INT32,
}

/// Original C function: `opj_sparse_array_int32_create` (openjpeg/src/lib/openjp2/sparse_array.c:45).
pub unsafe fn opj_sparse_array_int32_create(
    width: u32,
    height: u32,
    block_width: u32,
    block_height: u32,
) -> OpjStubField {
    if width == 0 || height == 0 || block_width == 0 || block_height == 0 {
        return 0;
    }
    if block_width > u32::MAX / block_height / size_of::<OPJ_INT32>() as u32 {
        return 0;
    }

    let sa = opj_malloc::opj_calloc(1, size_of::<opj_sparse_array_int32>())
        as *mut opj_sparse_array_int32;
    if sa.is_null() {
        return 0;
    }

    (*sa).width = width;
    (*sa).height = height;
    (*sa).block_width = block_width;
    (*sa).block_height = block_height;
    (*sa).block_count_hor = opj_intmath::opj_uint_ceildiv(width, block_width);
    (*sa).block_count_ver = opj_intmath::opj_uint_ceildiv(height, block_height);
    if (*sa).block_count_hor > u32::MAX / (*sa).block_count_ver {
        opj_malloc::opj_free(sa as OpjStubField);
        return 0;
    }

    (*sa).data_blocks = opj_malloc::opj_calloc(
        size_of::<*mut OPJ_INT32>(),
        ((*sa).block_count_hor as usize) * ((*sa).block_count_ver as usize),
    ) as *mut *mut OPJ_INT32;
    if (*sa).data_blocks.is_null() {
        opj_malloc::opj_free(sa as OpjStubField);
        return 0;
    }

    sa as OpjStubField
}

/// Original C function: `opj_sparse_array_int32_free` (openjpeg/src/lib/openjp2/sparse_array.c:81).
pub unsafe fn opj_sparse_array_int32_free(sa: OpjStubField) {
    let sa = sa as *mut opj_sparse_array_int32;
    if !sa.is_null() {
        let block_count = ((*sa).block_count_hor as usize) * ((*sa).block_count_ver as usize);
        let mut i = 0usize;
        while i < block_count {
            let block = *(*sa).data_blocks.add(i);
            if !block.is_null() {
                opj_malloc::opj_free(block as OpjStubField);
            }
            i += 1;
        }
        opj_malloc::opj_free((*sa).data_blocks as OpjStubField);
        opj_malloc::opj_free(sa as OpjStubField);
    }
}

/// Original C function: `opj_sparse_array_is_region_valid` (openjpeg/src/lib/openjp2/sparse_array.c:95).
pub unsafe fn opj_sparse_array_is_region_valid(
    sa: OpjStubField,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> i32 {
    let sa = sa as *const opj_sparse_array_int32;
    (!(x0 >= (*sa).width
        || x1 <= x0
        || x1 > (*sa).width
        || y0 >= (*sa).height
        || y1 <= y0
        || y1 > (*sa).height)) as i32
}

/// Original C function: `opj_sparse_array_int32_read_or_write` (openjpeg/src/lib/openjp2/sparse_array.c:105).
pub unsafe fn opj_sparse_array_int32_read_or_write(
    sa: OpjStubField,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    buf: OpjStubField,
    buf_col_stride: u32,
    buf_line_stride: u32,
    forgiving: i32,
    is_read_op: i32,
) -> i32 {
    let sa = sa as *mut opj_sparse_array_int32;
    let buf = buf as *mut OPJ_INT32;
    let mut y: u32;
    let mut block_y: u32;
    let block_width = (*sa).block_width;

    if opj_sparse_array_is_region_valid(sa as OpjStubField, x0, y0, x1, y1) == 0 {
        return (forgiving != 0) as i32;
    }

    block_y = y0 / (*sa).block_height;
    y = y0;
    while y < y1 {
        let mut x: u32;
        let mut block_x: u32;
        let block_y_offset: u32;
        let mut y_incr = if y == y0 {
            (*sa).block_height - (y0 % (*sa).block_height)
        } else {
            (*sa).block_height
        };
        block_y_offset = (*sa).block_height - y_incr;
        y_incr = opj_intmath::opj_uint_min(y_incr, y1 - y);
        block_x = x0 / block_width;
        x = x0;
        while x < x1 {
            let mut j: u32;
            let block_x_offset: u32;
            let block_index =
                (block_y as usize) * ((*sa).block_count_hor as usize) + block_x as usize;
            let src_block_ptr = (*sa).data_blocks.add(block_index);
            let mut src_block = *src_block_ptr;

            let mut x_incr = if x == x0 {
                block_width - (x0 % block_width)
            } else {
                block_width
            };
            block_x_offset = block_width - x_incr;
            x_incr = opj_intmath::opj_uint_min(x_incr, x1 - x);

            if is_read_op != 0 {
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
                    src_block = opj_malloc::opj_calloc(
                        1,
                        ((*sa).block_width as usize)
                            * ((*sa).block_height as usize)
                            * size_of::<OPJ_INT32>(),
                    ) as *mut OPJ_INT32;
                    if src_block.is_null() {
                        return 0;
                    }
                    *src_block_ptr = src_block;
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

    1
}

/// Original C function: `opj_sparse_array_int32_read` (openjpeg/src/lib/openjp2/sparse_array.c:311).
pub unsafe fn opj_sparse_array_int32_read(
    sa: OpjStubField,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    dest: OpjStubField,
    dest_col_stride: u32,
    dest_line_stride: u32,
    forgiving: i32,
) -> i32 {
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
        1,
    )
}

/// Original C function: `opj_sparse_array_int32_write` (openjpeg/src/lib/openjp2/sparse_array.c:330).
pub unsafe fn opj_sparse_array_int32_write(
    sa: OpjStubField,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    src: OpjStubField,
    src_col_stride: u32,
    src_line_stride: u32,
    forgiving: i32,
) -> i32 {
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
        0,
    )
}
