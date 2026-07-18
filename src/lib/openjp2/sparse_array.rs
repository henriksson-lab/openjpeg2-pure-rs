use super::opj_intmath;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SparseArrayError {
    InvalidGeometry,
    InvalidRegion,
    SizeOverflow,
    BufferTooSmall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SparseArrayOperation {
    Read,
    Write,
}

/// Original C function: `opj_sparse_array_int32_create` (openjpeg/src/lib/openjp2/sparse_array.c:45).
pub fn opj_sparse_array_int32_create(
    width: u32,
    height: u32,
    block_width: u32,
    block_height: u32,
) -> Result<Box<SparseArrayInt32>, SparseArrayError> {
    if width == 0 || height == 0 || block_width == 0 || block_height == 0 {
        Err(SparseArrayError::InvalidGeometry)
    } else if block_width > u32::MAX / block_height / core::mem::size_of::<i32>() as u32 {
        Err(SparseArrayError::SizeOverflow)
    } else {
        let block_count_hor = opj_intmath::opj_uint_ceildiv(width, block_width);
        let block_count_ver = opj_intmath::opj_uint_ceildiv(height, block_height);
        if block_count_hor > u32::MAX / block_count_ver {
            Err(SparseArrayError::SizeOverflow)
        } else {
            Ok(Box::new(SparseArrayInt32 {
                width,
                height,
                block_width,
                block_height,
                block_count_hor,
                block_count_ver,
                data_blocks: vec![None; (block_count_hor as usize) * (block_count_ver as usize)],
            }))
        }
    }
}

/// Original C function: `opj_sparse_array_is_region_valid` (openjpeg/src/lib/openjp2/sparse_array.c:95).
pub fn opj_sparse_array_is_region_valid(
    sa: &SparseArrayInt32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> bool {
    !(x0 >= sa.width || x1 <= x0 || x1 > sa.width || y0 >= sa.height || y1 <= y0 || y1 > sa.height)
}

/// Original C function: `opj_sparse_array_int32_read_or_write` (openjpeg/src/lib/openjp2/sparse_array.c:105).
pub fn opj_sparse_array_int32_read_or_write(
    sa: &mut SparseArrayInt32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    buf: &mut [i32],
    buf_col_stride: u32,
    buf_line_stride: u32,
    forgiving: bool,
    op: SparseArrayOperation,
) -> Result<(), SparseArrayError> {
    let mut y: u32;
    let mut block_y: u32;
    let block_width = sa.block_width;

    if !opj_sparse_array_is_region_valid(sa, x0, y0, x1, y1) {
        if forgiving {
            return Ok(());
        }
        return Err(SparseArrayError::InvalidRegion);
    }

    let region_w = x1 - x0;
    let region_h = y1 - y0;
    let max_index = (region_h - 1)
        .checked_mul(buf_line_stride)
        .and_then(|line| {
            (region_w - 1)
                .checked_mul(buf_col_stride)
                .and_then(|col| line.checked_add(col))
        })
        .ok_or(SparseArrayError::SizeOverflow)? as usize;
    if max_index >= buf.len() {
        return Err(SparseArrayError::BufferTooSmall);
    }

    block_y = y0 / sa.block_height;
    y = y0;
    while y < y1 {
        let mut y_incr = if y == y0 {
            sa.block_height - (y0 % sa.block_height)
        } else {
            sa.block_height
        };
        let block_y_offset = sa.block_height - y_incr;
        y_incr = opj_intmath::opj_uint_min(y_incr, y1 - y);

        let mut block_x = x0 / block_width;
        let mut x = x0;
        while x < x1 {
            let mut x_incr = if x == x0 {
                block_width - (x0 % block_width)
            } else {
                block_width
            };
            let block_x_offset = block_width - x_incr;
            x_incr = opj_intmath::opj_uint_min(x_incr, x1 - x);

            let block_index = (block_y as usize) * (sa.block_count_hor as usize) + block_x as usize;
            let data_block = &mut sa.data_blocks[block_index];

            if op == SparseArrayOperation::Write && data_block.is_none() {
                *data_block = Some(vec![
                    0;
                    (sa.block_width as usize) * (sa.block_height as usize)
                ]);
            }

            let mut j = 0;
            while j < y_incr {
                let mut k = 0;
                while k < x_incr {
                    let buf_index = ((y - y0 + j) as usize) * (buf_line_stride as usize)
                        + ((x - x0 + k) as usize) * (buf_col_stride as usize);
                    let block_index = ((block_y_offset + j) as usize) * (block_width as usize)
                        + (block_x_offset + k) as usize;
                    match op {
                        SparseArrayOperation::Read => {
                            buf[buf_index] = data_block
                                .as_ref()
                                .map(|block| block[block_index])
                                .unwrap_or(0);
                        }
                        SparseArrayOperation::Write => {
                            if let Some(block) = data_block.as_mut() {
                                block[block_index] = buf[buf_index];
                            }
                        }
                    }
                    k += 1;
                }
                j += 1;
            }

            block_x += 1;
            x += x_incr;
        }

        block_y += 1;
        y += y_incr;
    }
    Ok(())
}

/// Original C function: `opj_sparse_array_int32_read` (openjpeg/src/lib/openjp2/sparse_array.c:311).
pub fn opj_sparse_array_int32_read(
    sa: &mut SparseArrayInt32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    dest: &mut [i32],
    dest_col_stride: u32,
    dest_line_stride: u32,
    forgiving: bool,
) -> Result<(), SparseArrayError> {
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
        SparseArrayOperation::Read,
    )
}

/// Original C function: `opj_sparse_array_int32_write` (openjpeg/src/lib/openjp2/sparse_array.c:330).
pub fn opj_sparse_array_int32_write(
    sa: &mut SparseArrayInt32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    src: &[i32],
    src_col_stride: u32,
    src_line_stride: u32,
    forgiving: bool,
) -> Result<(), SparseArrayError> {
    let mut src = src.to_vec();
    opj_sparse_array_int32_read_or_write(
        sa,
        x0,
        y0,
        x1,
        y1,
        &mut src,
        src_col_stride,
        src_line_stride,
        forgiving,
        SparseArrayOperation::Write,
    )
}
