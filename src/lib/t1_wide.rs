//! Tier-1 coding (EBCOT, ITU-T T.800 Annex D) of code-blocks whose
//! coefficients need more bit-planes than the 32-bit coder in `t1` holds:
//! samples of more than about 25 bits (T.800 allows 38, Table A.11) and
//! large RGN shifts (Annex H: `Mb + s` bit-planes, Equation H-3).
//!
//! The coding passes are those of `t1` (same contexts, same MQ coder, same
//! pass and termination structure), on `i64` coefficients: up to 62
//! bit-planes (`2^62 + 2^61` is the largest reconstruction value with the
//! half-step bit). The `t1` coder keeps handling every code-block it can
//! represent; this one is only selected when it cannot, so existing output
//! is unchanged.

use super::mqc;
use super::t1::{
    opj_flag_t, opj_t1_enc_is_term_pass, opj_t1_getctxno_mag, opj_t1_getnmsedec_ref,
    opj_t1_getnmsedec_sig, opj_t1_getwmsedec, T1_NMSEDEC_FRACBITS, T1_SIGMA_10, T1_SIGMA_13,
    T1_SIGMA_4, T1_SIGMA_7, J2K_CCP_CBLKSTY_PTERM, opj_t1_getctxno_sc, opj_t1_getctxno_zc,
    opj_t1_getctxtno_sc_or_spb_index, opj_t1_getspb, opj_t1_update_flags, T1,
    J2K_CCP_CBLKSTY_LAZY, J2K_CCP_CBLKSTY_RESET, J2K_CCP_CBLKSTY_SEGSYM, J2K_CCP_CBLKSTY_VSC,
    OPJ_COMMON_CBLK_DATA_EXTRA, T1_CTXNO_AGG, T1_CTXNO_UNI, T1_CTXNO_ZC, T1_MU_THIS,
    T1_PI_0, T1_PI_1, T1_PI_2, T1_PI_3, T1_PI_THIS, T1_SIGMA_NEIGHBOURS, T1_SIGMA_THIS,
};
use super::tcd;

/// Most bit-planes (including the half-step bit position) an `i64`
/// coefficient holds here: `bpno_plus_one <= 62`.
pub(crate) const MAX_PLANES: i64 = 62;

/// Outcome of a deep code-block decode that did not fail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DeepDecodeInfo {
    /// The RGN shift and the code-block's bit-planes exceed [`MAX_PLANES`]:
    /// only the top planes were decoded (ROI coefficients are exact, the
    /// background loses this many least significant bits).
    pub truncated_planes: u32,
    /// PTERM check: bytes left over in a segment.
    pub pterm_remaining_bytes: bool,
    /// PTERM check: the MQ decoder read synthesized markers.
    pub pterm_synthesized: bool,
}

fn reset_contexts(mqc: &mut mqc::Mqc) {
    mqc.resetstates();
    mqc.setstate(T1_CTXNO_UNI, 0, 46);
    mqc.setstate(super::t1::T1_CTXNO_AGG, 0, 3);
    mqc.setstate(T1_CTXNO_ZC, 0, 4);
}

/// Significance propagation step (D.3.1) for row `ci` of the stripe column
/// at flag index `fp`, sample index `dp`.
#[allow(clippy::too_many_arguments)]
#[inline]
fn dec_sig_step(
    mqc: &mut mqc::Mqc,
    flags: &mut [opj_flag_t],
    fp: usize,
    data: &mut [i64],
    dp: usize,
    oneplushalf: i64,
    ci: u32,
    stride: u32,
    vsc: bool,
    raw: bool,
) {
    let f = flags[fp];
    if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0
        && (f & (T1_SIGMA_NEIGHBOURS << (ci * 3))) != 0
    {
        let sig = if raw {
            mqc.raw_decode()
        } else {
            mqc.curctx = opj_t1_getctxno_zc(mqc, f >> (ci * 3)) as usize;
            mqc.decode()
        };
        if sig != 0 {
            let v = if raw {
                mqc.raw_decode()
            } else {
                let lu = opj_t1_getctxtno_sc_or_spb_index(f, flags[fp - 1], flags[fp + 1], ci);
                mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
                mqc.decode() ^ u32::from(opj_t1_getspb(lu))
            };
            data[dp] = if v != 0 { -oneplushalf } else { oneplushalf };
            opj_t1_update_flags(flags, fp, ci, v, stride, vsc);
        }
        flags[fp] |= T1_PI_THIS << (ci * 3);
    }
}

