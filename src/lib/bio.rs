//! Bit input/output stream used by tier-2 packet-header coding.
//!
//! Translated from the OpenJPEG core module `bio`.

// Translation scaffold for OpenJPEG core module `bio`.

/// Borrowed packet-header bitstream buffer used by the JPEG 2000 BIO coder.
#[derive(Debug, Default)]
pub enum BioBuffer<'a> {
    #[default]
    /// BIO state before encoder/decoder construction attaches a byte slice.
    Uninitialized,
    /// Caller-owned byte slice plus the next byte position in that slice.
    Borrowed { data: &'a mut [u8], pos: usize },
}

/// JPEG 2000 bit-level packet-header coder state.
#[derive(Debug, Default)]
pub struct Bio<'a> {
    /// Byte storage and cursor for the active packet-header stream.
    pub buffer: BioBuffer<'a>,
    /// Shift register containing the byte currently being read or written.
    pub buf: u32,
    /// Number of available bits in `buf`; this is 7 after a stuffed `0xff` byte.
    pub ct: u32,
}

/// Error returned when BIO bit I/O reaches an invalid or exhausted buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BioError {
    UninitializedBuffer,
    EndOfBuffer,
}

impl<'a> Bio<'a> {
    pub fn encoder(data: &'a mut [u8]) -> Self {
        Self {
            buffer: BioBuffer::Borrowed { data, pos: 0 },
            buf: 0,
            ct: 8,
        }
    }

    pub fn decoder(data: &'a mut [u8]) -> Self {
        Self {
            buffer: BioBuffer::Borrowed { data, pos: 0 },
            buf: 0,
            ct: 0,
        }
    }

    /// Original C function: `opj_bio_byteout` (openjpeg/src/lib/openjp2/bio.c:75).
    pub fn byteout(&mut self) -> Result<(), BioError> {
        let BioBuffer::Borrowed { data, pos } = &mut self.buffer else {
            return Err(BioError::UninitializedBuffer);
        };
        self.buf = (self.buf << 8) & 0xffff;
        self.ct = if self.buf == 0xff00 { 7 } else { 8 };
        if *pos >= data.len() {
            return Err(BioError::EndOfBuffer);
        }
        data[*pos] = (self.buf >> 8) as u8;
        *pos += 1;
        Ok(())
    }

    /// Original C function: `opj_bio_bytein` (openjpeg/src/lib/openjp2/bio.c:86).
    pub fn bytein(&mut self) -> Result<(), BioError> {
        let BioBuffer::Borrowed { data, pos } = &mut self.buffer else {
            return Err(BioError::UninitializedBuffer);
        };
        self.buf = (self.buf << 8) & 0xffff;
        self.ct = if self.buf == 0xff00 { 7 } else { 8 };
        if *pos >= data.len() {
            return Err(BioError::EndOfBuffer);
        }
        self.buf |= data[*pos] as u32;
        *pos += 1;
        Ok(())
    }

    /// Original C function: `opj_bio_getbit` (openjpeg/src/lib/openjp2/bio.c:97).
    pub fn getbit(&mut self) -> Result<u32, BioError> {
        if self.ct == 0 {
            self.bytein()?;
        }
        self.ct -= 1;
        Ok((self.buf >> self.ct) & 1)
    }

    /// Original C function: `opj_bio_numbytes` (openjpeg/src/lib/openjp2/bio.c:126).
    pub fn numbytes(&self) -> isize {
        match self.buffer {
            BioBuffer::Uninitialized => 0,
            BioBuffer::Borrowed { pos, .. } => pos as isize,
        }
    }

    /// Original C function: `opj_bio_putbit` (openjpeg/src/lib/openjp2/bio.c:149).
    pub fn putbit(&mut self, b: u32) -> Result<(), BioError> {
        if self.ct == 0 {
            self.byteout()?;
        }
        self.ct -= 1;
        self.buf |= b << self.ct;
        Ok(())
    }

