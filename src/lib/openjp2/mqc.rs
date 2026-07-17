use super::*;

// Translation scaffold for OpenJPEG core module `mqc`.

const MQC_NUMCTXS: usize = 19;
const OPJ_COMMON_CBLK_DATA_EXTRA: usize = 2;
const BYPASS_CT_INIT: u32 = 0xDEADBEEF;

const T1_CTXNO_ZC: u32 = 0;
const T1_CTXNO_AGG: u32 = 17;
const T1_CTXNO_UNI: u32 = 18;

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_mqc_state {
    /// C type: `OPJ_UINT32`
    pub qeval: u32,
    /// C type: `OPJ_UINT32`
    pub mps: u32,
    /// C type: `struct opj_mqc_state *`
    pub nmps: usize,
    /// C type: `struct opj_mqc_state *`
    pub nlps: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_mqc {
    /// C type: `OPJ_UINT32`
    pub c: u32,
    /// C type: `OPJ_UINT32`
    pub a: u32,
    /// C type: `OPJ_UINT32`
    pub ct: u32,
    /// C type: `OPJ_UINT32`
    pub end_of_byte_stream_counter: u32,
    /// C type: `OPJ_BYTE *`
    pub bp: *mut OPJ_BYTE,
    /// C type: `OPJ_BYTE *`
    pub start: *mut OPJ_BYTE,
    /// C type: `OPJ_BYTE *`
    pub end: *mut OPJ_BYTE,
    /// C type: `opj_mqc_state_t *`
    pub ctxs: [usize; MQC_NUMCTXS],
    /// C type: `opj_mqc_state_t *`
    pub curctx: usize,
    /// C type: `OPJ_BYTE *`
    pub lut_ctxno_zc_orient: *const OPJ_BYTE,
    /// C type: `OPJ_BYTE[]`
    pub backup: [OPJ_BYTE; OPJ_COMMON_CBLK_DATA_EXTRA],
}

static MQC_STATES: [opj_mqc_state; 94] = [
    opj_mqc_state {
        qeval: 0x5601,
        mps: 0,
        nmps: 2,
        nlps: 3,
    },
    opj_mqc_state {
        qeval: 0x5601,
        mps: 1,
        nmps: 3,
        nlps: 2,
    },
    opj_mqc_state {
        qeval: 0x3401,
        mps: 0,
        nmps: 4,
        nlps: 12,
    },
    opj_mqc_state {
        qeval: 0x3401,
        mps: 1,
        nmps: 5,
        nlps: 13,
    },
    opj_mqc_state {
        qeval: 0x1801,
        mps: 0,
        nmps: 6,
        nlps: 18,
    },
    opj_mqc_state {
        qeval: 0x1801,
        mps: 1,
        nmps: 7,
        nlps: 19,
    },
    opj_mqc_state {
        qeval: 0x0ac1,
        mps: 0,
        nmps: 8,
        nlps: 24,
    },
    opj_mqc_state {
        qeval: 0x0ac1,
        mps: 1,
        nmps: 9,
        nlps: 25,
    },
    opj_mqc_state {
        qeval: 0x0521,
        mps: 0,
        nmps: 10,
        nlps: 58,
    },
    opj_mqc_state {
        qeval: 0x0521,
        mps: 1,
        nmps: 11,
        nlps: 59,
    },
    opj_mqc_state {
        qeval: 0x0221,
        mps: 0,
        nmps: 76,
        nlps: 66,
    },
    opj_mqc_state {
        qeval: 0x0221,
        mps: 1,
        nmps: 77,
        nlps: 67,
    },
    opj_mqc_state {
        qeval: 0x5601,
        mps: 0,
        nmps: 14,
        nlps: 13,
    },
    opj_mqc_state {
        qeval: 0x5601,
        mps: 1,
        nmps: 15,
        nlps: 12,
    },
    opj_mqc_state {
        qeval: 0x5401,
        mps: 0,
        nmps: 16,
        nlps: 28,
    },
    opj_mqc_state {
        qeval: 0x5401,
        mps: 1,
        nmps: 17,
        nlps: 29,
    },
    opj_mqc_state {
        qeval: 0x4801,
        mps: 0,
        nmps: 18,
        nlps: 28,
    },
    opj_mqc_state {
        qeval: 0x4801,
        mps: 1,
        nmps: 19,
        nlps: 29,
    },
    opj_mqc_state {
        qeval: 0x3801,
        mps: 0,
        nmps: 20,
        nlps: 28,
    },
    opj_mqc_state {
        qeval: 0x3801,
        mps: 1,
        nmps: 21,
        nlps: 29,
    },
    opj_mqc_state {
        qeval: 0x3001,
        mps: 0,
        nmps: 22,
        nlps: 34,
    },
    opj_mqc_state {
        qeval: 0x3001,
        mps: 1,
        nmps: 23,
        nlps: 35,
    },
    opj_mqc_state {
        qeval: 0x2401,
        mps: 0,
        nmps: 24,
        nlps: 36,
    },
    opj_mqc_state {
        qeval: 0x2401,
        mps: 1,
        nmps: 25,
        nlps: 37,
    },
    opj_mqc_state {
        qeval: 0x1c01,
        mps: 0,
        nmps: 26,
        nlps: 40,
    },
    opj_mqc_state {
        qeval: 0x1c01,
        mps: 1,
        nmps: 27,
        nlps: 41,
    },
    opj_mqc_state {
        qeval: 0x1601,
        mps: 0,
        nmps: 58,
        nlps: 42,
    },
    opj_mqc_state {
        qeval: 0x1601,
        mps: 1,
        nmps: 59,
        nlps: 43,
    },
    opj_mqc_state {
        qeval: 0x5601,
        mps: 0,
        nmps: 30,
        nlps: 29,
    },
    opj_mqc_state {
        qeval: 0x5601,
        mps: 1,
        nmps: 31,
        nlps: 28,
    },
    opj_mqc_state {
        qeval: 0x5401,
        mps: 0,
        nmps: 32,
        nlps: 28,
    },
    opj_mqc_state {
        qeval: 0x5401,
        mps: 1,
        nmps: 33,
        nlps: 29,
    },
    opj_mqc_state {
        qeval: 0x5101,
        mps: 0,
        nmps: 34,
        nlps: 30,
    },
    opj_mqc_state {
        qeval: 0x5101,
        mps: 1,
        nmps: 35,
        nlps: 31,
    },
    opj_mqc_state {
        qeval: 0x4801,
        mps: 0,
        nmps: 36,
        nlps: 32,
    },
    opj_mqc_state {
        qeval: 0x4801,
        mps: 1,
        nmps: 37,
        nlps: 33,
    },
    opj_mqc_state {
        qeval: 0x3801,
        mps: 0,
        nmps: 38,
        nlps: 34,
    },
    opj_mqc_state {
        qeval: 0x3801,
        mps: 1,
        nmps: 39,
        nlps: 35,
    },
    opj_mqc_state {
        qeval: 0x3401,
        mps: 0,
        nmps: 40,
        nlps: 36,
    },
    opj_mqc_state {
        qeval: 0x3401,
        mps: 1,
        nmps: 41,
        nlps: 37,
    },
    opj_mqc_state {
        qeval: 0x3001,
        mps: 0,
        nmps: 42,
        nlps: 38,
    },
    opj_mqc_state {
        qeval: 0x3001,
        mps: 1,
        nmps: 43,
        nlps: 39,
    },
    opj_mqc_state {
        qeval: 0x2801,
        mps: 0,
        nmps: 44,
        nlps: 38,
    },
    opj_mqc_state {
        qeval: 0x2801,
        mps: 1,
        nmps: 45,
        nlps: 39,
    },
    opj_mqc_state {
        qeval: 0x2401,
        mps: 0,
        nmps: 46,
        nlps: 40,
    },
    opj_mqc_state {
        qeval: 0x2401,
        mps: 1,
        nmps: 47,
        nlps: 41,
    },
    opj_mqc_state {
        qeval: 0x2201,
        mps: 0,
        nmps: 48,
        nlps: 42,
    },
    opj_mqc_state {
        qeval: 0x2201,
        mps: 1,
        nmps: 49,
        nlps: 43,
    },
    opj_mqc_state {
        qeval: 0x1c01,
        mps: 0,
        nmps: 50,
        nlps: 44,
    },
    opj_mqc_state {
        qeval: 0x1c01,
        mps: 1,
        nmps: 51,
        nlps: 45,
    },
    opj_mqc_state {
        qeval: 0x1801,
        mps: 0,
        nmps: 52,
        nlps: 46,
    },
    opj_mqc_state {
        qeval: 0x1801,
        mps: 1,
        nmps: 53,
        nlps: 47,
    },
    opj_mqc_state {
        qeval: 0x1601,
        mps: 0,
        nmps: 54,
        nlps: 48,
    },
    opj_mqc_state {
        qeval: 0x1601,
        mps: 1,
        nmps: 55,
        nlps: 49,
    },
    opj_mqc_state {
        qeval: 0x1401,
        mps: 0,
        nmps: 56,
        nlps: 50,
    },
    opj_mqc_state {
        qeval: 0x1401,
        mps: 1,
        nmps: 57,
        nlps: 51,
    },
    opj_mqc_state {
        qeval: 0x1201,
        mps: 0,
        nmps: 58,
        nlps: 52,
    },
    opj_mqc_state {
        qeval: 0x1201,
        mps: 1,
        nmps: 59,
        nlps: 53,
    },
    opj_mqc_state {
        qeval: 0x1101,
        mps: 0,
        nmps: 60,
        nlps: 54,
    },
    opj_mqc_state {
        qeval: 0x1101,
        mps: 1,
        nmps: 61,
        nlps: 55,
    },
    opj_mqc_state {
        qeval: 0x0ac1,
        mps: 0,
        nmps: 62,
        nlps: 56,
    },
    opj_mqc_state {
        qeval: 0x0ac1,
        mps: 1,
        nmps: 63,
        nlps: 57,
    },
    opj_mqc_state {
        qeval: 0x09c1,
        mps: 0,
        nmps: 64,
        nlps: 58,
    },
    opj_mqc_state {
        qeval: 0x09c1,
        mps: 1,
        nmps: 65,
        nlps: 59,
    },
    opj_mqc_state {
        qeval: 0x08a1,
        mps: 0,
        nmps: 66,
        nlps: 60,
    },
    opj_mqc_state {
        qeval: 0x08a1,
        mps: 1,
        nmps: 67,
        nlps: 61,
    },
    opj_mqc_state {
        qeval: 0x0521,
        mps: 0,
        nmps: 68,
        nlps: 62,
    },
    opj_mqc_state {
        qeval: 0x0521,
        mps: 1,
        nmps: 69,
        nlps: 63,
    },
    opj_mqc_state {
        qeval: 0x0441,
        mps: 0,
        nmps: 70,
        nlps: 64,
    },
    opj_mqc_state {
        qeval: 0x0441,
        mps: 1,
        nmps: 71,
        nlps: 65,
    },
    opj_mqc_state {
        qeval: 0x02a1,
        mps: 0,
        nmps: 72,
        nlps: 66,
    },
    opj_mqc_state {
        qeval: 0x02a1,
        mps: 1,
        nmps: 73,
        nlps: 67,
    },
    opj_mqc_state {
        qeval: 0x0221,
        mps: 0,
        nmps: 74,
        nlps: 68,
    },
    opj_mqc_state {
        qeval: 0x0221,
        mps: 1,
        nmps: 75,
        nlps: 69,
    },
    opj_mqc_state {
        qeval: 0x0141,
        mps: 0,
        nmps: 76,
        nlps: 70,
    },
    opj_mqc_state {
        qeval: 0x0141,
        mps: 1,
        nmps: 77,
        nlps: 71,
    },
    opj_mqc_state {
        qeval: 0x0111,
        mps: 0,
        nmps: 78,
        nlps: 72,
    },
    opj_mqc_state {
        qeval: 0x0111,
        mps: 1,
        nmps: 79,
        nlps: 73,
    },
    opj_mqc_state {
        qeval: 0x0085,
        mps: 0,
        nmps: 80,
        nlps: 74,
    },
    opj_mqc_state {
        qeval: 0x0085,
        mps: 1,
        nmps: 81,
        nlps: 75,
    },
    opj_mqc_state {
        qeval: 0x0049,
        mps: 0,
        nmps: 82,
        nlps: 76,
    },
    opj_mqc_state {
        qeval: 0x0049,
        mps: 1,
        nmps: 83,
        nlps: 77,
    },
    opj_mqc_state {
        qeval: 0x0025,
        mps: 0,
        nmps: 84,
        nlps: 78,
    },
    opj_mqc_state {
        qeval: 0x0025,
        mps: 1,
        nmps: 85,
        nlps: 79,
    },
    opj_mqc_state {
        qeval: 0x0015,
        mps: 0,
        nmps: 86,
        nlps: 80,
    },
    opj_mqc_state {
        qeval: 0x0015,
        mps: 1,
        nmps: 87,
        nlps: 81,
    },
    opj_mqc_state {
        qeval: 0x0009,
        mps: 0,
        nmps: 88,
        nlps: 82,
    },
    opj_mqc_state {
        qeval: 0x0009,
        mps: 1,
        nmps: 89,
        nlps: 83,
    },
    opj_mqc_state {
        qeval: 0x0005,
        mps: 0,
        nmps: 90,
        nlps: 84,
    },
    opj_mqc_state {
        qeval: 0x0005,
        mps: 1,
        nmps: 91,
        nlps: 85,
    },
    opj_mqc_state {
        qeval: 0x0001,
        mps: 0,
        nmps: 90,
        nlps: 86,
    },
    opj_mqc_state {
        qeval: 0x0001,
        mps: 1,
        nmps: 91,
        nlps: 87,
    },
    opj_mqc_state {
        qeval: 0x5601,
        mps: 0,
        nmps: 92,
        nlps: 92,
    },
    opj_mqc_state {
        qeval: 0x5601,
        mps: 1,
        nmps: 93,
        nlps: 93,
    },
];

/// Original C function: `opj_mqc_setbits` (openjpeg/src/lib/openjp2/mqc.c:164).
pub unsafe fn opj_mqc_setbits(mqc: *mut opj_mqc) {
    let tempc = (*mqc).c + (*mqc).a;
    (*mqc).c |= 0xffff;
    if (*mqc).c >= tempc {
        (*mqc).c -= 0x8000;
    }
}

/// Original C function: `opj_mqc_numbytes` (openjpeg/src/lib/openjp2/mqc.c:179).
pub unsafe fn opj_mqc_numbytes(mqc: *mut opj_mqc) -> u32 {
    (*mqc).bp.offset_from((*mqc).start) as u32
}

/// Original C function: `opj_mqc_init_enc` (openjpeg/src/lib/openjp2/mqc.c:188).
pub unsafe fn opj_mqc_init_enc(mqc: *mut opj_mqc, bp: *mut OPJ_BYTE) {
    (*mqc).curctx = 0;
    (*mqc).a = 0x8000;
    (*mqc).c = 0;
    (*mqc).bp = bp.sub(1);
    (*mqc).ct = 12;
    debug_assert!(*(*mqc).bp != 0xff);
    (*mqc).start = bp;
    (*mqc).end_of_byte_stream_counter = 0;
}

/// Original C function: `opj_mqc_flush` (openjpeg/src/lib/openjp2/mqc.c:212).
pub unsafe fn opj_mqc_flush(mqc: *mut opj_mqc) {
    opj_mqc_setbits(mqc);
    (*mqc).c <<= (*mqc).ct;
    opj_mqc_byteout(mqc);
    (*mqc).c <<= (*mqc).ct;
    opj_mqc_byteout(mqc);

    if *(*mqc).bp != 0xff {
        (*mqc).bp = (*mqc).bp.add(1);
    }
}

/// Original C function: `opj_mqc_bypass_init_enc` (openjpeg/src/lib/openjp2/mqc.c:229).
pub unsafe fn opj_mqc_bypass_init_enc(mqc: *mut opj_mqc) {
    debug_assert!((*mqc).bp >= (*mqc).start);
    (*mqc).c = 0;
    (*mqc).ct = BYPASS_CT_INIT;
    debug_assert!(*(*mqc).bp.sub(1) != 0xff);
}

/// Original C function: `opj_mqc_bypass_enc` (openjpeg/src/lib/openjp2/mqc.c:247).
pub unsafe fn opj_mqc_bypass_enc(mqc: *mut opj_mqc, d: u32) {
    if (*mqc).ct == BYPASS_CT_INIT {
        (*mqc).ct = 8;
    }
    (*mqc).ct -= 1;
    (*mqc).c += d << (*mqc).ct;
    if (*mqc).ct == 0 {
        *(*mqc).bp = (*mqc).c as OPJ_BYTE;
        (*mqc).ct = 8;
        if *(*mqc).bp == 0xff {
            (*mqc).ct = 7;
        }
        (*mqc).bp = (*mqc).bp.add(1);
        (*mqc).c = 0;
    }
}

/// Original C function: `opj_mqc_bypass_get_extra_bytes` (openjpeg/src/lib/openjp2/mqc.c:266).
pub unsafe fn opj_mqc_bypass_get_extra_bytes(mqc: *mut opj_mqc, erterm: OPJ_BOOL) -> u32 {
    if (*mqc).ct < 7 || ((*mqc).ct == 7 && (erterm != 0 || *(*mqc).bp.sub(1) != 0xff)) {
        1
    } else {
        0
    }
}

/// Original C function: `opj_mqc_bypass_flush_enc` (openjpeg/src/lib/openjp2/mqc.c:272).
pub unsafe fn opj_mqc_bypass_flush_enc(mqc: *mut opj_mqc, erterm: OPJ_BOOL) {
    if (*mqc).ct < 7 || ((*mqc).ct == 7 && (erterm != 0 || *(*mqc).bp.sub(1) != 0xff)) {
        let mut bit_value: OPJ_BYTE = 0;
        while (*mqc).ct > 0 {
            (*mqc).ct -= 1;
            (*mqc).c += (bit_value as u32) << (*mqc).ct;
            bit_value = 1 - bit_value;
        }
        *(*mqc).bp = (*mqc).c as OPJ_BYTE;
        (*mqc).bp = (*mqc).bp.add(1);
    } else if (*mqc).ct == 7 && *(*mqc).bp.sub(1) == 0xff {
        debug_assert!(erterm == 0);
        (*mqc).bp = (*mqc).bp.sub(1);
    } else if (*mqc).ct == 8
        && erterm == 0
        && *(*mqc).bp.sub(1) == 0x7f
        && *(*mqc).bp.sub(2) == 0xff
    {
        (*mqc).bp = (*mqc).bp.sub(2);
    }

    debug_assert!(*(*mqc).bp.sub(1) != 0xff);
}

/// Original C function: `opj_mqc_reset_enc` (openjpeg/src/lib/openjp2/mqc.c:310).
pub unsafe fn opj_mqc_reset_enc(mqc: *mut opj_mqc) {
    opj_mqc_resetstates(mqc);
    opj_mqc_setstate(mqc, T1_CTXNO_UNI, 0, 46);
    opj_mqc_setstate(mqc, T1_CTXNO_AGG, 0, 3);
    opj_mqc_setstate(mqc, T1_CTXNO_ZC, 0, 4);
}

/// Original C function: `opj_mqc_restart_enc` (openjpeg/src/lib/openjp2/mqc.c:319).
pub unsafe fn opj_mqc_restart_enc(mqc: *mut opj_mqc) -> u32 {
    let correction = 1;
    let mut n = 27 - 15 - (*mqc).ct as i32;
    (*mqc).c <<= (*mqc).ct;
    while n > 0 {
        opj_mqc_byteout(mqc);
        n -= (*mqc).ct as i32;
        (*mqc).c <<= (*mqc).ct;
    }
    opj_mqc_byteout(mqc);

    correction
}

/// Original C function: `opj_mqc_restart_init_enc` (openjpeg/src/lib/openjp2/mqc.c:337).
pub unsafe fn opj_mqc_restart_init_enc(mqc: *mut opj_mqc) {
    (*mqc).a = 0x8000;
    (*mqc).c = 0;
    (*mqc).ct = 12;
    (*mqc).bp = (*mqc).bp.sub(1);
    debug_assert!((*mqc).bp >= (*mqc).start.sub(1));
    debug_assert!(*(*mqc).bp != 0xff);
    if *(*mqc).bp == 0xff {
        (*mqc).ct = 13;
    }
}

/// Original C function: `opj_mqc_erterm_enc` (openjpeg/src/lib/openjp2/mqc.c:357).
pub unsafe fn opj_mqc_erterm_enc(mqc: *mut opj_mqc) {
    let mut k = 11 - (*mqc).ct as i32 + 1;

    while k > 0 {
        (*mqc).c <<= (*mqc).ct;
        (*mqc).ct = 0;
        opj_mqc_byteout(mqc);
        k -= (*mqc).ct as i32;
    }

    if *(*mqc).bp != 0xff {
        opj_mqc_byteout(mqc);
    }
}

/// Original C function: `opj_mqc_codemps` (openjpeg/src/lib/openjp2/mqc.c:377).
pub unsafe fn opj_mqc_codemps(mqc: *mut opj_mqc) {
    let curctx = (*mqc).curctx;
    let mut a = (*mqc).a;
    let mut c = (*mqc).c;
    let mut ct = (*mqc).ct;
    let state = MQC_STATES[(*mqc).ctxs[curctx]];

    a -= state.qeval;
    if (a & 0x8000) == 0 {
        if a < state.qeval {
            a = state.qeval;
        } else {
            c += state.qeval;
        }
        (*mqc).ctxs[curctx] = state.nmps;
        loop {
            a <<= 1;
            c <<= 1;
            ct -= 1;
            if ct == 0 {
                (*mqc).c = c;
                opj_mqc_byteout(mqc);
                c = (*mqc).c;
                ct = (*mqc).ct;
            }
            if (a & 0x8000) != 0 {
                break;
            }
        }
    } else {
        c += state.qeval;
    }

    (*mqc).a = a;
    (*mqc).c = c;
    (*mqc).ct = ct;
}

/// Original C function: `opj_mqc_codelps` (openjpeg/src/lib/openjp2/mqc.c:386).
pub unsafe fn opj_mqc_codelps(mqc: *mut opj_mqc) {
    let curctx = (*mqc).curctx;
    let mut a = (*mqc).a;
    let mut c = (*mqc).c;
    let mut ct = (*mqc).ct;
    let state = MQC_STATES[(*mqc).ctxs[curctx]];

    a -= state.qeval;
    if a < state.qeval {
        c += state.qeval;
    } else {
        a = state.qeval;
    }
    (*mqc).ctxs[curctx] = state.nlps;
    loop {
        a <<= 1;
        c <<= 1;
        ct -= 1;
        if ct == 0 {
            (*mqc).c = c;
            opj_mqc_byteout(mqc);
            c = (*mqc).c;
            ct = (*mqc).ct;
        }
        if (a & 0x8000) != 0 {
            break;
        }
    }

    (*mqc).a = a;
    (*mqc).c = c;
    (*mqc).ct = ct;
}

/// Original C function: `opj_mqc_encode` (openjpeg/src/lib/openjp2/mqc.c:396).
pub unsafe fn opj_mqc_encode(mqc: *mut opj_mqc, d: u32) {
    if MQC_STATES[(*mqc).ctxs[(*mqc).curctx]].mps == d {
        opj_mqc_codemps(mqc);
    } else {
        opj_mqc_codelps(mqc);
    }
}

/// Original C function: `opj_mqc_segmark_enc` (openjpeg/src/lib/openjp2/mqc.c:405).
pub unsafe fn opj_mqc_segmark_enc(mqc: *mut opj_mqc) {
    (*mqc).curctx = 18;

    for i in 1..5 {
        opj_mqc_encode(mqc, i % 2);
    }
}

/// Original C function: `opj_mqc_init_dec_common` (openjpeg/src/lib/openjp2/mqc.c:415).
pub unsafe fn opj_mqc_init_dec_common(
    mqc: *mut opj_mqc,
    bp: *mut OPJ_BYTE,
    len: u32,
    extra_writable_bytes: u32,
) {
    debug_assert!(extra_writable_bytes as usize >= OPJ_COMMON_CBLK_DATA_EXTRA);
    (*mqc).start = bp;
    (*mqc).end = bp.add(len as usize);
    (*mqc).backup[0] = *(*mqc).end;
    (*mqc).backup[1] = *(*mqc).end.add(1);
    *(*mqc).end = 0xff;
    *(*mqc).end.add(1) = 0xff;
    (*mqc).bp = bp;
}

/// Original C function: `opj_mqc_init_dec` (openjpeg/src/lib/openjp2/mqc.c:434).
pub unsafe fn opj_mqc_init_dec(
    mqc: *mut opj_mqc,
    bp: *mut OPJ_BYTE,
    len: u32,
    extra_writable_bytes: u32,
) {
    opj_mqc_init_dec_common(mqc, bp, len, extra_writable_bytes);
    (*mqc).curctx = 0;
    (*mqc).end_of_byte_stream_counter = 0;
    if len == 0 {
        (*mqc).c = 0xff << 16;
    } else {
        (*mqc).c = (*(*mqc).bp as u32) << 16;
    }

    opj_mqc_bytein(mqc);
    (*mqc).c <<= 7;
    (*mqc).ct -= 7;
    (*mqc).a = 0x8000;
}

/// Original C function: `opj_mqc_raw_init_dec` (openjpeg/src/lib/openjp2/mqc.c:458).
pub unsafe fn opj_mqc_raw_init_dec(
    mqc: *mut opj_mqc,
    bp: *mut OPJ_BYTE,
    len: u32,
    extra_writable_bytes: u32,
) {
    opj_mqc_init_dec_common(mqc, bp, len, extra_writable_bytes);
    (*mqc).c = 0;
    (*mqc).ct = 0;
}

/// Original C function: `opq_mqc_finish_dec` (openjpeg/src/lib/openjp2/mqc.c:467).
pub unsafe fn opq_mqc_finish_dec(mqc: *mut opj_mqc) {
    *(*mqc).end = (*mqc).backup[0];
    *(*mqc).end.add(1) = (*mqc).backup[1];
}

/// Original C function: `opj_mqc_resetstates` (openjpeg/src/lib/openjp2/mqc.c:473).
pub unsafe fn opj_mqc_resetstates(mqc: *mut opj_mqc) {
    let mut i = 0;
    while i < MQC_NUMCTXS {
        (*mqc).ctxs[i] = 0;
        i += 1;
    }
}

/// Original C function: `opj_mqc_setstate` (openjpeg/src/lib/openjp2/mqc.c:481).
pub unsafe fn opj_mqc_setstate(mqc: *mut opj_mqc, ctxno: u32, msb: u32, prob: i32) {
    (*mqc).ctxs[ctxno as usize] = (msb + ((prob as u32) << 1)) as usize;
}

/// Original C function: `opj_mqc_byteout` (openjpeg/src/lib/openjp2/mqc.c:487).
pub unsafe fn opj_mqc_byteout(mqc: *mut opj_mqc) {
    debug_assert!((*mqc).bp >= (*mqc).start.sub(1));
    if *(*mqc).bp == 0xff {
        (*mqc).bp = (*mqc).bp.add(1);
        *(*mqc).bp = ((*mqc).c >> 20) as OPJ_BYTE;
        (*mqc).c &= 0xfffff;
        (*mqc).ct = 7;
    } else if ((*mqc).c & 0x8000000) == 0 {
        (*mqc).bp = (*mqc).bp.add(1);
        *(*mqc).bp = ((*mqc).c >> 19) as OPJ_BYTE;
        (*mqc).c &= 0x7ffff;
        (*mqc).ct = 8;
    } else {
        *(*mqc).bp = (*(*mqc).bp).wrapping_add(1);
        if *(*mqc).bp == 0xff {
            (*mqc).c &= 0x7ffffff;
            (*mqc).bp = (*mqc).bp.add(1);
            *(*mqc).bp = ((*mqc).c >> 20) as OPJ_BYTE;
            (*mqc).c &= 0xfffff;
            (*mqc).ct = 7;
        } else {
            (*mqc).bp = (*mqc).bp.add(1);
            *(*mqc).bp = ((*mqc).c >> 19) as OPJ_BYTE;
            (*mqc).c &= 0x7ffff;
            (*mqc).ct = 8;
        }
    }
}

/// Original C function: `opj_mqc_raw_decode` (openjpeg/src/lib/openjp2/mqc_inl.h:74).
pub unsafe fn opj_mqc_raw_decode(mqc: *mut opj_mqc) -> u32 {
    let d;
    if (*mqc).ct == 0 {
        if (*mqc).c == 0xff {
            if *(*mqc).bp > 0x8f {
                (*mqc).c = 0xff;
                (*mqc).ct = 8;
            } else {
                (*mqc).c = *(*mqc).bp as u32;
                (*mqc).bp = (*mqc).bp.add(1);
                (*mqc).ct = 7;
            }
        } else {
            (*mqc).c = *(*mqc).bp as u32;
            (*mqc).bp = (*mqc).bp.add(1);
            (*mqc).ct = 8;
        }
    }
    (*mqc).ct -= 1;
    d = ((*mqc).c >> (*mqc).ct) & 0x01;

    d
}

/// Original C function: `opj_mqc_bytein` (openjpeg/src/lib/openjp2/mqc_inl.h:175).
pub unsafe fn opj_mqc_bytein(mqc: *mut opj_mqc) {
    let l_c = *(*mqc).bp.add(1) as u32;
    if *(*mqc).bp == 0xff {
        if l_c > 0x8f {
            (*mqc).c += 0xff00;
            (*mqc).ct = 8;
            (*mqc).end_of_byte_stream_counter += 1;
        } else {
            (*mqc).bp = (*mqc).bp.add(1);
            (*mqc).c += l_c << 9;
            (*mqc).ct = 7;
        }
    } else {
        (*mqc).bp = (*mqc).bp.add(1);
        (*mqc).c += l_c << 8;
        (*mqc).ct = 8;
    }
}

/// Original C macro: `opj_mqc_decode` (openjpeg/src/lib/openjp2/mqc_inl.h:193).
pub unsafe fn opj_mqc_decode(mqc: *mut opj_mqc) -> u32 {
    let curctx = (*mqc).curctx;
    let mut a = (*mqc).a;
    let mut c = (*mqc).c;
    let mut ct = (*mqc).ct;
    let state = MQC_STATES[(*mqc).ctxs[curctx]];
    let d;

    a -= state.qeval;
    if (c >> 16) < state.qeval {
        if a < state.qeval {
            a = state.qeval;
            d = state.mps;
            (*mqc).ctxs[curctx] = state.nmps;
        } else {
            a = state.qeval;
            d = 1 - state.mps;
            (*mqc).ctxs[curctx] = state.nlps;
        }
        loop {
            if ct == 0 {
                (*mqc).c = c;
                (*mqc).ct = ct;
                opj_mqc_bytein(mqc);
                c = (*mqc).c;
                ct = (*mqc).ct;
            }
            a <<= 1;
            c <<= 1;
            ct -= 1;
            if a >= 0x8000 {
                break;
            }
        }
    } else {
        c -= state.qeval << 16;
        if (a & 0x8000) == 0 {
            if a < state.qeval {
                d = 1 - state.mps;
                (*mqc).ctxs[curctx] = state.nlps;
            } else {
                d = state.mps;
                (*mqc).ctxs[curctx] = state.nmps;
            }
            loop {
                if ct == 0 {
                    (*mqc).c = c;
                    (*mqc).ct = ct;
                    opj_mqc_bytein(mqc);
                    c = (*mqc).c;
                    ct = (*mqc).ct;
                }
                a <<= 1;
                c <<= 1;
                ct -= 1;
                if a >= 0x8000 {
                    break;
                }
            }
        } else {
            d = state.mps;
        }
    }

    (*mqc).a = a;
    (*mqc).c = c;
    (*mqc).ct = ct;

    d
}
