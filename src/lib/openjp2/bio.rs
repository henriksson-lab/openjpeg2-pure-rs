// Translation scaffold for OpenJPEG core module `bio`.

#[derive(Debug, Default)]
pub enum BioBuffer<'a> {
    #[default]
    Uninitialized,
    Borrowed {
        data: &'a mut [u8],
        pos: usize,
    },
}

#[derive(Debug, Default)]
pub struct Bio<'a> {
    pub buffer: BioBuffer<'a>,
    pub buf: u32,
    pub ct: u32,
}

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
    assert!(n > 0 && n <= 32);
    let mut i = n as i32 - 1;
    while i >= 0 {
        opj_bio_putbit(bio, (v >> i) & 1)?;
        i -= 1;
    }
    Ok(())
}

/// Original C function: `opj_bio_read` (openjpeg/src/lib/openjp2/bio.c:169).
pub fn opj_bio_read(bio: &mut Bio<'_>, n: u32) -> Result<u32, BioError> {
    assert!(n > 0);
    let mut v = 0;
    let mut i = n as i32 - 1;
    while i >= 0 {
        v |= opj_bio_getbit(bio)? << i;
        i -= 1;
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