/// Magnitude refinement step (D.3.3).
#[inline]
fn dec_ref_step(
    mqc: &mut mqc::Mqc,
    flags: &mut [opj_flag_t],
    fp: usize,
    data: &mut [i64],
    dp: usize,
    poshalf: i64,
    ci: u32,
    raw: bool,
) {
    let f = flags[fp];
    if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == (T1_SIGMA_THIS << (ci * 3)) {
        let v = if raw {
            mqc.raw_decode()
        } else {
            mqc.curctx = opj_t1_getctxno_mag(f >> (ci * 3)) as usize;
            mqc.decode()
        };
        data[dp] += if (v ^ u32::from(data[dp] < 0)) != 0 {
            poshalf
        } else {
            -poshalf
        };
        flags[fp] |= T1_MU_THIS << (ci * 3);
    }
}

/// Cleanup step (D.3.4) outside run-length mode.
#[allow(clippy::too_many_arguments)]
#[inline]
fn dec_cln_step(
    mqc: &mut mqc::Mqc,
    flags: &mut [opj_flag_t],
    fp: usize,
    data: &mut [i64],
    dp: usize,
    oneplushalf: i64,
    ci: u32,
    stride: u32,
    vsc: bool,
) {
    let f = flags[fp];
    if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0 {
        mqc.curctx = opj_t1_getctxno_zc(mqc, f >> (ci * 3)) as usize;
        if mqc.decode() != 0 {
            let lu = opj_t1_getctxtno_sc_or_spb_index(f, flags[fp - 1], flags[fp + 1], ci);
            mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
            let v = mqc.decode() ^ u32::from(opj_t1_getspb(lu));
            data[dp] = if v != 0 { -oneplushalf } else { oneplushalf };
            opj_t1_update_flags(flags, fp, ci, v, stride, vsc);
        }
    }
}

