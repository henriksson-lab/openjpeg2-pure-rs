//! MQ arithmetic coder/decoder for tier-1 entropy coding.
//!
//! Translated from the OpenJPEG core module `mqc`.

// Translation scaffold for OpenJPEG core module `mqc`.

const MQC_NUMCTXS: usize = 19;
const OPJ_COMMON_CBLK_DATA_EXTRA: usize = 2;
const BYPASS_CT_INIT: u32 = 0xDEADBEEF;

const T1_CTXNO_ZC: u32 = 0;
const T1_CTXNO_AGG: u32 = 17;
const T1_CTXNO_UNI: u32 = 18;

/// One MQ arithmetic coder probability-state table entry.
#[derive(Clone, Copy, Debug, Default)]
pub struct MqcState {
    /// C type: `u32`
    pub qeval: u32,
    /// C type: `u32`
    pub mps: u32,
    /// C type: `struct opj_mqc_state *`
    pub nmps: usize,
    /// C type: `struct opj_mqc_state *`
    pub nlps: usize,
}

/// MQ arithmetic coder state for tier-1 code-block coding.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mqc {
    /// C type: `u32`
    pub c: u32,
    /// C type: `u32`
    pub a: u32,
    /// C type: `u32`
    pub ct: u32,
    /// C type: `u32`
    pub end_of_byte_stream_counter: u32,
    /// C type: `u8 *`
    pub bp: *mut u8,
    /// C type: `u8 *`
    pub start: *mut u8,
    /// C type: `opj_mqc_state_t *`
    pub ctxs: [usize; MQC_NUMCTXS],
    /// C type: `opj_mqc_state_t *`
    pub curctx: usize,
    pub lut_ctxno_zc_orient: u32,
    /// C type: `u8[]`
    pub backup: [u8; OPJ_COMMON_CBLK_DATA_EXTRA],
}

