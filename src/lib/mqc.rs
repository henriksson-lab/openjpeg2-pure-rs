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
    pub qeval: u32,
    pub mps: u32,
    pub nmps: usize,
    pub nlps: usize,
}

/// MQ arithmetic coder state for tier-1 code-block coding.
///
/// # Safety invariants (crate-internal type, used only by `t1`)
///
/// `bp` / `start` are raw cursors into a byte buffer owned by the caller.
///
/// *Decoding*: `init_dec` / `raw_init_dec` take a slice of
/// `len + OPJ_COMMON_CBLK_DATA_EXTRA` bytes and overwrite the two bytes at
/// `len..len + 2` with `0xFF` sentinels (restored by `finish_dec`). With
/// those sentinels the cursor can never pass them, whatever the data:
/// * `bytein` reads `bp[0]` and `bp[1]` and only advances `bp` when `bp[0]`
///   is not `0xFF` or `bp[1] <= 0x8F`. At `bp == len` both bytes are `0xFF`,
///   so `bp` stops at `len` and reads stay `<= len + 1`.
/// * `raw_decode` reads `bp[0]` and advances unless the previous byte was
///   `0xFF` and `bp[0] > 0x8F`; after consuming the sentinel at `len` it
///   stops at `len + 1`, whose value is `0xFF`.
///
/// So all reads stay inside the slice passed to `init_dec`. The caller (`t1`)
/// keeps that slice alive and otherwise untouched from `init_dec` until
/// `finish_dec`, and never calls the decoding methods outside that window.
///
/// *Encoding*: `init_enc` points `bp` one byte before `start` (offset
/// `start_offset - 1 >= 0`) and records `enc_limit`, the address of the last
/// byte of the output buffer. There is no proven worst-case size for the
/// MQ / raw output (the C code has had several heap overflows here, e.g.
/// small code-blocks with many terminated passes), so every store checks
/// that it targets an address below `enc_limit`. A store that does not fit
/// is dropped and `enc_overflow` is set; the coder state stays consistent
/// (no panics), and the caller re-encodes into a larger buffer. Since stores
/// never reach `enc_limit`, `bp` stays `<= enc_limit`. The cursor only moves
/// down in `restart_init_enc` / `bypass_flush_enc`, which check against
/// `enc_base` (the buffer start), so `bp >= enc_base` as well; `bp[-1]` /
/// `bp[-2]` are only read after checking they are `>= enc_base`. Every
/// encoder read and write therefore stays inside the buffer.
///
/// The coding methods have safe signatures but rely on this invariant (their
/// `# Invariants` doc sections restate the part each one needs). To keep it
/// local, the cursor fields (`bp`, `start`, `enc_limit`, `backup`) are
/// private: they are only set by `init_enc` / `init_dec` / `raw_init_dec`
/// from a caller-provided slice, and `t1` (the only user) keeps that slice
/// alive and unaliased while the coder is in use.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mqc {
    pub c: u32,
    pub a: u32,
    pub ct: u32,
    pub end_of_byte_stream_counter: u32,
    bp: *mut u8,
    start: *mut u8,
    pub ctxs: [usize; MQC_NUMCTXS],
    pub curctx: usize,
    pub lut_ctxno_zc_orient: u32,
    backup: [u8; OPJ_COMMON_CBLK_DATA_EXTRA],
    /// Encoding: address of the last byte of the output buffer (stores must
    /// target addresses strictly below it).
    enc_limit: usize,
    /// Encoding: address of the first byte of the output buffer (the
    /// pre-start byte at `start - 1`). The cursor never moves below it, and
    /// `bp[-1]` / `bp[-2]` are only read when they are at or above it.
    enc_base: usize,
    /// Encoding: set when a store was dropped because the output buffer was
    /// too small.
    pub enc_overflow: bool,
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

impl Mqc {
    /// Original C function: `opj_mqc_setbits` (openjpeg/src/lib/openjp2/mqc.c:164).
    pub fn setbits(&mut self) {
        let tempc = self.c + self.a;
        self.c |= 0xffff;
        if self.c >= tempc {
            self.c -= 0x8000;
        }
    }

