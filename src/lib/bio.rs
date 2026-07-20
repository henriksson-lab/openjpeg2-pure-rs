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
}

/// Original C function: `opj_bio_byteout` (openjpeg/src/lib/openjp2/bio.c:75).
pub fn opj_bio_byteout(bio: &mut Bio<'_>) -> Result<(), BioError> {
    let BioBuffer::Borrowed { data, pos } = &mut bio.buffer else {
        return Err(BioError::UninitializedBuffer);
    };
    bio.buf = (bio.buf << 8) & 0xffff;
    bio.ct = if bio.buf == 0xff00 { 7 } else { 8 };
    if *pos >= data.len() {
        return Err(BioError::EndOfBuffer);
    }
    data[*pos] = (bio.buf >> 8) as u8;
    *pos += 1;
    Ok(())
}

/// Original C function: `opj_bio_bytein` (openjpeg/src/lib/openjp2/bio.c:86).
pub fn opj_bio_bytein(bio: &mut Bio<'_>) -> Result<(), BioError> {
    let BioBuffer::Borrowed { data, pos } = &mut bio.buffer else {
        return Err(BioError::UninitializedBuffer);
    };
    bio.buf = (bio.buf << 8) & 0xffff;
    bio.ct = if bio.buf == 0xff00 { 7 } else { 8 };
    if *pos >= data.len() {
        return Err(BioError::EndOfBuffer);
    }
    bio.buf |= data[*pos] as u32;
    *pos += 1;
    Ok(())
}

/// Original C function: `opj_bio_getbit` (openjpeg/src/lib/openjp2/bio.c:97).
pub fn opj_bio_getbit(bio: &mut Bio<'_>) -> Result<u32, BioError> {
    if bio.ct == 0 {
        opj_bio_bytein(bio)?;
    }
    bio.ct -= 1;
    Ok((bio.buf >> bio.ct) & 1)
}

/// Original C function: `opj_bio_numbytes` (openjpeg/src/lib/openjp2/bio.c:126).
pub fn opj_bio_numbytes(bio: &Bio<'_>) -> isize {
    match bio.buffer {
        BioBuffer::Uninitialized => 0,
        BioBuffer::Borrowed { pos, .. } => pos as isize,
    }
}

/// Original C function: `opj_bio_putbit` (openjpeg/src/lib/openjp2/bio.c:149).
pub fn opj_bio_putbit(bio: &mut Bio<'_>, b: u32) -> Result<(), BioError> {
    if bio.ct == 0 {
        opj_bio_byteout(bio)?;
    }
    bio.ct -= 1;
    bio.buf |= b << bio.ct;
    Ok(())
}

/// Original C function: `opj_bio_write` (openjpeg/src/lib/openjp2/bio.c:159).
pub fn opj_bio_write(bio: &mut Bio<'_>, v: u32, n: u32) -> Result<(), BioError> {
    debug_assert!(n > 0 && n <= 32);
    let BioBuffer::Borrowed { data, pos } = &mut bio.buffer else {
        return Err(BioError::UninitializedBuffer);
    };
    let mut remaining = n;
    while remaining != 0 {
        if bio.ct == 0 {
            bio.buf = (bio.buf << 8) & 0xffff;
            bio.ct = if bio.buf == 0xff00 { 7 } else { 8 };
            if *pos >= data.len() {
                return Err(BioError::EndOfBuffer);
            }
            data[*pos] = (bio.buf >> 8) as u8;
            *pos += 1;
        }

        let chunk = remaining.min(bio.ct);
        let shift = remaining - chunk;
        let mask = (1u32 << chunk) - 1;
        let bits = (v >> shift) & mask;
        bio.ct -= chunk;
        bio.buf |= bits << bio.ct;
        remaining -= chunk;
    }
    Ok(())
}

/// Original C function: `opj_bio_read` (openjpeg/src/lib/openjp2/bio.c:169).
pub fn opj_bio_read(bio: &mut Bio<'_>, n: u32) -> Result<u32, BioError> {
    debug_assert!(n > 0 && n <= 32);
    let BioBuffer::Borrowed { data, pos } = &mut bio.buffer else {
        return Err(BioError::UninitializedBuffer);
    };
    let mut v = 0;
    let mut remaining = n;
    while remaining != 0 {
        if bio.ct == 0 {
            bio.buf = (bio.buf << 8) & 0xffff;
            bio.ct = if bio.buf == 0xff00 { 7 } else { 8 };
            if *pos >= data.len() {
                return Err(BioError::EndOfBuffer);
            }
            bio.buf |= data[*pos] as u32;
            *pos += 1;
        }

        let chunk = remaining.min(bio.ct);
        bio.ct -= chunk;
        let mask = (1u32 << chunk) - 1;
        v = (v << chunk) | ((bio.buf >> bio.ct) & mask);
        remaining -= chunk;
    }
    Ok(v)
}

/// Original C function: `opj_bio_flush` (openjpeg/src/lib/openjp2/bio.c:189).
pub fn opj_bio_flush(bio: &mut Bio<'_>) -> Result<(), BioError> {
    opj_bio_byteout(bio)?;
    if bio.ct == 7 {
        opj_bio_byteout(bio)?;
    }
    Ok(())
}

/// Original C function: `opj_bio_inalign` (openjpeg/src/lib/openjp2/bio.c:202).
pub fn opj_bio_inalign(bio: &mut Bio<'_>) -> Result<(), BioError> {
    if (bio.buf & 0xff) == 0xff {
        opj_bio_bytein(bio)?;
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
            opj_bio_write(&mut encoder, 0b101, 3).unwrap();
            opj_bio_write(&mut encoder, 0b1111_0000, 8).unwrap();
            opj_bio_write(&mut encoder, 0b10, 2).unwrap();
            opj_bio_flush(&mut encoder).unwrap();
            opj_bio_numbytes(&encoder) as usize
        };

        let mut decoder = Bio::decoder(&mut buffer[..bytes_written]);
        assert_eq!(opj_bio_read(&mut decoder, 3).unwrap(), 0b101);
        assert_eq!(opj_bio_read(&mut decoder, 8).unwrap(), 0b1111_0000);
        assert_eq!(opj_bio_read(&mut decoder, 2).unwrap(), 0b10);
    }

    #[test]
    fn write_and_read_handles_ff_byte_stuffing() {
        let mut buffer = [0u8; 8];
        let bytes_written = {
            let mut encoder = Bio::encoder(&mut buffer);
            opj_bio_write(&mut encoder, 0xff, 8).unwrap();
            opj_bio_write(&mut encoder, 0x7f, 7).unwrap();
            opj_bio_flush(&mut encoder).unwrap();
            opj_bio_numbytes(&encoder) as usize
        };

        assert_eq!(&buffer[..bytes_written], &[0xff, 0x7f]);

        let mut decoder = Bio::decoder(&mut buffer[..bytes_written]);
        assert_eq!(opj_bio_read(&mut decoder, 8).unwrap(), 0xff);
        assert_eq!(opj_bio_read(&mut decoder, 7).unwrap(), 0x7f);
    }
}