static MQC_STATES: [MqcState; 94] = [
    MqcState {
        qeval: 0x5601,
        mps: 0,
        nmps: 2,
        nlps: 3,
    },
    MqcState {
        qeval: 0x5601,
        mps: 1,
        nmps: 3,
        nlps: 2,
    },
    MqcState {
        qeval: 0x3401,
        mps: 0,
        nmps: 4,
        nlps: 12,
    },
    MqcState {
        qeval: 0x3401,
        mps: 1,
        nmps: 5,
        nlps: 13,
    },
    MqcState {
        qeval: 0x1801,
        mps: 0,
        nmps: 6,
        nlps: 18,
    },
    MqcState {
        qeval: 0x1801,
        mps: 1,
        nmps: 7,
        nlps: 19,
    },
    MqcState {
        qeval: 0x0ac1,
        mps: 0,
        nmps: 8,
        nlps: 24,
    },
    MqcState {
        qeval: 0x0ac1,
        mps: 1,
        nmps: 9,
        nlps: 25,
    },
    MqcState {
        qeval: 0x0521,
        mps: 0,
        nmps: 10,
        nlps: 58,
    },
    MqcState {
        qeval: 0x0521,
        mps: 1,
        nmps: 11,
        nlps: 59,
    },
    MqcState {
        qeval: 0x0221,
        mps: 0,
        nmps: 76,
        nlps: 66,
    },
    MqcState {
        qeval: 0x0221,
        mps: 1,
        nmps: 77,
        nlps: 67,
    },
    MqcState {
        qeval: 0x5601,
        mps: 0,
        nmps: 14,
        nlps: 13,
    },
    MqcState {
        qeval: 0x5601,
        mps: 1,
        nmps: 15,
        nlps: 12,
    },
    MqcState {
        qeval: 0x5401,
        mps: 0,
        nmps: 16,
        nlps: 28,
    },
    MqcState {
        qeval: 0x5401,
        mps: 1,
        nmps: 17,
        nlps: 29,
    },
    MqcState {
        qeval: 0x4801,
        mps: 0,
        nmps: 18,
        nlps: 28,
    },
    MqcState {
        qeval: 0x4801,
        mps: 1,
        nmps: 19,
        nlps: 29,
    },
    MqcState {
        qeval: 0x3801,
        mps: 0,
        nmps: 20,
        nlps: 28,
    },
    MqcState {
        qeval: 0x3801,
        mps: 1,
        nmps: 21,
        nlps: 29,
    },
    MqcState {
        qeval: 0x3001,
        mps: 0,
        nmps: 22,
        nlps: 34,
    },
    MqcState {
        qeval: 0x3001,
        mps: 1,
        nmps: 23,
        nlps: 35,
    },
    MqcState {
        qeval: 0x2401,
        mps: 0,
        nmps: 24,
        nlps: 36,
    },
    MqcState {
        qeval: 0x2401,
        mps: 1,
        nmps: 25,
        nlps: 37,
    },
    MqcState {
        qeval: 0x1c01,
        mps: 0,
        nmps: 26,
        nlps: 40,
    },
    MqcState {
        qeval: 0x1c01,
        mps: 1,
        nmps: 27,
        nlps: 41,
    },
    MqcState {
        qeval: 0x1601,
        mps: 0,
        nmps: 58,
        nlps: 42,
    },
    MqcState {
        qeval: 0x1601,
        mps: 1,
        nmps: 59,
        nlps: 43,
    },
    MqcState {
        qeval: 0x5601,
        mps: 0,
        nmps: 30,
        nlps: 29,
    },
    MqcState {
        qeval: 0x5601,
        mps: 1,
        nmps: 31,
        nlps: 28,
    },
    MqcState {
        qeval: 0x5401,
        mps: 0,
        nmps: 32,
        nlps: 28,
    },
    MqcState {
        qeval: 0x5401,
        mps: 1,
        nmps: 33,
        nlps: 29,
    },
    MqcState {
        qeval: 0x5101,
        mps: 0,
        nmps: 34,
        nlps: 30,
    },
    MqcState {
        qeval: 0x5101,
        mps: 1,
        nmps: 35,
        nlps: 31,
    },
    MqcState {
        qeval: 0x4801,
        mps: 0,
        nmps: 36,
        nlps: 32,
    },
    MqcState {
        qeval: 0x4801,
        mps: 1,
        nmps: 37,
        nlps: 33,
    },
    MqcState {
        qeval: 0x3801,
        mps: 0,
        nmps: 38,
        nlps: 34,
    },
    MqcState {
        qeval: 0x3801,
        mps: 1,
        nmps: 39,
        nlps: 35,
    },
    MqcState {
        qeval: 0x3401,
        mps: 0,
        nmps: 40,
        nlps: 36,
    },
    MqcState {
        qeval: 0x3401,
        mps: 1,
        nmps: 41,
        nlps: 37,
    },
    MqcState {
        qeval: 0x3001,
        mps: 0,
        nmps: 42,
        nlps: 38,
    },
    MqcState {
        qeval: 0x3001,
        mps: 1,
        nmps: 43,
        nlps: 39,
    },
    MqcState {
        qeval: 0x2801,
        mps: 0,
        nmps: 44,
        nlps: 38,
    },
    MqcState {
        qeval: 0x2801,
        mps: 1,
        nmps: 45,
        nlps: 39,
    },
    MqcState {
        qeval: 0x2401,
        mps: 0,
        nmps: 46,
        nlps: 40,
    },
    MqcState {
        qeval: 0x2401,
        mps: 1,
        nmps: 47,
        nlps: 41,
    },
    MqcState {
        qeval: 0x2201,
        mps: 0,
        nmps: 48,
        nlps: 42,
    },
    MqcState {
        qeval: 0x2201,
        mps: 1,
        nmps: 49,
        nlps: 43,
    },
    MqcState {
        qeval: 0x1c01,
        mps: 0,
        nmps: 50,
        nlps: 44,
    },
    MqcState {
        qeval: 0x1c01,
        mps: 1,
        nmps: 51,
        nlps: 45,
    },
    MqcState {
        qeval: 0x1801,
        mps: 0,
        nmps: 52,
        nlps: 46,
    },
    MqcState {
        qeval: 0x1801,
        mps: 1,
        nmps: 53,
        nlps: 47,
    },
    MqcState {
        qeval: 0x1601,
        mps: 0,
        nmps: 54,
        nlps: 48,
    },
    MqcState {
        qeval: 0x1601,
        mps: 1,
        nmps: 55,
        nlps: 49,
    },
    MqcState {
        qeval: 0x1401,
        mps: 0,
        nmps: 56,
        nlps: 50,
    },
    MqcState {
        qeval: 0x1401,
        mps: 1,
        nmps: 57,
        nlps: 51,
    },
    MqcState {
        qeval: 0x1201,
        mps: 0,
        nmps: 58,
        nlps: 52,
    },
    MqcState {
        qeval: 0x1201,
        mps: 1,
        nmps: 59,
        nlps: 53,
    },
    MqcState {
        qeval: 0x1101,
        mps: 0,
        nmps: 60,
        nlps: 54,
    },
    MqcState {
        qeval: 0x1101,
        mps: 1,
        nmps: 61,
        nlps: 55,
    },
    MqcState {
        qeval: 0x0ac1,
        mps: 0,
        nmps: 62,
        nlps: 56,
    },
    MqcState {
        qeval: 0x0ac1,
        mps: 1,
        nmps: 63,
        nlps: 57,
    },
    MqcState {
        qeval: 0x09c1,
        mps: 0,
        nmps: 64,
        nlps: 58,
    },
    MqcState {
        qeval: 0x09c1,
        mps: 1,
        nmps: 65,
        nlps: 59,
    },
    MqcState {
        qeval: 0x08a1,
        mps: 0,
        nmps: 66,
        nlps: 60,
    },
    MqcState {
        qeval: 0x08a1,
        mps: 1,
        nmps: 67,
        nlps: 61,
    },
    MqcState {
        qeval: 0x0521,
        mps: 0,
        nmps: 68,
        nlps: 62,
    },
    MqcState {
        qeval: 0x0521,
        mps: 1,
        nmps: 69,
        nlps: 63,
    },
    MqcState {
        qeval: 0x0441,
        mps: 0,
        nmps: 70,
        nlps: 64,
    },
    MqcState {
        qeval: 0x0441,
        mps: 1,
        nmps: 71,
        nlps: 65,
    },
    MqcState {
        qeval: 0x02a1,
        mps: 0,
        nmps: 72,
        nlps: 66,
    },
    MqcState {
        qeval: 0x02a1,
        mps: 1,
        nmps: 73,
        nlps: 67,
    },
    MqcState {
        qeval: 0x0221,
        mps: 0,
        nmps: 74,
        nlps: 68,
    },
    MqcState {
        qeval: 0x0221,
        mps: 1,
        nmps: 75,
        nlps: 69,
    },
    MqcState {
        qeval: 0x0141,
        mps: 0,
        nmps: 76,
        nlps: 70,
    },
    MqcState {
        qeval: 0x0141,
        mps: 1,
        nmps: 77,
        nlps: 71,
    },
    MqcState {
        qeval: 0x0111,
        mps: 0,
        nmps: 78,
        nlps: 72,
    },
    MqcState {
        qeval: 0x0111,
        mps: 1,
        nmps: 79,
        nlps: 73,
    },
    MqcState {
        qeval: 0x0085,
        mps: 0,
        nmps: 80,
        nlps: 74,
    },
    MqcState {
        qeval: 0x0085,
        mps: 1,
        nmps: 81,
        nlps: 75,
    },
    MqcState {
        qeval: 0x0049,
        mps: 0,
        nmps: 82,
        nlps: 76,
    },
    MqcState {
        qeval: 0x0049,
        mps: 1,
        nmps: 83,
        nlps: 77,
    },
    MqcState {
        qeval: 0x0025,
        mps: 0,
        nmps: 84,
        nlps: 78,
    },
    MqcState {
        qeval: 0x0025,
        mps: 1,
        nmps: 85,
        nlps: 79,
    },
    MqcState {
        qeval: 0x0015,
        mps: 0,
        nmps: 86,
        nlps: 80,
    },
    MqcState {
        qeval: 0x0015,
        mps: 1,
        nmps: 87,
        nlps: 81,
    },
    MqcState {
        qeval: 0x0009,
        mps: 0,
        nmps: 88,
        nlps: 82,
    },
    MqcState {
        qeval: 0x0009,
        mps: 1,
        nmps: 89,
        nlps: 83,
    },
    MqcState {
        qeval: 0x0005,
        mps: 0,
        nmps: 90,
        nlps: 84,
    },
    MqcState {
        qeval: 0x0005,
        mps: 1,
        nmps: 91,
        nlps: 85,
    },
    MqcState {
        qeval: 0x0001,
        mps: 0,
        nmps: 90,
        nlps: 86,
    },
    MqcState {
        qeval: 0x0001,
        mps: 1,
        nmps: 91,
        nlps: 87,
    },
    MqcState {
        qeval: 0x5601,
        mps: 0,
        nmps: 92,
        nlps: 92,
    },
    MqcState {
        qeval: 0x5601,
        mps: 1,
        nmps: 93,
        nlps: 93,
    },
];

