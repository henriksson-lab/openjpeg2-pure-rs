//! Tier-1 coding: per-code-block entropy encode/decode (classic and HT).
//!
//! Translated from the OpenJPEG core module `t1`.

use super::{dwt, event, ht_dec, ht_enc, j2k, mqc, opj_includes, t1_wide, tcd, thread};
use core::mem::size_of;
use core::ptr;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicBool, Ordering};

// Translation scaffold for OpenJPEG core module `t1`.

pub(crate) type opj_flag_t = u32;

pub(crate) const T1_NMSEDEC_BITS: u32 = 7;
pub(crate) const T1_NMSEDEC_FRACBITS: i32 = T1_NMSEDEC_BITS as i32 - 1;

pub(crate) const T1_CTXNO_ZC: u32 = 0;
pub(crate) const T1_NUMCTXS_ZC: u32 = 9;
pub(crate) const T1_NUMCTXS_SC: u32 = 5;
pub(crate) const T1_CTXNO_SC: u32 = T1_CTXNO_ZC + T1_NUMCTXS_ZC;
pub(crate) const T1_CTXNO_MAG: u32 = T1_CTXNO_SC + T1_NUMCTXS_SC;
pub(crate) const T1_CTXNO_AGG: u32 = 17;
pub(crate) const T1_CTXNO_UNI: u32 = 18;

pub(crate) const T1_TYPE_RAW: u8 = 1;
pub(crate) const T1_TYPE_MQ: u8 = 0;
pub(crate) const OPJ_COMMON_CBLK_DATA_EXTRA: u32 = 2;
pub(crate) const OPJ_TLS_KEY_T1: i32 = 0;

/// Errors returned by tier-1 code-block decoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum T1DecodeError {
    UnsupportedBitPlane,
    CodeBlockDecodeFailed,
}

pub(crate) const T1_SIGMA_0: u32 = 1 << 0;
pub(crate) const T1_SIGMA_1: u32 = 1 << 1;
pub(crate) const T1_SIGMA_2: u32 = 1 << 2;
pub(crate) const T1_SIGMA_3: u32 = 1 << 3;
pub(crate) const T1_SIGMA_4: u32 = 1 << 4;
pub(crate) const T1_SIGMA_5: u32 = 1 << 5;
pub(crate) const T1_SIGMA_6: u32 = 1 << 6;
pub(crate) const T1_SIGMA_7: u32 = 1 << 7;
pub(crate) const T1_SIGMA_8: u32 = 1 << 8;
pub(crate) const T1_SIGMA_10: u32 = 1 << 10;
pub(crate) const T1_SIGMA_13: u32 = 1 << 13;
pub(crate) const T1_SIGMA_15: u32 = 1 << 15;
pub(crate) const T1_SIGMA_16: u32 = 1 << 16;
pub(crate) const T1_SIGMA_17: u32 = 1 << 17;
pub(crate) const T1_CHI_0_I: u32 = 18;
pub(crate) const T1_CHI_1_I: u32 = 19;
pub(crate) const T1_MU_0: u32 = 1 << 20;
pub(crate) const T1_PI_0: u32 = 1 << 21;
pub(crate) const T1_CHI_2_I: u32 = 22;
pub(crate) const T1_PI_1: u32 = 1 << 24;
pub(crate) const T1_PI_2: u32 = 1 << 27;
pub(crate) const T1_PI_3: u32 = 1 << 30;
pub(crate) const T1_CHI_5_I: u32 = 31;

pub(crate) const T1_SIGMA_THIS: u32 = T1_SIGMA_4;
pub(crate) const T1_SIGMA_NEIGHBOURS: u32 = T1_SIGMA_0
    | T1_SIGMA_1
    | T1_SIGMA_2
    | T1_SIGMA_3
    | T1_SIGMA_5
    | T1_SIGMA_6
    | T1_SIGMA_7
    | T1_SIGMA_8;
pub(crate) const T1_CHI_THIS_I: u32 = T1_CHI_1_I;
pub(crate) const T1_MU_THIS: u32 = T1_MU_0;
pub(crate) const T1_PI_THIS: u32 = T1_PI_0;

pub(crate) const J2K_CCP_CBLKSTY_LAZY: u32 = 0x01;
pub(crate) const J2K_CCP_CBLKSTY_RESET: u32 = 0x02;
pub(crate) const J2K_CCP_CBLKSTY_TERMALL: u32 = 0x04;
pub(crate) const J2K_CCP_CBLKSTY_VSC: u32 = 0x08;
pub(crate) const J2K_CCP_CBLKSTY_PTERM: u32 = 0x10;
pub(crate) const J2K_CCP_CBLKSTY_SEGSYM: u32 = 0x20;
pub(crate) const J2K_CCP_CBLKSTY_HT: u32 = 0x40;
pub(crate) const J2K_CCP_CBLKSTY_HTMIXED: u32 = 0x80;

const LUT_CTXNO_SC: [u8; 256] = [
    0x9, 0x9, 0xa, 0xa, 0x9, 0x9, 0xa, 0xa, 0xc, 0xc, 0xd, 0xb, 0xc, 0xc, 0xd, 0xb, 0x9, 0x9, 0xa,
    0xa, 0x9, 0x9, 0xa, 0xa, 0xc, 0xc, 0xb, 0xd, 0xc, 0xc, 0xb, 0xd, 0xc, 0xc, 0xd, 0xd, 0xc, 0xc,
    0xb, 0xb, 0xc, 0x9, 0xd, 0xa, 0x9, 0xc, 0xa, 0xb, 0xc, 0xc, 0xb, 0xb, 0xc, 0xc, 0xd, 0xd, 0xc,
    0x9, 0xb, 0xa, 0x9, 0xc, 0xa, 0xd, 0x9, 0x9, 0xa, 0xa, 0x9, 0x9, 0xa, 0xa, 0xc, 0xc, 0xd, 0xb,
    0xc, 0xc, 0xd, 0xb, 0x9, 0x9, 0xa, 0xa, 0x9, 0x9, 0xa, 0xa, 0xc, 0xc, 0xb, 0xd, 0xc, 0xc, 0xb,
    0xd, 0xc, 0xc, 0xd, 0xd, 0xc, 0xc, 0xb, 0xb, 0xc, 0x9, 0xd, 0xa, 0x9, 0xc, 0xa, 0xb, 0xc, 0xc,
    0xb, 0xb, 0xc, 0xc, 0xd, 0xd, 0xc, 0x9, 0xb, 0xa, 0x9, 0xc, 0xa, 0xd, 0xa, 0xa, 0xa, 0xa, 0xa,
    0xa, 0xa, 0xa, 0xd, 0xb, 0xd, 0xb, 0xd, 0xb, 0xd, 0xb, 0xa, 0xa, 0x9, 0x9, 0xa, 0xa, 0x9, 0x9,
    0xd, 0xb, 0xc, 0xc, 0xd, 0xb, 0xc, 0xc, 0xd, 0xd, 0xd, 0xd, 0xb, 0xb, 0xb, 0xb, 0xd, 0xa, 0xd,
    0xa, 0xa, 0xb, 0xa, 0xb, 0xd, 0xd, 0xc, 0xc, 0xb, 0xb, 0xc, 0xc, 0xd, 0xa, 0xc, 0x9, 0xa, 0xb,
    0x9, 0xc, 0xa, 0xa, 0x9, 0x9, 0xa, 0xa, 0x9, 0x9, 0xb, 0xd, 0xc, 0xc, 0xb, 0xd, 0xc, 0xc, 0xa,
    0xa, 0xa, 0xa, 0xa, 0xa, 0xa, 0xa, 0xb, 0xd, 0xb, 0xd, 0xb, 0xd, 0xb, 0xd, 0xb, 0xb, 0xc, 0xc,
    0xd, 0xd, 0xc, 0xc, 0xb, 0xa, 0xc, 0x9, 0xa, 0xd, 0x9, 0xc, 0xb, 0xb, 0xb, 0xb, 0xd, 0xd, 0xd,
    0xd, 0xb, 0xa, 0xb, 0xa, 0xa, 0xd, 0xa, 0xd,
];

const LUT_SPB: [u8; 256] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 1, 0, 1, 1, 1,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 1, 0, 1, 1, 1,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1,
    0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 1,
    1, 1, 0, 0, 1, 1, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    0, 0, 0, 0, 1, 1, 1, 1, 0, 1, 0, 0, 1, 1, 0, 1, 0, 0, 0, 0, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1, 1,
];

/// Tier-1 code-block coder state, sample workspace, flags, and MQ coder.
///
/// # Invariants
///
/// `data` is either null or points at `w * h` writable samples with row
/// stride `w`: `data_storage` (set by `allocate_buffers_line_1451` /
/// the HT decoder) or, during `decode_cblk`, the code-block's own
/// `decoded_data` buffer of the same geometry. `flags_storage` is sized for
/// the same `w x h` by `init_flags`. The coding-pass methods (`dec_*` /
/// `enc_*`) rebuild slices from `data` under this invariant, so they are
/// private to this module and only called from `decode_cblk` /
/// `encode_cblk` after the buffers have been (re)allocated for the block.
#[derive(Clone, Debug, Default)]
pub struct T1 {
    pub mqc: mqc::Mqc,
    pub data: *mut i32,
    pub data_storage: Vec<i32>,
    /// Flag plane. C type: `opj_flag_t *`. Owned directly; the C raw pointer
    /// always aliased this Vec, so slices/base pointers are taken from it.
    pub flags_storage: Vec<opj_flag_t>,
    pub w: u32,
    pub h: u32,
    pub datasize: u32,
    pub flagssize: u32,
    pub encoder: bool,
    pub mustuse_cblkdatabuffer: bool,
    /// Encoder, T.801 Annex L: the code-block's s_Block (L-4); its coded
    /// bit-planes start at least that high.
    pub roi_extra: u32,
    pub cblkdatabuffer: Vec<u8>,
    pub cblkdatabuffersize: u32,
}

/// Original C function: `opj_t1_getctxno_zc` (openjpeg/src/lib/openjp2/t1.c:254).
pub fn opj_t1_getctxno_zc(mqc: &mqc::Mqc, f: u32) -> u8 {
    let mut orient = mqc.lut_ctxno_zc_orient;
    if orient == 1 {
        orient = 2;
    } else if orient == 2 {
        orient = 1;
    }

    let mut h = ((f & T1_SIGMA_3) != 0) as u32 + ((f & T1_SIGMA_5) != 0) as u32;
    let mut v = ((f & T1_SIGMA_1) != 0) as u32 + ((f & T1_SIGMA_7) != 0) as u32;
    let d = ((f & T1_SIGMA_0) != 0) as u32
        + ((f & T1_SIGMA_2) != 0) as u32
        + ((f & T1_SIGMA_8) != 0) as u32
        + ((f & T1_SIGMA_6) != 0) as u32;

    let n = if orient == 3 {
        let hv = h + v;
        if d == 0 {
            if hv == 0 {
                0
            } else if hv == 1 {
                1
            } else {
                2
            }
        } else if d == 1 {
            if hv == 0 {
                3
            } else if hv == 1 {
                4
            } else {
                5
            }
        } else if d == 2 {
            if hv == 0 {
                6
            } else {
                7
            }
        } else {
            8
        }
    } else {
        if orient == 2 {
            core::mem::swap(&mut h, &mut v);
        }
        if h == 0 {
            if v == 0 {
                if d == 0 {
                    0
                } else if d == 1 {
                    1
                } else {
                    2
                }
            } else if v == 1 {
                3
            } else {
                4
            }
        } else if h == 1 {
            if v == 0 {
                if d == 0 {
                    5
                } else {
                    6
                }
            } else {
                7
            }
        } else {
            8
        }
    };
    (T1_CTXNO_ZC + n) as u8
}

/// Original C function: `opj_t1_getctxtno_sc_or_spb_index` (openjpeg/src/lib/openjp2/t1.c:259).
pub fn opj_t1_getctxtno_sc_or_spb_index(f_x: u32, pf_x: u32, nf_x: u32, ci: u32) -> u32 {
    let mut lu = (f_x >> (ci * 3)) & (T1_SIGMA_1 | T1_SIGMA_3 | T1_SIGMA_5 | T1_SIGMA_7);

    lu |= (pf_x >> (T1_CHI_THIS_I + (ci * 3))) & (1 << 0);
    lu |= (nf_x >> (T1_CHI_THIS_I - 2 + (ci * 3))) & (1 << 2);
    if ci == 0 {
        lu |= (f_x >> (T1_CHI_0_I - 4)) & (1 << 4);
    } else {
        lu |= (f_x >> (T1_CHI_1_I - 4 + ((ci - 1) * 3))) & (1 << 4);
    }
    lu |= (f_x >> (T1_CHI_2_I - 6 + (ci * 3))) & (1 << 6);
    lu
}

/// Original C function: `opj_t1_getctxno_sc` (openjpeg/src/lib/openjp2/t1.c:289).
pub fn opj_t1_getctxno_sc(lu: u32) -> u8 {
    LUT_CTXNO_SC[lu as usize]
}

/// Original C function: `opj_t1_getctxno_mag` (openjpeg/src/lib/openjp2/t1.c:294).
pub fn opj_t1_getctxno_mag(f: u32) -> u32 {
    let tmp = if (f & T1_SIGMA_NEIGHBOURS) != 0 {
        T1_CTXNO_MAG + 1
    } else {
        T1_CTXNO_MAG
    };
    if (f & T1_MU_0) != 0 {
        T1_CTXNO_MAG + 2
    } else {
        tmp
    }
}

/// Original C function: `opj_t1_getspb` (openjpeg/src/lib/openjp2/t1.c:301).
pub fn opj_t1_getspb(lu: u32) -> u8 {
    LUT_SPB[lu as usize]
}

/// Original C function: `opj_t1_getnmsedec_sig` (openjpeg/src/lib/openjp2/t1.c:306).
pub fn opj_t1_getnmsedec_sig(x: u32, bitpos: u32) -> i16 {
    let i = if bitpos > 0 {
        (x >> bitpos) & ((1 << T1_NMSEDEC_BITS) - 1)
    } else {
        x & ((1 << T1_NMSEDEC_BITS) - 1)
    };
    let t = (i as f64) / (1u32 << T1_NMSEDEC_FRACBITS) as f64;
    let u = t;
    let v = if bitpos > 0 { t - 1.5 } else { 0.0 };
    let val = (((u * u - v * v) * (1u32 << T1_NMSEDEC_FRACBITS) as f64 + 0.5).floor()
        / (1u32 << T1_NMSEDEC_FRACBITS) as f64)
        * 8192.0;
    (val as i32).max(0) as i16
}

/// Original C function: `opj_t1_getnmsedec_ref` (openjpeg/src/lib/openjp2/t1.c:315).
pub fn opj_t1_getnmsedec_ref(x: u32, bitpos: u32) -> i16 {
    let i = if bitpos > 0 {
        (x >> bitpos) & ((1 << T1_NMSEDEC_BITS) - 1)
    } else {
        x & ((1 << T1_NMSEDEC_BITS) - 1)
    };
    let t = (i as f64) / (1u32 << T1_NMSEDEC_FRACBITS) as f64;
    let u = t - 1.0;
    let v = if bitpos > 0 {
        if (i & (1 << (T1_NMSEDEC_BITS - 1))) != 0 {
            t - 1.5
        } else {
            t - 0.5
        }
    } else {
        0.0
    };
    let val = (((u * u - v * v) * (1u32 << T1_NMSEDEC_FRACBITS) as f64 + 0.5).floor()
        / (1u32 << T1_NMSEDEC_FRACBITS) as f64)
        * 8192.0;
    (val as i32).max(0) as i16
}

/// Original C function: `opj_t1_update_flags` (openjpeg/src/lib/openjp2/t1.c:353).
pub fn opj_t1_update_flags(
    flags: &mut [opj_flag_t],
    fp: usize,
    ci: u32,
    s: u32,
    stride: u32,
    vsc: bool,
) {
    flags[fp - 1] |= T1_SIGMA_5 << (3 * ci);
    flags[fp] |= ((s << T1_CHI_1_I) | T1_SIGMA_4) << (3 * ci);
    flags[fp + 1] |= T1_SIGMA_3 << (3 * ci);

    if ci == 0 && !vsc {
        let north = fp - stride as usize;
        flags[north] |= (s << T1_CHI_5_I) | T1_SIGMA_16;
        flags[north - 1] |= T1_SIGMA_17;
        flags[north + 1] |= T1_SIGMA_15;
    }

    if ci == 3 {
        let south = fp + stride as usize;
        flags[south] |= (s << T1_CHI_0_I) | T1_SIGMA_1;
        flags[south - 1] |= T1_SIGMA_2;
        flags[south + 1] |= T1_SIGMA_0;
    }
}

/// Original C function: `opj_t1_dec_sigpass_step_raw` (openjpeg/src/lib/openjp2/t1.c:412).
pub fn opj_t1_dec_sigpass_step_raw(
    mqc: &mut mqc::Mqc,
    flags: &mut [opj_flag_t],
    fp: usize,
    data: &mut [i32],
    dp: usize,
    oneplushalf: i32,
    flags_stride: u32,
    vsc: bool,
    ci: u32,
) {
    let f = flags[fp];

    if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0
        && (f & (T1_SIGMA_NEIGHBOURS << (ci * 3))) != 0
    {
        if mqc.raw_decode() != 0 {
            let v = mqc.raw_decode();
            data[dp] = if v != 0 { -oneplushalf } else { oneplushalf };
            opj_t1_update_flags(flags, fp, ci, v, flags_stride, vsc);
        }
        flags[fp] |= T1_PI_THIS << (ci * 3);
    }
}

/// Original C function: `opj_t1_dec_sigpass_step_mqc` (openjpeg/src/lib/openjp2/t1.c:462).
pub fn opj_t1_dec_sigpass_step_mqc(
    mqc: &mut mqc::Mqc,
    flags: &mut [opj_flag_t],
    fp: usize,
    data: &mut [i32],
    dp: usize,
    oneplushalf: i32,
    ci: u32,
    flags_stride: u32,
    vsc: bool,
) {
    let f = flags[fp];

    if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0
        && (f & (T1_SIGMA_NEIGHBOURS << (ci * 3))) != 0
    {
        let ctxt1 = opj_t1_getctxno_zc(mqc, f >> (ci * 3));
        mqc.curctx = ctxt1 as usize;
        let mut v = mqc.decode();
        if v != 0 {
            let lu = opj_t1_getctxtno_sc_or_spb_index(f, flags[fp - 1], flags[fp + 1], ci);
            let ctxt2 = opj_t1_getctxno_sc(lu);
            let spb = opj_t1_getspb(lu);
            mqc.curctx = ctxt2 as usize;
            v = mqc.decode() ^ spb as u32;
            data[dp] = if v != 0 { -oneplushalf } else { oneplushalf };
            opj_t1_update_flags(flags, fp, ci, v, flags_stride, vsc);
        }
        flags[fp] |= T1_PI_THIS << (ci * 3);
    }
}

