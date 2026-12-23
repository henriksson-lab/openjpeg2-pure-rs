//! Tile decoding with 64-bit sample arithmetic: components of more than 31
//! bits (ITU-T T.800 Table A.11 allows Ssiz up to 38 bits) and code-blocks
//! whose coefficients need more than the 31 bits of the 32-bit pipeline
//! (e.g. reversibly coded 28- to 31-bit samples).
//!
//! The tile is decoded whole (the requested window is cut from the result):
//! tier-1 with `i64` coefficients (`t1_wide`; HT code-blocks through the
//! 32-bit HT decoder when they fit it), dequantisation (Annex E), the
//! inverse DWT on `i64` (5-3) or `f64` (9-7) (`dwt_wide`, Annex F), the
//! inverse RCT / ICT (Annex G) and the DC level shift with clipping
//! (G.1.2). The 32-bit pipeline stays in use for every tile it can decode,
//! so its output is unchanged.

use super::tcd::{opj_tcd, opj_tcd_is_band_empty, opj_tcd_tilecomp, TcdError};
use super::{dwt_wide, event, ht_dec, mct, openjpeg, t1, t1_wide, thread};
use core::ptr::NonNull;

const J2K_CCP_CBLKSTY_HT: u32 = 0x40;
const J2K_CCP_CBLKSTY_HTMIXED: u32 = 0x80;

/// One reconstructed tile-component of a wide decode: the samples of
/// `[x0, x1) x [y0, y1)` (component coordinates at the decoded resolution),
/// row-major, already DC shifted and clipped to the component's range.
#[derive(Clone, Debug, Default)]
pub struct WideOutComp {
    pub data: Vec<i64>,
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub resno_decoded: u32,
}

#[cfg(test)]
thread_local! {
    /// Tests: decode every tile with the wide pipeline.
    pub(crate) static FORCE_WIDE: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
}

/// Tile-component sample buffer of the wide pipeline.
enum Buf {
    Int(Vec<i64>),
    Float(Vec<f64>),
}

/// Clipping range of a `prec`-bit component (G.1.2), `prec <= 38`.
pub(crate) fn wide_range(prec: u32, sgnd: bool) -> (i64, i64) {
    let prec = prec.clamp(1, 62);
    if sgnd {
        (-(1i64 << (prec - 1)), (1i64 << (prec - 1)) - 1)
    } else {
        (0, (1i64 << prec) - 1)
    }
}

