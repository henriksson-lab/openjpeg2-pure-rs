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

        // C: block_width * block_height * sizeof(i32) must fit in u32.
        block_width
            .checked_mul(block_height)
            .and_then(|sample_count| sample_count.checked_mul(core::mem::size_of::<i32>() as u32))
            .ok_or(SparseArrayError::SizeOverflow)?;

        let block_count_hor = width.div_ceil(block_width);
        let block_count_ver = height.div_ceil(block_height);
        let block_count = block_count_hor
            .checked_mul(block_count_ver)
            .ok_or(SparseArrayError::SizeOverflow)? as usize;

        // Fallible allocation: the block table size comes from (untrusted) tile
        // geometry, so report failure instead of aborting on OOM (C returns NULL).
        let mut data_blocks = Vec::new();
        data_blocks
            .try_reserve_exact(block_count)
            .map_err(|_| SparseArrayError::SizeOverflow)?;
        data_blocks.resize(block_count, None);

        Ok(Box::new(SparseArrayInt32 {
            width,
            height,
            block_width,
            block_height,
            block_count_hor,
            block_count_ver,
            data_blocks,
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
        // The fields are public: make sure the block table really matches the
        // geometry before indexing it (a valid region implies a non-zero size).
        if self.block_width == 0
            || self.block_height == 0
            || self.block_count_hor != self.width.div_ceil(self.block_width)
            || self.block_count_ver != self.height.div_ceil(self.block_height)
            || self.data_blocks.len()
                != self.block_count_hor as usize * self.block_count_ver as usize
        {
            return Err(SparseArrayError::InvalidGeometry);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_rejects_bad_geometry() {
        assert_eq!(
            SparseArrayInt32::create(0, 1, 1, 1).unwrap_err(),
            SparseArrayError::InvalidGeometry
        );
        assert_eq!(
            SparseArrayInt32::create(1, 1, 0x10000, 0x10000).unwrap_err(),
            SparseArrayError::SizeOverflow
        );
        // 2^32 blocks of 1x1: block count overflows u32.
        assert_eq!(
            SparseArrayInt32::create(u32::MAX, u32::MAX, 1, 1).unwrap_err(),
            SparseArrayError::SizeOverflow
        );
    }

    #[test]
    fn write_read_roundtrip_and_bounds() {
        let mut sa = SparseArrayInt32::create(10, 7, 4, 3).unwrap();
        let src: Vec<i32> = (0..70).collect();
        sa.write(0, 0, 10, 7, &src, 1, 10, false).unwrap();
        let mut dst = vec![0; 70];
        sa.read(0, 0, 10, 7, &mut dst, 1, 10, false).unwrap();
        assert_eq!(src, dst);

        // Sub-region with column stride.
        let mut sub = vec![0; 2 * 3 * 2];
        sa.read(3, 2, 6, 4, &mut sub, 2, 6, false).unwrap();
        assert_eq!(sub[0], 23);
        assert_eq!(sub[2], 24);
        assert_eq!(sub[6], 33);

        // Out-of-range regions.
        assert_eq!(
            sa.read(0, 0, 11, 7, &mut dst, 1, 10, false),
            Err(SparseArrayError::InvalidRegion)
        );
        assert_eq!(sa.read(0, 0, 11, 7, &mut dst, 1, 10, true), Ok(()));
        assert_eq!(
            sa.read(5, 0, 5, 7, &mut dst, 1, 10, false),
            Err(SparseArrayError::InvalidRegion)
        );
        // Buffer too small for the region/stride.
        let mut small = vec![0; 69];
        assert_eq!(
            sa.read(0, 0, 10, 7, &mut small, 1, 10, false),
            Err(SparseArrayError::BufferTooSmall)
        );
        // Stride arithmetic overflow.
        assert_eq!(
            sa.read(0, 0, 10, 7, &mut dst, 1, u32::MAX, false),
            Err(SparseArrayError::SizeOverflow)
        );
    }

    #[test]
    fn unwritten_blocks_read_as_zero() {
        let mut sa = SparseArrayInt32::create(100, 100, 64, 64).unwrap();
        sa.write(70, 70, 71, 71, &[5], 1, 1, false).unwrap();
        let mut dst = vec![-1; 4];
        sa.read(69, 69, 71, 71, &mut dst, 1, 2, false).unwrap();
        assert_eq!(dst, [0, 0, 0, 5]);
    }

    #[test]
    fn inconsistent_public_fields_are_rejected() {
        let mut sa = SparseArrayInt32::create(8, 8, 4, 4).unwrap();
        sa.data_blocks.pop();
        let mut dst = vec![0; 64];
        assert_eq!(
            sa.read(0, 0, 8, 8, &mut dst, 1, 8, false),
            Err(SparseArrayError::InvalidGeometry)
        );
    }
}