/// Original C function: `opj_mqc_setbits` (openjpeg/src/lib/openjp2/mqc.c:164).
pub fn opj_mqc_setbits(mqc: &mut Mqc) {
    let tempc = mqc.c + mqc.a;
    mqc.c |= 0xffff;
    if mqc.c >= tempc {
        mqc.c -= 0x8000;
    }
}

/// Original C function: `opj_mqc_numbytes` (openjpeg/src/lib/openjp2/mqc.c:179).
pub fn opj_mqc_numbytes(mqc: &Mqc) -> u32 {
    (mqc.bp as usize).wrapping_sub(mqc.start as usize) as u32
}

/// Original C function: `opj_mqc_init_enc` (openjpeg/src/lib/openjp2/mqc.c:188).
pub fn opj_mqc_init_enc(mqc: &mut Mqc, buffer: &mut [u8], start_offset: usize) {
    assert!(start_offset > 0);
    assert!(start_offset < buffer.len());
    let bp = buffer.as_mut_ptr().wrapping_add(start_offset);
    mqc.curctx = 0;
    mqc.a = 0x8000;
    mqc.c = 0;
    mqc.bp = bp.wrapping_sub(1);
    mqc.ct = 12;
    debug_assert!(buffer[start_offset - 1] != 0xff);
    mqc.start = bp;
    mqc.end_of_byte_stream_counter = 0;
}