impl T1 {
    /// Original C function: `opj_t1_enc_sigpass` (openjpeg/src/lib/openjp2/t1.c:479).
    fn enc_sigpass(&mut self, bpno: i32, nmsedec: &mut i32, type_: u8, cblksty: u32) {
        let t1 = self;
        unsafe {
            let one = 1 << (bpno + T1_NMSEDEC_FRACBITS);
            let w = t1.w;
            let h = t1.h;
            let flags_stride = w + 2;
            // Base pointer into the owned flag plane; the removed `t1.flags` field
            // always aliased this Vec.
            let flags_base = t1.flags_storage.as_mut_ptr();
            let mut f = flags_base.add((flags_stride + 1) as usize);
            let extra = 2usize;
            let mqc = &mut t1.mqc;
            let mut datap = t1.data;

            *nmsedec = 0;
            let mut k = 0;
            while k < (h & !3) {
                let mut i = 0;
                while i < w {
                    if *f != 0 {
                        let mut ci = 0;
                        while ci < 4 {
                            let vsc = ci == 0 && (cblksty & J2K_CCP_CBLKSTY_VSC) != 0;
                            let flags = *f;
                            if (flags & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0
                                && (flags & (T1_SIGMA_NEIGHBOURS << (ci * 3))) != 0
                            {
                                let ctxt1 = opj_t1_getctxno_zc(mqc, flags >> (ci * 3));
                                mqc.curctx = ctxt1 as usize;
                                let mut v = (((*datap.add(ci as usize) as u32) & 0x7fff_ffff)
                                    & one as u32
                                    != 0) as u32;
                                if type_ == T1_TYPE_RAW {
                                    mqc.bypass_enc(v);
                                } else {
                                    mqc.encode(v);
                                }
                                if v != 0 {
                                    let lu = opj_t1_getctxtno_sc_or_spb_index(
                                        *f,
                                        *f.offset(-1),
                                        *f.offset(1),
                                        ci,
                                    );
                                    let ctxt2 = opj_t1_getctxno_sc(lu);
                                    v = ((*datap.add(ci as usize) as u32) >> 31) & 1;
                                    *nmsedec += opj_t1_getnmsedec_sig(
                                        (*datap.add(ci as usize) as u32) & 0x7fff_ffff,
                                        bpno as u32,
                                    ) as i32;
                                    mqc.curctx = ctxt2 as usize;
                                    if type_ == T1_TYPE_RAW {
                                        mqc.bypass_enc(v);
                                    } else {
                                        let spb = opj_t1_getspb(lu);
                                        mqc.encode(v ^ spb as u32);
                                    }
                                    {
                                        let fp_u = f.offset_from(flags_base) as usize;
                                        let flags_u = t1.flags_storage.as_mut_slice();
                                        opj_t1_update_flags(
                                            flags_u,
                                            fp_u,
                                            ci,
                                            v,
                                            flags_stride,
                                            vsc,
                                        );
                                    }
                                }
                                *f |= T1_PI_THIS << (ci * 3);
                            }
                            ci += 1;
                        }
                    }
                    f = f.add(1);
                    datap = datap.add(4);
                    i += 1;
                }
                f = f.add(extra);
                k += 4;
            }

            if k < h {
                let mut i = 0;
                while i < w {
                    if *f == 0 {
                        datap = datap.add((h - k) as usize);
                    } else {
                        let mut j = k;
                        while j < h {
                            let ci = j - k;
                            let vsc = j == k && (cblksty & J2K_CCP_CBLKSTY_VSC) != 0;
                            let flags = *f;
                            if (flags & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0
                                && (flags & (T1_SIGMA_NEIGHBOURS << (ci * 3))) != 0
                            {
                                let ctxt1 = opj_t1_getctxno_zc(mqc, flags >> (ci * 3));
                                mqc.curctx = ctxt1 as usize;
                                let mut v =
                                    (((*datap as u32) & 0x7fff_ffff) & one as u32 != 0) as u32;
                                if type_ == T1_TYPE_RAW {
                                    mqc.bypass_enc(v);
                                } else {
                                    mqc.encode(v);
                                }
                                if v != 0 {
                                    let lu = opj_t1_getctxtno_sc_or_spb_index(
                                        *f,
                                        *f.offset(-1),
                                        *f.offset(1),
                                        ci,
                                    );
                                    let ctxt2 = opj_t1_getctxno_sc(lu);
                                    v = ((*datap as u32) >> 31) & 1;
                                    *nmsedec += opj_t1_getnmsedec_sig(
                                        (*datap as u32) & 0x7fff_ffff,
                                        bpno as u32,
                                    ) as i32;
                                    mqc.curctx = ctxt2 as usize;
                                    if type_ == T1_TYPE_RAW {
                                        mqc.bypass_enc(v);
                                    } else {
                                        let spb = opj_t1_getspb(lu);
                                        mqc.encode(v ^ spb as u32);
                                    }
                                    {
                                        let fp_u = f.offset_from(flags_base) as usize;
                                        let flags_u = t1.flags_storage.as_mut_slice();
                                        opj_t1_update_flags(
                                            flags_u,
                                            fp_u,
                                            ci,
                                            v,
                                            flags_stride,
                                            vsc,
                                        );
                                    }
                                }
                                *f |= T1_PI_THIS << (ci * 3);
                            }
                            datap = datap.add(1);
                            j += 1;
                        }
                    }
                    f = f.add(1);
                    i += 1;
                }
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_sigpass_raw` (openjpeg/src/lib/openjp2/t1.c:582).
    fn dec_sigpass_raw(&mut self, bpno: i32, cblksty: i32) {
        let t1 = self;
        let one = 1 << bpno;
        let half = one >> 1;
        let oneplushalf = one | half;
        let l_w = t1.w;
        let h = t1.h;
        let flags_stride = l_w + 2;
        let lw = l_w as usize;
        let vsc0 = (cblksty as u32) & J2K_CCP_CBLKSTY_VSC != 0;
        let flags = t1.flags_storage.as_mut_slice();
        let data = unsafe { core::slice::from_raw_parts_mut(t1.data, lw * h as usize) };
        let mut dp = 0usize;
        let mut fp = (flags_stride + 1) as usize;
        let mut k = 0;
        while k < (h & !3) {
            let mut i = 0;
            while i < l_w {
                if flags[fp] != 0 {
                    opj_t1_dec_sigpass_step_raw(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp,
                        oneplushalf,
                        flags_stride,
                        vsc0,
                        0,
                    );
                    opj_t1_dec_sigpass_step_raw(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + lw,
                        oneplushalf,
                        flags_stride,
                        false,
                        1,
                    );
                    opj_t1_dec_sigpass_step_raw(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + 2 * lw,
                        oneplushalf,
                        flags_stride,
                        false,
                        2,
                    );
                    opj_t1_dec_sigpass_step_raw(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + 3 * lw,
                        oneplushalf,
                        flags_stride,
                        false,
                        3,
                    );
                }
                fp += 1;
                dp += 1;
                i += 1;
            }
            fp += 2;
            dp += 3 * lw;
            k += 4;
        }
        if k < h {
            let mut i = 0;
            while i < l_w {
                let mut j = 0;
                while j < h - k {
                    opj_t1_dec_sigpass_step_raw(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + j as usize * lw,
                        oneplushalf,
                        flags_stride,
                        vsc0,
                        j,
                    );
                    j += 1;
                }
                fp += 1;
                dp += 1;
                i += 1;
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_sigpass_mqc_64x64_novsc` (openjpeg/src/lib/openjp2/t1.c:690).
    fn dec_sigpass_mqc_64x64_novsc(&mut self, bpno: i32) {
        let t1 = self;
        unsafe {
            let one = 1 << bpno;
            let half = one >> 1;
            let oneplushalf = one | half;
            let l_w = 64u32;
            let flags_stride = 66u32;
            let lw = l_w as usize;
            let flags = t1.flags_storage.as_mut_slice();
            let data = core::slice::from_raw_parts_mut(t1.data, lw * 64);
            let mut fp = (flags_stride + 1) as usize;
            let mut dp = 0usize;
            let mut k = 0;
            while k < 64 {
                let mut i = 0;
                while i < l_w {
                    if flags[fp] != 0 {
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp,
                            oneplushalf,
                            0,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + lw,
                            oneplushalf,
                            1,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + 2 * lw,
                            oneplushalf,
                            2,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + 3 * lw,
                            oneplushalf,
                            3,
                            flags_stride,
                            false,
                        );
                    }
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
                fp += 2;
                dp += 3 * lw;
                k += 4;
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_sigpass_mqc_64x64_vsc` (openjpeg/src/lib/openjp2/t1.c:697).
    fn dec_sigpass_mqc_64x64_vsc(&mut self, bpno: i32) {
        let t1 = self;
        unsafe {
            let one = 1 << bpno;
            let half = one >> 1;
            let oneplushalf = one | half;
            let l_w = 64u32;
            let flags_stride = 66u32;
            let lw = l_w as usize;
            let flags = t1.flags_storage.as_mut_slice();
            let data = core::slice::from_raw_parts_mut(t1.data, lw * 64);
            let mut fp = (flags_stride + 1) as usize;
            let mut dp = 0usize;
            let mut k = 0;
            while k < 64 {
                let mut i = 0;
                while i < l_w {
                    if flags[fp] != 0 {
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp,
                            oneplushalf,
                            0,
                            flags_stride,
                            true,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + lw,
                            oneplushalf,
                            1,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + 2 * lw,
                            oneplushalf,
                            2,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + 3 * lw,
                            oneplushalf,
                            3,
                            flags_stride,
                            false,
                        );
                    }
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
                fp += 2;
                dp += 3 * lw;
                k += 4;
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_sigpass_mqc_generic_novsc` (openjpeg/src/lib/openjp2/t1.c:704).
    fn dec_sigpass_mqc_generic_novsc(&mut self, bpno: i32) {
        let t1 = self;
        unsafe {
            let one = 1 << bpno;
            let half = one >> 1;
            let oneplushalf = one | half;
            let l_w = t1.w;
            let h = t1.h;
            let flags_stride = l_w + 2;
            let lw = l_w as usize;
            let flags = t1.flags_storage.as_mut_slice();
            let data = core::slice::from_raw_parts_mut(t1.data, lw * h as usize);
            let mut fp = (flags_stride + 1) as usize;
            let mut dp = 0usize;
            let mut k = 0;
            while k < (h & !3) {
                let mut i = 0;
                while i < l_w {
                    if flags[fp] != 0 {
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp,
                            oneplushalf,
                            0,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + lw,
                            oneplushalf,
                            1,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + 2 * lw,
                            oneplushalf,
                            2,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + 3 * lw,
                            oneplushalf,
                            3,
                            flags_stride,
                            false,
                        );
                    }
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
                fp += 2;
                dp += 3 * lw;
                k += 4;
            }
            if k < h {
                let mut i = 0;
                while i < l_w {
                    let mut j = 0;
                    while j < h - k {
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + j as usize * lw,
                            oneplushalf,
                            j,
                            flags_stride,
                            false,
                        );
                        j += 1;
                    }
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_sigpass_mqc_generic_vsc` (openjpeg/src/lib/openjp2/t1.c:712).
    fn dec_sigpass_mqc_generic_vsc(&mut self, bpno: i32) {
        let t1 = self;
        unsafe {
            let one = 1 << bpno;
            let half = one >> 1;
            let oneplushalf = one | half;
            let l_w = t1.w;
            let h = t1.h;
            let flags_stride = l_w + 2;
            let lw = l_w as usize;
            let flags = t1.flags_storage.as_mut_slice();
            let data = core::slice::from_raw_parts_mut(t1.data, lw * h as usize);
            let mut fp = (flags_stride + 1) as usize;
            let mut dp = 0usize;
            let mut k = 0;
            while k < (h & !3) {
                let mut i = 0;
                while i < l_w {
                    if flags[fp] != 0 {
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp,
                            oneplushalf,
                            0,
                            flags_stride,
                            true,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + lw,
                            oneplushalf,
                            1,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + 2 * lw,
                            oneplushalf,
                            2,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + 3 * lw,
                            oneplushalf,
                            3,
                            flags_stride,
                            false,
                        );
                    }
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
                fp += 2;
                dp += 3 * lw;
                k += 4;
            }
            if k < h {
                let mut i = 0;
                while i < l_w {
                    let mut j = 0;
                    while j < h - k {
                        opj_t1_dec_sigpass_step_mqc(
                            &mut t1.mqc,
                            flags,
                            fp,
                            data,
                            dp + j as usize * lw,
                            oneplushalf,
                            j,
                            flags_stride,
                            true,
                        );
                        j += 1;
                    }
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_sigpass_mqc` (openjpeg/src/lib/openjp2/t1.c:720).
    fn dec_sigpass_mqc(&mut self, bpno: i32, cblksty: i32) {
        let t1 = self;
        {
            if t1.w == 64 && t1.h == 64 {
                if (cblksty as u32 & J2K_CCP_CBLKSTY_VSC) != 0 {
                    t1.dec_sigpass_mqc_64x64_vsc(bpno);
                } else {
                    t1.dec_sigpass_mqc_64x64_novsc(bpno);
                }
            } else if (cblksty as u32 & J2K_CCP_CBLKSTY_VSC) != 0 {
                t1.dec_sigpass_mqc_generic_vsc(bpno);
            } else {
                t1.dec_sigpass_mqc_generic_novsc(bpno);
            }
        }
    }
}

/// Original C function: `opj_t1_dec_refpass_step_raw` (openjpeg/src/lib/openjp2/t1.c:767).
pub fn opj_t1_dec_refpass_step_raw(
    mqc: &mut mqc::Mqc,
    flags: &mut [opj_flag_t],
    fp: usize,
    data: &mut [i32],
    dp: usize,
    poshalf: i32,
    ci: u32,
) {
    if (flags[fp] & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == (T1_SIGMA_THIS << (ci * 3)) {
        let v = mqc.raw_decode();
        data[dp] += if (v ^ (data[dp] < 0) as u32) != 0 {
            poshalf
        } else {
            -poshalf
        };
        flags[fp] |= T1_MU_THIS << (ci * 3);
    }
}

/// Original C function: `opj_t1_dec_refpass_step_mqc` (openjpeg/src/lib/openjp2/t1.c:799).
pub fn opj_t1_dec_refpass_step_mqc(
    mqc: &mut mqc::Mqc,
    flags: &mut [opj_flag_t],
    fp: usize,
    data: &mut [i32],
    dp: usize,
    poshalf: i32,
    ci: u32,
) {
    let f = flags[fp];

    if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == (T1_SIGMA_THIS << (ci * 3)) {
        let ctxt = opj_t1_getctxno_mag(f >> (ci * 3));
        mqc.curctx = ctxt as usize;
        let v = mqc.decode();
        data[dp] += if (v ^ (data[dp] < 0) as u32) != 0 {
            poshalf
        } else {
            -poshalf
        };
        flags[fp] |= T1_MU_THIS << (ci * 3);
    }
}

impl T1 {
    /// Original C function: `opj_t1_enc_refpass` (openjpeg/src/lib/openjp2/t1.c:814).
    fn enc_refpass(&mut self, bpno: i32, nmsedec: &mut i32, type_: u8) {
        let t1 = self;
        unsafe {
            let one = 1 << (bpno + T1_NMSEDEC_FRACBITS);
            let w = t1.w;
            let h = t1.h;
            let flags_base = t1.flags_storage.as_mut_ptr();
            let mut f = flags_base.add((w + 2 + 1) as usize);
            let extra = 2usize;
            let mqc = &mut t1.mqc;
            let mut datap = t1.data;

            *nmsedec = 0;
            let mut k = 0;
            while k < (h & !3) {
                let mut i = 0;
                while i < w {
                    let flags = *f;
                    let mut flags_updated = flags;
                    if (flags & (T1_SIGMA_4 | T1_SIGMA_7 | T1_SIGMA_10 | T1_SIGMA_13)) != 0
                        && (flags & (T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3))
                            != (T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3)
                    {
                        let mut ci = 0;
                        while ci < 4 {
                            if (flags & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3)))
                                == (T1_SIGMA_THIS << (ci * 3))
                            {
                                let shift_flags = flags >> (ci * 3);
                                let ctxt = opj_t1_getctxno_mag(shift_flags);
                                let abs_data = (*datap.add(ci as usize) as u32) & 0x7fff_ffff;
                                *nmsedec += opj_t1_getnmsedec_ref(abs_data, bpno as u32) as i32;
                                let v = ((abs_data & one as u32) != 0) as u32;
                                mqc.curctx = ctxt as usize;
                                if type_ == T1_TYPE_RAW {
                                    mqc.bypass_enc(v);
                                } else {
                                    mqc.encode(v);
                                }
                                flags_updated |= T1_MU_THIS << (ci * 3);
                            }
                            ci += 1;
                        }
                        *f = flags_updated;
                    }
                    f = f.add(1);
                    datap = datap.add(4);
                    i += 1;
                }
                f = f.add(extra);
                k += 4;
            }

            if k < h {
                let remaining_lines = h - k;
                let mut i = 0;
                while i < w {
                    if (*f & (T1_SIGMA_4 | T1_SIGMA_7 | T1_SIGMA_10 | T1_SIGMA_13)) == 0 {
                        datap = datap.add(remaining_lines as usize);
                    } else {
                        let mut j = 0;
                        while j < remaining_lines {
                            if (*f & ((T1_SIGMA_THIS | T1_PI_THIS) << (j * 3)))
                                == (T1_SIGMA_THIS << (j * 3))
                            {
                                let shift_flags = *f >> (j * 3);
                                let ctxt = opj_t1_getctxno_mag(shift_flags);
                                let abs_data = (*datap as u32) & 0x7fff_ffff;
                                *nmsedec += opj_t1_getnmsedec_ref(abs_data, bpno as u32) as i32;
                                let v = ((abs_data & one as u32) != 0) as u32;
                                mqc.curctx = ctxt as usize;
                                if type_ == T1_TYPE_RAW {
                                    mqc.bypass_enc(v);
                                } else {
                                    mqc.encode(v);
                                }
                                *f |= T1_MU_THIS << (j * 3);
                            }
                            datap = datap.add(1);
                            j += 1;
                        }
                    }
                    f = f.add(1);
                    i += 1;
                }
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_refpass_raw` (openjpeg/src/lib/openjp2/t1.c:925).
    fn dec_refpass_raw(&mut self, bpno: i32) {
        let t1 = self;
        let one = 1 << bpno;
        let poshalf = one >> 1;
        let l_w = t1.w;
        let h = t1.h;
        let lw = l_w as usize;
        let flags = t1.flags_storage.as_mut_slice();
        let data = unsafe { core::slice::from_raw_parts_mut(t1.data, lw * h as usize) };
        let mut dp = 0usize;
        let mut fp = (l_w + 2 + 1) as usize;
        let mut k = 0;
        while k < (h & !3) {
            let mut i = 0;
            while i < l_w {
                if flags[fp] != 0 {
                    opj_t1_dec_refpass_step_raw(&mut t1.mqc, flags, fp, data, dp, poshalf, 0);
                    opj_t1_dec_refpass_step_raw(&mut t1.mqc, flags, fp, data, dp + lw, poshalf, 1);
                    opj_t1_dec_refpass_step_raw(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + 2 * lw,
                        poshalf,
                        2,
                    );
                    opj_t1_dec_refpass_step_raw(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + 3 * lw,
                        poshalf,
                        3,
                    );
                }
                fp += 1;
                dp += 1;
                i += 1;
            }
            fp += 2;
            dp += 3 * lw;
            k += 4;
        }
        if k < h {
            let mut i = 0;
            while i < l_w {
                let mut j = 0;
                while j < h - k {
                    opj_t1_dec_refpass_step_raw(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + j as usize * lw,
                        poshalf,
                        j,
                    );
                    j += 1;
                }
                fp += 1;
                dp += 1;
                i += 1;
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_refpass_mqc_64x64` (openjpeg/src/lib/openjp2/t1.c:1023).
    fn dec_refpass_mqc_64x64(&mut self, bpno: i32) {
        let t1 = self;
        let one = 1 << bpno;
        let poshalf = one >> 1;
        let l_w = 64u32;
        let flags_stride = 66u32;
        let lw = 64usize;
        let flags = t1.flags_storage.as_mut_slice();
        let data = unsafe { core::slice::from_raw_parts_mut(t1.data, lw * 64) };
        let mut dp = 0usize;
        let mut fp = (flags_stride + 1) as usize;
        let mut k = 0;
        while k < 64 {
            let mut i = 0;
            while i < l_w {
                if flags[fp] != 0 {
                    opj_t1_dec_refpass_step_mqc(&mut t1.mqc, flags, fp, data, dp, poshalf, 0);
                    opj_t1_dec_refpass_step_mqc(&mut t1.mqc, flags, fp, data, dp + lw, poshalf, 1);
                    opj_t1_dec_refpass_step_mqc(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + 2 * lw,
                        poshalf,
                        2,
                    );
                    opj_t1_dec_refpass_step_mqc(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + 3 * lw,
                        poshalf,
                        3,
                    );
                }
                fp += 1;
                dp += 1;
                i += 1;
            }
            fp += 2;
            dp += 3 * lw;
            k += 4;
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_refpass_mqc_generic` (openjpeg/src/lib/openjp2/t1.c:1030).
    fn dec_refpass_mqc_generic(&mut self, bpno: i32) {
        let t1 = self;
        let one = 1 << bpno;
        let poshalf = one >> 1;
        let l_w = t1.w;
        let h = t1.h;
        let flags_stride = l_w + 2;
        let lw = l_w as usize;
        let flags = t1.flags_storage.as_mut_slice();
        let data = unsafe { core::slice::from_raw_parts_mut(t1.data, lw * h as usize) };
        let mut dp = 0usize;
        let mut fp = (flags_stride + 1) as usize;
        let mut k = 0;
        while k < (h & !3) {
            let mut i = 0;
            while i < l_w {
                if flags[fp] != 0 {
                    opj_t1_dec_refpass_step_mqc(&mut t1.mqc, flags, fp, data, dp, poshalf, 0);
                    opj_t1_dec_refpass_step_mqc(&mut t1.mqc, flags, fp, data, dp + lw, poshalf, 1);
                    opj_t1_dec_refpass_step_mqc(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + 2 * lw,
                        poshalf,
                        2,
                    );
                    opj_t1_dec_refpass_step_mqc(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + 3 * lw,
                        poshalf,
                        3,
                    );
                }
                fp += 1;
                dp += 1;
                i += 1;
            }
            fp += 2;
            dp += 3 * lw;
            k += 4;
        }
        if k < h {
            let mut i = 0;
            while i < l_w {
                let mut j = 0;
                while j < h - k {
                    opj_t1_dec_refpass_step_mqc(
                        &mut t1.mqc,
                        flags,
                        fp,
                        data,
                        dp + j as usize * lw,
                        poshalf,
                        j,
                    );
                    j += 1;
                }
                fp += 1;
                dp += 1;
                i += 1;
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_refpass_mqc` (openjpeg/src/lib/openjp2/t1.c:1037).
    fn dec_refpass_mqc(&mut self, bpno: i32) {
        let t1 = self;
        {
            if t1.w == 64 && t1.h == 64 {
                t1.dec_refpass_mqc_64x64(bpno);
            } else {
                t1.dec_refpass_mqc_generic(bpno);
            }
        }
    }
}

/// Original C function: `opj_t1_dec_clnpass_step` (openjpeg/src/lib/openjp2/t1.c:1146).
pub fn opj_t1_dec_clnpass_step(
    mqc: &mut mqc::Mqc,
    flags: &mut [opj_flag_t],
    fp: usize,
    data: &mut [i32],
    dp: usize,
    oneplushalf: i32,
    ci: u32,
    flags_stride: u32,
    vsc: bool,
) {
    let f = flags[fp];

    if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0 {
        let ctxt1 = opj_t1_getctxno_zc(mqc, f >> (ci * 3));
        mqc.curctx = ctxt1 as usize;
        let mut v = mqc.decode();
        if v != 0 {
            let lu = opj_t1_getctxtno_sc_or_spb_index(f, flags[fp - 1], flags[fp + 1], ci);
            mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
            v = mqc.decode() ^ opj_t1_getspb(lu) as u32;
            data[dp] = if v != 0 { -oneplushalf } else { oneplushalf };
            opj_t1_update_flags(flags, fp, ci, v, flags_stride, vsc);
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_enc_clnpass` (openjpeg/src/lib/openjp2/t1.c:1163).
    fn enc_clnpass(&mut self, bpno: i32, nmsedec: &mut i32, cblksty: u32) {
        let t1 = self;
        unsafe {
            let one = 1 << (bpno + T1_NMSEDEC_FRACBITS);
            let w = t1.w;
            let h = t1.h;
            let flags_stride = w + 2;
            let flags_base = t1.flags_storage.as_mut_ptr();
            let mqc = &mut t1.mqc;
            let mut datap = t1.data;
            let mut f = flags_base.add((flags_stride + 1) as usize);
            let extra = 2usize;
            let check = T1_SIGMA_4
                | T1_SIGMA_7
                | T1_SIGMA_10
                | T1_SIGMA_13
                | T1_PI_0
                | T1_PI_1
                | T1_PI_2
                | T1_PI_3;

            *nmsedec = 0;
            let mut k = 0;
            while k < (h & !3) {
                let mut i = 0;
                while i < w {
                    let agg = (*f == 0) as u32;
                    let mut runlen = 0;
                    if agg != 0 {
                        while runlen < 4 {
                            if (((*datap.add(runlen as usize) as u32) & 0x7fff_ffff) & one as u32)
                                != 0
                            {
                                break;
                            }
                            runlen += 1;
                        }
                        mqc.curctx = T1_CTXNO_AGG as usize;
                        mqc.encode((runlen != 4) as u32);
                        if runlen == 4 {
                            datap = datap.add(4);
                            f = f.add(1);
                            i += 1;
                            continue;
                        }
                        mqc.curctx = T1_CTXNO_UNI as usize;
                        mqc.encode(runlen >> 1);
                        mqc.encode(runlen & 1);
                    }

                    if (*f & check) == check {
                        if runlen == 0 {
                            *f &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                        } else if runlen == 1 {
                            *f &= !(T1_PI_1 | T1_PI_2 | T1_PI_3);
                        } else if runlen == 2 {
                            *f &= !(T1_PI_2 | T1_PI_3);
                        } else if runlen == 3 {
                            *f &= !T1_PI_3;
                        }
                    } else {
                        let mut ci = runlen;
                        while ci < 4 {
                            let mut goto_partial = false;
                            if agg != 0 && ci == runlen {
                                goto_partial = true;
                            } else if (*f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0 {
                                let ctxt1 = opj_t1_getctxno_zc(mqc, *f >> (ci * 3));
                                mqc.curctx = ctxt1 as usize;
                                let v = (((*datap.add(ci as usize) as u32) & 0x7fff_ffff)
                                    & one as u32
                                    != 0) as u32;
                                mqc.encode(v);
                                if v != 0 {
                                    goto_partial = true;
                                }
                            }
                            if goto_partial {
                                let lu = opj_t1_getctxtno_sc_or_spb_index(
                                    *f,
                                    *f.offset(-1),
                                    *f.offset(1),
                                    ci,
                                );
                                *nmsedec += opj_t1_getnmsedec_sig(
                                    (*datap.add(ci as usize) as u32) & 0x7fff_ffff,
                                    bpno as u32,
                                ) as i32;
                                let ctxt2 = opj_t1_getctxno_sc(lu);
                                mqc.curctx = ctxt2 as usize;
                                let v = ((*datap.add(ci as usize) as u32) >> 31) & 1;
                                let spb = opj_t1_getspb(lu);
                                mqc.encode(v ^ spb as u32);
                                let vsc = (cblksty & J2K_CCP_CBLKSTY_VSC) != 0 && ci == 0;
                                {
                                    let fp_u = f.offset_from(flags_base) as usize;
                                    let flags_u = t1.flags_storage.as_mut_slice();
                                    opj_t1_update_flags(flags_u, fp_u, ci, v, flags_stride, vsc);
                                }
                            }
                            *f &= !(T1_PI_THIS << (3 * ci));
                            ci += 1;
                        }
                    }
                    datap = datap.add(4);
                    f = f.add(1);
                    i += 1;
                }
                f = f.add(extra);
                k += 4;
            }

            if k < h {
                let runlen = 0;
                let agg = 0;
                let mut i = 0;
                while i < w {
                    let lim = h - k;
                    if (*f & check) == check {
                        *f &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                    } else {
                        let mut ci = runlen;
                        while ci < lim {
                            let mut goto_partial = false;
                            if agg != 0 && ci == runlen {
                                goto_partial = true;
                            } else if (*f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0 {
                                let ctxt1 = opj_t1_getctxno_zc(mqc, *f >> (ci * 3));
                                mqc.curctx = ctxt1 as usize;
                                let v = (((*datap.add(ci as usize) as u32) & 0x7fff_ffff)
                                    & one as u32
                                    != 0) as u32;
                                mqc.encode(v);
                                if v != 0 {
                                    goto_partial = true;
                                }
                            }
                            if goto_partial {
                                let lu = opj_t1_getctxtno_sc_or_spb_index(
                                    *f,
                                    *f.offset(-1),
                                    *f.offset(1),
                                    ci,
                                );
                                *nmsedec += opj_t1_getnmsedec_sig(
                                    (*datap.add(ci as usize) as u32) & 0x7fff_ffff,
                                    bpno as u32,
                                ) as i32;
                                let ctxt2 = opj_t1_getctxno_sc(lu);
                                mqc.curctx = ctxt2 as usize;
                                let v = ((*datap.add(ci as usize) as u32) >> 31) & 1;
                                let spb = opj_t1_getspb(lu);
                                mqc.encode(v ^ spb as u32);
                                let vsc = (cblksty & J2K_CCP_CBLKSTY_VSC) != 0 && ci == 0;
                                {
                                    let fp_u = f.offset_from(flags_base) as usize;
                                    let flags_u = t1.flags_storage.as_mut_slice();
                                    opj_t1_update_flags(flags_u, fp_u, ci, v, flags_stride, vsc);
                                }
                            }
                            *f &= !(T1_PI_THIS << (3 * ci));
                            ci += 1;
                        }
                    }
                    datap = datap.add(lim as usize);
                    f = f.add(1);
                    i += 1;
                }
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_clnpass_check_segsym` (openjpeg/src/lib/openjp2/t1.c:1343).
    fn dec_clnpass_check_segsym(&mut self, cblksty: i32) {
        let t1 = self;
        {
            if (cblksty as u32 & J2K_CCP_CBLKSTY_SEGSYM) != 0 {
                let mqc = &mut t1.mqc;
                mqc.curctx = T1_CTXNO_UNI as usize;
                let mut v = mqc.decode();
                let mut v2 = mqc.decode();
                v = (v << 1) | v2;
                v2 = mqc.decode();
                v = (v << 1) | v2;
                v2 = mqc.decode();
                let _ = (v << 1) | v2;
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_clnpass_64x64_novsc` (openjpeg/src/lib/openjp2/t1.c:1364).
    fn dec_clnpass_64x64_novsc(&mut self, bpno: i32) {
        let t1 = self;
        unsafe {
            let one = 1 << bpno;
            let half = one >> 1;
            let oneplushalf = one | half;
            let l_w = 64u32;
            let flags_stride = 66u32;
            let lw = l_w as usize;
            let flags = t1.flags_storage.as_mut_slice();
            let data = core::slice::from_raw_parts_mut(t1.data, lw * 64);
            let mut fp = (flags_stride + 1) as usize;
            let mut dp = 0usize;
            let mqc = &mut t1.mqc;
            let mut k = 0;
            while k < 64 {
                let mut i = 0;
                while i < l_w {
                    if flags[fp] == 0 {
                        mqc.curctx = T1_CTXNO_AGG as usize;
                        if mqc.decode() != 0 {
                            mqc.curctx = T1_CTXNO_UNI as usize;
                            let mut runlen = mqc.decode();
                            let v = mqc.decode();
                            runlen = (runlen << 1) | v;
                            let mut partial = true;
                            let mut ci = runlen;
                            while ci < 4 {
                                if !partial {
                                    let ctxt1 = opj_t1_getctxno_zc(mqc, flags[fp] >> (ci * 3));
                                    mqc.curctx = ctxt1 as usize;
                                    if mqc.decode() == 0 {
                                        ci += 1;
                                        continue;
                                    }
                                }
                                let lu = opj_t1_getctxtno_sc_or_spb_index(
                                    flags[fp],
                                    flags[fp - 1],
                                    flags[fp + 1],
                                    ci,
                                );
                                mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
                                let sign = mqc.decode() ^ opj_t1_getspb(lu) as u32;
                                data[dp + ci as usize * lw] =
                                    if sign != 0 { -oneplushalf } else { oneplushalf };
                                opj_t1_update_flags(flags, fp, ci, sign, flags_stride, false);
                                partial = false;
                                ci += 1;
                            }
                        }
                    } else {
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp,
                            oneplushalf,
                            0,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + lw,
                            oneplushalf,
                            1,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + 2 * lw,
                            oneplushalf,
                            2,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + 3 * lw,
                            oneplushalf,
                            3,
                            flags_stride,
                            false,
                        );
                    }
                    flags[fp] &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
                fp += 2;
                dp += 3 * lw;
                k += 4;
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_clnpass_64x64_vsc` (openjpeg/src/lib/openjp2/t1.c:1371).
    fn dec_clnpass_64x64_vsc(&mut self, bpno: i32) {
        let t1 = self;
        unsafe {
            let one = 1 << bpno;
            let half = one >> 1;
            let oneplushalf = one | half;
            let l_w = 64u32;
            let flags_stride = 66u32;
            let lw = l_w as usize;
            let flags = t1.flags_storage.as_mut_slice();
            let data = core::slice::from_raw_parts_mut(t1.data, lw * 64);
            let mut fp = (flags_stride + 1) as usize;
            let mut dp = 0usize;
            let mqc = &mut t1.mqc;
            let mut k = 0;
            while k < 64 {
                let mut i = 0;
                while i < l_w {
                    if flags[fp] == 0 {
                        mqc.curctx = T1_CTXNO_AGG as usize;
                        if mqc.decode() != 0 {
                            mqc.curctx = T1_CTXNO_UNI as usize;
                            let mut runlen = mqc.decode();
                            let v = mqc.decode();
                            runlen = (runlen << 1) | v;
                            let mut partial = true;
                            let mut ci = runlen;
                            while ci < 4 {
                                if !partial {
                                    let ctxt1 = opj_t1_getctxno_zc(mqc, flags[fp] >> (ci * 3));
                                    mqc.curctx = ctxt1 as usize;
                                    if mqc.decode() == 0 {
                                        ci += 1;
                                        continue;
                                    }
                                }
                                let lu = opj_t1_getctxtno_sc_or_spb_index(
                                    flags[fp],
                                    flags[fp - 1],
                                    flags[fp + 1],
                                    ci,
                                );
                                mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
                                let sign = mqc.decode() ^ opj_t1_getspb(lu) as u32;
                                data[dp + ci as usize * lw] =
                                    if sign != 0 { -oneplushalf } else { oneplushalf };
                                let vsc = ci == 0;
                                opj_t1_update_flags(flags, fp, ci, sign, flags_stride, vsc);
                                partial = false;
                                ci += 1;
                            }
                        }
                    } else {
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp,
                            oneplushalf,
                            0,
                            flags_stride,
                            true,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + lw,
                            oneplushalf,
                            1,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + 2 * lw,
                            oneplushalf,
                            2,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + 3 * lw,
                            oneplushalf,
                            3,
                            flags_stride,
                            false,
                        );
                    }
                    flags[fp] &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
                fp += 2;
                dp += 3 * lw;
                k += 4;
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_clnpass_generic_novsc` (openjpeg/src/lib/openjp2/t1.c:1378).
    fn dec_clnpass_generic_novsc(&mut self, bpno: i32) {
        let t1 = self;
        unsafe {
            let one = 1 << bpno;
            let half = one >> 1;
            let oneplushalf = one | half;
            let l_w = t1.w;
            let h = t1.h;
            let flags_stride = l_w + 2;
            let lw = l_w as usize;
            let flags = t1.flags_storage.as_mut_slice();
            let data = core::slice::from_raw_parts_mut(t1.data, lw * h as usize);
            let mut fp = (flags_stride + 1) as usize;
            let mut dp = 0usize;
            let mqc = &mut t1.mqc;
            let mut k = 0;
            while k < (h & !3) {
                let mut i = 0;
                while i < l_w {
                    if flags[fp] == 0 {
                        mqc.curctx = T1_CTXNO_AGG as usize;
                        if mqc.decode() != 0 {
                            mqc.curctx = T1_CTXNO_UNI as usize;
                            let mut runlen = mqc.decode();
                            let v = mqc.decode();
                            runlen = (runlen << 1) | v;
                            let mut partial = true;
                            let mut ci = runlen;
                            while ci < 4 {
                                if !partial {
                                    let ctxt1 = opj_t1_getctxno_zc(mqc, flags[fp] >> (ci * 3));
                                    mqc.curctx = ctxt1 as usize;
                                    if mqc.decode() == 0 {
                                        ci += 1;
                                        continue;
                                    }
                                }
                                let lu = opj_t1_getctxtno_sc_or_spb_index(
                                    flags[fp],
                                    flags[fp - 1],
                                    flags[fp + 1],
                                    ci,
                                );
                                mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
                                let sign = mqc.decode() ^ opj_t1_getspb(lu) as u32;
                                data[dp + ci as usize * lw] =
                                    if sign != 0 { -oneplushalf } else { oneplushalf };
                                opj_t1_update_flags(flags, fp, ci, sign, flags_stride, false);
                                partial = false;
                                ci += 1;
                            }
                        }
                    } else {
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp,
                            oneplushalf,
                            0,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + lw,
                            oneplushalf,
                            1,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + 2 * lw,
                            oneplushalf,
                            2,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + 3 * lw,
                            oneplushalf,
                            3,
                            flags_stride,
                            false,
                        );
                    }
                    flags[fp] &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
                fp += 2;
                dp += 3 * lw;
                k += 4;
            }
            if k < h {
                let mut i = 0;
                while i < l_w {
                    let mut j = 0;
                    while j < h - k {
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + j as usize * lw,
                            oneplushalf,
                            j,
                            flags_stride,
                            false,
                        );
                        j += 1;
                    }
                    flags[fp] &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_clnpass_generic_vsc` (openjpeg/src/lib/openjp2/t1.c:1386).
    fn dec_clnpass_generic_vsc(&mut self, bpno: i32) {
        let t1 = self;
        unsafe {
            let one = 1 << bpno;
            let half = one >> 1;
            let oneplushalf = one | half;
            let l_w = t1.w;
            let h = t1.h;
            let flags_stride = l_w + 2;
            let lw = l_w as usize;
            let flags = t1.flags_storage.as_mut_slice();
            let data = core::slice::from_raw_parts_mut(t1.data, lw * h as usize);
            let mut fp = (flags_stride + 1) as usize;
            let mut dp = 0usize;
            let mqc = &mut t1.mqc;
            let mut k = 0;
            while k < (h & !3) {
                let mut i = 0;
                while i < l_w {
                    if flags[fp] == 0 {
                        mqc.curctx = T1_CTXNO_AGG as usize;
                        if mqc.decode() != 0 {
                            mqc.curctx = T1_CTXNO_UNI as usize;
                            let mut runlen = mqc.decode();
                            let v = mqc.decode();
                            runlen = (runlen << 1) | v;
                            let mut partial = true;
                            let mut ci = runlen;
                            while ci < 4 {
                                if !partial {
                                    let ctxt1 = opj_t1_getctxno_zc(mqc, flags[fp] >> (ci * 3));
                                    mqc.curctx = ctxt1 as usize;
                                    if mqc.decode() == 0 {
                                        ci += 1;
                                        continue;
                                    }
                                }
                                let lu = opj_t1_getctxtno_sc_or_spb_index(
                                    flags[fp],
                                    flags[fp - 1],
                                    flags[fp + 1],
                                    ci,
                                );
                                mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
                                let sign = mqc.decode() ^ opj_t1_getspb(lu) as u32;
                                data[dp + ci as usize * lw] =
                                    if sign != 0 { -oneplushalf } else { oneplushalf };
                                let vsc = ci == 0;
                                opj_t1_update_flags(flags, fp, ci, sign, flags_stride, vsc);
                                partial = false;
                                ci += 1;
                            }
                        }
                    } else {
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp,
                            oneplushalf,
                            0,
                            flags_stride,
                            true,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + lw,
                            oneplushalf,
                            1,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + 2 * lw,
                            oneplushalf,
                            2,
                            flags_stride,
                            false,
                        );
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + 3 * lw,
                            oneplushalf,
                            3,
                            flags_stride,
                            false,
                        );
                    }
                    flags[fp] &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
                fp += 2;
                dp += 3 * lw;
                k += 4;
            }
            if k < h {
                let mut i = 0;
                while i < l_w {
                    let mut j = 0;
                    while j < h - k {
                        opj_t1_dec_clnpass_step(
                            mqc,
                            flags,
                            fp,
                            data,
                            dp + j as usize * lw,
                            oneplushalf,
                            j,
                            flags_stride,
                            true,
                        );
                        j += 1;
                    }
                    flags[fp] &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                    fp += 1;
                    dp += 1;
                    i += 1;
                }
            }
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_dec_clnpass` (openjpeg/src/lib/openjp2/t1.c:1394).
    fn dec_clnpass(&mut self, bpno: i32, cblksty: i32) {
        let t1 = self;
        {
            if t1.w == 64 && t1.h == 64 {
                if (cblksty as u32 & J2K_CCP_CBLKSTY_VSC) != 0 {
                    t1.dec_clnpass_64x64_vsc(bpno);
                } else {
                    t1.dec_clnpass_64x64_novsc(bpno);
                }
            } else if (cblksty as u32 & J2K_CCP_CBLKSTY_VSC) != 0 {
                t1.dec_clnpass_generic_vsc(bpno);
            } else {
                t1.dec_clnpass_generic_novsc(bpno);
            }
            t1.dec_clnpass_check_segsym(cblksty);
        }
    }
}

/// Original C function: `opj_t1_getwmsedec` (openjpeg/src/lib/openjp2/t1.c:1416).
pub fn opj_t1_getwmsedec(
    nmsedec: i32,
    compno: u32,
    level: u32,
    orient: u32,
    bpno: i32,
    qmfbid: u32,
    mut stepsize: f64,
    numcomps: u32,
    mct_norms: &[f64],
    mct_numcomps: u32,
) -> f64 {
    {
        let mut w1 = 1.0;
        let w2;
        let _ = numcomps;

        // `mct_norms` empty == the C NULL case; `mct_numcomps` bounds the index.
        if !mct_norms.is_empty() && compno < mct_numcomps {
            w1 = mct_norms[compno as usize];
        }

        if qmfbid == 1 {
            w2 = dwt::opj_dwt_getnorm(level, orient);
        } else {
            let log2_gain = if orient == 0 {
                0
            } else if orient == 3 {
                2
            } else {
                1
            };
            w2 = dwt::opj_dwt_getnorm_real(level, orient);
            stepsize /= (1 << log2_gain) as f64;
        }

        let wmsedec = w1 * (w2 * stepsize * (1 << bpno) as f64);
        (wmsedec * wmsedec) * nmsedec as f64 / 8192.0
    }
}

impl T1 {
    /// Original C function: `opj_t1_allocate_buffers` (openjpeg/src/lib/openjp2/t1.c:1451).
    ///
    /// Returns `false` (instead of the C `assert`) when the code-block
    /// dimensions exceed the limits imposed by the standard (`w, h <= 1024`,
    /// `w * h <= 4096`). Negative extents from a corrupt geometry wrap to huge
    /// `u32` values and are rejected here as well.
    #[must_use]
    pub fn allocate_buffers_line_1451(&mut self, w: u32, h: u32) -> bool {
        let t1 = self;
        if w > 1024 || h > 1024 || w * h > 4096 {
            return false;
        }

        let datasize = w * h;
        if datasize > t1.datasize {
            t1.data_storage = vec![0; datasize as usize];
            t1.data = t1.data_storage.as_mut_ptr();
            t1.datasize = datasize;
        }
        t1.data_storage[..datasize as usize].fill(0);
        t1.data = t1.data_storage.as_mut_ptr();

        t1.init_flags(w, h);

        t1.w = w;
        t1.h = h;
        true
    }

    /// Flag-plane part of `opj_t1_allocate_buffers`: (re)allocates and resets
    /// the flags for a `w x h` code-block (`w, h <= 1024`, `w * h <= 4096`).
    pub(crate) fn init_flags(&mut self, w: u32, h: u32) {
        let t1 = self;
        let flags_stride = w + 2;
        let flags_height = h.div_ceil(4);
        let flagssize = (flags_height + 2) * flags_stride;

        if flagssize > t1.flagssize {
            t1.flags_storage = vec![0; flagssize as usize];
        }
        t1.flagssize = flagssize;
        t1.flags_storage[..flagssize as usize].fill(0);

        let flags_stride = flags_stride as usize;
        let flags_height = flags_height as usize;
        let border = T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3;
        t1.flags_storage[..flags_stride].fill(border);
        let bottom_row = (flags_height + 1) * flags_stride;
        t1.flags_storage[bottom_row..bottom_row + flags_stride].fill(border);

        if !h.is_multiple_of(4) {
            let mut v = 0;
            if h % 4 == 1 {
                v |= T1_PI_1 | T1_PI_2 | T1_PI_3;
            } else if h % 4 == 2 {
                v |= T1_PI_2 | T1_PI_3;
            } else if h % 4 == 3 {
                v |= T1_PI_3;
            }
            let last_data_row = flags_height * flags_stride;
            t1.flags_storage[last_data_row..last_data_row + flags_stride].fill(v);
        }
    }
}

/// Atomic view of the shared `pret` success flag of the T1 thread jobs.
///
/// Worker jobs clear the flag while the submitting thread (and other workers)
/// may be reading it, so every access made while jobs can be in flight must be
/// atomic; a plain `bool` read/write would be a data race.
///
/// # Safety
///
/// `p` must point to a live `bool` that outlives all jobs holding it (the
/// submitter waits for job completion before the flag goes out of scope), and
/// all concurrent accesses must go through this helper.
pub(crate) unsafe fn pret_flag<'a>(p: NonNull<bool>) -> &'a AtomicBool {
    // SAFETY: see the function contract; `bool` and `AtomicBool` have the same
    // size and alignment.
    unsafe { AtomicBool::from_ptr(p.as_ptr()) }
}

impl T1 {
    /// Original C function: `opj_t1_create` (openjpeg/src/lib/openjp2/t1.c:1550).
    pub fn create(is_encoder: bool) -> Box<T1> {
        Box::new(T1 {
            encoder: is_encoder,
            ..Default::default()
        })
    }
}

/// Thread-pool job for encoding one tier-1 code-block.
#[derive(Clone, Copy, Debug)]
pub struct T1CblkEncodeProcessingJob {
    pub compno: u32,
    pub resno: u32,
    pub cblk: *mut tcd::opj_tcd_cblk_enc,
    /// Number of components in the enclosing tile.
    pub tile_numcomps: u32,
    /// Shared tile distortion accumulator updated under `mutex`.
    pub tile_distortion: NonNull<f64>,
    pub band: *mut tcd::opj_tcd_band,
    pub tilec: *mut tcd::opj_tcd_tilecomp,
    /// Quantization filter identifier for this component.
    pub qmfbid: u32,
    /// Code-block style flags for this component.
    pub cblksty: u32,
    pub mct_norms: *const f64,
    pub mct_numcomps: u32,
    /// HT code-blocks: code every HT set (needed when rate allocation may
    /// truncate), instead of only the full-precision one.
    pub ht_all_sets: bool,
    /// T.801 Annexes C / D: deadzone adjustment and TCQ of this band.
    pub p2q: Option<(f32, bool)>,
    /// Quantization step size: the band's, or its precinct's (T.801 QPD /
    /// QPC, A.3.11 / A.3.12).
    pub stepsize: f32,
    pub pret: NonNull<bool>,
    pub mutex: thread::MutexHandle,
}

/// Thread-pool job for decoding one tier-1 code-block.
#[derive(Clone, Copy, Debug)]
pub struct T1CblkDecodeProcessingJob {
    pub whole_tile_decoding: bool,
    pub resno: u32,
    pub cblk: *mut tcd::opj_tcd_cblk_dec,
    pub band: *mut tcd::opj_tcd_band,
    pub tilec: *mut tcd::opj_tcd_tilecomp,
    /// Code-block style flags for this component.
    pub cblksty: u32,
    /// Region-of-interest shift for this component.
    pub roishift: i32,
    /// Quantization filter identifier for this component.
    pub qmfbid: u32,
    pub mustuse_cblkdatabuffer: bool,
    pub pret: NonNull<bool>,
    pub p_manager: NonNull<dyn event::EventReporter>,
    pub p_manager_mutex: thread::MutexHandle,
    pub check_pterm: bool,
    /// Part 2 extended dequantization of this band (T.801 Annexes C, D):
    /// deadzone adjustment nz and TCQ flag. None for Part 1 dequantization.
    pub p2q: Option<(f32, bool)>,
    /// Quantization step size of the code-block: the band's, or its
    /// precinct's with T.801 QPD / QPC.
    pub stepsize: f32,
}

/// Original C function: `opj_t1_clbl_decode_processor` (openjpeg/src/lib/openjp2/t1.c:1610).
///
/// # Safety
///
/// `payload` must be the `T1Decode` job built by `opj_t1_decode_cblks`: its raw pointers
/// (`cblk`, `band`, `tilec`, `pret`, `p_manager` and the mutex handle) must be valid for the duration of the call, the code-block and
/// its slice of the tile buffer must not be accessed by any other job or
/// thread meanwhile (shared state is only touched atomically or under the
/// mutex), and the submitter must wait for completion before freeing them.
pub(crate) unsafe fn opj_t1_clbl_decode_processor(payload: thread::ThreadJobPayload, tls: &mut thread::RustTls) {
    unsafe {
        let thread::ThreadJobPayload::T1Decode(job) = payload else {
            panic!("unexpected thread job payload for opj_t1_clbl_decode_processor");
        };
        let cblk = job.cblk;

        if !job.whole_tile_decoding {
            let cblk_w = ((*cblk).x1.wrapping_sub((*cblk).x0)) as u32;
            let cblk_h = ((*cblk).y1.wrapping_sub((*cblk).y0)) as u32;
            // Only allocate for geometries the code-block decoders accept
            // (they reject anything else, failing the job); a corrupt extent
            // must not turn into a huge allocation.
            let len = if cblk_w <= 1024 && cblk_h <= 1024 && cblk_w * cblk_h <= 4096 {
                (cblk_w * cblk_h) as usize
            } else {
                0
            };
            (*cblk).decoded_data_storage = vec![0; len];
            (*cblk).decoded_data = if (*cblk).decoded_data_storage.is_empty() {
                ptr::null_mut()
            } else {
                (*cblk).decoded_data_storage.as_mut_ptr()
            };
        } else if !(*cblk).decoded_data.is_null() {
            (*cblk).decoded_data_storage.clear();
            (*cblk).decoded_data = ptr::null_mut();
        }

        let resno = job.resno;
        let band = job.band;
        let tilec = job.tilec;
        // Other worker jobs read the same tile-component concurrently: only
        // take shared borrows of it (`as_ptr`, not `as_mut_ptr`).
        let tile_res =
            &(&(*tilec).resolutions_storage)[(*tilec).minimum_num_resolutions as usize - 1];
        let tile_w = (tile_res.x1 - tile_res.x0) as u32;
        let pret = pret_flag(job.pret);

        if !pret.load(Ordering::Relaxed) {
            return;
        }

        if thread::opj_tls_get(tls, OPJ_TLS_KEY_T1).is_none() {
            let new_t1 = T1::create(false);
            if thread::opj_tls_set(tls, OPJ_TLS_KEY_T1, new_t1).is_err() {
                let mut manager = job.p_manager;
                let _manager_guard = thread::lock_manager(job.p_manager_mutex);
                manager
                    .as_mut()
                    .emit(event::EventKind::Error, "Unable to set t1 handle as TLS");
                pret.store(false, Ordering::Relaxed);
                return;
            }
        }
        let t1 = thread::opj_tls_get(tls, OPJ_TLS_KEY_T1).expect("T1 TLS was just initialized");
        t1.mustuse_cblkdatabuffer = job.mustuse_cblkdatabuffer;

        let mut x = (*cblk).x0 - (*band).x0;
        let mut y = (*cblk).y0 - (*band).y0;
        if ((*band).bandno & 1) != 0 {
            // Shared borrow only: other jobs read the same resolutions.
            let pres = &(&(*tilec).resolutions_storage)[resno as usize - 1];
            x += pres.x1 - pres.x0;
        }
        if ((*band).bandno & 2) != 0 {
            // Shared borrow only: other jobs read the same resolutions.
            let pres = &(&(*tilec).resolutions_storage)[resno as usize - 1];
            y += pres.y1 - pres.y0;
        }
        if let Some((bx, by)) = (*band).p2_buf {
            // T.801 Annex F sub-band layout (p2wave::leaves).
            x = (*cblk).x0 - (*band).x0 + i64::from(bx);
            y = (*cblk).y0 - (*band).y0 + i64::from(by);
        }

        // T.801 Annex L: s_Min / s_Max of the code-block; it was coded with
        // s_Block = s_Max - s_Min more bit-planes (L-4), counted like the
        // Part 1 max-shift.
        let roi = (*band).p2_roi.as_deref().map(|m| {
            let (w, h) = (((*cblk).x1 - (*cblk).x0).max(0) as usize, ((*cblk).y1 - (*cblk).y0).max(0) as usize);
            let (lo, hi) = m.range(x.max(0) as usize, y.max(0) as usize, w, h);
            (m, lo, hi)
        });
        let roishift = match roi {
            Some((_, lo, hi)) => hi - lo,
            None => job.roishift,
        };

        // HT|MIXED tile-components hold HT and Part 1 code-blocks; t2 marks
        // the Part 1 ones (T.814 A.4), decoded without the HT style bits.
        let is_ht = (job.cblksty & J2K_CCP_CBLKSTY_HT) != 0 && !(*cblk).mixed_part1;
        // More bit-planes (with the RGN shift) than the 32-bit coder holds:
        // decode with i64 coefficients, descale the ROI there (the values
        // then fit again: the tile coder takes the wide path for blocks
        // whose own bit-planes do not), and copy them into the i32 buffer.
        let deep = !is_ht
            && roi.is_none()
            && job.roishift > 0
            && t1_wide::needs_deep_decode((*cblk).numbps, job.roishift as u32);
        let decode_result = if deep {
            let w = ((*cblk).x1.wrapping_sub((*cblk).x0)) as u32;
            let h = ((*cblk).y1.wrapping_sub((*cblk).y0)) as u32;
            let mut wide = Vec::new();
            match t1_wide::decode_cblk(
                t1,
                &*cblk,
                (*band).bandno,
                job.roishift as u32,
                job.cblksty & !(J2K_CCP_CBLKSTY_HT | J2K_CCP_CBLKSTY_HTMIXED),
                &mut wide,
            ) {
                Ok(info) if t1.allocate_buffers_line_1451(w, h) => {
                    let dst = if (*cblk).decoded_data.is_null() {
                        t1.data
                    } else {
                        (*cblk).decoded_data
                    };
                    for (i, &v) in wide.iter().enumerate() {
                        *dst.add(i) = v.clamp(i64::from(i32::MIN + 1), i64::from(i32::MAX)) as i32;
                    }
                    if job.check_pterm && (info.pterm_remaining_bytes || info.pterm_synthesized) {
                        let _manager_guard = thread::lock_manager(job.p_manager_mutex);
                        let mut manager = job.p_manager;
                        manager.as_mut().emit(
                            event::EventKind::Warning,
                            if info.pterm_remaining_bytes {
                                "PTERM check failure: remaining bytes in code block"
                            } else {
                                "PTERM check failure: synthesized markers read"
                            },
                        );
                    }
                    Ok(())
                }
                _ => Err(T1DecodeError::CodeBlockDecodeFailed),
            }
        } else if is_ht {
            if ht_dec::opj_t1_ht_decode_cblk(
                t1,
                &mut *cblk,
                (*band).bandno,
                roishift as u32,
                job.cblksty,
                job.p_manager,
                job.p_manager_mutex,
                job.check_pterm,
            ) {
                Ok(())
            } else {
                Err(T1DecodeError::CodeBlockDecodeFailed)
            }
        } else {
            t1.decode_cblk(
                &mut *cblk,
                (*band).bandno,
                roishift as u32,
                job.cblksty & !(J2K_CCP_CBLKSTY_HT | J2K_CCP_CBLKSTY_HTMIXED),
                job.p_manager,
                job.p_manager_mutex,
                job.check_pterm,
            )
        };
        if decode_result.is_err() {
            pret.store(false, Ordering::Relaxed);
            return;
        }

        let mut datap = if !(*cblk).decoded_data.is_null() {
            (*cblk).decoded_data
        } else {
            t1.data
        };
        let cblk_w = t1.w;
        let cblk_h = t1.h;

        if let Some((m, lo, _)) = roi {
            // L-2 / L-3 with s(u, v) = s_Max - max_i(s_i M_i(u, v)): the
            // magnitude moves s_Block - s(u, v) bit-planes down.
            for j in 0..cblk_h {
                for i in 0..cblk_w {
                    let k = m.at((x + i64::from(i)) as usize, (y + i64::from(j)) as usize) - lo;
                    if k > 0 {
                        let p = datap.add((j * cblk_w + i) as usize);
                        let val = *p;
                        let mag = if k >= 31 { 0 } else { val.wrapping_abs() >> k };
                        *p = if val < 0 { -mag } else { mag };
                    }
                }
            }
        } else if job.roishift != 0 && !deep {
            if job.roishift >= 31 {
                let mut j = 0;
                while j < cblk_h {
                    let mut i = 0;
                    while i < cblk_w {
                        *datap.add((j * cblk_w + i) as usize) = 0;
                        i += 1;
                    }
                    j += 1;
                }
            } else {
                let thresh: i32 = 1 << job.roishift;
                let mut j = 0;
                while j < cblk_h {
                    let mut i = 0;
                    while i < cblk_w {
                        let p = datap.add((j * cblk_w + i) as usize);
                        let val = *p;
                        // `wrapping_abs`: i32::MIN must not panic (debug).
                        let mut mag = val.wrapping_abs();
                        if mag >= thresh {
                            mag >>= job.roishift;
                            *p = if val < 0 { -mag } else { mag };
                        }
                        i += 1;
                    }
                    j += 1;
                }
            }
        }

        // A zero-area code-block (an empty band or precinct projection, e.g.
        // a high-pass band with no rows) has nothing to copy out, and its
        // offset can lie past the end of the tile buffer: computing that
        // pointer (as the C code does) would already be out of bounds.
        if cblk_w == 0 || cblk_h == 0 {
            return;
        }

        debug_assert!(!(*cblk).decoded_data.is_null() || !(*tilec).data.is_null());

        // Part 2 extended dequantization: reconstruct into `datap` as f32
        // bit patterns, copied out below instead of the Part 1 scaling.
        let p2_dequantized = match job.p2q {
            Some((nz, tcq)) if job.qmfbid != 1 => {
                let passes: u32 = (*cblk)
                    .segs_storage
                    .iter()
                    .take((*cblk).real_num_segs as usize)
                    .map(|seg| seg.real_num_passes)
                    .sum();
                let full = roishift == 0
                    && (*cblk).numbps > 0
                    && passes >= 3 * (*cblk).numbps - 2;
                let data = core::slice::from_raw_parts_mut(datap, (cblk_w * cblk_h) as usize);
                crate::part2::dequant_cblk(data, cblk_w as usize, nz, tcq, full, job.stepsize);
                true
            }
            _ => false,
        };

        if !(*cblk).decoded_data.is_null() {
            let cblk_size = cblk_w * cblk_h;
            if job.qmfbid == 1 {
                let mut i = 0;
                while i < cblk_size {
                    *datap.add(i as usize) /= 2;
                    i += 1;
                }
            } else if !p2_dequantized {
                let stepsize = 0.5f32 * job.stepsize;
                // Contiguous `decoded_data` block: dequantize in place, storing
                // each `(sample as f32) * stepsize` as its f32 bit pattern back
                // into the i32 buffer. Matches the C SSE2 path in
                // `opj_t1_clbl_decode_processor`.
                let data = core::slice::from_raw_parts_mut(datap, cblk_size as usize);
                t1_dequant_stepsize(data, stepsize);
            }
        } else if job.qmfbid == 1 {
            let tiledp = (*tilec).data.add(
                (y as usize)
                    .wrapping_mul(tile_w as usize)
                    .wrapping_add(x as usize),
            );
            let w = cblk_w as usize;
            let mut j = 0;
            while j < cblk_h {
                // Copy-and-halve one row: reconstruct the row-major source row
                // (stride `cblk_w`) and the tile destination row (stride
                // `tile_w`) as slices; they address disjoint buffers. The helper
                // dispatches to avx512f/avx2/scalar, all bit-exact with `tmp/2`.
                let src = core::slice::from_raw_parts(datap.add((j * cblk_w) as usize), w);
                let dst = core::slice::from_raw_parts_mut(
                    tiledp.add((j as usize).wrapping_mul(tile_w as usize)),
                    w,
                );
                t1_halve_row(src, dst, w);
                j += 1;
            }
        } else {
            let stepsize = 0.5f32 * job.stepsize;
            let mut tiledp = (*tilec).data.add(
                (y as usize)
                    .wrapping_mul(tile_w as usize)
                    .wrapping_add(x as usize),
            ) as *mut f32;
            let mut j = 0;
            while j < cblk_h {
                let mut tiledp2 = tiledp;
                let mut i = 0;
                while i < cblk_w {
                    *tiledp2 = if p2_dequantized {
                        f32::from_bits(*datap as u32)
                    } else {
                        (*datap as f32) * stepsize
                    };
                    datap = datap.add(1);
                    tiledp2 = tiledp2.add(1);
                    i += 1;
                }
                // May step past the end of the tile buffer after the last row
                // (never dereferenced there), so it must not use in-bounds `add`.
                tiledp = tiledp.wrapping_add(tile_w as usize);
                j += 1;
            }
        }
    }
}

/// Original C function: `opj_t1_decode_cblks` (openjpeg/src/lib/openjp2/t1.c:1872).
/// # Invariants
///
/// `tilec` is derived internally as a raw pointer into `tcd`'s owned tile-
/// component array (`tcd.tcd_image.tiles.comps[compno]`); it aliases `tcd`, so
/// the body accesses it and the other `tcd` sub-objects (tcp, thread pool)
/// through raw pointers rather than overlapping `&mut` borrows. `compno` must be
/// a valid component index for the current tile — guaranteed by the caller loop.
pub fn opj_t1_decode_cblks(
    tcd: &mut tcd::opj_tcd,
    pret: NonNull<bool>,
    compno: u32,
    cblksty: u32,
    roishift: i32,
    qmfbid: u32,
    p_manager: NonNull<dyn event::EventReporter>,
    p_manager_mutex: thread::MutexHandle,
    check_pterm: bool,
) {
    unsafe {
        // `tilec` points into tcd-owned data (see # Safety); disjoint from the
        // tcd.tcp / thread_pool sub-objects the body also touches.
        if compno as usize >= (*(*tcd.tcd_image).tiles).comps.len() {
            pret_flag(pret).store(false, Ordering::Relaxed);
            return;
        }
        let tilec: *mut tcd::opj_tcd_tilecomp = (*(*tcd.tcd_image).tiles)
            .comps
            .as_mut_ptr()
            .add(compno as usize);
        // `pret` and `p_manager` are created once by the caller (tcd
        // `t1_decode`) before its component loop and shared by every job of
        // every component; the caller waits for all jobs before they die.
        let pret_handle = pret;
        // Jobs already submitted may clear the flag concurrently.
        let pret_atomic = pret_flag(pret_handle);
        let tp = tcd.thread_pool;

        // Worker jobs read the resolution/band/precinct structures through raw
        // pointers while this loop is still running; only take shared borrows
        // here (`as_ptr`), never `&mut`, so the accesses do not alias a unique
        // borrow. The band pointer is only ever read by the jobs.
        // Step-size index of the first band of the resolution: sub-bands are
        // numbered in resolution order (T.800 A.6.4), with the band count of
        // each resolution (1, 2 or 3 with a T.801 DFS decomposition).
        let mut step_base = 0usize;
        let mut resno = 0;
        while resno < (*tilec).minimum_num_resolutions {
            let res = (*tilec).resolutions_storage.as_ptr().add(resno as usize);
            let res_step_base = step_base;
            step_base += (*res).numbands as usize;
            let mut bandno = 0;
            while bandno < (*res).numbands {
                let band = (*res).bands.as_ptr().add(bandno as usize) as *mut tcd::opj_tcd_band;
                let tccps: &[crate::j2k::opj_tccp] = &(*tcd.tcp).tccps_storage;
                let band_p2q = tccps
                    .get(compno as usize)
                    .and_then(|tccp| tccp.p2q.as_deref())
                    .map(|q| (q.nz_for(res_step_base + bandno as usize), q.tcq));
                let mut precno = 0;
                while precno < (*res).pw * (*res).ph {
                    let precinct = (*band).precincts_storage.as_ptr().add(precno as usize);

                    if !tcd::opj_tcd_is_subband_area_of_interest(
                        &*tcd.tcp,
                        &*tcd.image,
                        &*(*tcd.tcd_image).tiles,
                        tcd.win_x0,
                        tcd.win_y0,
                        tcd.win_x1,
                        tcd.win_y1,
                        (*tilec).compno,
                        resno,
                        (*band).bandno,
                        (*precinct).x0 as u32,
                        (*precinct).y0 as u32,
                        (*precinct).x1 as u32,
                        (*precinct).y1 as u32,
                    ) {
                        let mut cblkno = 0;
                        while cblkno < (*precinct).cw * (*precinct).ch {
                            let cblk = match (*precinct).cblks {
                                tcd::TcdCblks::Dec(cblks) => cblks.add(cblkno as usize),
                                _ => { pret_atomic.store(false, Ordering::Relaxed); return; }
                            };
                            if !(*cblk).decoded_data.is_null() {
                                (*cblk).decoded_data_storage.clear();
                                (*cblk).decoded_data = ptr::null_mut();
                            }
                            cblkno += 1;
                        }
                        precno += 1;
                        continue;
                    }

                    let mut cblkno = 0;
                    while cblkno < (*precinct).cw * (*precinct).ch {
                        let cblk = match (*precinct).cblks {
                            tcd::TcdCblks::Dec(cblks) => cblks.add(cblkno as usize),
                            _ => { pret_atomic.store(false, Ordering::Relaxed); return; }
                        };
                        if !tcd::opj_tcd_is_subband_area_of_interest(
                            &*tcd.tcp,
                            &*tcd.image,
                            &*(*tcd.tcd_image).tiles,
                            tcd.win_x0,
                            tcd.win_y0,
                            tcd.win_x1,
                            tcd.win_y1,
                            (*tilec).compno,
                            resno,
                            (*band).bandno,
                            (*cblk).x0 as u32,
                            (*cblk).y0 as u32,
                            (*cblk).x1 as u32,
                            (*cblk).y1 as u32,
                        ) {
                            if !(*cblk).decoded_data.is_null() {
                                (*cblk).decoded_data_storage.clear();
                                (*cblk).decoded_data = ptr::null_mut();
                            }
                            cblkno += 1;
                            continue;
                        }

                        if !tcd.whole_tile_decoding {
                            let cblk_w = ((*cblk).x1.wrapping_sub((*cblk).x0)) as u32;
                            let cblk_h = ((*cblk).y1.wrapping_sub((*cblk).y0)) as u32;
                            if !(*cblk).decoded_data.is_null() {
                                cblkno += 1;
                                continue;
                            }
                            if cblk_w == 0 || cblk_h == 0 {
                                cblkno += 1;
                                continue;
                            }
                        }

                        let job = Box::new(T1CblkDecodeProcessingJob {
                            whole_tile_decoding: tcd.whole_tile_decoding,
                            resno,
                            cblk,
                            band,
                            tilec,
                            cblksty,
                            roishift,
                            qmfbid,
                            p2q: band_p2q,
                            stepsize: (*precinct).p2_quant.map_or((*band).stepsize, |q| q.0),
                            mustuse_cblkdatabuffer: thread::opj_thread_pool_get_thread_count(
                                tp.map(|tp| tp.as_ref()),
                            ) > 1,
                            pret: pret_handle,
                            p_manager,
                            p_manager_mutex,
                            check_pterm,
                        });
                        if thread::opj_thread_pool_submit_job(
                            tp.map(|mut tp| tp.as_mut()),
                            opj_t1_clbl_decode_processor,
                            thread::ThreadJobPayload::T1Decode(job),
                        )
                        .is_err()
                        {
                            // A dropped job would leave its code-block zeroed
                            // while the decode reports success.
                            pret_atomic.store(false, Ordering::Relaxed);
                            return;
                        }
                        if !pret_atomic.load(Ordering::Relaxed) {
                            return;
                        }
                        cblkno += 1;
                    }
                    precno += 1;
                }
                bandno += 1;
            }
            resno += 1;
        }
    }
}

impl T1 {
    /// Original C function: `opj_t1_decode_cblk` (openjpeg/src/lib/openjp2/t1.c:1998).
    pub fn decode_cblk(
        &mut self,
        cblk: &mut tcd::opj_tcd_cblk_dec,
        orient: u32,
        roishift: u32,
        cblksty: u32,
        p_manager: NonNull<dyn event::EventReporter>,
        p_manager_mutex: thread::MutexHandle,
        check_pterm: bool,
    ) -> Result<(), T1DecodeError> {
        let t1 = self;
        let cblk: *mut tcd::opj_tcd_cblk_dec = cblk;
        unsafe {
            let mut bpno_plus_one: i32;
            let mut passtype: u32;
            let mut cblkdataindex: u32 = 0;
            let mut original_t1_data: *mut i32 = ptr::null_mut();

            t1.mqc.lut_ctxno_zc_orient = orient;

            if !t1.allocate_buffers_line_1451(
                ((*cblk).x1.wrapping_sub((*cblk).x0)) as u32,
                ((*cblk).y1.wrapping_sub((*cblk).y0)) as u32,
            ) {
                return Err(T1DecodeError::CodeBlockDecodeFailed);
            }

            // C: `(OPJ_INT32)(roishift + cblk->numbps)` with unsigned wrap.
            // `numbps` may be "negative" (wrapped) for corrupt MSB counts.
            bpno_plus_one = roishift.wrapping_add((*cblk).numbps) as i32;
            if bpno_plus_one >= 31 {
                let _manager_guard = thread::lock_manager(p_manager_mutex);
                let mut manager = p_manager;
                manager.as_mut().emit(
                    event::EventKind::Warning,
                    "opj_t1_decode_cblk(): unsupported bpno_plus_one >= 31",
                );
                return Err(T1DecodeError::UnsupportedBitPlane);
            }
            passtype = 2;

            t1.mqc.resetstates();
            t1.mqc.setstate(T1_CTXNO_UNI, 0, 46);
            t1.mqc.setstate(T1_CTXNO_AGG, 0, 3);
            t1.mqc.setstate(T1_CTXNO_ZC, 0, 4);

            if (*cblk).corrupted {
                debug_assert!((*cblk).numchunks == 0);
                return Ok(());
            }

            // Bounds-checked views of the chunk/segment tables (the counts come
            // from t2 and must never exceed the backing storage).
            let numchunks = ((*cblk).numchunks as usize).min((*cblk).chunks_storage.len());
            let chunks = &(&(*cblk).chunks_storage)[..numchunks];
            let numsegs = ((*cblk).real_num_segs as usize).min((*cblk).segs_storage.len());

            // Total code-block byte count; overflow means a corrupt stream.
            let Some(cblk_len) = chunks
                .iter()
                .try_fold(0u32, |acc, chunk| acc.checked_add(chunk.len))
                .filter(|len| len.checked_add(OPJ_COMMON_CBLK_DATA_EXTRA).is_some())
            else {
                // Corrupt chunk table: leave the code-block zeroed (tolerant,
                // like the C handling of corrupted code-blocks).
                return Ok(());
            };
            // The segments are decoded back to back out of the concatenated
            // chunk data; their total length must not exceed it, otherwise the
            // MQ decoder (and its 0xFF sentinel writes) would run past the
            // buffer. t2 guarantees equality for well-formed streams.
            let segs_len = (&(*cblk).segs_storage)[..numsegs]
                .iter()
                .try_fold(0u32, |acc, seg| acc.checked_add(seg.len));
            if segs_len.is_none_or(|len| len > cblk_len) {
                let _manager_guard = thread::lock_manager(p_manager_mutex);
                let mut manager = p_manager;
                manager.as_mut().emit(
                    event::EventKind::Warning,
                    "opj_t1_decode_cblk(): segment lengths exceed code-block data",
                );
                // Leave the code-block zeroed rather than failing the decode.
                return Ok(());
            }

            // Buffer holding the code-block bytes, followed by at least
            // OPJ_COMMON_CBLK_DATA_EXTRA writable bytes (used for the MQ
            // decoder's temporary 0xFF sentinels).
            //
            // Unlike the C code, a single chunk is never decoded in place in
            // the tile codestream buffer: the chunk pointers are derived from
            // a shared `&[u8]` (writing the sentinels through them would be
            // UB), and they only cover the chunk bytes themselves, not the
            // spare bytes after the tile data. The copy is cheap compared
            // to MQ decoding and yields identical results (the decoder never
            // reads past the sentinels of a segment).
            let cblkdata: *mut u8 = if numchunks > 0 {
                let needed = (cblk_len + OPJ_COMMON_CBLK_DATA_EXTRA) as usize;
                if needed > t1.cblkdatabuffer.len() {
                    t1.cblkdatabuffer.resize(needed, 0);
                    t1.cblkdatabuffersize = needed as u32;
                }
                let mut off = 0usize;
                for chunk in chunks {
                    let len = chunk.len as usize;
                    if len == 0 {
                        // Nothing to copy; `data` may be null (a default
                        // chunk), which `from_raw_parts` forbids even for 0.
                        continue;
                    }
                    // SAFETY: each chunk borrows `len` readable bytes of the
                    // tile codestream buffer (set up by t2); the destination
                    // range is in bounds since `off + len <= cblk_len`.
                    let src = core::slice::from_raw_parts(chunk.data, len);
                    t1.cblkdatabuffer[off..off + len].copy_from_slice(src);
                    off += len;
                }
                t1.cblkdatabuffer.as_mut_ptr()
            } else {
                return Ok(());
            };

            if !(*cblk).decoded_data.is_null() {
                original_t1_data = t1.data;
                t1.data = (*cblk).decoded_data;
            }

            let mut pterm_has_remaining_bytes = false;
            let mut segno = 0;
            while segno < numsegs {
                let seg = (*cblk).segs_storage.as_mut_ptr().add(segno);
                // T.800 D.6: the bypass starts with the fifth bit-plane coded
                // in the code-block, which (with an RGN shift, H.1) is
                // `roishift + numbps - 4`. C compares with `numbps - 4` and so
                // misdecodes bypass code-blocks of an ROI component.
                let type_ = if bpno_plus_one
                    <= (roishift.wrapping_add((*cblk).numbps) as i32).wrapping_sub(4)
                    && passtype < 2
                    && (cblksty & J2K_CCP_CBLKSTY_LAZY) != 0
                {
                    T1_TYPE_RAW
                } else {
                    T1_TYPE_MQ
                };

                // SAFETY: `cblkdataindex + seg.len <= cblk_len` (checked above
                // against the sum of all segment lengths), and `cblkdata` has
                // `cblk_len + OPJ_COMMON_CBLK_DATA_EXTRA` accessible bytes. The
                // MQ decoder stores raw pointers into this slice; they are only
                // dereferenced until `finish_dec` below, while the slice is
                // live, and the MQ cursor never moves past
                // `seg.len + OPJ_COMMON_CBLK_DATA_EXTRA - 1` (see `mqc::Mqc`).
                let segment_buffer = core::slice::from_raw_parts_mut(
                    cblkdata.add(cblkdataindex as usize),
                    ((*seg).len + OPJ_COMMON_CBLK_DATA_EXTRA) as usize,
                );
                if type_ == T1_TYPE_RAW {
                    t1.mqc.raw_init_dec(segment_buffer, (*seg).len);
                } else {
                    t1.mqc.init_dec(segment_buffer, (*seg).len);
                }
                cblkdataindex = cblkdataindex.wrapping_add((*seg).len);

                let mut passno = 0;
                while passno < (*seg).real_num_passes && bpno_plus_one >= 1 {
                    if passtype == 0 {
                        if type_ == T1_TYPE_RAW {
                            t1.dec_sigpass_raw(bpno_plus_one, cblksty as i32);
                        } else {
                            t1.dec_sigpass_mqc(bpno_plus_one, cblksty as i32);
                        }
                    } else if passtype == 1 {
                        if type_ == T1_TYPE_RAW {
                            t1.dec_refpass_raw(bpno_plus_one);
                        } else {
                            t1.dec_refpass_mqc(bpno_plus_one);
                        }
                    } else {
                        t1.dec_clnpass(bpno_plus_one, cblksty as i32);
                    }

                    if (cblksty & J2K_CCP_CBLKSTY_RESET) != 0 && type_ == T1_TYPE_MQ {
                        t1.mqc.resetstates();
                        t1.mqc.setstate(T1_CTXNO_UNI, 0, 46);
                        t1.mqc.setstate(T1_CTXNO_AGG, 0, 3);
                        t1.mqc.setstate(T1_CTXNO_ZC, 0, 4);
                    }
                    passtype += 1;
                    if passtype == 3 {
                        passtype = 0;
                        bpno_plus_one -= 1;
                    }
                    passno += 1;
                }

                let segment_end = segment_buffer.as_ptr() as usize + (*seg).len as usize;
                pterm_has_remaining_bytes = t1.mqc.cursor_addr().wrapping_add(2) < segment_end;
                t1.mqc.finish_dec(segment_buffer, (*seg).len);
                segno += 1;
            }

            if check_pterm {
                if pterm_has_remaining_bytes {
                    let _manager_guard = thread::lock_manager(p_manager_mutex);
                    let mut manager = p_manager;
                    manager.as_mut().emit(
                        event::EventKind::Warning,
                        "PTERM check failure: remaining bytes in code block",
                    );
                } else if t1.mqc.end_of_byte_stream_counter > 2 {
                    let _manager_guard = thread::lock_manager(p_manager_mutex);
                    let mut manager = p_manager;
                    manager.as_mut().emit(
                        event::EventKind::Warning,
                        "PTERM check failure: synthesized markers read",
                    );
                }
            }

            if !(*cblk).decoded_data.is_null() {
                t1.data = original_t1_data;
            }

            Ok(())
        }
    }
}

/// Original C function: `opj_t1_cblk_encode_processor` (openjpeg/src/lib/openjp2/t1.c:2206).
///
/// # Safety
///
/// `payload` must be the `T1Encode` job built by `opj_t1_encode_cblks`: its raw pointers
/// (`cblk`, `band`, `tilec`, `tile_distortion`, `mct_norms` (`mct_numcomps` entries), `pret` and the mutex handle) must be valid for the duration of the call, the code-block and
/// its slice of the tile buffer must not be accessed by any other job or
/// thread meanwhile (shared state is only touched atomically or under the
/// mutex), and the submitter must wait for completion before freeing them.
pub(crate) unsafe fn opj_t1_cblk_encode_processor(payload: thread::ThreadJobPayload, tls: &mut thread::RustTls) {
    unsafe {
        let thread::ThreadJobPayload::T1Encode(job) = payload else {
            panic!("unexpected thread job payload for opj_t1_cblk_encode_processor");
        };
        let cblk = job.cblk;
        let band = job.band;
        let tilec = job.tilec;
        let resno = job.resno;
        let tile_w = ((*tilec).x1 - (*tilec).x0) as u32;
        let mut x = (*cblk).x0 - (*band).x0;
        let mut y = (*cblk).y0 - (*band).y0;

        let pret = pret_flag(job.pret);
        if !pret.load(Ordering::Relaxed) {
            return;
        }

        if thread::opj_tls_get(tls, OPJ_TLS_KEY_T1).is_none() {
            let new_t1 = T1::create(true);
            if thread::opj_tls_set(tls, OPJ_TLS_KEY_T1, new_t1).is_err() {
                pret.store(false, Ordering::Relaxed);
                return;
            }
        }
        let t1 = thread::opj_tls_get(tls, OPJ_TLS_KEY_T1).expect("T1 TLS was just initialized");

        if ((*band).bandno & 1) != 0 {
            // Shared borrow only: other jobs read the same resolutions.
            let pres = &(&(*tilec).resolutions_storage)[resno as usize - 1];
            x += pres.x1 - pres.x0;
        }
        if ((*band).bandno & 2) != 0 {
            // Shared borrow only: other jobs read the same resolutions.
            let pres = &(&(*tilec).resolutions_storage)[resno as usize - 1];
            y += pres.y1 - pres.y0;
        }
        if let Some((bx, by)) = (*band).p2_buf {
            // T.801 Annex F sub-band layout (p2wave::leaves).
            x = (*cblk).x0 - (*band).x0 + i64::from(bx);
            y = (*cblk).y0 - (*band).y0 + i64::from(by);
        }

        if !t1.allocate_buffers_line_1451(
            ((*cblk).x1.wrapping_sub((*cblk).x0)) as u32,
            ((*cblk).y1.wrapping_sub((*cblk).y0)) as u32,
        ) {
            pret.store(false, Ordering::Relaxed);
            return;
        }

        let cblk_w = t1.w;
        // A zero-area code-block (empty band / precinct projection) has
        // nothing to copy in (`encode_cblk` below still records zero passes),
        // and its offset can lie past the end of the tile buffer: make the
        // copy loops empty and only form the pointer with wrapping arithmetic
        // (it is dereferenced only for a non-empty block, where it is in
        // bounds).
        let cblk_h = if cblk_w == 0 { 0 } else { t1.h };
        let tiledp = (*tilec).data.wrapping_add(
            (y as usize)
                .wrapping_mul(tile_w as usize)
                .wrapping_add(x as usize),
        );

        if job.qmfbid == 1 {
            let tiledp_u = tiledp as *mut u32;
            let mut t1data = t1.data as *mut u32;
            let w = cblk_w as usize;
            let mut j: u32 = 0;
            while j < (cblk_h & !3u32) {
                // Natural->zigzag convert of a 4-row group: reconstruct the four
                // source rows (each `cblk_w` wide, `tile_w`-strided) and the
                // `4*cblk_w` output block as slices, then dispatch to
                // avx512f/avx2/scalar (all bit-exact with the scalar shift).
                let r0 = core::slice::from_raw_parts(tiledp_u.add((j * tile_w) as usize), w);
                let r1 = core::slice::from_raw_parts(tiledp_u.add(((j + 1) * tile_w) as usize), w);
                let r2 = core::slice::from_raw_parts(tiledp_u.add(((j + 2) * tile_w) as usize), w);
                let r3 = core::slice::from_raw_parts(tiledp_u.add(((j + 3) * tile_w) as usize), w);
                let out = core::slice::from_raw_parts_mut(t1data, 4 * w);
                t1_encode_transpose4(r0, r1, r2, r3, out, w);
                t1data = t1data.add(4 * w);
                j += 4;
            }
            if j < cblk_h {
                let mut i: u32 = 0;
                while i < cblk_w {
                    let mut k = j;
                    while k < cblk_h {
                        *t1data = *tiledp_u.add((k * tile_w + i) as usize) << T1_NMSEDEC_FRACBITS;
                        t1data = t1data.add(1);
                        k += 1;
                    }
                    i += 1;
                }
            }
        } else {
            let tiledp_f = tiledp as *mut f32;
            let mut t1data = t1.data;
            let mut j: u32 = 0;
            while j < (cblk_h & !3u32) {
                let mut i: u32 = 0;
                while i < cblk_w {
                    *t1data.add(0) = opj_includes::opj_lrintf(
                        (*tiledp_f.add((j * tile_w + i) as usize) * (1.0f32 / job.stepsize))
                            * (1 << T1_NMSEDEC_FRACBITS) as f32,
                    ) as i32;
                    *t1data.add(1) = opj_includes::opj_lrintf(
                        (*tiledp_f.add(((j + 1) * tile_w + i) as usize) * (1.0f32 / job.stepsize))
                            * (1 << T1_NMSEDEC_FRACBITS) as f32,
                    ) as i32;
                    *t1data.add(2) = opj_includes::opj_lrintf(
                        (*tiledp_f.add(((j + 2) * tile_w + i) as usize) * (1.0f32 / job.stepsize))
                            * (1 << T1_NMSEDEC_FRACBITS) as f32,
                    ) as i32;
                    *t1data.add(3) = opj_includes::opj_lrintf(
                        (*tiledp_f.add(((j + 3) * tile_w + i) as usize) * (1.0f32 / job.stepsize))
                            * (1 << T1_NMSEDEC_FRACBITS) as f32,
                    ) as i32;
                    t1data = t1data.add(4);
                    i += 1;
                }
                j += 4;
            }
            if j < cblk_h {
                let mut i: u32 = 0;
                while i < cblk_w {
                    let mut k = j;
                    while k < cblk_h {
                        *t1data = opj_includes::opj_lrintf(
                            (*tiledp_f.add((k * tile_w + i) as usize) * (1.0f32 / job.stepsize))
                                * (1 << T1_NMSEDEC_FRACBITS) as f32,
                        ) as i32;
                        t1data = t1data.add(1);
                        k += 1;
                    }
                    i += 1;
                }
            }
        }

        // T.801 Annexes C / D: deadzone / trellis coded quantization of
        // the irreversible coefficients (t1.data is in scan order).
        if let (Some((nz, tcq)), 0) = (job.p2q, job.qmfbid) {
            let n = cblk_w as usize * cblk_h as usize;
            let data = core::slice::from_raw_parts_mut(t1.data, n);
            crate::part2::quant_cblk_enc(data, T1_NMSEDEC_FRACBITS as u32, nz, tcq);
        }

        // T.801 Annex L (L.2.1, informative): coefficients move
        // s_Max - s(u, v) = map - s_Min bit-planes up (L-5 / L-7); the
        // code-block is coded with s_Block more bit-planes and its zero
        // bit-planes counted from M_b (as the decoder's max-shift).
        t1.roi_extra = 0;
        if let Some(m) = (*band).p2_roi.as_deref() {
            let (lo, hi) = m.range(x as usize, y as usize, cblk_w as usize, cblk_h as usize);
            t1.roi_extra = (hi - lo) as u32;
            if hi > lo {
                let w = cblk_w as usize;
                let h = cblk_h as usize;
                let full = h & !3;
                let data = core::slice::from_raw_parts_mut(t1.data, w * h);
                for row in 0..h {
                    for i in 0..w {
                        let k = m.at(x as usize + i, y as usize + row) - lo;
                        if k <= 0 {
                            continue;
                        }
                        let idx = if row < full {
                            (row / 4) * 4 * w + i * 4 + row % 4
                        } else {
                            full * w + i * (h - full) + (row - full)
                        };
                        data[idx] = data[idx].wrapping_shl(k as u32);
                    }
                }
            }
        }

        // Reconstruct the (thread-shared) mct_norms raw pointer as a slice for
        // the now-safe encode_cblk; empty == the C NULL case.
        let mct_norms: &[f64] = if job.mct_norms.is_null() {
            &[]
        } else {
            core::slice::from_raw_parts(job.mct_norms, job.mct_numcomps as usize)
        };
        let cumwmsedec = if (job.cblksty & J2K_CCP_CBLKSTY_HT) != 0 {
            match t1.encode_cblk_ht(
                &mut *cblk,
                (*band).bandno,
                job.compno,
                (*tilec).numresolutions - 1 - resno,
                job.qmfbid,
                job.stepsize as f64,
                job.cblksty,
                job.tile_numcomps,
                mct_norms,
                job.mct_numcomps,
                job.ht_all_sets,
            ) {
                Some(d) => d,
                None => {
                    pret.store(false, Ordering::Relaxed);
                    return;
                }
            }
        } else {
            t1.encode_cblk(
                &mut *cblk,
                (*band).bandno,
                job.compno,
                (*tilec).numresolutions - 1 - resno,
                job.qmfbid,
                job.stepsize as f64,
                job.cblksty,
                job.tile_numcomps,
                mct_norms,
                job.mct_numcomps,
            )
        };
        if (*cblk).numbps != 0 {
            // Zero bit-planes are signalled relative to M_b (Annex L).
            (*cblk).numbps -= t1.roi_extra.min((*cblk).numbps);
        }
        // Rate allocation (Annex L.2.1 leaves it to the encoder): the
        // distortion estimates of a code-block include 4^(map - s_Min)
        // through the scaling; 4^s_Min more weighs every coefficient by
        // 4^map, so that ROI coefficients precede the background in all
        // code-blocks alike.
        let mut cumwmsedec = cumwmsedec;
        if let Some(m) = (*band).p2_roi.as_deref() {
            let (lo, _) = m.range(x as usize, y as usize, cblk_w as usize, cblk_h as usize);
            if lo > 0 {
                let f = 4f64.powi(lo.min(500));
                for p in (*cblk).passes_storage.iter_mut().take((*cblk).totalpasses as usize) {
                    p.distortiondec *= f;
                }
                cumwmsedec *= f;
            }
        }
        let _distortion_guard = thread::lock_manager(job.mutex);
        *job.tile_distortion.as_ptr() += cumwmsedec;
    }
}

/// Original C function: `opj_t1_encode_cblks` (openjpeg/src/lib/openjp2/t1.c:2452).
pub fn opj_t1_encode_cblks(
    tp: Option<NonNull<thread::RustThreadPool>>,
    tile: &mut tcd::opj_tcd_tile,
    tcp: &j2k::opj_tcp,
    mct_norms: &[f64],
    mct_numcomps: u32,
    ht_all_sets: bool,
) -> bool {
    // `mct_norms` is stored in the (thread-shared) job as a raw ptr + count and
    // reconstructed at the processor; it outlives the pool wait below.
    // Store NULL for an empty (no-MCT) slice so the thread processor's is_null()
    // check matches C — an empty slice's as_ptr() is dangling-but-non-null.
    let mct_norms_ptr = if mct_norms.is_empty() {
        core::ptr::null()
    } else {
        mct_norms.as_ptr()
    };
    unsafe {
        let mut ret = true;
        tile.distotile = 0.0;
        // Raw handles shared with the worker jobs are created once, up front,
        // and `ret` / `tile.distotile` are not touched through their original
        // places again until all jobs have completed (creating fresh `&mut`
        // borrows of them while jobs run would alias the jobs' accesses).
        let tile_distortion = NonNull::from(&mut tile.distotile);
        let pret_handle = NonNull::from(&mut ret);
        let mutex = thread::RustMutex::default();
        // SAFETY: the wait guard below waits for every job holding the
        // handle before `mutex` is dropped.
        let mutex_handle = thread::MutexHandle::new(&mutex);
        let numcomps = tile.numcomps;
        // Bounds-checked: the raw `tcp.tccps` pointer may be stale.
        let Some(tccps) = tcp.tccps_storage.get(..numcomps as usize) else {
            return false;
        };
        if tile.comps.len() < numcomps as usize {
            return false;
        }
        let comps = tile.comps.as_mut_ptr();

        /// Waits for all queued pool jobs when dropped, including on unwind:
        /// the jobs hold raw pointers to `ret`, `mutex` and `tile.distotile`.
        struct WaitOnDrop(Option<NonNull<thread::RustThreadPool>>);
        impl Drop for WaitOnDrop {
            fn drop(&mut self) {
                // SAFETY: the pool is owned by the codec and outlives this call.
                thread::opj_thread_pool_wait_completion(self.0.map(|tp| unsafe { tp.as_ref() }), 0);
            }
        }
        // Declared after everything the jobs borrow, so it drops first.
        let wait_guard = WaitOnDrop(tp);
        // Discard a stale flag from an earlier operation.
        let _ = thread::opj_thread_pool_take_job_panicked(tp.map(|tp| tp.as_ref()));

        let mut compno: u32 = 0;
        while compno < numcomps {
            let tilec = comps.add(compno as usize);
            let tccp = &tccps[compno as usize];

            let mut resno: u32 = 0;
            let mut step_base = 0usize;
            while resno < (*tilec).numresolutions {
                // Shared borrows only: running jobs read these structures.
                let res = (*tilec).resolutions_storage.as_ptr().add(resno as usize);
                let res_step_base = step_base;
                step_base += (*res).numbands as usize;

                let mut bandno: u32 = 0;
                while bandno < (*res).numbands {
                    let band = (*res).bands.as_ptr().add(bandno as usize) as *mut tcd::opj_tcd_band;
                    if tcd::opj_tcd_is_band_empty(&*band) {
                        bandno += 1;
                        continue;
                    }
                    let band_p2q = tccp
                        .p2q
                        .as_deref()
                        .map(|q| (q.nz_for(res_step_base + bandno as usize), q.tcq));

                    let mut precno: u32 = 0;
                    while precno < (*res).pw * (*res).ph {
                        let prc = (*band).precincts_storage.as_ptr().add(precno as usize);

                        let mut cblkno: u32 = 0;
                        while cblkno < (*prc).cw * (*prc).ch {
                            let cblk = match (*prc).cblks {
                                tcd::TcdCblks::Enc(cblks) => cblks.add(cblkno as usize),
                                _ => return false,
                            };
                            let job = Box::new(T1CblkEncodeProcessingJob {
                                compno,
                                resno,
                                cblk,
                                tile_numcomps: numcomps,
                                tile_distortion,
                                band,
                                tilec,
                                qmfbid: tccp.qmfbid,
                                cblksty: tccp.cblksty,
                                mct_norms: mct_norms_ptr,
                                // The job rebuilds a slice of this length from
                                // the raw pointer: never exceed the real slice.
                                mct_numcomps: mct_numcomps.min(mct_norms.len() as u32),
                                ht_all_sets,
                                p2q: band_p2q,
                                stepsize: (*prc).p2_quant.map_or((*band).stepsize, |q| q.0),
                                pret: pret_handle,
                                mutex: mutex_handle,
                            });
                            if thread::opj_thread_pool_submit_job(
                                tp.map(|mut tp| tp.as_mut()),
                                opj_t1_cblk_encode_processor,
                                thread::ThreadJobPayload::T1Encode(job),
                            )
                            .is_err()
                            {
                                return false;
                            }

                            cblkno += 1;
                        }
                        precno += 1;
                    }
                    bandno += 1;
                }
                resno += 1;
            }
            compno += 1;
        }

        drop(wait_guard);
        if thread::opj_thread_pool_take_job_panicked(tp.map(|tp| tp.as_ref())) {
            return false;
        }

        pret_flag(pret_handle).load(Ordering::Relaxed)
    }
}

/// Original C function: `opj_t1_enc_is_term_pass` (openjpeg/src/lib/openjp2/t1.c:2522).
pub fn opj_t1_enc_is_term_pass(
    cblk: &tcd::opj_tcd_cblk_enc,
    cblksty: u32,
    bpno: i32,
    passtype: u32,
) -> bool {
    if passtype == 2 && bpno == 0 {
        return true;
    }

    if (cblksty & J2K_CCP_CBLKSTY_TERMALL) != 0 {
        return true;
    }

    if (cblksty & J2K_CCP_CBLKSTY_LAZY) != 0 {
        if bpno == cblk.numbps as i32 - 4 && passtype == 2 {
            return true;
        }
        if bpno < cblk.numbps as i32 - 4 && passtype > 0 {
            return true;
        }
    }

    false
}

impl T1 {
    /// Original C function: `opj_t1_encode_cblk` (openjpeg/src/lib/openjp2/t1.c:2552).
    pub fn encode_cblk(
        &mut self,
        cblk: &mut tcd::opj_tcd_cblk_enc,
        orient: u32,
        compno: u32,
        level: u32,
        qmfbid: u32,
        stepsize: f64,
        cblksty: u32,
        numcomps: u32,
        mct_norms: &[f64],
        mct_numcomps: u32,
    ) -> f64 {
        let t1 = self;
        // `cblk` is disjoint from `t1`; its body still walks it via a raw pointer.
        let cblk: *mut tcd::opj_tcd_cblk_enc = cblk;
        unsafe {
            let mut cumwmsedec: f64 = 0.0;
            let mut passno: u32;
            let mut bpno: i32;
            let mut passtype: u32;
            let mut nmsedec: i32 = 0;
            let mut max: i32;
            let mut datap: *mut i32;

            t1.mqc.lut_ctxno_zc_orient = orient;

            max = 0;
            datap = t1.data;
            let mut j: u32 = 0;
            while j < t1.h {
                let w = t1.w;
                let mut i: u32 = 0;
                while i < w {
                    let mut tmp = *datap;
                    if tmp < 0 {
                        if tmp == i32::MIN {
                            tmp = i32::MIN + 1;
                        }
                        max = max.max(-tmp);
                        let tmp_unsigned = (-tmp as u32) | 0x8000_0000u32;
                        core::ptr::copy_nonoverlapping(
                            &tmp_unsigned as *const u32 as *const u8,
                            datap as *mut u8,
                            core::mem::size_of::<i32>(),
                        );
                    } else {
                        max = max.max(tmp);
                    }
                    datap = datap.add(1);
                    i += 1;
                }
                j += 1;
            }

            (*cblk).numbps = if max != 0 {
                (max.checked_ilog2().unwrap_or(0) as i32 + 1 - T1_NMSEDEC_FRACBITS) as u32
            } else {
                0
            };
            if (*cblk).numbps != 0 {
                (*cblk).numbps = (*cblk).numbps.max(t1.roi_extra);
            }
            if (*cblk).numbps == 0 {
                (*cblk).totalpasses = 0;
                return cumwmsedec;
            }

            // There is no proven bound on the MQ / raw output size (see
            // `mqc::Mqc`): if the code-block buffer sized by tcd turns out to
            // be too small (C: heap overflow), grow it and encode again.
            loop {
                bpno = (*cblk).numbps as i32 - 1;
                passtype = 2;
                cumwmsedec = 0.0;

                t1.mqc.resetstates();
                t1.mqc.setstate(T1_CTXNO_UNI, 0, 46);
                t1.mqc.setstate(T1_CTXNO_AGG, 0, 3);
                t1.mqc.setstate(T1_CTXNO_ZC, 0, 4);
                // Derive the MQ output buffer from `cblk.data` (which tcd sets to
                // `data_storage.as_mut_ptr() + 1`) instead of re-borrowing
                // `data_storage` mutably: a fresh `&mut [u8]` of the Vec would
                // invalidate `cblk.data` (and the layer pointers derived from it)
                // that are used after encoding.
                let enc_buf = core::slice::from_raw_parts_mut(
                    (*cblk).data.sub(1),
                    (*cblk).data_storage.len(),
                );
                t1.mqc.init_enc(enc_buf, 1);

                passno = 0;
                while bpno >= 0 {
                    // `numbps <= 25` (|sample| < 2^31 with 6 fraction bits), so
                    // at most 73 passes; tcd allocates 100.
                    assert!((passno as usize) < (*cblk).passes_storage.len());
                    let pass = (*cblk).passes_storage.as_mut_ptr().add(passno as usize);
                    let type_ = if bpno < (*cblk).numbps as i32 - 4
                        && passtype < 2
                        && (cblksty & J2K_CCP_CBLKSTY_LAZY) != 0
                    {
                        T1_TYPE_RAW
                    } else {
                        T1_TYPE_MQ
                    };

                    if passno > 0
                        && (*(*cblk).passes_storage.as_mut_ptr().add(passno as usize - 1)).term != 0
                    {
                        if type_ == T1_TYPE_RAW {
                            t1.mqc.bypass_init_enc();
                        } else {
                            t1.mqc.restart_init_enc();
                        }
                    }

                    if passtype == 0 {
                        t1.enc_sigpass(bpno, &mut nmsedec, type_, cblksty);
                    } else if passtype == 1 {
                        t1.enc_refpass(bpno, &mut nmsedec, type_);
                    } else {
                        t1.enc_clnpass(bpno, &mut nmsedec, cblksty);
                        if (cblksty & J2K_CCP_CBLKSTY_SEGSYM) != 0 {
                            t1.mqc.segmark_enc();
                        }
                    }

                    let tempwmsedec = opj_t1_getwmsedec(
                        nmsedec,
                        compno,
                        level,
                        orient,
                        bpno,
                        qmfbid,
                        stepsize,
                        numcomps,
                        mct_norms,
                        mct_numcomps,
                    );
                    cumwmsedec += tempwmsedec;
                    (*pass).distortiondec = cumwmsedec;

                    if opj_t1_enc_is_term_pass(&*cblk, cblksty, bpno, passtype) {
                        if type_ == T1_TYPE_RAW {
                            t1.mqc
                                .bypass_flush_enc((cblksty & J2K_CCP_CBLKSTY_PTERM) != 0);
                        } else if (cblksty & J2K_CCP_CBLKSTY_PTERM) != 0 {
                            t1.mqc.erterm_enc();
                        } else {
                            t1.mqc.flush();
                        }
                        (*pass).term = 1;
                        (*pass).rate = t1.mqc.numbytes();
                    } else {
                        let rate_extra_bytes = if type_ == T1_TYPE_RAW {
                            t1.mqc
                                .bypass_get_extra_bytes((cblksty & J2K_CCP_CBLKSTY_PTERM) != 0)
                        } else {
                            3
                        };
                        (*pass).term = 0;
                        (*pass).rate = t1.mqc.numbytes().wrapping_add(rate_extra_bytes);
                    }

                    passtype += 1;
                    if passtype == 3 {
                        passtype = 0;
                        bpno -= 1;
                    }

                    if (cblksty & J2K_CCP_CBLKSTY_RESET) != 0 {
                        t1.mqc.reset_enc();
                    }

                    passno += 1;
                }

                if !t1.mqc.enc_overflow {
                    break;
                }
                // Nothing points into `data_storage` yet (layer pointers are set
                // up by rate allocation, after encoding).
                let new_size = (*cblk).data_size.saturating_mul(2).min(u32::MAX - 1);
                if new_size <= (*cblk).data_size {
                    // Cannot grow further: give up on this code-block's passes.
                    (*cblk).totalpasses = 0;
                    return 0.0;
                }
                (*cblk).data_storage = vec![0; new_size as usize + 1];
                (*cblk).data_size = new_size;
                (*cblk).data = (*cblk).data_storage.as_mut_ptr().add(1);
                t1.init_flags(t1.w, t1.h);
            }

            (*cblk).totalpasses = passno;

            if (*cblk).totalpasses != 0 {
                let mut last_pass_rate = t1.mqc.numbytes();
                passno = (*cblk).totalpasses;
                while passno > 0 {
                    passno -= 1;
                    let pass = (*cblk).passes_storage.as_mut_ptr().add(passno as usize);
                    if (*pass).rate > last_pass_rate {
                        (*pass).rate = last_pass_rate;
                    } else {
                        last_pass_rate = (*pass).rate;
                    }
                }
            }

            passno = 0;
            while passno < (*cblk).totalpasses {
                let pass = (*cblk).passes_storage.as_mut_ptr().add(passno as usize);
                debug_assert!((*pass).rate > 0);
                if (*pass).rate > 0 && *(*cblk).data.add((*pass).rate as usize - 1) == 0xff {
                    (*pass).rate -= 1;
                }
                (*pass).len = (*pass).rate
                    - if passno == 0 {
                        0
                    } else {
                        (*(*cblk).passes_storage.as_mut_ptr().add(passno as usize - 1)).rate
                    };
                passno += 1;
            }

            cumwmsedec
        }
    }
}

impl T1 {
    /// HT block encoder (ITU-T T.814 | ISO/IEC 15444-15) for the code-block
    /// whose quantized samples (with `T1_NMSEDEC_FRACBITS` fraction bits, in
    /// the stripe layout of the Part 1 encoder) are in `self.data`.
    ///
    /// With `K = numbps` magnitude bit-planes, HT set `j` (`0 <= j < K`) is a
    /// cleanup pass at bit-plane `K - 1 - j` followed, for `j < K - 1`, by the
    /// SigProp and MagRef passes of bit-plane `K - 2 - j`; the coding passes
    /// are numbered as in Part 1 (`3K - 2` in all), so that the passes of the
    /// HT sets before the one a layer selects are placeholder passes or
    /// skipped HT sets (T.814 B.1 / B.3: `S_blk = P + P0 + S_skip` with
    /// `P = Mb - K`). With `all_sets == false` only the last HT set (the
    /// full-precision cleanup pass at bit-plane 0) is coded. Returns the
    /// weighted distortion decrease of the whole code-block, or `None` if a
    /// segment exceeds the T.814 7.1.1 limits.
    pub fn encode_cblk_ht(
        &mut self,
        cblk: &mut tcd::opj_tcd_cblk_enc,
        orient: u32,
        compno: u32,
        level: u32,
        qmfbid: u32,
        stepsize: f64,
        cblksty: u32,
        numcomps: u32,
        mct_norms: &[f64],
        mct_numcomps: u32,
        all_sets: bool,
    ) -> Option<f64> {
        let w = self.w as usize;
        let h = self.h as usize;
        cblk.ht_sets.clear();
        cblk.totalpasses = 0;
        cblk.numbps = 0;
        if w == 0 || h == 0 {
            return Some(0.0);
        }
        // SAFETY: `allocate_buffers_line_1451` sized `data` for `w * h` samples.
        let data = unsafe { core::slice::from_raw_parts(self.data, w * h) };
        let mut samples = vec![0u32; w * h];
        let mut mags = vec![0f64; w * h];
        let full = h & !3;
        let mut maxq = 0u32;
        for y in 0..h {
            for x in 0..w {
                let off = if y < full {
                    (y & !3) * w + x * 4 + (y & 3)
                } else {
                    full * w + x * (h - full) + (y - full)
                };
                let v = data[off];
                let a = v.unsigned_abs();
                let q = a >> T1_NMSEDEC_FRACBITS;
                maxq = maxq.max(q);
                samples[y * w + x] = q | if v < 0 { ht_enc::HT_SIGN } else { 0 };
                mags[y * w + x] = f64::from(a) / f64::from(1u32 << T1_NMSEDEC_FRACBITS);
            }
        }
        let k = 32 - maxq.leading_zeros();
        if k == 0 {
            return Some(0.0);
        }
        let npasses = 3 * k - 2;
        if npasses as usize > cblk.passes_storage.len() {
            return None;
        }
        let vsc = (cblksty & J2K_CCP_CBLKSTY_VSC) != 0;
        let mut bytes = Vec::new();
        let mut sets = vec![tcd::HtSetInfo::default(); k as usize];
        let mut dists = vec![(0.0f64, 0.0f64); k as usize];
        let mut new_sig = vec![false; w * h];
        let first = if all_sets { 0 } else { k - 1 };
        for j in first..k {
            let p = k - 1 - j;
            let cup_off = bytes.len() as u32;
            let cup_len = ht_enc::encode_cleanup(&samples, w, h, p, &mut bytes).ok()?;
            let ref_len = if p > 0 {
                ht_enc::encode_refinement(&samples, w, h, p, vsc, &mut new_sig, &mut bytes).ok()?
            } else {
                0
            };
            sets[j as usize] = tcd::HtSetInfo {
                cup_off,
                cup_len: cup_len as u32,
                ref_len: ref_len as u32,
            };
            dists[j as usize] =
                ht_enc::set_distortion(&samples, &mags, p, (p > 0).then_some(&new_sig[..]));
        }
        // Distortion weight of one squared quantization step.
        let unit = opj_t1_getwmsedec(
            1 << 13,
            compno,
            level,
            orient,
            0,
            qmfbid,
            stepsize,
            numcomps,
            mct_norms,
            mct_numcomps,
        );
        // Truncation points for rate allocation: the rate of pass `i` is
        // the size of its HT set up to that pass (made non-decreasing, as
        // the allocator expects; the real contribution sizes come from
        // `tcd::ht_layer_contribution`).
        let mut rate = 0u32;
        let mut dist = 0.0f64;
        for i in 0..npasses {
            let s = sets[(i / 3) as usize];
            let (d_cup, d_full) = dists[(i / 3) as usize];
            let (r, d) = if i % 3 == 0 {
                (s.cup_len, d_cup)
            } else {
                (s.cup_len + s.ref_len, d_full)
            };
            let prev_rate = rate;
            rate = rate.max(r);
            dist = dist.max(d * unit);
            let pass = &mut cblk.passes_storage[i as usize];
            pass.rate = rate;
            pass.distortiondec = dist;
            pass.len = rate - prev_rate;
            pass.term = 1;
        }
        // Store the coded bytes behind the leading reserved byte
        // (`data == data_storage.as_mut_ptr() + 1`, see tcd).
        if bytes.len() + 1 > cblk.data_storage.len() {
            cblk.data_storage = vec![0; bytes.len() + 1];
            cblk.data_size = bytes.len() as u32;
        }
        cblk.data_storage[1..1 + bytes.len()].copy_from_slice(&bytes);
        cblk.data = cblk.data_storage.as_mut_ptr().wrapping_add(1);
        cblk.ht_sets = sets;
        cblk.numbps = k;
        cblk.totalpasses = npasses;
        Some(dist)
    }
}

/// In-place dequantization of a contiguous code-block sample buffer:
/// `data[i] = ((data[i] as f32) * stepsize).to_bits() as i32`.
///
/// Mirrors the SSE2 path in `opj_t1_clbl_decode_processor`
/// (openjpeg/src/lib/openjp2/t1.c, the `xmm_stepsize` loop): each i32 sample is
/// converted to f32, multiplied by `stepsize`, and the resulting f32 *bits* are
/// written back into the same i32 slot. Dispatches to an SSE2 kernel when
/// available (bit-identical to the scalar path: `_mm_cvtepi32_ps` matches
/// `as f32`, `_mm_mul_ps` matches `* stepsize`, and storing the `__m128` back
/// matches `.to_bits()`; no FMA), else the scalar fallback.
fn t1_dequant_stepsize(data: &mut [i32], stepsize: f32) {
    // SIMD dispatch is skipped under Miri so the scalar path is exercised.
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    if std::is_x86_feature_detected!("sse2") {
        // Safety: sse2 confirmed present.
        unsafe { x86_simd::t1_dequant_stepsize_sse2(data, stepsize) };
        return;
    }
    t1_dequant_stepsize_scalar(data, stepsize);
}

fn t1_dequant_stepsize_scalar(data: &mut [i32], stepsize: f32) {
    for d in data.iter_mut() {
        *d = ((*d as f32) * stepsize).to_bits() as i32;
    }
}

/// Copy-and-halve one code-block row into the (differently strided) tile buffer,
/// computing `dst[i] = src[i] / 2` (round toward zero) for `i in 0..w`.
///
/// Original C: the `qmfbid == 1` per-row loop in `opj_t1_clbl_decode_processor`.
/// For i32, Rust `/ 2` already rounds toward zero, matching the C `tmp / 2`; the
/// AVX kernels reproduce that with `x + (x >>> 31)` then arithmetic `>> 1`, so
/// they are bit-exact. Dispatches to avx512f, then avx2, else scalar.
fn t1_halve_row(src: &[i32], dst: &mut [i32], w: usize) {
    // The SIMD kernels access `src[..w]` / `dst[..w]` through raw pointers.
    assert!(src.len() >= w && dst.len() >= w);
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    {
        if std::is_x86_feature_detected!("avx512f") {
            // Safety: avx512f confirmed present.
            unsafe { x86_simd::t1_halve_row_avx512(src, dst, w) };
            return;
        }
        if std::is_x86_feature_detected!("avx2") {
            // Safety: avx2 confirmed present.
            unsafe { x86_simd::t1_halve_row_avx2(src, dst, w) };
            return;
        }
    }
    t1_halve_row_scalar(src, dst, w);
}

fn t1_halve_row_scalar(src: &[i32], dst: &mut [i32], w: usize) {
    for i in 0..w {
        dst[i] = src[i] / 2;
    }
}

/// Encode-side "natural order -> zigzag order" convert for a 4-row block group.
///
/// For each column `i in 0..w`, writes the four source rows (each already
/// reinterpreted as `u32`) left-shifted by `T1_NMSEDEC_FRACBITS` into the four
/// consecutive output slots `out[4*i..4*i+4]`. `out` must have length `>= 4*w`.
///
/// Original C: the `qmfbid == 1` transpose loop in `opj_t1_cblk_encode_processor`
/// (the AVX-512 / AVX2 / scalar paths). The shift is done on `u32` — matching the
/// C code, which casts to `OPJ_UINT32*` to avoid UB on left-shift overflow. The
/// AVX kernels perform the same shift then a pure lane transpose, so they are
/// bit-exact with the scalar path. Dispatches to avx512f, then avx2, else scalar.
fn t1_encode_transpose4(r0: &[u32], r1: &[u32], r2: &[u32], r3: &[u32], out: &mut [u32], w: usize) {
    // The SIMD kernels access `r*[..w]` / `out[..4 * w]` through raw pointers.
    assert!(r0.len() >= w && r1.len() >= w && r2.len() >= w && r3.len() >= w);
    assert!(out.len() >= 4 * w);
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
    {
        if std::is_x86_feature_detected!("avx512f") {
            // Safety: avx512f confirmed present.
            unsafe { x86_simd::t1_encode_transpose4_avx512(r0, r1, r2, r3, out, w) };
            return;
        }
        if std::is_x86_feature_detected!("avx2") {
            // Safety: avx2 confirmed present.
            unsafe { x86_simd::t1_encode_transpose4_avx2(r0, r1, r2, r3, out, w) };
            return;
        }
    }
    t1_encode_transpose4_scalar(r0, r1, r2, r3, out, w);
}

fn t1_encode_transpose4_scalar(
    r0: &[u32],
    r1: &[u32],
    r2: &[u32],
    r3: &[u32],
    out: &mut [u32],
    w: usize,
) {
    const F: u32 = T1_NMSEDEC_FRACBITS as u32;
    for i in 0..w {
        out[4 * i] = r0[i] << F;
        out[4 * i + 1] = r1[i] << F;
        out[4 * i + 2] = r2[i] << F;
        out[4 * i + 3] = r3[i] << F;
    }
}

/// x86 SSE2 kernel for the contiguous code-block dequantization.
///
/// Straight translation of the OpenJPEG intrinsic path (t1.c). Processes 16
/// samples per iteration; the scalar tail handles `len % 16`. Uses unaligned
/// load/store since the `decoded_data` buffer is not guaranteed 16-byte
/// aligned. Bit-exact with the scalar path by construction (round-to-nearest
/// convert, single multiply, no FMA). Raw-pointer/intrinsic ops sit in an
/// explicit `unsafe` block (the crate enforces `deny(unsafe_op_in_unsafe_fn)`).
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod x86_simd {
    #[cfg(target_arch = "x86")]
    use core::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::*;

    /// Original: `opj_t1_clbl_decode_processor` SSE2 `xmm_stepsize` loop.
    ///
    /// # Safety
    ///
    /// SSE2 must be available. (All accesses stay within `data`.)
    #[target_feature(enable = "sse2")]
    pub unsafe fn t1_dequant_stepsize_sse2(data: &mut [i32], stepsize: f32) {
        let len = data.len();
        let n16 = len & !15;
        let p = data.as_mut_ptr();
        let mut i = 0usize;
        unsafe {
            let xmm_stepsize = _mm_set1_ps(stepsize);
            while i < n16 {
                let base = p.add(i);
                let d0 = _mm_cvtepi32_ps(_mm_loadu_si128(base.add(0) as *const __m128i));
                let d1 = _mm_cvtepi32_ps(_mm_loadu_si128(base.add(4) as *const __m128i));
                let d2 = _mm_cvtepi32_ps(_mm_loadu_si128(base.add(8) as *const __m128i));
                let d3 = _mm_cvtepi32_ps(_mm_loadu_si128(base.add(12) as *const __m128i));
                _mm_storeu_ps(base.add(0) as *mut f32, _mm_mul_ps(d0, xmm_stepsize));
                _mm_storeu_ps(base.add(4) as *mut f32, _mm_mul_ps(d1, xmm_stepsize));
                _mm_storeu_ps(base.add(8) as *mut f32, _mm_mul_ps(d2, xmm_stepsize));
                _mm_storeu_ps(base.add(12) as *mut f32, _mm_mul_ps(d3, xmm_stepsize));
                i += 16;
            }
        }
        while i < len {
            data[i] = ((data[i] as f32) * stepsize).to_bits() as i32;
            i += 1;
        }
    }

    /// AVX-512 copy-and-halve of one code-block row (`dst[i] = src[i] / 2`,
    /// round toward zero). Original: `opj_t1_clbl_decode_processor` `__AVX512F__`
    /// path. Processes 16 lanes at a time; the scalar tail handles `w % 16`.
    /// Unaligned load/store (tile buffers are not 64-byte aligned). Bit-exact:
    /// `x + (x >>> 31)` then arithmetic `>> 1` equals i32 `x / 2`.
    ///
    /// # Safety
    ///
    /// AVX-512F must be available. `src.len() >= w` and `dst.len() >= w` (the
    /// vector loop indexes both unchecked).
    #[target_feature(enable = "avx512f")]
    pub unsafe fn t1_halve_row_avx512(src: &[i32], dst: &mut [i32], w: usize) {
        let n16 = w & !15;
        let ps = src.as_ptr();
        let pd = dst.as_mut_ptr();
        let mut i = 0usize;
        unsafe {
            while i < n16 {
                let x = _mm512_loadu_si512(ps.add(i) as *const __m512i);
                let add = _mm512_srli_epi32(x, 31);
                let y = _mm512_add_epi32(x, add);
                _mm512_storeu_si512(pd.add(i) as *mut __m512i, _mm512_srai_epi32(y, 1));
                i += 16;
            }
        }
        while i < w {
            dst[i] = src[i] / 2;
            i += 1;
        }
    }

    /// AVX2 copy-and-halve of one code-block row (`dst[i] = src[i] / 2`, round
    /// toward zero). Original: `opj_t1_clbl_decode_processor` `__AVX2__` path.
    /// Processes 8 lanes at a time; the scalar tail handles `w % 8`. Unaligned
    /// load/store. Bit-exact: `x + (x >>> 31)` then arithmetic `>> 1` equals i32
    /// `x / 2`.
    ///
    /// # Safety
    ///
    /// AVX2 must be available. `src.len() >= w` and `dst.len() >= w` (the vector
    /// loop indexes both unchecked).
    #[target_feature(enable = "avx2")]
    pub unsafe fn t1_halve_row_avx2(src: &[i32], dst: &mut [i32], w: usize) {
        let n8 = w & !7;
        let ps = src.as_ptr();
        let pd = dst.as_mut_ptr();
        let mut i = 0usize;
        unsafe {
            while i < n8 {
                let x = _mm256_loadu_si256(ps.add(i) as *const __m256i);
                let add = _mm256_srli_epi32(x, 31);
                let y = _mm256_add_epi32(x, add);
                _mm256_storeu_si256(pd.add(i) as *mut __m256i, _mm256_srai_epi32(y, 1));
                i += 8;
            }
        }
        while i < w {
            dst[i] = src[i] / 2;
            i += 1;
        }
    }

    /// AVX-512 encode-side natural->zigzag transpose of a 4-row block group.
    /// Original: `opj_t1_cblk_encode_processor` `__AVX512F__` path. Processes 16
    /// columns (producing 64 outputs) per iteration; the scalar tail handles
    /// `w % 16`. Unaligned load/store. Pure shift + lane transpose, so bit-exact
    /// with the scalar path.
    ///
    /// # Safety
    ///
    /// AVX-512F must be available. Each of `r0..r3` must hold at least `w`
    /// elements and `out` at least `4 * w` (the vector loop indexes them unchecked).
    #[target_feature(enable = "avx512f")]
    pub unsafe fn t1_encode_transpose4_avx512(
        r0: &[u32],
        r1: &[u32],
        r2: &[u32],
        r3: &[u32],
        out: &mut [u32],
        w: usize,
    ) {
        const F: u32 = super::T1_NMSEDEC_FRACBITS as u32;
        let (p0, p1, p2, p3) = (r0.as_ptr(), r1.as_ptr(), r2.as_ptr(), r3.as_ptr());
        let mut o = out.as_mut_ptr();
        let mut i = 0usize;
        unsafe {
            let perm1 = _mm512_setr_epi64(2, 3, 10, 11, 4, 5, 12, 13);
            let perm2 = _mm512_setr_epi64(6, 7, 14, 15, 0, 0, 0, 0);
            while i + 16 <= w {
                let mut in1 = _mm512_slli_epi32(_mm512_loadu_si512(p0.add(i) as *const __m512i), F);
                let mut in2 = _mm512_slli_epi32(_mm512_loadu_si512(p1.add(i) as *const __m512i), F);
                let mut in3 = _mm512_slli_epi32(_mm512_loadu_si512(p2.add(i) as *const __m512i), F);
                let mut in4 = _mm512_slli_epi32(_mm512_loadu_si512(p3.add(i) as *const __m512i), F);

                let tmp1 = _mm512_unpacklo_epi32(in1, in2);
                let tmp2 = _mm512_unpacklo_epi32(in3, in4);
                let tmp3 = _mm512_unpackhi_epi32(in1, in2);
                let tmp4 = _mm512_unpackhi_epi32(in3, in4);

                in1 = _mm512_unpacklo_epi64(tmp1, tmp2);
                in2 = _mm512_unpacklo_epi64(tmp3, tmp4);
                in3 = _mm512_unpackhi_epi64(tmp1, tmp2);
                in4 = _mm512_unpackhi_epi64(tmp3, tmp4);

                _mm_storeu_si128(o.add(0) as *mut __m128i, _mm512_castsi512_si128(in1));
                _mm_storeu_si128(o.add(4) as *mut __m128i, _mm512_castsi512_si128(in3));
                _mm_storeu_si128(o.add(8) as *mut __m128i, _mm512_castsi512_si128(in2));
                _mm_storeu_si128(o.add(12) as *mut __m128i, _mm512_castsi512_si128(in4));

                let q1 = _mm512_permutex2var_epi64(in1, perm1, in3);
                let q2 = _mm512_permutex2var_epi64(in2, perm1, in4);

                _mm256_storeu_si256(o.add(16) as *mut __m256i, _mm512_castsi512_si256(q1));
                _mm256_storeu_si256(o.add(24) as *mut __m256i, _mm512_castsi512_si256(q2));
                _mm256_storeu_si256(
                    o.add(32) as *mut __m256i,
                    _mm512_extracti64x4_epi64(q1, 0x1),
                );
                _mm256_storeu_si256(
                    o.add(40) as *mut __m256i,
                    _mm512_extracti64x4_epi64(q2, 0x1),
                );
                _mm256_storeu_si256(
                    o.add(48) as *mut __m256i,
                    _mm512_castsi512_si256(_mm512_permutex2var_epi64(in1, perm2, in3)),
                );
                _mm256_storeu_si256(
                    o.add(56) as *mut __m256i,
                    _mm512_castsi512_si256(_mm512_permutex2var_epi64(in2, perm2, in4)),
                );
                o = o.add(64);
                i += 16;
            }
        }
        while i < w {
            unsafe { out_scalar_col(&mut o, p0, p1, p2, p3, i, F) };
            i += 1;
        }
    }

    /// AVX2 encode-side natural->zigzag transpose of a 4-row block group.
    /// Original: `opj_t1_cblk_encode_processor` `__AVX2__` path. Processes 8
    /// columns (producing 32 outputs) per iteration; the scalar tail handles
    /// `w % 8`. Unaligned load/store. Pure shift + lane transpose, so bit-exact
    /// with the scalar path.
    ///
    /// # Safety
    ///
    /// AVX2 must be available. Each of `r0..r3` must hold at least `w` elements
    /// and `out` at least `4 * w` (the vector loop indexes them unchecked).
    #[target_feature(enable = "avx2")]
    pub unsafe fn t1_encode_transpose4_avx2(
        r0: &[u32],
        r1: &[u32],
        r2: &[u32],
        r3: &[u32],
        out: &mut [u32],
        w: usize,
    ) {
        const F: u32 = super::T1_NMSEDEC_FRACBITS as u32;
        let (p0, p1, p2, p3) = (r0.as_ptr(), r1.as_ptr(), r2.as_ptr(), r3.as_ptr());
        let mut o = out.as_mut_ptr();
        let mut i = 0usize;
        unsafe {
            while i + 8 <= w {
                let mut in1 =
                    _mm256_slli_epi32(_mm256_loadu_si256(p0.add(i) as *const __m256i), F as i32);
                let mut in2 =
                    _mm256_slli_epi32(_mm256_loadu_si256(p1.add(i) as *const __m256i), F as i32);
                let mut in3 =
                    _mm256_slli_epi32(_mm256_loadu_si256(p2.add(i) as *const __m256i), F as i32);
                let mut in4 =
                    _mm256_slli_epi32(_mm256_loadu_si256(p3.add(i) as *const __m256i), F as i32);

                let tmp1 = _mm256_unpacklo_epi32(in1, in2);
                let tmp2 = _mm256_unpacklo_epi32(in3, in4);
                let tmp3 = _mm256_unpackhi_epi32(in1, in2);
                let tmp4 = _mm256_unpackhi_epi32(in3, in4);

                in1 = _mm256_unpacklo_epi64(tmp1, tmp2);
                in2 = _mm256_unpacklo_epi64(tmp3, tmp4);
                in3 = _mm256_unpackhi_epi64(tmp1, tmp2);
                in4 = _mm256_unpackhi_epi64(tmp3, tmp4);

                _mm_storeu_si128(o.add(0) as *mut __m128i, _mm256_castsi256_si128(in1));
                _mm_storeu_si128(o.add(4) as *mut __m128i, _mm256_castsi256_si128(in3));
                _mm_storeu_si128(o.add(8) as *mut __m128i, _mm256_castsi256_si128(in2));
                _mm_storeu_si128(o.add(12) as *mut __m128i, _mm256_castsi256_si128(in4));
                _mm256_storeu_si256(
                    o.add(16) as *mut __m256i,
                    _mm256_permute2x128_si256(in1, in3, 0x31),
                );
                _mm256_storeu_si256(
                    o.add(24) as *mut __m256i,
                    _mm256_permute2x128_si256(in2, in4, 0x31),
                );
                o = o.add(32);
                i += 8;
            }
        }
        while i < w {
            unsafe { out_scalar_col(&mut o, p0, p1, p2, p3, i, F) };
            i += 1;
        }
    }

    /// Scalar tail helper for the encode transpose kernels: writes the four rows
    /// at column `i` (shifted) to `*o..*o+4` and advances `*o` by 4.
    #[inline]
    unsafe fn out_scalar_col(
        o: &mut *mut u32,
        p0: *const u32,
        p1: *const u32,
        p2: *const u32,
        p3: *const u32,
        i: usize,
        f: u32,
    ) {
        unsafe {
            *o.add(0) = *p0.add(i) << f;
            *o.add(1) = *p1.add(i) << f;
            *o.add(2) = *p2.add(i) << f;
            *o.add(3) = *p3.add(i) << f;
            *o = o.add(4);
        }
    }
}

#[cfg(all(test, any(target_arch = "x86", target_arch = "x86_64"), not(miri)))]
mod dequant_simd_tests {
    use super::*;

    // Deterministic pseudo-random i32 stream (LCG); lengths cover the 16-wide
    // SIMD body plus every scalar-tail remainder around the boundary.
    fn lcg(seed: &mut u64) -> i32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 33) as i32
    }

    #[test]
    fn dequant_stepsize_simd_matches_scalar_bit_exact() {
        if !std::is_x86_feature_detected!("sse2") {
            return;
        }
        for &len in &[0usize, 1, 3, 8, 15, 16, 17, 31, 32, 33, 47, 64, 100, 257] {
            let mut s = 0x0bad_c0de_dead_beefu64;
            let base: Vec<i32> = (0..len).map(|_| lcg(&mut s) >> 4).collect();
            for &stepsize in &[
                0.0f32,
                1.0,
                0.5,
                2.0,
                1.0 / 128.0,
                7.375e-3,
                -3.25,
                12345.678,
                f32::from_bits(0x3f2aaaab), // ~0.6666667
            ] {
                let mut a = base.clone();
                let mut b = base.clone();
                t1_dequant_stepsize_scalar(&mut a, stepsize);
                unsafe { x86_simd::t1_dequant_stepsize_sse2(&mut b, stepsize) };
                assert_eq!(
                    a, b,
                    "SSE2 dequant differs from scalar (bit pattern) len={len} stepsize={stepsize}"
                );
            }
        }
    }

    #[test]
    fn halve_row_simd_matches_scalar_bit_exact() {
        // Lengths cover the 16-wide (AVX-512) and 8-wide (AVX2) SIMD bodies plus
        // every scalar-tail remainder around both boundaries.
        let lens = [
            0usize, 1, 2, 3, 7, 8, 9, 15, 16, 17, 23, 24, 25, 31, 32, 33, 47, 48, 64, 100, 257,
        ];
        for &len in &lens {
            let mut s = 0xf00d_1234_5678_beefu64;
            // Include the full negative/positive range so round-toward-zero of
            // odd negatives (e.g. -83/2 == -41) is exercised.
            let src: Vec<i32> = (0..len).map(|_| lcg(&mut s)).collect();

            let mut expected = vec![0i32; len];
            t1_halve_row_scalar(&src, &mut expected, len);

            if std::is_x86_feature_detected!("avx512f") {
                let mut got = vec![0i32; len];
                unsafe { x86_simd::t1_halve_row_avx512(&src, &mut got, len) };
                assert_eq!(expected, got, "AVX-512 halve differs from scalar len={len}");
            }
            if std::is_x86_feature_detected!("avx2") {
                let mut got = vec![0i32; len];
                unsafe { x86_simd::t1_halve_row_avx2(&src, &mut got, len) };
                assert_eq!(expected, got, "AVX2 halve differs from scalar len={len}");
            }
        }
    }

    #[test]
    fn encode_transpose4_simd_matches_scalar_bit_exact() {
        // Widths cover the 16-wide (AVX-512) and 8-wide (AVX2) SIMD bodies plus
        // every scalar-tail remainder around both boundaries.
        let widths = [
            0usize, 1, 2, 3, 7, 8, 9, 15, 16, 17, 23, 24, 25, 31, 32, 33, 47, 48, 64, 100, 257,
        ];
        for &w in &widths {
            let mut s = 0x1357_9bdf_2468_ace0u64;
            let mk = |s: &mut u64| -> Vec<u32> { (0..w).map(|_| lcg(s) as u32).collect() };
            let (r0, r1, r2, r3) = (mk(&mut s), mk(&mut s), mk(&mut s), mk(&mut s));

            let mut expected = vec![0u32; 4 * w];
            t1_encode_transpose4_scalar(&r0, &r1, &r2, &r3, &mut expected, w);

            if std::is_x86_feature_detected!("avx512f") {
                let mut got = vec![0u32; 4 * w];
                unsafe { x86_simd::t1_encode_transpose4_avx512(&r0, &r1, &r2, &r3, &mut got, w) };
                assert_eq!(expected, got, "AVX-512 transpose differs from scalar w={w}");
            }
            if std::is_x86_feature_detected!("avx2") {
                let mut got = vec![0u32; 4 * w];
                unsafe { x86_simd::t1_encode_transpose4_avx2(&r0, &r1, &r2, &r3, &mut got, w) };
                assert_eq!(expected, got, "AVX2 transpose differs from scalar w={w}");
            }
        }
    }
}

/// Robustness tests: random / malformed code-block data and headers through
/// the classic (MQ / raw) code-block decoder must not panic or go out of
/// bounds. Kept small so they also run under Miri.
#[cfg(test)]
mod robustness_tests {
    use super::*;
    use crate::event::NoopEventReporter;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as u32
        }
        fn below(&mut self, n: u32) -> u32 {
            self.next() % n
        }
    }

    /// Decodes a code-block over `data` (which must have
    /// `OPJ_COMMON_CBLK_DATA_EXTRA` spare bytes after the chunk bytes, like
    /// the tile buffer).
    #[allow(clippy::too_many_arguments)]
    fn run(
        t1: &mut T1,
        w: i32,
        h: i32,
        data: &mut [u8],
        chunk_lens: &[u32],
        segs: &[(u32, u32)],
        numbps: u32,
        roishift: u32,
        cblksty: u32,
    ) -> Result<(), T1DecodeError> {
        let mut cblk = tcd::opj_tcd_cblk_dec {
            x1: i64::from(w),
            y1: i64::from(h),
            numbps,
            ..Default::default()
        };
        // One base pointer for all chunks (re-borrowing `data` per chunk would
        // invalidate the earlier chunk pointers).
        let base = data.as_mut_ptr();
        let mut off = 0usize;
        for &len in chunk_lens {
            assert!(off + len as usize <= data.len());
            cblk.chunks_storage.push(tcd::opj_tcd_seg_data_chunk {
                data: base.wrapping_add(off),
                len,
            });
            off += len as usize;
        }
        assert!(off + OPJ_COMMON_CBLK_DATA_EXTRA as usize <= data.len());
        cblk.numchunks = chunk_lens.len() as u32;
        for &(len, passes) in segs {
            cblk.segs_storage.push(tcd::opj_tcd_seg {
                len,
                real_num_passes: passes,
                numpasses: passes,
                ..Default::default()
            });
        }
        cblk.real_num_segs = segs.len() as u32;
        cblk.numsegs = cblk.real_num_segs;
        let mut rep = NoopEventReporter;
        let rep = NonNull::from(&mut rep as &mut dyn event::EventReporter);
        t1.decode_cblk(&mut cblk, 0, roishift, cblksty, rep, thread::MutexHandle::NONE, true)
    }

    #[test]
    fn random_codeblocks_do_not_panic() {
        let (iters, max_len) = if cfg!(miri) {
            (16u32, 48u32)
        } else {
            (2000, 1024)
        };
        let dims: [(i32, i32); 6] = [(64, 64), (16, 16), (1, 1), (5, 3), (3, 9), (128, 32)];
        let mut rng = Rng(0xdead_beef_cafe_f00d);
        let mut t1 = T1::create(false);
        for iter in 0..iters {
            let (w, h) = dims[(iter as usize) % dims.len()];
            let (w, h) = if cfg!(miri) {
                (w.min(8), h.min(8))
            } else {
                (w, h)
            };
            let total = rng.below(max_len);
            let mut data: Vec<u8> = (0..total + OPJ_COMMON_CBLK_DATA_EXTRA)
                .map(|_| rng.next() as u8)
                .collect();
            let nchunks = 1 + rng.below(3);
            let mut chunk_lens = Vec::new();
            let mut rest = total;
            for i in 0..nchunks {
                let l = if i + 1 == nchunks {
                    rest
                } else {
                    rng.below(rest + 1)
                };
                chunk_lens.push(l);
                rest -= l;
            }
            // Segment table: usually consistent with the data, sometimes not.
            let nsegs = rng.below(5);
            let mut segs = Vec::new();
            let mut rest = total;
            for _ in 0..nsegs {
                let l = match rng.below(8) {
                    0 => rng.next(),
                    _ => rng.below(rest + 1),
                };
                rest = rest.saturating_sub(l);
                segs.push((l, rng.below(40)));
            }
            let numbps = match rng.below(6) {
                0 => rng.next(),
                _ => rng.below(34),
            };
            let roishift = if rng.below(4) == 0 { rng.below(40) } else { 0 };
            let cblksty = rng.below(0x40);
            t1.mustuse_cblkdatabuffer = rng.below(2) == 0;
            let _ = run(
                &mut t1,
                w,
                h,
                &mut data,
                &chunk_lens,
                &segs,
                numbps,
                roishift,
                cblksty,
            );
        }
    }

    #[test]
    fn bad_geometry_is_rejected() {
        let mut t1 = T1::create(false);
        let mut data = vec![0u8; 8 + OPJ_COMMON_CBLK_DATA_EXTRA as usize];
        for (w, h) in [(2048, 2), (2, 2048), (128, 64), (-4, 4), (4, -4)] {
            assert!(run(&mut t1, w, h, &mut data, &[8], &[(8, 1)], 4, 0, 0).is_err());
        }
    }

    #[test]
    fn segment_lengths_beyond_data_are_tolerated() {
        let mut t1 = T1::create(false);
        let mut data = vec![0x5au8; 8 + OPJ_COMMON_CBLK_DATA_EXTRA as usize];
        // Segments claim more bytes than the chunks provide: the block is
        // left zeroed instead of reading past the buffer.
        assert!(run(
            &mut t1,
            8,
            8,
            &mut data,
            &[8],
            &[(6, 3), (u32::MAX, 3)],
            6,
            0,
            0
        )
        .is_ok());
        assert!(run(&mut t1, 8, 8, &mut data, &[8], &[(9, 1)], 6, 0, 0).is_ok());
        // Wrapping `roishift + numbps` and huge "negative" numbps.
        assert!(run(
            &mut t1,
            8,
            8,
            &mut data,
            &[8],
            &[(8, 9)],
            u32::MAX - 2,
            5,
            0
        )
        .is_ok());
        assert!(run(&mut t1, 8, 8, &mut data, &[8], &[(8, 9)], 0x8000_0001, 0, 0).is_ok());
        assert!(run(&mut t1, 8, 8, &mut data, &[8], &[(8, 9)], 31, 0, 0).is_err());
    }
}

/// Encoder output-buffer overflow: small code-blocks with many terminated
/// passes emit more bytes than tcd's `4 * w * h + 74` buffer (a heap
/// overflow in the C code). The encoder must grow the buffer and produce the
/// same bytes as with an ample buffer.
#[cfg(test)]
mod encode_buffer_tests {
    use super::*;

    fn encode(w: u32, h: u32, vals: &[i32], cblksty: u32, ample: bool) -> (Vec<u8>, Vec<u32>) {
        let mut t1 = T1::create(true);
        assert!(t1.allocate_buffers_line_1451(w, h));
        for (i, &v) in vals.iter().enumerate() {
            // SAFETY: `t1.data` holds `w * h` samples.
            unsafe { *t1.data.add(i) = v };
        }
        let mut cblk = tcd::opj_tcd_cblk_enc {
            x1: i64::from(w),
            y1: i64::from(h),
            ..Default::default()
        };
        tcd::opj_tcd_code_block_enc_allocate(&mut cblk);
        tcd::opj_tcd_code_block_enc_allocate_data(&mut cblk);
        if ample {
            cblk.data_size = 4096;
            cblk.data_storage = vec![0; 4097];
            cblk.data = cblk.data_storage.as_mut_ptr().wrapping_add(1);
        }
        t1.encode_cblk(&mut cblk, 0, 0, 0, 1, 1.0, cblksty, 1, &[], 0);
        assert_eq!(cblk.data_storage.len(), cblk.data_size as usize + 1);
        assert_eq!(cblk.data, cblk.data_storage.as_mut_ptr().wrapping_add(1));
        let passes = &cblk.passes_storage[..cblk.totalpasses as usize];
        let rate = passes.last().map_or(0, |p| p.rate) as usize;
        let rates = passes.iter().map(|p| p.rate).collect();
        (cblk.data_storage[1..1 + rate].to_vec(), rates)
    }

    #[test]
    fn small_codeblock_termall_does_not_overflow() {
        for (w, h, v) in [
            (1u32, 1u32, i32::MAX),
            (1, 2, 0x4000_1234),
            (2, 1, -0x3fff_ffff),
        ] {
            let vals = vec![v; (w * h) as usize];
            let sty = J2K_CCP_CBLKSTY_TERMALL;
            let small = encode(w, h, &vals, sty, false);
            let big = encode(w, h, &vals, sty, true);
            assert!(small.0.len() > (4 * w * h + 74) as usize);
            assert_eq!(small, big);
        }
    }

    /// Overflowing tiny buffers with every termination / bypass style: the
    /// dropped-store path (and the cursor guards of restart / bypass flush)
    /// must still end in the same bytes as an ample buffer.
    #[test]
    fn overflow_retry_matches_ample_for_all_styles() {
        let styles = [
            J2K_CCP_CBLKSTY_TERMALL | J2K_CCP_CBLKSTY_LAZY,
            J2K_CCP_CBLKSTY_TERMALL | J2K_CCP_CBLKSTY_LAZY | J2K_CCP_CBLKSTY_PTERM,
            J2K_CCP_CBLKSTY_TERMALL
                | J2K_CCP_CBLKSTY_RESET
                | J2K_CCP_CBLKSTY_SEGSYM
                | J2K_CCP_CBLKSTY_PTERM,
            J2K_CCP_CBLKSTY_LAZY | J2K_CCP_CBLKSTY_VSC | J2K_CCP_CBLKSTY_SEGSYM,
        ];
        let mut seed = 0x1234_5678u32;
        for &sty in &styles {
            for (w, h) in [(1u32, 1u32), (1, 3), (3, 1), (2, 2)] {
                let vals: Vec<i32> = (0..w * h)
                    .map(|_| {
                        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                        (seed >> 1) as i32 - 0x4000_0000
                    })
                    .collect();
                assert_eq!(encode(w, h, &vals, sty, false), encode(w, h, &vals, sty, true));
            }
        }
    }
}

/// Zero-area code-blocks: a 4x1 image at `y0 = 2` with two resolution levels
/// has row-less HL / HH bands at resolution 1, each holding one zero-height
/// code-block whose tile offset (row 1 of a one-row tile buffer) lies past
/// the buffer. Under Miri the copy-in / copy-out pointer arithmetic for those
/// blocks must stay in bounds.
#[cfg(test)]
mod empty_cblk_tests {
    use crate::api::{ColorSpace, Decoder, Encoder, Image, ImageComponent};

    #[test]
    fn zero_height_band_codeblocks_roundtrip() {
        let data = vec![10, 200, 30, 77];
        let comp = ImageComponent::new(4, 1, 8, false, data.clone()).unwrap();
        let image = Image::new(4, 1, ColorSpace::Greyscale, vec![comp])
            .unwrap()
            .with_origin(0, 2);
        for irreversible in [false, true] {
            let cs = Encoder::new()
                .resolutions(2)
                .tile_size(4, 4)
                .irreversible(irreversible)
                .encode(&image)
                .unwrap();
            let out = Decoder::new().decode(&cs).unwrap();
            if !irreversible {
                assert_eq!(out.components[0].data, data);
            }
        }
    }
}
