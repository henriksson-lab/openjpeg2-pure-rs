//! Sparse block coefficient storage used by partial (windowed) decoding.
//!
//! Translated from the OpenJPEG core module `sparse_array`.

// Translation scaffold for OpenJPEG core module `sparse_array`.

/// Sparse two-dimensional i32 tile buffer split into lazily allocated blocks.
#[derive(Debug, Default)]
pub struct SparseArrayInt32 {
    pub width: u32,
    pub height: u32,
    pub block_width: u32,
    pub block_height: u32,
    pub block_count_hor: u32,
    pub block_count_ver: u32,
    pub data_blocks: Vec<Option<Vec<i32>>>,
}

/// Errors returned by sparse tile-buffer access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SparseArrayError {
    InvalidGeometry,
    InvalidRegion,
    SizeOverflow,
    BufferTooSmall,
}

/// Direction and backing buffer for a sparse array transfer.
#[derive(Debug)]
enum SparseArrayOperation<'a> {
    Read(&'a mut [i32]),
    Write(&'a [i32]),
}

impl SparseArrayInt32 {
    /// Original C function: `opj_sparse_array_int32_create` (openjpeg/src/lib/openjp2/sparse_array.c:45).
    pub fn create(
        width: u32,
        height: u32,
        block_width: u32,
        block_height: u32,
    ) -> Result<Box<SparseArrayInt32>, SparseArrayError> {
        if width == 0 || height == 0 || block_width == 0 || block_height == 0 {
            return Err(SparseArrayError::InvalidGeometry);
        }

        let block_size_bytes = block_width
            .checked_mul(block_height)
            .and_then(|sample_count| sample_count.checked_mul(core::mem::size_of::<i32>() as u32))
            .ok_or(SparseArrayError::SizeOverflow)?;
        let block_len = block_size_bytes / core::mem::size_of::<i32>() as u32;

        let block_count_hor = width.div_ceil(block_width);
        let block_count_ver = height.div_ceil(block_height);
        let block_count = block_count_hor
            .checked_mul(block_count_ver)
            .ok_or(SparseArrayError::SizeOverflow)?;

        Ok(Box::new(SparseArrayInt32 {
            width,
            height,
            block_width,
            block_height,
            block_count_hor,
            block_count_ver,
            data_blocks: vec![None; block_count as usize],
        }))
    }

    /// Original C function: `opj_sparse_array_is_region_valid` (openjpeg/src/lib/openjp2/sparse_array.c:95).
    pub fn is_region_valid(&self, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
        !(x0 >= self.width
            || x1 <= x0
            || x1 > self.width
            || y0 >= self.height
            || y1 <= y0
            || y1 > self.height)
    }

    /// Original C function: `opj_sparse_array_int32_read_or_write` (openjpeg/src/lib/openjp2/sparse_array.c:105).
    fn read_or_write(
        &mut self,
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
        buf_col_stride: u32,
        buf_line_stride: u32,
        forgiving: bool,
        mut op: SparseArrayOperation<'_>,
    ) -> Result<(), SparseArrayError> {
        let mut y: u32;
        let mut block_y: u32;
        let block_width = self.block_width;
        let block_len = (self.block_width as usize) * (self.block_height as usize);

        if !self.is_region_valid(x0, y0, x1, y1) {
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
        let buf_len = match &op {
            SparseArrayOperation::Read(buf) => buf.len(),
            SparseArrayOperation::Write(buf) => buf.len(),
        };
        if max_index >= buf_len {
            return Err(SparseArrayError::BufferTooSmall);
        }

        block_y = y0 / self.block_height;
        y = y0;
        while y < y1 {
            let mut y_incr = if y == y0 {
                self.block_height - (y0 % self.block_height)
            } else {
                self.block_height
            };
            let block_y_offset = self.block_height - y_incr;
            y_incr = y_incr.min(y1 - y);

            let mut block_x = x0 / block_width;
            let mut x = x0;
            while x < x1 {
                let mut x_incr = if x == x0 {
                    block_width - (x0 % block_width)
                } else {
                    block_width
                };
                let block_x_offset = block_width - x_incr;
                x_incr = x_incr.min(x1 - x);

                let block_index =
                    (block_y as usize) * (self.block_count_hor as usize) + block_x as usize;
                let data_block = &mut self.data_blocks[block_index];

                match &mut op {
                    SparseArrayOperation::Read(buf) => {
                        let mut j = 0;
                        while j < y_incr {
                            let mut k = 0;
                            while k < x_incr {
                                let buf_index = ((y - y0 + j) as usize)
                                    * (buf_line_stride as usize)
                                    + ((x - x0 + k) as usize) * (buf_col_stride as usize);
                                let block_index = ((block_y_offset + j) as usize)
                                    * (block_width as usize)
                                    + (block_x_offset + k) as usize;
                                buf[buf_index] = data_block
                                    .as_ref()
                                    .map(|block| block[block_index])
                                    .unwrap_or(0);
                                k += 1;
                            }
                            j += 1;
                        }
                    }
                    SparseArrayOperation::Write(buf) => {
                        let block = data_block.get_or_insert_with(|| vec![0; block_len]);
                        let mut j = 0;
                        while j < y_incr {
                            let mut k = 0;
                            while k < x_incr {
                                let buf_index = ((y - y0 + j) as usize)
                                    * (buf_line_stride as usize)
                                    + ((x - x0 + k) as usize) * (buf_col_stride as usize);
                                let block_index = ((block_y_offset + j) as usize)
                                    * (block_width as usize)
                                    + (block_x_offset + k) as usize;
                                block[block_index] = buf[buf_index];
                                k += 1;
                            }
                            j += 1;
                        }
                    }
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
    pub fn read(
        &mut self,
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
        dest: &mut [i32],
        dest_col_stride: u32,
        dest_line_stride: u32,
        forgiving: bool,
    ) -> Result<(), SparseArrayError> {
        self.read_or_write(
            x0,
            y0,
            x1,
            y1,
            dest_col_stride,
            dest_line_stride,
            forgiving,
            SparseArrayOperation::Read(dest),
        )
    }

    /// Original C function: `opj_sparse_array_int32_write` (openjpeg/src/lib/openjp2/sparse_array.c:330).
    pub fn write(
        &mut self,
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
        src: &[i32],
        src_col_stride: u32,
        src_line_stride: u32,
        forgiving: bool,
    ) -> Result<(), SparseArrayError> {
        self.read_or_write(
            x0,
            y0,
            x1,
            y1,
            src_col_stride,
            src_line_stride,
            forgiving,
            SparseArrayOperation::Write(src),
        )
    }
}