/// Original C function: `opj_mqc_flush` (openjpeg/src/lib/openjp2/mqc.c:212).
///
/// # Safety
///
/// `mqc` must have been initialized with a live writable MQC byte buffer whose
/// cursor fields remain inside the allocation for all bytes emitted here.
pub unsafe fn opj_mqc_flush(mqc: &mut Mqc) {
    unsafe {
        opj_mqc_setbits(mqc);
        mqc.c <<= mqc.ct;
        opj_mqc_byteout(mqc);
        mqc.c <<= mqc.ct;
        opj_mqc_byteout(mqc);

        if *mqc.bp != 0xff {
            mqc.bp = mqc.bp.add(1);
        }
    }
}

/// Original C function: `opj_mqc_bypass_init_enc` (openjpeg/src/lib/openjp2/mqc.c:229).
///
/// # Safety
///
/// `mqc` must have been initialized for encoding and its cursor must still have
/// the one-byte pre-start sentinel required by the translated MQC code.
pub unsafe fn opj_mqc_bypass_init_enc(mqc: &mut Mqc) {
    unsafe {
        debug_assert!(mqc.bp >= mqc.start);
        mqc.c = 0;
        mqc.ct = BYPASS_CT_INIT;
        debug_assert!(*mqc.bp.sub(1) != 0xff);
    }
}

/// Original C function: `opj_mqc_bypass_enc` (openjpeg/src/lib/openjp2/mqc.c:247).
///
/// # Safety
///
/// `mqc` must reference a live writable MQC byte buffer large enough for the
/// emitted bypass byte and any cursor advance.
pub unsafe fn opj_mqc_bypass_enc(mqc: &mut Mqc, d: u32) {
    unsafe {
        if mqc.ct == BYPASS_CT_INIT {
            mqc.ct = 8;
        }
        mqc.ct -= 1;
        mqc.c += d << mqc.ct;
        if mqc.ct == 0 {
            *mqc.bp = mqc.c as u8;
            mqc.ct = 8;
            if *mqc.bp == 0xff {
                mqc.ct = 7;
            }
            mqc.bp = mqc.bp.add(1);
            mqc.c = 0;
        }
    }
}