    /// Original C function: `opj_mqc_numbytes` (openjpeg/src/lib/openjp2/mqc.c:179).
    /// Address of the byte cursor (for end-of-segment checks; never
    /// dereferenced by the caller).
    pub fn cursor_addr(&self) -> usize {
        self.bp as usize
    }

    pub fn numbytes(&self) -> u32 {
        (self.bp as usize).wrapping_sub(self.start as usize) as u32
    }

    /// Original C function: `opj_mqc_init_enc` (openjpeg/src/lib/openjp2/mqc.c:188).
    pub fn init_enc(&mut self, buffer: &mut [u8], start_offset: usize) {
        assert!(start_offset > 0);
        assert!(start_offset < buffer.len());
        let bp = buffer.as_mut_ptr().wrapping_add(start_offset);
        self.curctx = 0;
        self.a = 0x8000;
        self.c = 0;
        self.bp = bp.wrapping_sub(1);
        self.ct = 12;
        debug_assert!(buffer[start_offset - 1] != 0xff);
        self.start = bp;
        self.end_of_byte_stream_counter = 0;
        self.enc_limit = buffer.as_ptr() as usize + (buffer.len() - 1);
        self.enc_base = buffer.as_ptr() as usize;
        self.enc_overflow = false;
    }

    /// Whether a store at `bp + ahead` would reach the last buffer byte.
    #[inline(always)]
    fn enc_full(&self, ahead: usize) -> bool {
        (self.bp as usize).wrapping_add(ahead) >= self.enc_limit
    }

    /// Original C function: `opj_mqc_flush` (openjpeg/src/lib/openjp2/mqc.c:212).
    ///
    /// # Invariants
    ///
    /// `mqc` must have been initialized with a live writable MQC byte buffer whose
    /// cursor fields remain inside the allocation for all bytes emitted here.
    pub fn flush(&mut self) {
        unsafe {
            self.setbits();
            self.c <<= self.ct;
            self.byteout();
            self.c <<= self.ct;
            self.byteout();

            // `bp < enc_limit` always holds here unless stores were dropped
            // (overflow); keep `bp <= enc_limit` in that case too.
            if *self.bp != 0xff && (self.bp as usize) < self.enc_limit {
                self.bp = self.bp.add(1);
            }
        }
    }

    /// Whether `bp[-back]` lies inside the output buffer.
    #[inline(always)]
    fn enc_can_look_back(&self, back: usize) -> bool {
        (self.bp as usize) >= self.enc_base.wrapping_add(back)
    }

    /// Original C function: `opj_mqc_bypass_init_enc` (openjpeg/src/lib/openjp2/mqc.c:229).
    ///
    /// # Invariants
    ///
    /// `mqc` must have been initialized for encoding and its cursor must still have
    /// the one-byte pre-start sentinel required by the translated MQC code.
    pub fn bypass_init_enc(&mut self) {
        unsafe {
            debug_assert!(self.bp >= self.start);
            self.c = 0;
            self.ct = BYPASS_CT_INIT;
            debug_assert!(!self.enc_can_look_back(1) || *self.bp.sub(1) != 0xff);
        }
    }

    /// Original C function: `opj_mqc_bypass_enc` (openjpeg/src/lib/openjp2/mqc.c:247).
    ///
    /// # Invariants
    ///
    /// `mqc` must reference a live writable MQC byte buffer large enough for the
    /// emitted bypass byte and any cursor advance.
    pub fn bypass_enc(&mut self, d: u32) {
        unsafe {
            if self.ct == BYPASS_CT_INIT {
                self.ct = 8;
            }
            self.ct -= 1;
            self.c += d << self.ct;
            if self.ct == 0 {
                if self.enc_full(0) {
                    self.enc_overflow = true;
                    self.ct = 8;
                    self.c = 0;
                    return;
                }
                *self.bp = self.c as u8;
                self.ct = 8;
                if *self.bp == 0xff {
                    self.ct = 7;
                }
                self.bp = self.bp.add(1);
                self.c = 0;
            }
        }
    }

