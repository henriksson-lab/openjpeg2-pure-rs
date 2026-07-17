use super::*;
use core::mem::size_of;

// Translation scaffold for OpenJPEG core module `bio`.

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_bio {
    /// C type: `OPJ_BYTE *`
    pub start: *mut OPJ_BYTE,
    /// C type: `OPJ_BYTE *`
    pub end: *mut OPJ_BYTE,
    /// C type: `OPJ_BYTE *`
    pub bp: *mut OPJ_BYTE,
    /// C type: `OPJ_UINT32`
    pub buf: u32,
    /// C type: `OPJ_UINT32`
    pub ct: u32,
}

/// Original C function: `opj_bio_byteout` (openjpeg/src/lib/openjp2/bio.c:75).
pub unsafe fn opj_bio_byteout(bio: OpjStubField) -> OPJ_BOOL {
    let bio = bio as *mut opj_bio;
    (*bio).buf = ((*bio).buf << 8) & 0xffff;
    (*bio).ct = if (*bio).buf == 0xff00 { 7 } else { 8 };
    if ((*bio).bp as OPJ_SIZE_T) >= ((*bio).end as OPJ_SIZE_T) {
        return 0;
    }
    *(*bio).bp = ((*bio).buf >> 8) as OPJ_BYTE;
    (*bio).bp = (*bio).bp.add(1);
    1
}

/// Original C function: `opj_bio_bytein` (openjpeg/src/lib/openjp2/bio.c:86).
pub unsafe fn opj_bio_bytein(bio: OpjStubField) -> OPJ_BOOL {
    let bio = bio as *mut opj_bio;
    (*bio).buf = ((*bio).buf << 8) & 0xffff;
    (*bio).ct = if (*bio).buf == 0xff00 { 7 } else { 8 };
    if ((*bio).bp as OPJ_SIZE_T) >= ((*bio).end as OPJ_SIZE_T) {
        return 0;
    }
    (*bio).buf |= *(*bio).bp as OPJ_UINT32;
    (*bio).bp = (*bio).bp.add(1);
    1
}

/// Original C function: `opj_bio_getbit` (openjpeg/src/lib/openjp2/bio.c:97).
pub unsafe fn opj_bio_getbit(bio: OpjStubField) -> OPJ_UINT32 {
    let bio_ptr = bio as *mut opj_bio;
    if (*bio_ptr).ct == 0 {
        opj_bio_bytein(bio);
    }
    (*bio_ptr).ct -= 1;
    ((*bio_ptr).buf >> (*bio_ptr).ct) & 1
}

/// Original C function: `opj_bio_create` (openjpeg/src/lib/openjp2/bio.c:113).
pub unsafe fn opj_bio_create() -> OpjStubField {
    opj_malloc::opj_malloc(size_of::<opj_bio>())
}

/// Original C function: `opj_bio_destroy` (openjpeg/src/lib/openjp2/bio.c:119).
pub unsafe fn opj_bio_destroy(bio: OpjStubField) {
    if bio != 0 {
        opj_malloc::opj_free(bio);
    }
}

/// Original C function: `opj_bio_numbytes` (openjpeg/src/lib/openjp2/bio.c:126).
pub unsafe fn opj_bio_numbytes(bio: OpjStubField) -> isize {
    let bio = bio as *mut opj_bio;
    (*bio).bp.offset_from((*bio).start)
}

/// Original C function: `opj_bio_init_enc` (openjpeg/src/lib/openjp2/bio.c:131).
pub unsafe fn opj_bio_init_enc(bio: OpjStubField, bp: OpjStubField, len: OPJ_UINT32) {
    let bio = bio as *mut opj_bio;
    let bp = bp as *mut OPJ_BYTE;
    (*bio).start = bp;
    (*bio).end = bp.add(len as usize);
    (*bio).bp = bp;
    (*bio).buf = 0;
    (*bio).ct = 8;
}

/// Original C function: `opj_bio_init_dec` (openjpeg/src/lib/openjp2/bio.c:140).
pub unsafe fn opj_bio_init_dec(bio: OpjStubField, bp: OpjStubField, len: OPJ_UINT32) {
    let bio = bio as *mut opj_bio;
    let bp = bp as *mut OPJ_BYTE;
    (*bio).start = bp;
    (*bio).end = bp.add(len as usize);
    (*bio).bp = bp;
    (*bio).buf = 0;
    (*bio).ct = 0;
}

/// Original C function: `opj_bio_putbit` (openjpeg/src/lib/openjp2/bio.c:149).
pub unsafe fn opj_bio_putbit(bio: OpjStubField, b: OPJ_UINT32) {
    let bio_ptr = bio as *mut opj_bio;
    if (*bio_ptr).ct == 0 {
        opj_bio_byteout(bio);
    }
    (*bio_ptr).ct -= 1;
    (*bio_ptr).buf |= b << (*bio_ptr).ct;
}

/// Original C function: `opj_bio_write` (openjpeg/src/lib/openjp2/bio.c:159).
pub unsafe fn opj_bio_write(bio: OpjStubField, v: OPJ_UINT32, n: OPJ_UINT32) {
    assert!(n > 0 && n <= 32);
    let mut i = n as OPJ_INT32 - 1;
    while i >= 0 {
        opj_bio_putbit(bio, (v >> i) & 1);
        i -= 1;
    }
}

/// Original C function: `opj_bio_read` (openjpeg/src/lib/openjp2/bio.c:169).
pub unsafe fn opj_bio_read(bio: OpjStubField, n: OPJ_UINT32) -> OPJ_UINT32 {
    assert!(n > 0);
    let mut v = 0;
    let mut i = n as OPJ_INT32 - 1;
    while i >= 0 {
        v |= opj_bio_getbit(bio) << i;
        i -= 1;
    }
    v
}

/// Original C function: `opj_bio_flush` (openjpeg/src/lib/openjp2/bio.c:189).
pub unsafe fn opj_bio_flush(bio: OpjStubField) -> OPJ_BOOL {
    let bio_ptr = bio as *mut opj_bio;
    if opj_bio_byteout(bio) == 0 {
        return 0;
    }
    if (*bio_ptr).ct == 7 && opj_bio_byteout(bio) == 0 {
        return 0;
    }
    1
}

/// Original C function: `opj_bio_inalign` (openjpeg/src/lib/openjp2/bio.c:202).
pub unsafe fn opj_bio_inalign(bio: OpjStubField) -> OPJ_BOOL {
    let bio_ptr = bio as *mut opj_bio;
    if ((*bio_ptr).buf & 0xff) == 0xff && opj_bio_bytein(bio) == 0 {
        return 0;
    }
    (*bio_ptr).ct = 0;
    1
}