/// Original C function: `opj_mqc_bypass_get_extra_bytes` (openjpeg/src/lib/openjp2/mqc.c:266).
///
/// # Safety
///
/// `mqc.bp` must point into a live MQC buffer with the previous byte readable.
pub unsafe fn opj_mqc_bypass_get_extra_bytes(mqc: &Mqc, erterm: bool) -> u32 {
    unsafe {
        let needs_extra_byte = mqc.ct < 7 || (mqc.ct == 7 && (erterm || *mqc.bp.sub(1) != 0xff));
        u32::from(needs_extra_byte)
    }
}

/// Original C function: `opj_mqc_bypass_flush_enc` (openjpeg/src/lib/openjp2/mqc.c:272).
///
/// # Safety
///
/// `mqc` must reference a live writable MQC byte buffer with the translated
/// previous-byte sentinel readable and enough capacity for final bypass bytes.
pub unsafe fn opj_mqc_bypass_flush_enc(mqc: &mut Mqc, erterm: bool) {
    unsafe {
        let needs_extra_byte = mqc.ct < 7 || (mqc.ct == 7 && (erterm || *mqc.bp.sub(1) != 0xff));
        if needs_extra_byte {
            let mut bit_value = false;
            while mqc.ct > 0 {
                mqc.ct -= 1;
                mqc.c += u32::from(bit_value) << mqc.ct;
                bit_value = !bit_value;
            }
            *mqc.bp = mqc.c as u8;
            mqc.bp = mqc.bp.add(1);
        } else if mqc.ct == 7 && *mqc.bp.sub(1) == 0xff {
            debug_assert!(!erterm);
            mqc.bp = mqc.bp.sub(1);
        } else if mqc.ct == 8 && !erterm && *mqc.bp.sub(1) == 0x7f && *mqc.bp.sub(2) == 0xff {
            mqc.bp = mqc.bp.sub(2);
        }

        debug_assert!(*mqc.bp.sub(1) != 0xff);
    }
}

/// Original C function: `opj_mqc_reset_enc` (openjpeg/src/lib/openjp2/mqc.c:310).
pub fn opj_mqc_reset_enc(mqc: &mut Mqc) {
    opj_mqc_resetstates(mqc);
    opj_mqc_setstate(mqc, T1_CTXNO_UNI, 0, 46);
    opj_mqc_setstate(mqc, T1_CTXNO_AGG, 0, 3);
    opj_mqc_setstate(mqc, T1_CTXNO_ZC, 0, 4);
}

/// Original C function: `opj_mqc_restart_enc` (openjpeg/src/lib/openjp2/mqc.c:319).
///
/// # Safety
///
/// `mqc` must reference a live writable MQC byte buffer large enough for the
/// restart bytes emitted through `opj_mqc_byteout`.
pub unsafe fn opj_mqc_restart_enc(mqc: &mut Mqc) -> u32 {
    unsafe {
        let mut n = 27 - 15 - mqc.ct as i32;
        mqc.c <<= mqc.ct;
        while n > 0 {
            opj_mqc_byteout(mqc);
            n -= mqc.ct as i32;
            mqc.c <<= mqc.ct;
        }
        opj_mqc_byteout(mqc);

        1
    }
}

/// Original C function: `opj_mqc_restart_init_enc` (openjpeg/src/lib/openjp2/mqc.c:337).
///
/// # Safety
///
/// `mqc` must have been initialized for encoding and its cursor must have the
/// one-byte pre-start sentinel readable.
pub unsafe fn opj_mqc_restart_init_enc(mqc: &mut Mqc) {
    unsafe {
        mqc.a = 0x8000;
        mqc.c = 0;
        mqc.ct = 12;
        mqc.bp = mqc.bp.sub(1);
        debug_assert!(mqc.bp >= mqc.start.sub(1));
        debug_assert!(*mqc.bp != 0xff);
        if *mqc.bp == 0xff {
            mqc.ct = 13;
        }
    }
}