    /// Original C function: `opj_mqc_bypass_get_extra_bytes` (openjpeg/src/lib/openjp2/mqc.c:266).
    ///
    /// # Invariants
    ///
    /// `mqc.bp` must point into a live MQC buffer with the previous byte readable.
    pub fn bypass_get_extra_bytes(&self, erterm: bool) -> u32 {
        if !self.enc_can_look_back(1) {
            // Unreachable for a consistent coder (`bp >= start` here).
            return 1;
        }
        unsafe {
            let needs_extra_byte =
                self.ct < 7 || (self.ct == 7 && (erterm || *self.bp.sub(1) != 0xff));
            u32::from(needs_extra_byte)
        }
    }

    /// Original C function: `opj_mqc_bypass_flush_enc` (openjpeg/src/lib/openjp2/mqc.c:272).
    ///
    /// # Invariants
    ///
    /// `mqc` must reference a live writable MQC byte buffer with the translated
    /// previous-byte sentinel readable and enough capacity for final bypass bytes.
    pub fn bypass_flush_enc(&mut self, erterm: bool) {
        if !self.enc_can_look_back(1) {
            // Unreachable for a consistent coder (`bp >= start` here): never
            // read before the buffer; the caller re-encodes on overflow.
            self.enc_overflow = true;
            return;
        }
        unsafe {
            let needs_extra_byte =
                self.ct < 7 || (self.ct == 7 && (erterm || *self.bp.sub(1) != 0xff));
            if needs_extra_byte {
                let mut bit_value = false;
                while self.ct > 0 {
                    self.ct -= 1;
                    self.c += u32::from(bit_value) << self.ct;
                    bit_value = !bit_value;
                }
                if self.enc_full(0) {
                    self.enc_overflow = true;
                    return;
                }
                *self.bp = self.c as u8;
                self.bp = self.bp.add(1);
            } else if self.ct == 7 && *self.bp.sub(1) == 0xff {
                debug_assert!(!erterm);
                self.bp = self.bp.sub(1);
            } else if self.ct == 8
                && !erterm
                && *self.bp.sub(1) == 0x7f
                && self.enc_can_look_back(2)
                && *self.bp.sub(2) == 0xff
            {
                self.bp = self.bp.sub(2);
            }

            debug_assert!(!self.enc_can_look_back(1) || *self.bp.sub(1) != 0xff);
        }
    }

    /// Original C function: `opj_mqc_reset_enc` (openjpeg/src/lib/openjp2/mqc.c:310).
    pub fn reset_enc(&mut self) {
        self.resetstates();
        self.setstate(T1_CTXNO_UNI, 0, 46);
        self.setstate(T1_CTXNO_AGG, 0, 3);
        self.setstate(T1_CTXNO_ZC, 0, 4);
    }

    /// Original C function: `opj_mqc_restart_enc` (openjpeg/src/lib/openjp2/mqc.c:319).
    ///
    /// # Invariants
    ///
    /// `mqc` must reference a live writable MQC byte buffer large enough for the
    /// restart bytes emitted through `opj_mqc_byteout`.
    pub fn restart_enc(&mut self) -> u32 {
        let mut n = 27 - 15 - self.ct as i32;
        self.c <<= self.ct;
        while n > 0 {
            self.byteout();
            n -= self.ct as i32;
            self.c <<= self.ct;
        }
        self.byteout();

        1
    }