/// One decoding pass over the code-block (stripes of four rows, D.1).
fn dec_pass(t1: &mut T1, data: &mut [i64], passtype: u32, bpno: i64, raw: bool, cblksty: u32) {
    let w = t1.w;
    let h = t1.h;
    let lw = w as usize;
    let stride = w + 2;
    let vsc_style = cblksty & J2K_CCP_CBLKSTY_VSC != 0;
    let one = 1i64 << bpno;
    let half = one >> 1;
    let oneplushalf = one | half;
    let mqc = &mut t1.mqc;
    let flags = t1.flags_storage.as_mut_slice();
    let mut fp = (stride + 1) as usize;
    let mut dp = 0usize;
    let mut k = 0;
    while k < h {
        let rows = (h - k).min(4);
        for _ in 0..w {
            match passtype {
                0 => {
                    if flags[fp] != 0 {
                        for ci in 0..rows {
                            dec_sig_step(
                                mqc,
                                flags,
                                fp,
                                data,
                                dp + ci as usize * lw,
                                oneplushalf,
                                ci,
                                stride,
                                vsc_style && ci == 0,
                                raw,
                            );
                        }
                    }
                }
                1 => {
                    if flags[fp] != 0 {
                        for ci in 0..rows {
                            dec_ref_step(mqc, flags, fp, data, dp + ci as usize * lw, half, ci, raw);
                        }
                    }
                }
                _ => {
                    if rows == 4 && flags[fp] == 0 {
                        // Run-length mode (D.3.4).
                        mqc.curctx = T1_CTXNO_AGG as usize;
                        if mqc.decode() != 0 {
                            mqc.curctx = T1_CTXNO_UNI as usize;
                            let mut runlen = mqc.decode();
                            runlen = (runlen << 1) | mqc.decode();
                            let mut partial = true;
                            for ci in runlen..4 {
                                if !partial {
                                    mqc.curctx = opj_t1_getctxno_zc(mqc, flags[fp] >> (ci * 3)) as usize;
                                    if mqc.decode() == 0 {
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
                                let v = mqc.decode() ^ u32::from(opj_t1_getspb(lu));
                                data[dp + ci as usize * lw] =
                                    if v != 0 { -oneplushalf } else { oneplushalf };
                                opj_t1_update_flags(flags, fp, ci, v, stride, vsc_style && ci == 0);
                                partial = false;
                            }
                        }
                    } else {
                        for ci in 0..rows {
                            dec_cln_step(
                                mqc,
                                flags,
                                fp,
                                data,
                                dp + ci as usize * lw,
                                oneplushalf,
                                ci,
                                stride,
                                vsc_style && ci == 0,
                            );
                        }
                    }
                    flags[fp] &= !(T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3);
                }
            }
            fp += 1;
            dp += 1;
        }
        fp += 2;
        dp += 3 * lw;
        k += 4;
    }
    if passtype == 2 && cblksty & J2K_CCP_CBLKSTY_SEGSYM != 0 {
        // Segmentation symbol (D.5): four symbols in the uniform context.
        mqc.curctx = T1_CTXNO_UNI as usize;
        for _ in 0..4 {
            mqc.decode();
        }
    }
}

/// Decode a Part 1 code-block into `out` (`w * h` samples, row-major) with
/// `i64` coefficients, as `T1::decode_cblk` does, for code-blocks whose
/// `roishift + numbps` exceeds what it supports. The samples are in the
/// representation of `T1::decode_cblk` (value times two plus the half-step
/// bit) after the ROI descaling (H.1). `t1` provides the MQ decoder, flag
/// plane and byte buffer.
///
/// When `roishift + numbps > 62`, only the top 62 bit-planes are decoded
/// (later coding passes are ignored): ROI coefficients are exact, the
/// background coefficients lose the `roishift + numbps - 62` least
/// significant bits.
pub(crate) fn decode_cblk(
    t1: &mut T1,
    cblk: &tcd::opj_tcd_cblk_dec,
    orient: u32,
    roishift: u32,
    cblksty: u32,
    out: &mut Vec<i64>,
) -> Result<DeepDecodeInfo, &'static str> {
    let mut info = DeepDecodeInfo::default();
    let w = cblk.x1.wrapping_sub(cblk.x0) as u32;
    let h = cblk.y1.wrapping_sub(cblk.y0) as u32;
    if w > 1024 || h > 1024 || w * h > 4096 {
        return Err("invalid code-block size");
    }
    out.clear();
    out.resize((w * h) as usize, 0);
    t1.init_flags(w, h);
    t1.w = w;
    t1.h = h;
    t1.mqc.lut_ctxno_zc_orient = orient;
    reset_contexts(&mut t1.mqc);

    // Total bit-planes: `numbps` may be "negative" (wrapped) for a corrupt
    // MSB count, as in `T1::decode_cblk`; then nothing is decoded.
    let numbps = i64::from(cblk.numbps as i32);
    let total = i64::from(roishift) + numbps;
    let truncate = (total - MAX_PLANES).max(0);
    info.truncated_planes = truncate as u32;
    // Coefficients are kept scaled by 2^-truncate.
    let mut bpno_plus_one = total - truncate;
    // D.6: the bypass starts with the fifth bit-plane coded in the block.
    let raw_from = total - 4 - truncate;

    if cblk.corrupted {
        return Ok(info);
    }
    let numchunks = (cblk.numchunks as usize).min(cblk.chunks_storage.len());
    let chunks = &cblk.chunks_storage[..numchunks];
    let numsegs = (cblk.real_num_segs as usize).min(cblk.segs_storage.len());
    let Some(cblk_len) = chunks
        .iter()
        .try_fold(0u32, |acc, chunk| acc.checked_add(chunk.len))
        .filter(|len| len.checked_add(OPJ_COMMON_CBLK_DATA_EXTRA).is_some())
    else {
        return Ok(info);
    };
    let segs = &cblk.segs_storage[..numsegs];
    let segs_len = segs
        .iter()
        .try_fold(0u32, |acc, seg| acc.checked_add(seg.len));
    if segs_len.is_none_or(|len| len > cblk_len) || numchunks == 0 {
        // As `T1::decode_cblk`: leave the code-block zeroed.
        return Ok(info);
    }
    let needed = (cblk_len + OPJ_COMMON_CBLK_DATA_EXTRA) as usize;
    let mut buf = core::mem::take(&mut t1.cblkdatabuffer);
    if buf.len() < needed {
        buf.resize(needed, 0);
    }
    let mut off = 0usize;
    for chunk in chunks {
        let len = chunk.len as usize;
        if len == 0 {
            continue;
        }
        // SAFETY: each chunk borrows `len` readable bytes of the tile
        // codestream buffer (set up by t2, live for the tile decode); the
        // destination range is in bounds since `off + len <= cblk_len`.
        let src = unsafe { core::slice::from_raw_parts(chunk.data, len) };
        buf[off..off + len].copy_from_slice(src);
        off += len;
    }

    let mut passtype = 2u32;
    let mut index = 0usize;
    for seg in segs {
        let raw = bpno_plus_one <= raw_from && passtype < 2 && (cblksty & J2K_CCP_CBLKSTY_LAZY) != 0;
        let seg_len = seg.len as usize;
        let segment = &mut buf[index..index + seg_len + OPJ_COMMON_CBLK_DATA_EXTRA as usize];
        if raw {
            t1.mqc.raw_init_dec(segment, seg.len);
        } else {
            t1.mqc.init_dec(segment, seg.len);
        }
        index += seg_len;
        let mut passno = 0;
        while passno < seg.real_num_passes && bpno_plus_one >= 1 {
            let (w_, h_) = (t1.w, t1.h);
            debug_assert_eq!(out.len(), (w_ * h_) as usize);
            dec_pass(t1, out, passtype, bpno_plus_one, raw, cblksty);
            if (cblksty & J2K_CCP_CBLKSTY_RESET) != 0 && !raw {
                reset_contexts(&mut t1.mqc);
            }
            passtype += 1;
            if passtype == 3 {
                passtype = 0;
                bpno_plus_one -= 1;
            }
            passno += 1;
        }
        let segment_end = segment.as_ptr() as usize + seg_len;
        info.pterm_remaining_bytes = t1.mqc.cursor_addr().wrapping_add(2) < segment_end;
        t1.mqc.finish_dec(segment, seg.len);
    }
    info.pterm_synthesized = t1.mqc.end_of_byte_stream_counter > 2;
    t1.cblkdatabuffer = buf;

    // ROI descaling (H.1), in the scaled domain: ROI coefficients hold
    // their value shifted up by `roishift`.
    if roishift != 0 {
        let s = i64::from(roishift) - truncate;
        if s >= 63 {
            out.fill(0);
        } else if s >= 0 {
            let thresh = 1i64 << s;
            for v in out.iter_mut() {
                let mag = v.unsigned_abs() as i64;
                if mag >= thresh {
                    let m = mag >> s;
                    *v = if *v < 0 { -m } else { m };
                } else if truncate > 0 {
                    // Background: back to its scale (low bits lost).
                    let m = ((mag as i128) << truncate.min(64)).min(i64::MAX as i128) as i64;
                    *v = if *v < 0 { -m } else { m };
                }
            }
        }
    }
    Ok(info)
}

/// Whether `T1::decode_cblk` cannot decode a code-block with `numbps`
/// bit-planes and RGN shift `roishift` (it handles `roishift + numbps <= 30`).
pub(crate) fn needs_deep_decode(numbps: u32, roishift: u32) -> bool {
    i64::from(roishift) + i64::from(numbps as i32) >= 31
}

/// Sign bit of the sign-magnitude coefficients of the encoder.
const SIGN: u64 = 1 << 63;

/// Distortion decrease of a coefficient becoming significant at `bpno`
/// (`opj_t1_getnmsedec_sig` on the bits below and at the bit-plane).
fn nmsedec_sig(mag: u64, bpno: i32) -> i32 {
    if bpno > 0 {
        let i = ((mag >> bpno) & 0x7f) as u32;
        i32::from(opj_t1_getnmsedec_sig(i << 1, 1))
    } else {
        i32::from(opj_t1_getnmsedec_sig((mag & 0x7f) as u32, 0))
    }
}

/// Distortion decrease of a refinement at `bpno` (`opj_t1_getnmsedec_ref`).
fn nmsedec_ref(mag: u64, bpno: i32) -> i32 {
    if bpno > 0 {
        let i = ((mag >> bpno) & 0x7f) as u32;
        i32::from(opj_t1_getnmsedec_ref(i << 1, 1))
    } else {
        i32::from(opj_t1_getnmsedec_ref((mag & 0x7f) as u32, 0))
    }
}

/// One encoding pass (D.3, the passes of `T1::enc_sigpass`,
/// `T1::enc_refpass` and `T1::enc_clnpass`) over sign-magnitude
/// coefficients with `T1_NMSEDEC_FRACBITS` fraction bits, row-major.
fn enc_pass(t1: &mut T1, data: &[u64], passtype: u32, bpno: i32, raw: bool, cblksty: u32) -> i32 {
    let (w, h) = (t1.w, t1.h);
    let lw = w as usize;
    let stride = w + 2;
    let vsc_style = cblksty & J2K_CCP_CBLKSTY_VSC != 0;
    let one = 1u64 << (bpno + T1_NMSEDEC_FRACBITS);
    let mqc = &mut t1.mqc;
    let flags = t1.flags_storage.as_mut_slice();
    let pi_all = T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3;
    let check = T1_SIGMA_4 | T1_SIGMA_7 | T1_SIGMA_10 | T1_SIGMA_13 | pi_all;
    let mut nmsedec = 0i32;
    let mut k = 0;
    while k < h {
        let rows = (h - k).min(4);
        let fp0 = ((k / 4 + 1) * stride + 1) as usize;
        for i in 0..lw {
            let fp = fp0 + i;
            let dp = |ci: u32| (k + ci) as usize * lw + i;
            match passtype {
                0 => {
                    if flags[fp] != 0 {
                        for ci in 0..rows {
                            let f = flags[fp];
                            if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0
                                && (f & (T1_SIGMA_NEIGHBOURS << (ci * 3))) != 0
                            {
                                let d = data[dp(ci)];
                                let v = u32::from(d & one != 0);
                                if raw {
                                    mqc.bypass_enc(v);
                                } else {
                                    mqc.curctx = opj_t1_getctxno_zc(mqc, f >> (ci * 3)) as usize;
                                    mqc.encode(v);
                                }
                                if v != 0 {
                                    let lu = opj_t1_getctxtno_sc_or_spb_index(
                                        f,
                                        flags[fp - 1],
                                        flags[fp + 1],
                                        ci,
                                    );
                                    let s = u32::from(d & SIGN != 0);
                                    nmsedec += nmsedec_sig(d & !SIGN, bpno);
                                    if raw {
                                        mqc.bypass_enc(s);
                                    } else {
                                        mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
                                        mqc.encode(s ^ u32::from(opj_t1_getspb(lu)));
                                    }
                                    opj_t1_update_flags(flags, fp, ci, s, stride, vsc_style && ci == 0);
                                }
                                flags[fp] |= T1_PI_THIS << (ci * 3);
                            }
                        }
                    }
                }
                1 => {
                    for ci in 0..rows {
                        let f = flags[fp];
                        if (f & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == (T1_SIGMA_THIS << (ci * 3)) {
                            let mag = data[dp(ci)] & !SIGN;
                            nmsedec += nmsedec_ref(mag, bpno);
                            let v = u32::from(mag & one != 0);
                            if raw {
                                mqc.bypass_enc(v);
                            } else {
                                mqc.curctx = opj_t1_getctxno_mag(f >> (ci * 3)) as usize;
                                mqc.encode(v);
                            }
                            flags[fp] |= T1_MU_THIS << (ci * 3);
                        }
                    }
                }
                _ => {
                    let agg = rows == 4 && flags[fp] == 0;
                    let mut runlen = 0u32;
                    let mut skip = false;
                    if agg {
                        while runlen < 4 && data[dp(runlen)] & one == 0 {
                            runlen += 1;
                        }
                        mqc.curctx = T1_CTXNO_AGG as usize;
                        mqc.encode(u32::from(runlen != 4));
                        if runlen == 4 {
                            skip = true;
                        } else {
                            mqc.curctx = T1_CTXNO_UNI as usize;
                            mqc.encode(runlen >> 1);
                            mqc.encode(runlen & 1);
                        }
                    }
                    if !skip {
                        if (flags[fp] & check) == check {
                            for ci in runlen..4 {
                                flags[fp] &= !(T1_PI_THIS << (3 * ci));
                            }
                        } else {
                            for ci in runlen..rows {
                                let mut partial = agg && ci == runlen;
                                let d = data[dp(ci)];
                                if !partial && (flags[fp] & ((T1_SIGMA_THIS | T1_PI_THIS) << (ci * 3))) == 0 {
                                    mqc.curctx = opj_t1_getctxno_zc(mqc, flags[fp] >> (ci * 3)) as usize;
                                    let v = u32::from(d & one != 0);
                                    mqc.encode(v);
                                    partial = v != 0;
                                }
                                if partial {
                                    let lu = opj_t1_getctxtno_sc_or_spb_index(
                                        flags[fp],
                                        flags[fp - 1],
                                        flags[fp + 1],
                                        ci,
                                    );
                                    nmsedec += nmsedec_sig(d & !SIGN, bpno);
                                    mqc.curctx = opj_t1_getctxno_sc(lu) as usize;
                                    let s = u32::from(d & SIGN != 0);
                                    mqc.encode(s ^ u32::from(opj_t1_getspb(lu)));
                                    opj_t1_update_flags(flags, fp, ci, s, stride, vsc_style && ci == 0);
                                }
                                flags[fp] &= !(T1_PI_THIS << (3 * ci));
                            }
                        }
                    }
                }
            }
        }
        k += 4;
    }
    nmsedec
}

/// Encode a Part 1 code-block whose quantized coefficients (with
/// `T1_NMSEDEC_FRACBITS` fraction bits, row-major, `t1.w x t1.h`, set up by
/// `T1::allocate_buffers_line_1451`) are `coeffs`: the passes, rates and
/// distortions of `T1::encode_cblk`, for coefficients beyond its 32 bits.
/// Returns the weighted distortion decrease of the code-block.
#[allow(clippy::too_many_arguments)]
pub(crate) fn encode_cblk(
    t1: &mut T1,
    cblk: &mut tcd::opj_tcd_cblk_enc,
    coeffs: &[i64],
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
    t1.mqc.lut_ctxno_zc_orient = orient;
    let mut max = 0u64;
    let data: Vec<u64> = coeffs
        .iter()
        .map(|&v| {
            let mag = v.unsigned_abs().min(i64::MAX as u64);
            max = max.max(mag);
            mag | if v < 0 { SIGN } else { 0 }
        })
        .collect();
    // As `T1::encode_cblk`: a block below one bit-plane (9/7) records a
    // "negative" count.
    cblk.numbps = if max != 0 {
        (max.ilog2() as i32 + 1 - T1_NMSEDEC_FRACBITS) as u32
    } else {
        0
    };
    if cblk.numbps == 0 {
        cblk.totalpasses = 0;
        return 0.0;
    }
    let numbps = cblk.numbps as i32;
    let maxpasses = (numbps.max(0) as usize * 3).saturating_sub(2);
    if cblk.passes_storage.len() < maxpasses {
        cblk.passes_storage.resize(maxpasses, tcd::opj_tcd_pass::default());
    }
    let mut cumwmsedec;
    let mut passno;
    loop {
        let mut bpno = numbps - 1;
        let mut passtype = 2u32;
        cumwmsedec = 0.0;
        reset_contexts(&mut t1.mqc);
        t1.mqc.init_enc(&mut cblk.data_storage, 1);
        passno = 0usize;
        while bpno >= 0 {
            let raw = bpno < numbps - 4 && passtype < 2 && (cblksty & J2K_CCP_CBLKSTY_LAZY) != 0;
            if passno > 0 && cblk.passes_storage[passno - 1].term != 0 {
                if raw {
                    t1.mqc.bypass_init_enc();
                } else {
                    t1.mqc.restart_init_enc();
                }
            }
            let nmsedec = enc_pass(t1, &data, passtype, bpno, raw, cblksty);
            if passtype == 2 && (cblksty & J2K_CCP_CBLKSTY_SEGSYM) != 0 {
                t1.mqc.segmark_enc();
            }
            // Weighted distortion: proportional to 4^bpno, so planes beyond
            // the 32-bit coder's `1 << bpno` scale exactly from plane 30.
            cumwmsedec += 4f64.powi((bpno - 30).max(0)) * opj_t1_getwmsedec(
                nmsedec,
                compno,
                level,
                orient,
                bpno.min(30),
                qmfbid,
                stepsize,
                numcomps,
                mct_norms,
                mct_numcomps,
            );
            let term = opj_t1_enc_is_term_pass(cblk, cblksty, bpno, passtype);
            let pass = &mut cblk.passes_storage[passno];
            pass.distortiondec = cumwmsedec;
            if term {
                if raw {
                    t1.mqc.bypass_flush_enc((cblksty & J2K_CCP_CBLKSTY_PTERM) != 0);
                } else if (cblksty & J2K_CCP_CBLKSTY_PTERM) != 0 {
                    t1.mqc.erterm_enc();
                } else {
                    t1.mqc.flush();
                }
                pass.term = 1;
                pass.rate = t1.mqc.numbytes();
            } else {
                let extra = if raw {
                    t1.mqc.bypass_get_extra_bytes((cblksty & J2K_CCP_CBLKSTY_PTERM) != 0)
                } else {
                    3
                };
                pass.term = 0;
                pass.rate = t1.mqc.numbytes().wrapping_add(extra);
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
        let new_size = cblk.data_size.saturating_mul(2).min(u32::MAX - 1);
        if new_size <= cblk.data_size {
            cblk.totalpasses = 0;
            cblk.data = cblk.data_storage.as_mut_ptr().wrapping_add(1);
            return 0.0;
        }
        cblk.data_storage = vec![0; new_size as usize + 1];
        cblk.data_size = new_size;
        t1.init_flags(t1.w, t1.h);
    }
    // `cblk.data` is the cached `data_storage + 1` pointer (see
    // `opj_tcd_code_block_enc_allocate_data`).
    cblk.data = cblk.data_storage.as_mut_ptr().wrapping_add(1);
    cblk.totalpasses = passno as u32;
    let mut last = t1.mqc.numbytes();
    for pass in cblk.passes_storage[..passno].iter_mut().rev() {
        if pass.rate > last {
            pass.rate = last;
        } else {
            last = pass.rate;
        }
    }
    let mut prev = 0;
    for pass in cblk.passes_storage[..passno].iter_mut() {
        if pass.rate > 0 && cblk.data_storage[pass.rate as usize] == 0xff {
            pass.rate -= 1;
        }
        pass.len = pass.rate - prev;
        prev = pass.rate;
    }
    cumwmsedec
}

#[cfg(test)]
mod tests {
    use super::super::t1::*;
    use super::super::tcd;

    type Out = (u32, Vec<u8>, Vec<(u32, u32, u32)>, Vec<u64>, u64);

    fn cblk(w: u32, h: u32) -> tcd::opj_tcd_cblk_enc {
        let mut c = tcd::opj_tcd_cblk_enc {
            x1: i64::from(w),
            y1: i64::from(h),
            ..Default::default()
        };
        tcd::opj_tcd_code_block_enc_allocate(&mut c);
        tcd::opj_tcd_code_block_enc_allocate_data(&mut c);
        c
    }

    fn summary(c: &tcd::opj_tcd_cblk_enc, d: f64) -> Out {
        let passes = &c.passes_storage[..c.totalpasses as usize];
        let rate = passes.last().map_or(0, |p| p.rate) as usize;
        (
            c.numbps,
            c.data_storage[1..1 + rate].to_vec(),
            passes.iter().map(|p| (p.rate, p.len, p.term)).collect(),
            passes.iter().map(|p| p.distortiondec.to_bits()).collect(),
            d.to_bits(),
        )
    }

    fn narrow(w: u32, h: u32, vals: &[i32], sty: u32, qmfbid: u32) -> Out {
        let mut t1 = T1::create(true);
        assert!(t1.allocate_buffers_line_1451(w, h));
        // Stripe-column layout of the 32-bit encoder.
        let mut o = 0;
        let mut k = 0;
        while k < h {
            let rows = (h - k).min(4);
            for i in 0..w {
                for ci in 0..rows {
                    // SAFETY: `t1.data` holds `w * h` samples.
                    unsafe { *t1.data.add(o) = vals[((k + ci) * w + i) as usize] };
                    o += 1;
                }
            }
            k += 4;
        }
        let mut c = cblk(w, h);
        let d = t1.encode_cblk(&mut c, 1, 0, 2, qmfbid, 0.75, sty, 3, &[1.0, 1.5, 2.0], 3);
        summary(&c, d)
    }

    fn wide(w: u32, h: u32, vals: &[i64], sty: u32, qmfbid: u32) -> Out {
        let mut t1 = T1::create(true);
        assert!(t1.allocate_buffers_line_1451(w, h));
        let mut c = cblk(w, h);
        let d = super::encode_cblk(&mut t1, &mut c, vals, 1, 0, 2, qmfbid, 0.75, sty, 3, &[1.0, 1.5, 2.0], 3);
        summary(&c, d)
    }

    /// The 64-bit encoder produces the bytes, passes and distortions of the
    /// 32-bit one on coefficients both hold.
    #[test]
    fn wide_encoder_matches_narrow_encoder() {
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut rnd = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            seed >> 33
        };
        let styles = [
            0,
            J2K_CCP_CBLKSTY_LAZY,
            J2K_CCP_CBLKSTY_RESET,
            J2K_CCP_CBLKSTY_TERMALL,
            J2K_CCP_CBLKSTY_VSC,
            J2K_CCP_CBLKSTY_PTERM,
            J2K_CCP_CBLKSTY_SEGSYM,
            0x3f,
            J2K_CCP_CBLKSTY_LAZY | J2K_CCP_CBLKSTY_PTERM,
        ];
        for (w, h) in [(1, 1), (4, 4), (7, 5), (16, 13), (32, 32), (64, 3), (3, 64), (64, 64)] {
            for bits in [1u32, 4, 9, 17, 24, 30] {
                for &sty in &styles {
                    let sparse = rnd() % 3 == 0;
                    let vals: Vec<i32> = (0..w * h)
                        .map(|_| {
                            let m = (rnd() as i64) & ((1i64 << bits) - 1);
                            let m = if sparse && rnd() % 4 != 0 { 0 } else { m };
                            (if rnd() & 1 != 0 { -m } else { m }) as i32
                        })
                        .collect();
                    let v64: Vec<i64> = vals.iter().map(|&v| i64::from(v)).collect();
                    for qmfbid in [0, 1] {
                        assert_eq!(
                            narrow(w, h, &vals, sty, qmfbid),
                            wide(w, h, &v64, sty, qmfbid),
                            "{w}x{h} bits {bits} style {sty:#x}"
                        );
                    }
                }
            }
        }
    }

    /// Coefficients of up to 62 bits code without panicking, with one pass
    /// structure per bit-plane.
    #[test]
    fn wide_encoder_codes_deep_coefficients() {
        for bits in [31u32, 40, 50, 62] {
            let vals: Vec<i64> = (0..64i64).map(|i| ((1i64 << (bits - 1)) - i * 977) * if i % 3 == 0 { -1 } else { 1 }).collect();
            let out = wide(8, 8, &vals, J2K_CCP_CBLKSTY_LAZY, 1);
            assert_eq!(out.0, bits - T1_NMSEDEC_FRACBITS as u32);
            assert_eq!(out.2.len(), 3 * out.0 as usize - 2);
        }
    }
}