/// Original C function: `opj_mqc_erterm_enc` (openjpeg/src/lib/openjp2/mqc.c:357).
///
/// # Safety
///
/// `mqc` must reference a live writable MQC byte buffer large enough for all
/// termination bytes emitted through `opj_mqc_byteout`.
pub unsafe fn opj_mqc_erterm_enc(mqc: &mut Mqc) {
    unsafe {
        let mut k = 11 - mqc.ct as i32 + 1;

        while k > 0 {
            mqc.c <<= mqc.ct;
            mqc.ct = 0;
            opj_mqc_byteout(mqc);
            k -= mqc.ct as i32;
        }

        if *mqc.bp != 0xff {
            opj_mqc_byteout(mqc);
        }
    }
}

/// Original C function: `opj_mqc_codemps` (openjpeg/src/lib/openjp2/mqc.c:377).
///
/// # Safety
///
/// `mqc` must reference a live writable MQC byte buffer when renormalization
/// emits bytes through `opj_mqc_byteout`.
pub unsafe fn opj_mqc_codemps(mqc: &mut Mqc) {
    unsafe {
        let curctx = mqc.curctx;
        let mut a = mqc.a;
        let mut c = mqc.c;
        let mut ct = mqc.ct;
        let state = MQC_STATES[mqc.ctxs[curctx]];

        a -= state.qeval;
        if (a & 0x8000) == 0 {
            if a < state.qeval {
                a = state.qeval;
            } else {
                c += state.qeval;
            }
            mqc.ctxs[curctx] = state.nmps;
            loop {
                a <<= 1;
                c <<= 1;
                ct -= 1;
                if ct == 0 {
                    mqc.c = c;
                    opj_mqc_byteout(mqc);
                    c = mqc.c;
                    ct = mqc.ct;
                }
                if (a & 0x8000) != 0 {
                    break;
                }
            }
        } else {
            c += state.qeval;
        }

        mqc.a = a;
        mqc.c = c;
        mqc.ct = ct;
    }
}

/// Original C function: `opj_mqc_codelps` (openjpeg/src/lib/openjp2/mqc.c:386).
///
/// # Safety
///
/// `mqc` must reference a live writable MQC byte buffer when renormalization
/// emits bytes through `opj_mqc_byteout`.
pub unsafe fn opj_mqc_codelps(mqc: &mut Mqc) {
    unsafe {
        let curctx = mqc.curctx;
        let mut a = mqc.a;
        let mut c = mqc.c;
        let mut ct = mqc.ct;
        let state = MQC_STATES[mqc.ctxs[curctx]];

        a -= state.qeval;
        if a < state.qeval {
            c += state.qeval;
        } else {
            a = state.qeval;
        }
        mqc.ctxs[curctx] = state.nlps;
        loop {
            a <<= 1;
            c <<= 1;
            ct -= 1;
            if ct == 0 {
                mqc.c = c;
                opj_mqc_byteout(mqc);
                c = mqc.c;
                ct = mqc.ct;
            }
            if (a & 0x8000) != 0 {
                break;
            }
        }

        mqc.a = a;
        mqc.c = c;
        mqc.ct = ct;
    }
}

/// Original C function: `opj_mqc_encode` (openjpeg/src/lib/openjp2/mqc.c:396).
///
/// # Safety
///
/// `mqc` must be initialized for encoding with a live writable MQC byte buffer.
pub unsafe fn opj_mqc_encode(mqc: &mut Mqc, d: u32) {
    unsafe {
        if MQC_STATES[mqc.ctxs[mqc.curctx]].mps == d {
            opj_mqc_codemps(mqc);
        } else {
            opj_mqc_codelps(mqc);
        }
    }
}

/// Original C function: `opj_mqc_segmark_enc` (openjpeg/src/lib/openjp2/mqc.c:405).
///
/// # Safety
///
/// `mqc` must be initialized for encoding with a live writable MQC byte buffer.
pub unsafe fn opj_mqc_segmark_enc(mqc: &mut Mqc) {
    unsafe {
        mqc.curctx = T1_CTXNO_UNI as usize;

        for i in 1..5 {
            opj_mqc_encode(mqc, i % 2);
        }
    }
}