    /// Original C function: `opj_mqc_restart_init_enc` (openjpeg/src/lib/openjp2/mqc.c:337).
    ///
    /// # Invariants
    ///
    /// `mqc` must have been initialized for encoding and its cursor must have the
    /// one-byte pre-start sentinel readable.
    pub fn restart_init_enc(&mut self) {
        unsafe {
            self.a = 0x8000;
            self.c = 0;
            self.ct = 12;
            // After a terminated pass `bp >= start`, so this stays at or above
            // the pre-start byte. Guard it anyway: with dropped stores
            // (overflow) `bp` does not advance, and repeated restarts must not
            // walk the cursor (and later stores) out of the buffer.
            if !self.enc_can_look_back(1) {
                self.enc_overflow = true;
                return;
            }
            self.bp = self.bp.sub(1);
            debug_assert!(self.bp >= self.start.sub(1));
            debug_assert!(*self.bp != 0xff);
            if *self.bp == 0xff {
                self.ct = 13;
            }
        }
    }

    /// Original C function: `opj_mqc_erterm_enc` (openjpeg/src/lib/openjp2/mqc.c:357).
    ///
    /// # Invariants
    ///
    /// `mqc` must reference a live writable MQC byte buffer large enough for all
    /// termination bytes emitted through `opj_mqc_byteout`.
    pub fn erterm_enc(&mut self) {
        unsafe {
            let mut k = 11 - self.ct as i32 + 1;

            while k > 0 {
                self.c <<= self.ct;
                self.ct = 0;
                self.byteout();
                k -= self.ct as i32;
            }

            if *self.bp != 0xff {
                self.byteout();
            }
        }
    }

    /// Original C function: `opj_mqc_codemps` (openjpeg/src/lib/openjp2/mqc.c:377).
    ///
    /// # Invariants
    ///
    /// `mqc` must reference a live writable MQC byte buffer when renormalization
    /// emits bytes through `opj_mqc_byteout`.
    pub fn codemps(&mut self) {
        let curctx = self.curctx;
        let mut a = self.a;
        let mut c = self.c;
        let mut ct = self.ct;
        let state = MQC_STATES[self.ctxs[curctx]];

        a -= state.qeval;
        if (a & 0x8000) == 0 {
            if a < state.qeval {
                a = state.qeval;
            } else {
                c += state.qeval;
            }
            self.ctxs[curctx] = state.nmps;
            loop {
                a <<= 1;
                c <<= 1;
                ct -= 1;
                if ct == 0 {
                    self.c = c;
                    self.byteout();
                    c = self.c;
                    ct = self.ct;
                }
                if (a & 0x8000) != 0 {
                    break;
                }
            }
        } else {
            c += state.qeval;
        }

        self.a = a;
        self.c = c;
        self.ct = ct;
    }

    /// Original C function: `opj_mqc_codelps` (openjpeg/src/lib/openjp2/mqc.c:386).
    ///
    /// # Invariants
    ///
    /// `mqc` must reference a live writable MQC byte buffer when renormalization
    /// emits bytes through `opj_mqc_byteout`.
    pub fn codelps(&mut self) {
        let curctx = self.curctx;
        let mut a = self.a;
        let mut c = self.c;
        let mut ct = self.ct;
        let state = MQC_STATES[self.ctxs[curctx]];

        a -= state.qeval;
        if a < state.qeval {
            c += state.qeval;
        } else {
            a = state.qeval;
        }
        self.ctxs[curctx] = state.nlps;
        loop {
            a <<= 1;
            c <<= 1;
            ct -= 1;
            if ct == 0 {
                self.c = c;
                self.byteout();
                c = self.c;
                ct = self.ct;
            }
            if (a & 0x8000) != 0 {
                break;
            }
        }

        self.a = a;
        self.c = c;
        self.ct = ct;
    }

    /// Original C function: `opj_mqc_encode` (openjpeg/src/lib/openjp2/mqc.c:396).
    ///
    /// # Invariants
    ///
    /// `mqc` must be initialized for encoding with a live writable MQC byte buffer.
    pub fn encode(&mut self, d: u32) {
        if MQC_STATES[self.ctxs[self.curctx]].mps == d {
            self.codemps();
        } else {
            self.codelps();
        }
    }

    /// Original C function: `opj_mqc_segmark_enc` (openjpeg/src/lib/openjp2/mqc.c:405).
    ///
    /// # Invariants
    ///
    /// `mqc` must be initialized for encoding with a live writable MQC byte buffer.
    pub fn segmark_enc(&mut self) {
        self.curctx = T1_CTXNO_UNI as usize;

        for i in 1..5 {
            self.encode(i % 2);
        }
    }