impl opj_tcd {
    /// Whether the tile just parsed by t2 needs the wide pipeline: a used
    /// component wider than 31 bits, or a Part 1 code-block whose own
    /// bit-planes (without the RGN shift, which `t1` handles) do not fit
    /// the 32-bit coefficients (`numbps >= 31`), or an HT code-block the
    /// 32-bit HT decoder rejects.
    pub(crate) fn wide_tile_needed(&self) -> bool {
        #[cfg(test)]
        if FORCE_WIDE.with(|f| f.get()) {
            return true;
        }
        // SAFETY: image / tcp are the live views set up by `decode_tile`.
        let (image, tcp) = unsafe { (&*self.image, &*self.tcp) };
        let Some(tile) = self
            .tcd_image_storage
            .as_ref()
            .and_then(|t| t.tile_storage.as_ref())
        else {
            return false;
        };
        let numcomps = (image.numcomps as usize)
            .min(tile.comps.len())
            .min(tcp.tccps_storage.len());
        for c in 0..numcomps {
            if !self.used_component.is_empty() && !self.used_component[c] {
                continue;
            }
            if image.comps_storage[c].prec > 31 {
                return true;
            }
            let tccp = &tcp.tccps_storage[c];
            let roishift = tccp.roishift.max(0) as u32;
            let ht = tccp.cblksty & J2K_CCP_CBLKSTY_HT != 0;
            let tilec = &tile.comps[c];
            for res in tilec
                .resolutions_storage
                .iter()
                .take(tilec.minimum_num_resolutions as usize)
            {
                for band in res.bands.iter().take(res.numbands as usize) {
                    for prc in band.precincts_storage.iter().take((res.pw * res.ph) as usize) {
                        for cblk in prc.cblks_dec_storage.iter().take((prc.cw * prc.ch) as usize) {
                            if ht && !cblk.mixed_part1 {
                                if cblk.numchunks > 0 && cblk.mb.saturating_add(roishift) > 30 {
                                    return true;
                                }
                            } else if cblk.numchunks > 0
                                && t1_wide::needs_deep_decode(cblk.numbps, 0)
                            {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }

    /// Decode the tile parsed by t2 with the wide pipeline, into
    /// `self.wide_out` (one entry per image component, `None` if unused).
    pub(crate) fn decode_tile_wide(
        &mut self,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<(), TcdError> {
        // SAFETY: image / tcp / cp are the live views set up by
        // `decode_tile`; separate allocations from the tile storage.
        let (image, tcp, rsiz) = unsafe { (&*self.image, &*self.tcp, (*self.cp).rsiz) };
        let numcomps = image.numcomps as usize;
        if tcp.tccps_storage.len() < numcomps {
            return Err(TcdError::InvalidComponent);
        }
        let used = |c: usize| self.used_component.is_empty() || self.used_component[c];
        // Part 2 extensions (tile and code-block geometry, ROI maps,
        // quantization, transforms) are reconstructed by the 32-bit
        // pipeline only: refuse any Part 2 codestream here.
        let p2_tile = rsiz & 0x8000 != 0
            || crate::part2::tile_mode(rsiz, tcp.p2c.as_deref())
            != crate::part2::TileMode::Part1
            || crate::part2::vms_active(rsiz, tcp.p2c.as_deref());
        if p2_tile
            || (0..numcomps).any(|c| {
                used(c) && (tcp.tccps_storage[c].p2.is_active() || tcp.tccps_storage[c].p2q.is_some())
            })
        {
            p_manager.emit(
                event::EventKind::Error,
                "ISO/IEC 15444-2 codestreams are not supported with samples beyond 31 bits or code-blocks of 31 or more bit-planes",
            );
            return Err(TcdError::T1DecodeFailed);
        }
        let window = (self.win_x0, self.win_y0, self.win_x1, self.win_y1);
        let whole = self.whole_tile_decoding;
        let check_pterm = tcp.num_layers_to_decode == tcp.numlayers
            && tcp
                .tccps_storage
                .first()
                .is_some_and(|c| c.cblksty & t1::J2K_CCP_CBLKSTY_PTERM != 0);
        let tile_ptr = self
            .tcd_image_storage
            .as_ref()
            .map(|t| t.tiles)
            .ok_or(TcdError::InconsistentTileData)?;
        let mut bufs: Vec<Option<(Buf, usize)>> = Vec::with_capacity(numcomps);
        let mut t1 = t1::T1::create(false);
        for c in 0..numcomps {
            if !used(c) {
                bufs.push(None);
                continue;
            }
            let tccp = &tcp.tccps_storage[c];
            let resno_decoded = image.comps_storage[c].resno_decoded;
            // Code-blocks the window needs (all for a whole-tile decode), in
            // the traversal order below, from shared reads of the tile.
            let interest: Vec<bool> = {
                // SAFETY: `tile_ptr` is the tile owned by
                // `self.tcd_image_storage`; no mutable reference into it is
                // live here.
                let tile = unsafe { &*tile_ptr };
                let tilec = tile.comps.get(c).ok_or(TcdError::InvalidComponent)?;
                let mut v = Vec::new();
                for (resno, res) in tilec
                    .resolutions_storage
                    .iter()
                    .enumerate()
                    .take((resno_decoded + 1) as usize)
                {
                    for band in res.bands.iter().take(res.numbands as usize) {
                        for prc in band.precincts_storage.iter().take((res.pw * res.ph) as usize) {
                            for cblk in prc.cblks_dec_storage.iter().take((prc.cw * prc.ch) as usize) {
                                v.push(
                                    whole
                                        || super::tcd::opj_tcd_is_subband_area_of_interest(
                                            tcp,
                                            image,
                                            tile,
                                            window.0,
                                            window.1,
                                            window.2,
                                            window.3,
                                            c as u32,
                                            resno as u32,
                                            band.bandno,
                                            cblk.x0 as u32,
                                            cblk.y0 as u32,
                                            cblk.x1 as u32,
                                            cblk.y1 as u32,
                                        ),
                                );
                            }
                        }
                    }
                }
                v
            };
            let mut interest = interest.into_iter();
            // SAFETY: as above; the shared borrow has ended and this is the
            // only reference into the tile until the next component.
            let comps: &mut Vec<opj_tcd_tilecomp> = unsafe { &mut (*tile_ptr).comps };
            let tilec = comps.get_mut(c).ok_or(TcdError::InvalidComponent)?;
            let numres = resno_decoded + 1;
            if numres > tilec.numresolutions || numres > tilec.minimum_num_resolutions {
                return Err(TcdError::InconsistentTileData);
            }
            let levels: Vec<dwt_wide::Level> = tilec.resolutions_storage[..numres as usize]
                .iter()
                .map(|r| {
                    (
                        r.x0,
                        r.y0,
                        (r.x1 - r.x0).max(0) as usize,
                        (r.y1 - r.y0).max(0) as usize,
                    )
                })
                .collect();
            let (_, _, w, h) = *levels.last().ok_or(TcdError::InconsistentTileData)?;
            let n = w.checked_mul(h).ok_or(TcdError::TileDataSizeExceedsSystemLimits)?;
            let reversible = tccp.qmfbid == 1;
            let mut ibuf: Vec<i64> = Vec::new();
            let mut fbuf: Vec<f64> = Vec::new();
            let alloc = if reversible {
                ibuf.try_reserve_exact(n).map(|_| ibuf.resize(n, 0))
            } else {
                fbuf.try_reserve_exact(n).map(|_| fbuf.resize(n, 0.0))
            };
            if alloc.is_err() {
                p_manager.emit(event::EventKind::Error, "Size of tile data exceeds system limits");
                return Err(TcdError::OutOfMemory);
            }
            let roishift = tccp.roishift.max(0) as u32;
            let mut wide = Vec::new();
            for resno in 0..numres as usize {
                let (pw, ph) = if resno > 0 {
                    let p = &tilec.resolutions_storage[resno - 1];
                    (p.x1 - p.x0, p.y1 - p.y0)
                } else {
                    (0, 0)
                };
                let numbands = tilec.resolutions_storage[resno].numbands as usize;
                let nprec = (tilec.resolutions_storage[resno].pw * tilec.resolutions_storage[resno].ph) as usize;
                for bandno in 0..numbands {
                    let band = &mut tilec.resolutions_storage[resno].bands[bandno];
                    let (bx0, by0, orient, stepsize) = (band.x0, band.y0, band.bandno, band.stepsize);
                    for prc in band.precincts_storage.iter_mut().take(nprec) {
                        let ncblk = (prc.cw * prc.ch) as usize;
                        for cblk in prc.cblks_dec_storage.iter_mut().take(ncblk) {
                            let (cw, ch) = (
                                cblk.x1.wrapping_sub(cblk.x0),
                                cblk.y1.wrapping_sub(cblk.y0),
                            );
                            if cw <= 0 || ch <= 0 {
                                interest.next();
                                continue;
                            }
                            if !interest.next().unwrap_or(false) {
                                continue;
                            }
                            let is_ht = tccp.cblksty & J2K_CCP_CBLKSTY_HT != 0 && !cblk.mixed_part1;
                            if is_ht {
                                decode_ht_cblk(
                                    &mut t1,
                                    cblk,
                                    orient,
                                    roishift,
                                    tccp.cblksty,
                                    check_pterm,
                                    p_manager,
                                    &mut wide,
                                )?;
                            } else {
                                let info = t1_wide::decode_cblk(
                                    &mut t1,
                                    cblk,
                                    orient,
                                    roishift,
                                    tccp.cblksty & !(J2K_CCP_CBLKSTY_HT | J2K_CCP_CBLKSTY_HTMIXED),
                                    &mut wide,
                                )
                                .map_err(|e| {
                                    p_manager.emit(event::EventKind::Error, e);
                                    TcdError::T1DecodeFailed
                                })?;
                                if check_pterm && info.pterm_remaining_bytes {
                                    p_manager.emit(
                                        event::EventKind::Warning,
                                        "PTERM check failure: remaining bytes in code block",
                                    );
                                } else if check_pterm && info.pterm_synthesized {
                                    p_manager.emit(
                                        event::EventKind::Warning,
                                        "PTERM check failure: synthesized markers read",
                                    );
                                }
                            }
                            // Position of the code-block in the sub-band layout
                            // of the tile buffer (as `opj_t1_clbl_decode_processor`).
                            let mut x = cblk.x0 - bx0;
                            let mut y = cblk.y0 - by0;
                            if orient & 1 != 0 {
                                x += pw;
                            }
                            if orient & 2 != 0 {
                                y += ph;
                            }
                            let (cw, ch) = (cw as usize, ch as usize);
                            if x < 0 || y < 0 || x as usize + cw > w || y as usize + ch > h {
                                return Err(TcdError::InconsistentTileData);
                            }
                            let half_step = 0.5 * f64::from(stepsize);
                            for j in 0..ch {
                                let src = &wide[j * cw..(j + 1) * cw];
                                let d = (y as usize + j) * w + x as usize;
                                if reversible {
                                    for (o, &v) in ibuf[d..d + cw].iter_mut().zip(src) {
                                        *o = v / 2;
                                    }
                                } else {
                                    for (o, &v) in fbuf[d..d + cw].iter_mut().zip(src) {
                                        *o = v as f64 * half_step;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            let dwt = if reversible {
                dwt_wide::decode_53(&mut ibuf, w, &levels)
            } else {
                dwt_wide::decode_97(&mut fbuf, w, &levels)
            };
            if dwt.is_err() {
                return Err(TcdError::DwtDecodeFailed);
            }
            bufs.push(Some((
                if reversible {
                    Buf::Int(ibuf)
                } else {
                    Buf::Float(fbuf)
                },
                w,
            )));
        }

        // Inverse component transform (Annex G), on components 0..2 when
        // every component is decoded (as `mct_decode`).
        if tcp.mct != 0 && self.used_component.is_empty() {
            if tcp.mct == 2 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Custom multiple component transforms are not supported with samples wider than 31 bits",
                );
                return Err(TcdError::MctDecodeFailed);
            }
            if numcomps < 3 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Number of components is inconsistent with a MCT. Skip the MCT step.",
                );
            } else {
                let lens: Vec<usize> = bufs[..3]
                    .iter()
                    .map(|b| match b {
                        Some((Buf::Int(v), _)) => v.len(),
                        Some((Buf::Float(v), _)) => v.len(),
                        None => usize::MAX,
                    })
                    .collect();
                let res_same = (1..3).all(|c| {
                    image.comps_storage[c].resno_decoded == image.comps_storage[0].resno_decoded
                });
                if lens[0] != lens[1] || lens[0] != lens[2] || !res_same {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Tiles don't all have the same dimension. Skip the MCT step.",
                    );
                    return Err(TcdError::MctDecodeFailed);
                }
                let (a, rest) = bufs.split_at_mut(1);
                let (b, rest) = rest.split_at_mut(1);
                match (&mut a[0], &mut b[0], &mut rest[0]) {
                    (Some((Buf::Int(y), _)), Some((Buf::Int(u), _)), Some((Buf::Int(v), _)))
                        if tcp.tccps_storage[0].qmfbid == 1 =>
                    {
                        // G.2.2 (RCT), Equation G-7.
                        for ((y, u), v) in y.iter_mut().zip(u.iter_mut()).zip(v.iter_mut()) {
                            let (yy, uu, vv) = (*y, *u, *v);
                            let g = yy - ((uu + vv) >> 2);
                            *y = vv + g;
                            *u = g;
                            *v = uu + g;
                        }
                    }
                    (Some((Buf::Float(y), _)), Some((Buf::Float(u), _)), Some((Buf::Float(v), _)))
                        if tcp.tccps_storage[0].qmfbid != 1 =>
                    {
                        // G.3.2 (ICT), Equation G-10 (the 32-bit decoder's constants).
                        for ((y, u), v) in y.iter_mut().zip(u.iter_mut()).zip(v.iter_mut()) {
                            let (yy, uu, vv) = (*y, *u, *v);
                            *y = yy + vv * f64::from(1.402f32);
                            *u = yy - (uu * f64::from(0.34413f32) + vv * f64::from(0.71414f32));
                            *v = yy + uu * f64::from(1.772f32);
                        }
                    }
                    _ => {
                        p_manager.emit(
                            event::EventKind::Error,
                            "Components of different wavelet transforms with a MCT",
                        );
                        return Err(TcdError::MctDecodeFailed);
                    }
                }
            }
        }

        // DC level shift and clipping (G.1.2), and the requested window.
        let mut outs = Vec::with_capacity(numcomps);
        for (c, buf) in bufs.into_iter().enumerate() {
            let Some((buf, stride)) = buf else {
                outs.push(None);
                continue;
            };
            let ic = &image.comps_storage[c];
            // G.1.2: unsigned components are shifted by 2^(prec - 1). (The
            // i32 `m_dc_level_shift` cannot hold it beyond 31 bits; Part 2
            // offsets are not supported here, see above.)
            let shift = if ic.sgnd == 0 { 1i64 << (ic.prec.clamp(1, 62) - 1) } else { 0 };
            let (lo, hi) = wide_range(ic.prec, ic.sgnd != 0);
            // SAFETY: as above.
            let tilec = unsafe { &(&(*tile_ptr).comps)[c] };
            let res = &tilec.resolutions_storage[ic.resno_decoded as usize];
            let (x0, y0, x1, y1) = if whole {
                (res.x0, res.y0, res.x1, res.y1)
            } else {
                (
                    i64::from(res.win_x0),
                    i64::from(res.win_y0),
                    i64::from(res.win_x1),
                    i64::from(res.win_y1),
                )
            };
            if x0 < res.x0 || y0 < res.y0 || x1 > res.x1 || y1 > res.y1 || x1 < x0 || y1 < y0 {
                return Err(TcdError::InvalidTileWindow);
            }
            let (ow, oh) = ((x1 - x0) as usize, (y1 - y0) as usize);
            let mut data = Vec::new();
            data.try_reserve_exact(ow * oh)
                .map_err(|_| TcdError::OutOfMemory)?;
            for j in 0..oh {
                let base = (j + (y0 - res.y0) as usize) * stride + (x0 - res.x0) as usize;
                match &buf {
                    Buf::Int(v) => data.extend(
                        v[base..base + ow]
                            .iter()
                            .map(|&s| s.saturating_add(shift).clamp(lo, hi)),
                    ),
                    Buf::Float(v) => data.extend(v[base..base + ow].iter().map(|&s| {
                        // As the 32-bit decoder: round half to even, then shift.
                        (s.round_ties_even() as i64).saturating_add(shift).clamp(lo, hi)
                    })),
                }
            }
            outs.push(Some(WideOutComp {
                data,
                x0,
                y0,
                x1,
                y1,
                resno_decoded: ic.resno_decoded,
            }));
        }
        self.wide_out = outs;
        Ok(())
    }
}

/// HT code-block of a wide tile: decoded by the 32-bit HT decoder when it
/// fits it (the samples are then widened), else rejected.
#[allow(clippy::too_many_arguments)]
fn decode_ht_cblk(
    t1: &mut t1::T1,
    cblk: &mut super::tcd::opj_tcd_cblk_dec,
    orient: u32,
    roishift: u32,
    cblksty: u32,
    check_pterm: bool,
    p_manager: &mut dyn event::EventReporter,
    out: &mut Vec<i64>,
) -> Result<(), TcdError> {
    let w = cblk.x1.wrapping_sub(cblk.x0) as u32;
    let h = cblk.y1.wrapping_sub(cblk.y0) as u32;
    if cblk.mb.saturating_add(roishift) > 30 {
        p_manager.emit(
            event::EventKind::Error,
            "HT code-blocks with more than 30 bit-planes are not supported",
        );
        return Err(TcdError::T1DecodeFailed);
    }
    // Decode into `t1.data` (whole code-block buffer).
    cblk.decoded_data_storage.clear();
    cblk.decoded_data = core::ptr::null_mut();
    // The HT decoder reports through a raw reporter handle.
    // SAFETY: the reporter outlives this call; no other reference to it is
    // used while the decoder runs.
    let reporter: NonNull<dyn event::EventReporter> = unsafe {
        core::mem::transmute::<NonNull<dyn event::EventReporter + '_>, NonNull<dyn event::EventReporter>>(
            NonNull::from(&mut *p_manager),
        )
    };
    // Single-threaded: no reporter lock needed.
    if !ht_dec::opj_t1_ht_decode_cblk(
        t1,
        cblk,
        orient,
        roishift,
        cblksty,
        reporter,
        thread::MutexHandle::NONE,
        check_pterm,
    ) {
        return Err(TcdError::T1DecodeFailed);
    }
    let n = (w * h) as usize;
    out.clear();
    if t1.w != w || t1.h != h || t1.data_storage.len() < n {
        out.resize(n, 0);
        return Ok(());
    }
    // ROI descaling (H.1) as `opj_t1_clbl_decode_processor`.
    out.extend(t1.data_storage[..n].iter().map(|&v| {
        let v = i64::from(v);
        if roishift == 0 {
            return v;
        }
        let mag = v.abs();
        if mag >= 1i64 << roishift {
            let m = mag >> roishift;
            if v < 0 {
                -m
            } else {
                m
            }
        } else {
            v
        }
    }));
    Ok(())
}

/// Copy the tile-components of the last wide decode (`tcd.wide_out`) into
/// the output image components: `i64` storage for components wider than 31
/// bits, `i32` otherwise (the samples are clipped to the precision, so they
/// fit).
pub fn update_image_data_wide(p_tcd: &mut opj_tcd, p_output_image: &mut openjpeg::opj_image) -> bool {
    let numcomps = (p_output_image.numcomps as usize).min(p_output_image.comps_storage.len());
    for (src, dest) in p_tcd
        .wide_out
        .iter()
        .zip(p_output_image.comps_storage[..numcomps].iter_mut())
    {
        let Some(src) = src else { continue };
        dest.resno_decoded = src.resno_decoded;
        let Some(scale) = 1i64.checked_shl(dest.factor) else {
            return false;
        };
        let dx0 = (i64::from(dest.x0) + scale - 1) / scale;
        let dy0 = (i64::from(dest.y0) + scale - 1) / scale;
        let (dw, dh) = (i64::from(dest.w), i64::from(dest.h));
        let x0 = src.x0.max(dx0);
        let y0 = src.y0.max(dy0);
        let x1 = src.x1.min(dx0 + dw);
        let y1 = src.y1.min(dy0 + dh);
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let sw = src.x1 - src.x0;
        if src.data.len() as i64 != sw * (src.y1 - src.y0) {
            return false;
        }
        let len = (dw * dh) as usize;
        let wide = dest.is_wide();
        let held = if wide {
            dest.data64_storage.len()
        } else {
            dest.data_storage.len()
        };
        if held != len {
            let ok = if wide {
                let mut v = Vec::new();
                let r = v.try_reserve_exact(len).map(|_| v.resize(len, 0i64));
                dest.data64_storage = v;
                r.is_ok()
            } else {
                let mut v = Vec::new();
                let r = v.try_reserve_exact(len).map(|_| v.resize(len, 0i32));
                dest.data_storage = v;
                r.is_ok()
            };
            if !ok {
                return false;
            }
        }
        let w = (x1 - x0) as usize;
        for y in y0..y1 {
            let s = ((y - src.y0) * sw + (x0 - src.x0)) as usize;
            let d = ((y - dy0) * dw + (x0 - dx0)) as usize;
            if wide {
                dest.data64_storage[d..d + w].copy_from_slice(&src.data[s..s + w]);
            } else {
                for (o, &v) in dest.data_storage[d..d + w].iter_mut().zip(&src.data[s..s + w]) {
                    *o = v as i32;
                }
            }
        }
    }
    p_tcd.wide_out.clear();
    true
}

#[cfg(test)]
mod tests {
    use super::FORCE_WIDE;
    use crate::api::{ColorSpace, Decoder, Encoder, Image, ImageComponent};

    fn decode_both(d: &Decoder, bytes: &[u8]) -> (Image, Image) {
        FORCE_WIDE.with(|f| f.set(false));
        let a = d.decode(bytes).unwrap();
        FORCE_WIDE.with(|f| f.set(true));
        let b = d.decode(bytes);
        FORCE_WIDE.with(|f| f.set(false));
        (a, b.unwrap())
    }

    fn image(w: u32, h: u32, n: usize, prec: u8, signed: bool, sub: bool) -> Image {
        let comps = (0..n)
            .map(|c| {
                let (dx, dy) = if sub && c > 0 { (2, 1) } else { (1, 1) };
                let (cw, ch) = (w.div_ceil(dx), h.div_ceil(dy));
                let lo = if signed { -(1i64 << (prec - 1)) } else { 0 };
                let span = 1i64 << prec;
                let data = (0..cw * ch)
                    .map(|i| {
                        let (x, y) = (i64::from(i % cw), i64::from(i / cw));
                        let v = (x * 37 + y * 11 + c as i64 * 5) * span / 97 + (x * y) % 13;
                        (lo + v.rem_euclid(span)) as i32
                    })
                    .collect();
                ImageComponent::new(cw, ch, prec, signed, data)
                    .unwrap()
                    .with_subsampling(dx, dy)
            })
            .collect();
        Image::new(w, h, ColorSpace::Srgb, comps).unwrap()
    }

    /// The wide pipeline decodes 32-bit-pipeline streams to the same
    /// samples (reversible) or within one (irreversible: f64 instead of f32).
    #[test]
    fn forced_wide_matches_32_bit_pipeline() {
        let cases: Vec<(Encoder, Image, i64)> = vec![
            (Encoder::new(), image(37, 29, 1, 8, false, false), 0),
            (Encoder::new().mct(true), image(40, 33, 3, 12, false, false), 0),
            (Encoder::new().mct(true).irreversible(true), image(40, 33, 3, 10, false, false), 1),
            (Encoder::new().irreversible(true), image(23, 31, 1, 16, true, false), 1),
            (Encoder::new().tile_size(16, 16).resolutions(3), image(45, 38, 3, 8, false, true), 0),
            (Encoder::new().code_block_size(8, 8).resolutions(4), image(70, 20, 1, 24, false, false), 0),
            (Encoder::new().high_throughput(true), image(33, 27, 1, 12, true, false), 0),
            (Encoder::new().quality_layers(&[20.0, 5.0]), image(64, 64, 1, 8, false, false), 0),
        ];
        for (k, (enc, img, tol)) in cases.into_iter().enumerate() {
            let bytes = enc.encode(&img).unwrap();
            for d in [
                Decoder::new(),
                Decoder::new().reduce(1),
                Decoder::new().region(3, 5, 17, 11),
                Decoder::new().layers(1),
                Decoder::new().components(&[0]),
            ] {
                let (a, b) = decode_both(&d, &bytes);
                assert_eq!(a.components.len(), b.components.len());
                for (ca, cb) in a.components.iter().zip(&b.components) {
                    assert_eq!((ca.width, ca.height), (cb.width, cb.height), "case {k}");
                    let worst = ca.data.iter().zip(&cb.data).map(|(x, y)| (x - y).abs()).max().unwrap_or(0);
                    assert!(worst <= tol, "case {k}: {worst} > {tol} ({d:?})");
                }
            }
        }
    }
}

#[cfg(test)]
mod conformance_tests {
    use super::FORCE_WIDE;
    use crate::api::Decoder;

    /// `OPJ_WIDE_DIR=dir cargo test --release --lib wide_dir -- --ignored`:
    /// every codestream / JP2 file in `dir` decodes to the same samples
    /// through the wide pipeline (within `OPJ_WIDE_TOL`, default 0; the
    /// irreversible 9-7 runs in f64 there, in f32 in the 32-bit pipeline).
    #[test]
    #[ignore]
    fn wide_dir() {
        let Ok(dir) = std::env::var("OPJ_WIDE_DIR") else {
            return;
        };
        let tol: i64 = std::env::var("OPJ_WIDE_TOL").ok().and_then(|t| t.parse().ok()).unwrap_or(0);
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
        names.sort();
        let mut bad = 0;
        for p in names {
            let Ok(bytes) = std::fs::read(&p) else { continue };
            FORCE_WIDE.with(|f| f.set(false));
            let Ok(a) = Decoder::new().decode(&bytes) else { continue };
            FORCE_WIDE.with(|f| f.set(true));
            let b = Decoder::new().decode(&bytes);
            FORCE_WIDE.with(|f| f.set(false));
            let msg = match b {
                Err(e) => format!("wide decode failed: {e}"),
                Ok(b) => {
                    let worst = a
                        .components
                        .iter()
                        .zip(&b.components)
                        .map(|(x, y)| {
                            if x.data.len() != y.data.len() {
                                i64::MAX
                            } else {
                                x.data.iter().zip(&y.data).map(|(s, t)| (s - t).abs()).max().unwrap_or(0)
                            }
                        })
                        .max()
                        .unwrap_or(0);
                    if worst <= tol {
                        println!("ok   {} (max diff {worst})", p.display());
                        continue;
                    }
                    format!("max diff {worst}")
                }
            };
            bad += 1;
            println!("FAIL {}: {msg}", p.display());
        }
        assert_eq!(bad, 0);
    }
}

/// Nominal precision limit for the narrow encoder. Reversible coefficients
/// near this limit also need a range check after the DWT (see `dwt_encode`).
///
/// Reversible: up to 24 bits (25 without a wavelet transform). Irreversible:
/// a quantized coefficient reaches `2^(prec - 1) * N_LL * 2^6` (the 9-7
/// low-pass has unit DC gain, the step size of the lowest band is
/// `1 / N_LL`, its synthesis norm), so `prec - 1 + log2(N_LL) + 6 < 31`; for
/// the default 5 decomposition levels that is 20 bits. (Beyond, C and
/// earlier versions of this port wrote streams that decode to garbage for
/// bright, smooth content.)
pub(crate) fn narrow_encode_ok(prec: u32, numresolutions: u32, reversible: bool) -> bool {
    if reversible {
        return prec <= if numresolutions <= 1 { 25 } else { 24 };
    }
    let levels = numresolutions.saturating_sub(1);
    let norm = super::dwt::opj_dwt_getnorm_real(levels, 0);
    prec <= 25 && f64::from(prec) - 1.0 + norm.log2() + 6.0 < 31.0
}

impl opj_tcd {
    /// Whether the tile set up by `init_encode_tile` is encoded by the wide
    /// pipeline (a component beyond the 32-bit pipeline's precision).
    pub(crate) fn wide_encode_needed(&self) -> bool {
        // SAFETY: `image` is the encoder's private image (see `init`).
        let Some(image) = (unsafe { self.image.as_ref() }) else {
            return false;
        };
        let Some(tile) = self
            .tcd_image_storage
            .as_ref()
            .and_then(|t| t.tile_storage.as_ref())
        else {
            return false;
        };
        // SAFETY: `cp` is the codec's coding parameters (see `init`).
        let Some(cp) = (unsafe { self.cp.as_ref() }) else {
            return false;
        };
        let Some(tcp) = cp.tcps_storage.first() else {
            return false;
        };
        let reversible = tcp.tccps_storage.first().is_none_or(|c| c.qmfbid == 1);
        // An odd singleton doubles in each direction, and RCT differences
        // can require one extra bit before the wavelet transform. Prefer
        // wide coding near the limit. HT and Part 2 have only the narrow
        // path, where we check the actual coefficients before tier-1.
        let can_widen = cp.p2enc.is_none() && tcp.mct != 2
            && tcp.tccps_storage.iter().all(|c| c.cblksty & J2K_CCP_CBLKSTY_HT == 0);
        image.comps_storage.iter().zip(&tile.comps).take(image.numcomps as usize)
            .enumerate().any(|(i, (c, tc))| {
                let rct_chroma = tcp.mct == 1 && matches!(i, 1 | 2);
                !narrow_encode_ok(c.prec, tc.numresolutions, reversible)
                    || (can_widen && reversible && tc.numresolutions > 1
                        && c.prec + u32::from(rct_chroma) >= 24)
            })
    }

    /// Copy the current tile's samples from the encoder image into
    /// `self.wide_in` (one `i64` buffer per component, tile-component area).
    pub(crate) fn load_wide_input(&mut self) -> Result<(), TcdError> {
        // SAFETY: as `wide_encode_needed`.
        let image = unsafe { self.image.as_ref() }.ok_or(TcdError::InconsistentTileData)?;
        let tile = self
            .tcd_image_storage
            .as_ref()
            .and_then(|t| t.tile_storage.as_ref())
            .ok_or(TcdError::InconsistentTileData)?;
        let numcomps = image.numcomps as usize;
        if image.comps_storage.len() < numcomps || tile.comps.len() < numcomps {
            return Err(TcdError::InvalidComponent);
        }
        let mut bufs = Vec::with_capacity(numcomps);
        for (comp, tilec) in image.comps_storage[..numcomps].iter().zip(&tile.comps) {
            if comp.dx == 0 || comp.dy == 0 {
                return Err(TcdError::InvalidComponent);
            }
            let ox = i64::from(image.x0.div_ceil(comp.dx));
            let oy = i64::from(image.y0.div_ceil(comp.dy));
            let iw = i64::from(image.x1.div_ceil(comp.dx)) - ox;
            let ih = i64::from(image.y1.div_ceil(comp.dy)) - oy;
            let (x0, y0) = (tilec.x0 - ox, tilec.y0 - oy);
            let (w, h) = (
                (tilec.x1 - tilec.x0).max(0),
                (tilec.y1 - tilec.y0).max(0),
            );
            if x0 < 0 || y0 < 0 || x0 + w > iw || y0 + h > ih {
                return Err(TcdError::InconsistentTileData);
            }
            let n = (w * h) as usize;
            let need = (iw * ih) as usize;
            let src_len = if comp.is_wide() {
                comp.data64_storage.len()
            } else {
                comp.data_storage.len()
            };
            if src_len < need {
                return Err(TcdError::TileDataSizeMismatch {
                    expected: need,
                    actual: src_len,
                });
            }
            let mut v: Vec<i64> = Vec::new();
            v.try_reserve_exact(n).map_err(|_| TcdError::OutOfMemory)?;
            for y in 0..h {
                let s = ((y0 + y) * iw + x0) as usize;
                if comp.is_wide() {
                    v.extend_from_slice(&comp.data64_storage[s..s + w as usize]);
                } else {
                    v.extend(comp.data_storage[s..s + w as usize].iter().map(|&x| i64::from(x)));
                }
            }
            bufs.push(v);
        }
        self.wide_in = bufs;
        Ok(())
    }

    /// Transforms and tier-1 coding of a tile with the wide pipeline (the
    /// first part of `encode_tile`; rate allocation and tier-2 are shared).
    pub(crate) fn encode_tile_wide_t1(&mut self) -> Result<(), TcdError> {
        // SAFETY: tcp / image / cp are the live views set by `encode_tile`.
        let (tcp, image) = unsafe { (&*self.tcp, &*self.image) };
        let mut input = core::mem::take(&mut self.wide_in);
        let numcomps = image.numcomps as usize;
        let tile = self
            .tcd_image_storage
            .as_mut()
            .and_then(|t| t.tile_storage.as_mut())
            .ok_or(TcdError::InconsistentTileData)?;
        if input.len() != numcomps || tile.comps.len() < numcomps || tcp.tccps_storage.len() < numcomps {
            return Err(TcdError::InvalidComponent);
        }
        if tcp.mct == 2 {
            return Err(TcdError::MctEncodeFailed);
        }
        if tcp.tccps_storage[..numcomps]
            .iter()
            .any(|c| c.cblksty & J2K_CCP_CBLKSTY_HT != 0)
        {
            return Err(TcdError::T1EncodeFailed);
        }
        // DC level shift (G.1.2) and the forward component transform (G.2 / G.3).
        let mut bufs: Vec<Buf> = Vec::with_capacity(numcomps);
        for (c, data) in input.drain(..).enumerate() {
            let comp = &image.comps_storage[c];
            let shift = if comp.sgnd == 0 {
                1i64 << (comp.prec.clamp(1, 62) - 1)
            } else {
                0
            };
            bufs.push(if tcp.tccps_storage[c].qmfbid == 1 {
                let mut d = data;
                d.iter_mut().for_each(|v| *v -= shift);
                Buf::Int(d)
            } else {
                let mut f = Vec::new();
                f.try_reserve_exact(data.len()).map_err(|_| TcdError::OutOfMemory)?;
                f.extend(data.iter().map(|&v| (v - shift) as f64));
                Buf::Float(f)
            });
        }
        if tcp.mct == 1 && numcomps >= 3 {
            let (a, rest) = bufs.split_at_mut(1);
            let (b, rest) = rest.split_at_mut(1);
            match (&mut a[0], &mut b[0], &mut rest[0]) {
                (Buf::Int(r), Buf::Int(g), Buf::Int(bl)) if r.len() == g.len() && r.len() == bl.len() => {
                    // Equation G-6.
                    for ((r, g), b) in r.iter_mut().zip(g.iter_mut()).zip(bl.iter_mut()) {
                        let (rr, gg, bb) = (*r, *g, *b);
                        *r = (rr + 2 * gg + bb) >> 2;
                        *g = bb - gg;
                        *b = rr - gg;
                    }
                }
                (Buf::Float(r), Buf::Float(g), Buf::Float(bl)) if r.len() == g.len() && r.len() == bl.len() => {
                    // Equation G-9 (the 32-bit encoder's coefficients).
                    let k = |x: f32| f64::from(x);
                    for ((r, g), b) in r.iter_mut().zip(g.iter_mut()).zip(bl.iter_mut()) {
                        let (rr, gg, bb) = (*r, *g, *b);
                        *r = (gg * k(0.587) + bb * k(0.114)) + rr * k(0.299);
                        *g = (gg * k(-0.331260) + bb * k(0.5)) + rr * k(-0.16875);
                        *b = (gg * k(-0.41869) + bb * k(-0.08131)) + rr * k(0.5);
                    }
                }
                _ => return Err(TcdError::MctEncodeFailed),
            }
        }
        // Forward DWT (Annex F) and tier-1, code-block by code-block.
        let mct_norms_real = mct::opj_mct_get_mct_norms_real();
        let mct_norms_int = mct::opj_mct_get_mct_norms();
        let (mct_norms, mct_numcomps): (&[f64], u32) = if tcp.mct == 1 {
            if tcp.tccps_storage[0].qmfbid == 0 {
                (&mct_norms_real[..], 3)
            } else {
                (&mct_norms_int[..], 3)
            }
        } else {
            (&[], image.numcomps)
        };
        let mut t1 = t1::T1::create(true);
        let mut coeffs: Vec<i64> = Vec::new();
        tile.distotile = 0.0;
        let tile_numcomps = tile.numcomps;
        let mut distotile = 0.0;
        for (c, buf) in bufs.iter_mut().enumerate() {
            let tccp = &tcp.tccps_storage[c];
            let tilec = &mut tile.comps[c];
            let numres = tilec.numresolutions as usize;
            let levels: Vec<dwt_wide::Level> = tilec.resolutions_storage[..numres]
                .iter()
                .map(|r| {
                    (
                        r.x0,
                        r.y0,
                        (r.x1 - r.x0).max(0) as usize,
                        (r.y1 - r.y0).max(0) as usize,
                    )
                })
                .collect();
            let w = (tilec.x1 - tilec.x0).max(0) as usize;
            let ok = match buf {
                Buf::Int(d) => dwt_wide::encode_53(d, w, &levels),
                Buf::Float(d) => dwt_wide::encode_97(d, w, &levels),
            };
            if ok.is_err() {
                return Err(TcdError::DwtEncodeFailed);
            }
            for resno in 0..numres {
                let (pw, ph) = if resno > 0 {
                    let p = &tilec.resolutions_storage[resno - 1];
                    (p.x1 - p.x0, p.y1 - p.y0)
                } else {
                    (0, 0)
                };
                let res = &mut tilec.resolutions_storage[resno];
                let nprec = (res.pw * res.ph) as usize;
                for band in res.bands.iter_mut().take(res.numbands as usize) {
                    if opj_tcd_is_band_empty(band) {
                        continue;
                    }
                    let (bx0, by0, orient, stepsize) = (band.x0, band.y0, band.bandno, band.stepsize);
                    for prc in band.precincts_storage.iter_mut().take(nprec) {
                        let ncblk = (prc.cw * prc.ch) as usize;
                        for cblk in prc.cblks_enc_storage.iter_mut().take(ncblk) {
                            let cw = cblk.x1.wrapping_sub(cblk.x0).max(0) as u32;
                            let ch = cblk.y1.wrapping_sub(cblk.y0).max(0) as u32;
                            if !t1.allocate_buffers_line_1451(cw, ch) {
                                return Err(TcdError::T1EncodeFailed);
                            }
                            let mut x = cblk.x0 - bx0;
                            let mut y = cblk.y0 - by0;
                            if orient & 1 != 0 {
                                x += pw;
                            }
                            if orient & 2 != 0 {
                                y += ph;
                            }
                            coeffs.clear();
                            if cw > 0 && ch > 0 {
                                let (cw, ch) = (cw as usize, ch as usize);
                                let h = match buf {
                                    Buf::Int(d) => d.len(),
                                    Buf::Float(d) => d.len(),
                                } / w.max(1);
                                if x < 0 || y < 0 || x as usize + cw > w || y as usize + ch > h {
                                    return Err(TcdError::InconsistentTileData);
                                }
                                let inv = 1.0 / f64::from(stepsize);
                                for j in 0..ch {
                                    let s = (y as usize + j) * w + x as usize;
                                    match buf {
                                        // `T1_NMSEDEC_FRACBITS` fraction bits.
                                        Buf::Int(d) => coeffs.extend(d[s..s + cw].iter().map(|&v| v << 6)),
                                        Buf::Float(d) => coeffs.extend(
                                            d[s..s + cw]
                                                .iter()
                                                .map(|&v| (v * inv * 64.0).round_ties_even() as i64),
                                        ),
                                    }
                                }
                            }
                            distotile += t1_wide::encode_cblk(
                                &mut t1,
                                cblk,
                                &coeffs,
                                orient,
                                c as u32,
                                tilec.numresolutions - 1 - resno as u32,
                                tccp.qmfbid,
                                // Distortion weights: reversible bands have unit
                                // steps (their signalled exponents may be clamped,
                                // see `opj_j2k_fit_exponents`).
                                if tccp.qmfbid == 1 { 1.0 } else { f64::from(stepsize) },
                                tccp.cblksty,
                                tile_numcomps,
                                mct_norms,
                                mct_numcomps,
                            );
                        }
                    }
                }
            }
        }
        tile.distotile = distotile;
        Ok(())
    }
}