/// Original C function: `opj_mqc_init_dec_common` (openjpeg/src/lib/openjp2/mqc.c:415).
pub fn opj_mqc_init_dec_common(mqc: &mut Mqc, buffer: &mut [u8], len: u32) {
    let len = len as usize;
    assert!(buffer.len() >= len + OPJ_COMMON_CBLK_DATA_EXTRA);
    let bp = buffer.as_mut_ptr();
    mqc.start = bp;
    let tail = &mut buffer[len..len + OPJ_COMMON_CBLK_DATA_EXTRA];
    mqc.backup.copy_from_slice(tail);
    tail.fill(0xff);
    mqc.bp = bp;
}

/// Original C function: `opj_mqc_init_dec` (openjpeg/src/lib/openjp2/mqc.c:434).
pub fn opj_mqc_init_dec(mqc: &mut Mqc, buffer: &mut [u8], len: u32) {
    opj_mqc_init_dec_common(mqc, buffer, len);
    mqc.curctx = 0;
    mqc.end_of_byte_stream_counter = 0;
    let first_byte = if len == 0 { 0xff } else { buffer[0] };
    mqc.c = (first_byte as u32) << 16;

    unsafe {
        opj_mqc_bytein(mqc);
    }
    mqc.c <<= 7;
    mqc.ct -= 7;
    mqc.a = 0x8000;
}

/// Original C function: `opj_mqc_raw_init_dec` (openjpeg/src/lib/openjp2/mqc.c:458).
pub fn opj_mqc_raw_init_dec(mqc: &mut Mqc, buffer: &mut [u8], len: u32) {
    opj_mqc_init_dec_common(mqc, buffer, len);
    mqc.c = 0;
    mqc.ct = 0;
}

/// Original C function: `opq_mqc_finish_dec` (openjpeg/src/lib/openjp2/mqc.c:467).
pub fn opq_mqc_finish_dec(mqc: &mut Mqc, buffer: &mut [u8], len: u32) {
    let len = len as usize;
    assert!(buffer.len() >= len + OPJ_COMMON_CBLK_DATA_EXTRA);
    buffer[len..len + OPJ_COMMON_CBLK_DATA_EXTRA].copy_from_slice(&mqc.backup);
}

/// Original C function: `opj_mqc_resetstates` (openjpeg/src/lib/openjp2/mqc.c:473).
pub fn opj_mqc_resetstates(mqc: &mut Mqc) {
    mqc.ctxs.fill(0);
}

/// Original C function: `opj_mqc_setstate` (openjpeg/src/lib/openjp2/mqc.c:481).
pub fn opj_mqc_setstate(mqc: &mut Mqc, ctxno: u32, msb: u32, prob: i32) {
    let state = msb + ((prob as u32) << 1);
    mqc.ctxs[ctxno as usize] = state as usize;
}

/// Original C function: `opj_mqc_byteout` (openjpeg/src/lib/openjp2/mqc.c:487).
///
/// # Safety
///
/// `mqc` must reference a live writable MQC byte buffer with any translated
/// sentinel byte readable and enough room for cursor advancement.
pub unsafe fn opj_mqc_byteout(mqc: &mut Mqc) {
    unsafe {
        debug_assert!(mqc.bp >= mqc.start.sub(1));
        if *mqc.bp == 0xff {
            mqc.bp = mqc.bp.add(1);
            *mqc.bp = (mqc.c >> 20) as u8;
            mqc.c &= 0xfffff;
            mqc.ct = 7;
        } else if (mqc.c & 0x8000000) == 0 {
            mqc.bp = mqc.bp.add(1);
            *mqc.bp = (mqc.c >> 19) as u8;
            mqc.c &= 0x7ffff;
            mqc.ct = 8;
        } else {
            *mqc.bp = (*mqc.bp).wrapping_add(1);
            if *mqc.bp == 0xff {
                mqc.c &= 0x7ffffff;
                mqc.bp = mqc.bp.add(1);
                *mqc.bp = (mqc.c >> 20) as u8;
                mqc.c &= 0xfffff;
                mqc.ct = 7;
            } else {
                mqc.bp = mqc.bp.add(1);
                *mqc.bp = (mqc.c >> 19) as u8;
                mqc.c &= 0x7ffff;
                mqc.ct = 8;
            }
        }
    }
}