    /// Original C function: `opj_mqc_init_dec_common` (openjpeg/src/lib/openjp2/mqc.c:415).
    pub fn init_dec_common(&mut self, buffer: &mut [u8], len: u32) {
        let len = len as usize;
        assert!(buffer.len() >= len + OPJ_COMMON_CBLK_DATA_EXTRA);
        let tail = &mut buffer[len..len + OPJ_COMMON_CBLK_DATA_EXTRA];
        self.backup.copy_from_slice(tail);
        tail.fill(0xff);
        // Take the raw cursor last: re-borrowing `buffer` mutably after it
        // (as the sentinel write above does) would invalidate the pointer.
        let bp = buffer.as_mut_ptr();
        self.start = bp;
        self.bp = bp;
    }

    /// Original C function: `opj_mqc_init_dec` (openjpeg/src/lib/openjp2/mqc.c:434).
    pub fn init_dec(&mut self, buffer: &mut [u8], len: u32) {
        self.init_dec_common(buffer, len);
        self.curctx = 0;
        self.end_of_byte_stream_counter = 0;
        // SAFETY: `bp` points at `buffer[0]`, which is in bounds (the buffer
        // holds at least the two sentinel bytes); for `len == 0` it is the
        // 0xFF sentinel, matching the C `len == 0 ? 0xff : *bp`.
        let first_byte = unsafe { *self.bp };
        self.c = (first_byte as u32) << 16;

        self.bytein();
        self.c <<= 7;
        self.ct -= 7;
        self.a = 0x8000;
    }

    /// Original C function: `opj_mqc_raw_init_dec` (openjpeg/src/lib/openjp2/mqc.c:458).
    pub fn raw_init_dec(&mut self, buffer: &mut [u8], len: u32) {
        self.init_dec_common(buffer, len);
        self.c = 0;
        self.ct = 0;
    }

    /// Original C function: `opq_mqc_finish_dec` (openjpeg/src/lib/openjp2/mqc.c:467).
    pub fn finish_dec(&mut self, buffer: &mut [u8], len: u32) {
        let len = len as usize;
        assert!(buffer.len() >= len + OPJ_COMMON_CBLK_DATA_EXTRA);
        buffer[len..len + OPJ_COMMON_CBLK_DATA_EXTRA].copy_from_slice(&self.backup);
    }

    /// Original C function: `opj_mqc_resetstates` (openjpeg/src/lib/openjp2/mqc.c:473).
    pub fn resetstates(&mut self) {
        self.ctxs.fill(0);
    }

    /// Original C function: `opj_mqc_setstate` (openjpeg/src/lib/openjp2/mqc.c:481).
    pub fn setstate(&mut self, ctxno: u32, msb: u32, prob: i32) {
        let state = msb + ((prob as u32) << 1);
        self.ctxs[ctxno as usize] = state as usize;
    }

    /// Original C function: `opj_mqc_byteout` (openjpeg/src/lib/openjp2/mqc.c:487).
    ///
    /// # Invariants
    ///
    /// `mqc` must reference a live writable MQC byte buffer with any translated
    /// sentinel byte readable and enough room for cursor advancement.
    pub fn byteout(&mut self) {
        // Every branch stores at `bp + 1`.
        if self.enc_full(1) {
            self.enc_overflow = true;
            // Keep the register state sane (as after a regular byte out).
            self.c &= 0x7ffff;
            self.ct = 8;
            return;
        }
        unsafe {
            debug_assert!(self.bp >= self.start.wrapping_sub(1));
            if *self.bp == 0xff {
                self.bp = self.bp.add(1);
                *self.bp = (self.c >> 20) as u8;
                self.c &= 0xfffff;
                self.ct = 7;
            } else if (self.c & 0x8000000) == 0 {
                self.bp = self.bp.add(1);
                *self.bp = (self.c >> 19) as u8;
                self.c &= 0x7ffff;
                self.ct = 8;
            } else {
                *self.bp = (*self.bp).wrapping_add(1);
                if *self.bp == 0xff {
                    self.c &= 0x7ffffff;
                    self.bp = self.bp.add(1);
                    *self.bp = (self.c >> 20) as u8;
                    self.c &= 0xfffff;
                    self.ct = 7;
                } else {
                    self.bp = self.bp.add(1);
                    *self.bp = (self.c >> 19) as u8;
                    self.c &= 0x7ffff;
                    self.ct = 8;
                }
            }
        }
    }