    /// Original C function: `opj_bio_write` (openjpeg/src/lib/openjp2/bio.c:159).
    pub fn write(&mut self, v: u32, n: u32) -> Result<(), BioError> {
        debug_assert!(n > 0 && n <= 32);
        let BioBuffer::Borrowed { data, pos } = &mut self.buffer else {
            return Err(BioError::UninitializedBuffer);
        };
        let mut remaining = n;
        while remaining != 0 {
            if self.ct == 0 {
                self.buf = (self.buf << 8) & 0xffff;
                self.ct = if self.buf == 0xff00 { 7 } else { 8 };
                if *pos >= data.len() {
                    return Err(BioError::EndOfBuffer);
                }
                data[*pos] = (self.buf >> 8) as u8;
                *pos += 1;
            }

            let chunk = remaining.min(self.ct);
            let shift = remaining - chunk;
            let mask = (1u32 << chunk) - 1;
            // `n` is at most 32 for every caller; `checked_shr` keeps an
            // out-of-contract `n > 32` from panicking (bits above 32 are 0).
            let bits = v.checked_shr(shift).unwrap_or(0) & mask;
            self.ct -= chunk;
            self.buf |= bits << self.ct;
            remaining -= chunk;
        }
        Ok(())
    }

    /// Original C function: `opj_bio_read` (openjpeg/src/lib/openjp2/bio.c:169).
    pub fn read(&mut self, n: u32) -> Result<u32, BioError> {
        debug_assert!(n > 0 && n <= 32);
        let BioBuffer::Borrowed { data, pos } = &mut self.buffer else {
            return Err(BioError::UninitializedBuffer);
        };
        let mut v = 0;
        let mut remaining = n;
        while remaining != 0 {
            if self.ct == 0 {
                self.buf = (self.buf << 8) & 0xffff;
                self.ct = if self.buf == 0xff00 { 7 } else { 8 };
                if *pos >= data.len() {
                    return Err(BioError::EndOfBuffer);
                }
                self.buf |= data[*pos] as u32;
                *pos += 1;
            }

            let chunk = remaining.min(self.ct);
            self.ct -= chunk;
            let mask = (1u32 << chunk) - 1;
            v = (v << chunk) | ((self.buf >> self.ct) & mask);
            remaining -= chunk;
        }
        Ok(v)
    }
}

/// Original C function: `opj_bio_flush` (openjpeg/src/lib/openjp2/bio.c:189).
pub fn opj_bio_flush(bio: &mut Bio<'_>) -> Result<(), BioError> {
    bio.byteout()?;
    if bio.ct == 7 {
        bio.byteout()?;
    }
    Ok(())
}

/// Original C function: `opj_bio_inalign` (openjpeg/src/lib/openjp2/bio.c:202).
pub fn opj_bio_inalign(bio: &mut Bio<'_>) -> Result<(), BioError> {
    if (bio.buf & 0xff) == 0xff {
        bio.bytein()?;
    }
    bio.ct = 0;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_and_read_across_byte_boundaries() {
        let mut buffer = [0u8; 8];
        let bytes_written = {
            let mut encoder = Bio::encoder(&mut buffer);
            encoder.write(0b101, 3).unwrap();
            encoder.write(0b1111_0000, 8).unwrap();
            encoder.write(0b10, 2).unwrap();
            opj_bio_flush(&mut encoder).unwrap();
            encoder.numbytes() as usize
        };

        let mut decoder = Bio::decoder(&mut buffer[..bytes_written]);
        assert_eq!(decoder.read(3).unwrap(), 0b101);
        assert_eq!(decoder.read(8).unwrap(), 0b1111_0000);
        assert_eq!(decoder.read(2).unwrap(), 0b10);
    }

    #[test]
    fn write_and_read_handles_ff_byte_stuffing() {
        let mut buffer = [0u8; 8];
        let bytes_written = {
            let mut encoder = Bio::encoder(&mut buffer);
            encoder.write(0xff, 8).unwrap();
            encoder.write(0x7f, 7).unwrap();
            opj_bio_flush(&mut encoder).unwrap();
            encoder.numbytes() as usize
        };

        assert_eq!(&buffer[..bytes_written], &[0xff, 0x7f]);

        let mut decoder = Bio::decoder(&mut buffer[..bytes_written]);
        assert_eq!(decoder.read(8).unwrap(), 0xff);
        assert_eq!(decoder.read(7).unwrap(), 0x7f);
    }
}