/// Original C function: `opj_mqc_raw_decode` (openjpeg/src/lib/openjp2/mqc_inl.h:74).
///
/// # Safety
///
/// `mqc` must be initialized for raw decoding and its byte cursor must remain
/// inside the readable decode buffer plus the temporary 0xff tail bytes.
pub unsafe fn opj_mqc_raw_decode(mqc: &mut Mqc) -> u32 {
    unsafe {
        if mqc.ct == 0 {
            if mqc.c == 0xff {
                if *mqc.bp > 0x8f {
                    mqc.c = 0xff;
                    mqc.ct = 8;
                } else {
                    mqc.c = *mqc.bp as u32;
                    mqc.bp = mqc.bp.add(1);
                    mqc.ct = 7;
                }
            } else {
                mqc.c = *mqc.bp as u32;
                mqc.bp = mqc.bp.add(1);
                mqc.ct = 8;
            }
        }
        mqc.ct -= 1;
        (mqc.c >> mqc.ct) & 0x01
    }
}

/// Original C function: `opj_mqc_bytein` (openjpeg/src/lib/openjp2/mqc_inl.h:175).
///
/// # Safety
///
/// `mqc` must be initialized for decoding and `bp + 1` must be readable, either
/// in the original input or in the temporary 0xff tail bytes.
pub unsafe fn opj_mqc_bytein(mqc: &mut Mqc) {
    unsafe {
        let l_c = *mqc.bp.add(1) as u32;
        if *mqc.bp == 0xff {
            if l_c > 0x8f {
                mqc.c += 0xff00;
                mqc.ct = 8;
                mqc.end_of_byte_stream_counter += 1;
            } else {
                mqc.bp = mqc.bp.add(1);
                mqc.c += l_c << 9;
                mqc.ct = 7;
            }
        } else {
            mqc.bp = mqc.bp.add(1);
            mqc.c += l_c << 8;
            mqc.ct = 8;
        }
    }
}

/// Original C macro: `opj_mqc_decode` (openjpeg/src/lib/openjp2/mqc_inl.h:193).
///
/// # Safety
///
/// `mqc` must be initialized for MQ decoding and its byte cursor must remain
/// inside the readable decode buffer plus the temporary 0xff tail bytes.
pub unsafe fn opj_mqc_decode(mqc: &mut Mqc) -> u32 {
    unsafe {
        let curctx = mqc.curctx;
        let mut a = mqc.a;
        let mut c = mqc.c;
        let mut ct = mqc.ct;
        let state = MQC_STATES[mqc.ctxs[curctx]];

        a -= state.qeval;
        let d = if (c >> 16) < state.qeval {
            let d = if a < state.qeval {
                a = state.qeval;
                mqc.ctxs[curctx] = state.nmps;
                state.mps
            } else {
                a = state.qeval;
                mqc.ctxs[curctx] = state.nlps;
                1 - state.mps
            };
            loop {
                if ct == 0 {
                    mqc.c = c;
                    mqc.ct = ct;
                    opj_mqc_bytein(mqc);
                    c = mqc.c;
                    ct = mqc.ct;
                }
                a <<= 1;
                c <<= 1;
                ct -= 1;
                if a >= 0x8000 {
                    break;
                }
            }
            d
        } else {
            c -= state.qeval << 16;
            if (a & 0x8000) == 0 {
                let d = if a < state.qeval {
                    mqc.ctxs[curctx] = state.nlps;
                    1 - state.mps
                } else {
                    mqc.ctxs[curctx] = state.nmps;
                    state.mps
                };
                loop {
                    if ct == 0 {
                        mqc.c = c;
                        mqc.ct = ct;
                        opj_mqc_bytein(mqc);
                        c = mqc.c;
                        ct = mqc.ct;
                    }
                    a <<= 1;
                    c <<= 1;
                    ct -= 1;
                    if a >= 0x8000 {
                        break;
                    }
                }
                d
            } else {
                state.mps
            }
        };

        mqc.a = a;
        mqc.c = c;
        mqc.ct = ct;

        d
    }
}