    /// Original C function: `opj_mqc_raw_decode` (openjpeg/src/lib/openjp2/mqc_inl.h:74).
    ///
    /// # Invariants
    ///
    /// `mqc` must be initialized for raw decoding and its byte cursor must remain
    /// inside the readable decode buffer plus the temporary 0xff tail bytes.
    pub fn raw_decode(&mut self) -> u32 {
        unsafe {
            if self.ct == 0 {
                if self.c == 0xff {
                    if *self.bp > 0x8f {
                        self.c = 0xff;
                        self.ct = 8;
                    } else {
                        self.c = *self.bp as u32;
                        self.bp = self.bp.add(1);
                        self.ct = 7;
                    }
                } else {
                    self.c = *self.bp as u32;
                    self.bp = self.bp.add(1);
                    self.ct = 8;
                }
            }
            self.ct -= 1;
            (self.c >> self.ct) & 0x01
        }
    }

    /// Original C function: `opj_mqc_bytein` (openjpeg/src/lib/openjp2/mqc_inl.h:175).
    ///
    /// # Invariants
    ///
    /// `mqc` must be initialized for decoding and `bp + 1` must be readable, either
    /// in the original input or in the temporary 0xff tail bytes.
    pub fn bytein(&mut self) {
        unsafe {
            let l_c = *self.bp.add(1) as u32;
            if *self.bp == 0xff {
                // Wrapping like the C unsigned arithmetic: a malformed
                // stream can carry into the top of the register.
                if l_c > 0x8f {
                    self.c = self.c.wrapping_add(0xff00);
                    self.ct = 8;
                    self.end_of_byte_stream_counter += 1;
                } else {
                    self.bp = self.bp.add(1);
                    self.c = self.c.wrapping_add(l_c << 9);
                    self.ct = 7;
                }
            } else {
                self.bp = self.bp.add(1);
                self.c = self.c.wrapping_add(l_c << 8);
                self.ct = 8;
            }
        }
    }

    /// Original C macro: `opj_mqc_decode` (openjpeg/src/lib/openjp2/mqc_inl.h:193).
    ///
    /// # Invariants
    ///
    /// `mqc` must be initialized for MQ decoding and its byte cursor must remain
    /// inside the readable decode buffer plus the temporary 0xff tail bytes.
    pub fn decode(&mut self) -> u32 {
        let curctx = self.curctx;
        let mut a = self.a;
        let mut c = self.c;
        let mut ct = self.ct;
        let state = MQC_STATES[self.ctxs[curctx]];

        a -= state.qeval;
        let d = if (c >> 16) < state.qeval {
            let d = if a < state.qeval {
                a = state.qeval;
                self.ctxs[curctx] = state.nmps;
                state.mps
            } else {
                a = state.qeval;
                self.ctxs[curctx] = state.nlps;
                1 - state.mps
            };
            loop {
                if ct == 0 {
                    self.c = c;
                    self.ct = ct;
                    self.bytein();
                    c = self.c;
                    ct = self.ct;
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
                    self.ctxs[curctx] = state.nlps;
                    1 - state.mps
                } else {
                    self.ctxs[curctx] = state.nmps;
                    state.mps
                };
                loop {
                    if ct == 0 {
                        self.c = c;
                        self.ct = ct;
                        self.bytein();
                        c = self.c;
                        ct = self.ct;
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

        self.a = a;
        self.c = c;
        self.ct = ct;

        d
    }
}
