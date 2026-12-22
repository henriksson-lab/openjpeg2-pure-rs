//! Packet iterator: walks packets in the configured progression order.
//!
//! Translated from the OpenJPEG core module `pi`.

use super::{event, j2k, openjpeg, p2wave, t2};
use core::mem::size_of;
use core::ptr;
use core::ptr::NonNull;
use openjpeg::opj_prog_order::{Cprl, Lrcp, Pcrl, Rlcp, Rpcl, Unknown};

// Translation scaffold for OpenJPEG core module `pi`.

const OPJ_J2K_MAXRLVLS: u32 = 33;
const OPJ_PROFILE_CINEMA_2K: u16 = 0x0003;
const OPJ_PROFILE_CINEMA_S4K: u16 = 0x0006;
const OPJ_PROFILE_IMF_2K: u16 = 0x0400;
const OPJ_PROFILE_IMF_8K_R: u16 = 0x0900;

/// Packet-iterator resolution geometry and precinct grid size.
#[derive(Clone, Copy, Debug, Default)]
pub struct PiResolution {
    pub pdx: u32,
    pub pdy: u32,
    pub pw: u32,
    pub ph: u32,
    /// T.801 DFS: horizontal / vertical resolution shifts (F-1), used when
    /// `p2_shifts` is set instead of the Part 1 `levelno` for both axes.
    pub p2_shifts: bool,
    pub xshift: u32,
    pub yshift: u32,
}

impl PiResolution {
    /// Horizontal / vertical shifts of this resolution, `levelno` (NL - r)
    /// for both in Part 1.
    #[inline]
    pub fn shifts(&self, levelno: u32) -> (u32, u32) {
        if self.p2_shifts {
            (self.xshift, self.yshift)
        } else {
            (levelno, levelno)
        }
    }
}

/// Packet-iterator component sampling and resolution table.
#[derive(Clone, Debug, Default)]
pub struct PiComp {
    pub dx: u32,
    pub dy: u32,
    pub numresolutions: u32,
    pub resolutions: *mut PiResolution,
    pub resolutions_storage: Vec<PiResolution>,
}

/// Packet iterator state for JPEG 2000 progression-order traversal.
#[derive(Clone, Debug)]
pub struct PiIterator<'a> {
    pub tp_on: u8,
    pub include: *mut i16,
    pub include_storage: Vec<i16>,
    pub include_size: u32,
    pub step_l: u32,
    pub step_r: u32,
    pub step_c: u32,
    pub step_p: u32,
    pub compno: u32,
    pub resno: u32,
    pub precno: u32,
    pub layno: u32,
    pub first: bool,
    pub poc: openjpeg::opj_poc,
    pub numcomps: u32,
    pub comps: *mut PiComp,
    pub comps_storage: Vec<PiComp>,
    pub tx0: u32,
    pub ty0: u32,
    pub tx1: u32,
    pub ty1: u32,
    pub x: u32,
    pub y: u32,
    pub dx: u32,
    pub dy: u32,
    pub manager: NonNull<dyn event::EventReporter + 'a>,
}

impl PiIterator<'_> {
    /// Emits an event through the borrowed reporter handle.
    ///
    /// Encapsulates the single `manager` dereference so callers need no `unsafe`.
    pub(crate) fn emit(&self, kind: event::EventKind, message: &str) {
        // Safety: `manager` is built (in the pi constructors) from a live
        // `&mut dyn EventReporter` that outlives this iterator.
        unsafe { &mut *self.manager.as_ptr() }.emit(kind, message);
    }
}

/// Tile bounds and packet-iteration limits derived from image/coding parameters.
#[derive(Clone, Copy, Debug, Default)]
pub struct EncodingParameters {
    pub tx0: u32,
    pub tx1: u32,
    pub ty0: u32,
    pub ty1: u32,
    pub dx_min: u32,
    pub dy_min: u32,
    pub max_prec: u32,
    pub max_res: u32,
}

impl PiIterator<'_> {
    /// Marks the packet at the current (layno, resno, compno, precno) as
    /// included. Returns `Some(true)` if it was not yet included (i.e. this is
    /// the next packet), `Some(false)` if it was, and `None` (after emitting
    /// an error) if the index is out of range of the include table.
    ///
    /// The index is computed in 64 bits so that hostile POC/precinct values
    /// can not wrap around into a valid-looking slot.
    #[inline]
    fn try_include(&mut self) -> Option<bool> {
        let index = u64::from(self.layno) * u64::from(self.step_l)
            + u64::from(self.resno) * u64::from(self.step_r)
            + u64::from(self.compno) * u64::from(self.step_c)
            + u64::from(self.precno) * u64::from(self.step_p);
        if index >= u64::from(self.include_size) || index >= self.include_storage.len() as u64 {
            self.emit(event::EventKind::Error, "Invalid access to pi->include");
            return None;
        }
        let slot = &mut self.include_storage[index as usize];
        if *slot == 0 {
            *slot = 1;
            Some(true)
        } else {
            Some(false)
        }
    }

    /// Computes the smallest precinct step (in reference-grid units) over the
    /// resolutions of `comp`, folding it into `(self.dx, self.dy)`.
    #[inline]
    fn fold_min_step(dx_acc: &mut u32, dy_acc: &mut u32, comp: &PiComp) {
        for (resno, res) in comp
            .resolutions_storage
            .iter()
            .enumerate()
            .take(comp.numresolutions as usize)
        {
            let levelno = comp.numresolutions - 1 - resno as u32;
            let (xs, ys) = res.shifts(levelno);
            let shift = u64::from(res.pdx) + u64::from(xs);
            if shift < 32 && comp.dx <= u32::MAX / (1u32 << shift) {
                let dx = comp.dx * (1u32 << shift);
                *dx_acc = if *dx_acc == 0 { dx } else { (*dx_acc).min(dx) };
            }
            let shift = u64::from(res.pdy) + u64::from(ys);
            if shift < 32 && comp.dy <= u32::MAX / (1u32 << shift) {
                let dy = comp.dy * (1u32 << shift);
                *dy_acc = if *dy_acc == 0 { dy } else { (*dy_acc).min(dy) };
            }
        }
    }

    /// Position-driven progressions (RPCL, PCRL, CPRL): returns the precinct
    /// index whose upper-left corner is at the current (x, y) for resolution
    /// `resno` of `comp`, or `None` when no precinct starts here (C `continue`).
    ///
    /// Besides the checks done by C OpenJPEG this rejects zero sub-sampling
    /// factors (division by zero), oversized shifts and precinct indices
    /// outside the `pw x ph` grid (which C would let through to an
    /// out-of-bounds precinct access in t2).
    #[inline]
    fn position_precno(&self, comp: &PiComp, res: &PiResolution, resno: u32) -> Option<u32> {
        if comp.dx == 0 || comp.dy == 0 || resno >= comp.numresolutions {
            return None;
        }
        let levelno = comp.numresolutions - 1 - resno;
        let (xs, ys) = res.shifts(levelno);
        let rpx = res.pdx.checked_add(xs)?;
        let rpy = res.pdy.checked_add(ys)?;
        if rpx >= 64 || rpy >= 64 {
            return None;
        }
        let (dx, dy) = (u64::from(comp.dx), u64::from(comp.dy));

        if ((dx << xs) >> xs) as u32 != comp.dx || ((dy << ys) >> ys) as u32 != comp.dy {
            return None;
        }

        let rdx = dx << xs;
        let rdy = dy << ys;
        let trx0 = u64::from(self.tx0).div_ceil(rdx) as u32;
        let try0 = u64::from(self.ty0).div_ceil(rdy) as u32;
        let trx1 = u64::from(self.tx1).div_ceil(rdx) as u32;
        let try1 = u64::from(self.ty1).div_ceil(rdy) as u32;

        if ((dx << rpx) >> rpx) as u32 != comp.dx || ((dy << rpy) >> rpy) as u32 != comp.dy {
            return None;
        }
        // See ISO-15441. B.12.1.3 Resolution level-position-component-layer progression
        if !(u64::from(self.y).is_multiple_of(dy << rpy)
            || (self.y == self.ty0 && !(u64::from(try0) << ys).is_multiple_of(1u64 << rpy)))
        {
            return None;
        }
        if !(u64::from(self.x).is_multiple_of(dx << rpx)
            || (self.x == self.tx0 && !(u64::from(trx0) << xs).is_multiple_of(1u64 << rpx)))
        {
            return None;
        }
        if res.pw == 0 || res.ph == 0 || trx0 == trx1 || try0 == try1 {
            return None;
        }
        let pdx = res.pdx.min(31);
        let pdy = res.pdy.min(31);
        let prci = ((u64::from(self.x).div_ceil(rdx) as u32) >> pdx).wrapping_sub(trx0 >> pdx);
        let prcj = ((u64::from(self.y).div_ceil(rdy) as u32) >> pdy).wrapping_sub(try0 >> pdy);
        if prci >= res.pw || prcj >= res.ph {
            return None;
        }
        u32::try_from(u64::from(prci) + u64::from(prcj) * u64::from(res.pw)).ok()
    }

    /// Advances `x` to the next multiple of `dx` (C: `x += dx - x % dx`),
    /// saturating instead of wrapping so the position loop always terminates.
    #[inline]
    fn step_x(&mut self) {
        self.x = self.x.saturating_add(self.dx - (self.x % self.dx));
    }

    /// Same as [`Self::step_x`] for `y`.
    #[inline]
    fn step_y(&mut self) {
        self.y = self.y.saturating_add(self.dy - (self.y % self.dy));
    }

    /// Original C function: `opj_pi_next_lrcp` (openjpeg/src/lib/openjp2/pi.c:237).
    pub fn next_lrcp(&mut self) -> bool {
        if self.poc.compno0 >= self.numcomps || self.poc.compno1 > self.numcomps {
            self.emit(
                event::EventKind::Error,
                "opj_pi_next_lrcp(): invalid compno0/compno1",
            );
            return false;
        }

        if !self.first {
            self.precno = self.precno.wrapping_add(1);
        } else {
            self.first = false;
            self.layno = self.poc.layno0;
            self.resno = self.poc.resno0;
            self.compno = self.poc.compno0;
            self.precno = self.poc.precno0;
        }

        while self.layno < self.poc.layno1 {
            while self.resno < self.poc.resno1 {
                while self.compno < self.poc.compno1 {
                    let comp = &self.comps_storage[self.compno as usize];
                    if self.resno >= comp.numresolutions {
                        self.compno = self.compno.wrapping_add(1);
                        self.precno = self.poc.precno0;
                        continue;
                    }
                    let res = &comp.resolutions_storage[self.resno as usize];
                    let nb_precincts = res.pw.wrapping_mul(res.ph);
                    if self.tp_on == 0 {
                        self.poc.precno1 = nb_precincts;
                    }
                    // In tile-part mode `precno1` is the tile-wide maximum
                    // precinct count; C iterates up to it in every
                    // resolution and then fails ("accessing precno") or
                    // writes stray empty packets for precincts the
                    // resolution does not have. Stop at its own count.
                    let precno_end = self.poc.precno1.min(nb_precincts);
                    while self.precno < precno_end {
                        match self.try_include() {
                            None => return false,
                            Some(true) => return true,
                            Some(false) => {}
                        }
                        self.precno = self.precno.wrapping_add(1);
                    }
                    self.compno = self.compno.wrapping_add(1);
                    self.precno = self.poc.precno0;
                }
                self.resno = self.resno.wrapping_add(1);
                self.compno = self.poc.compno0;
            }
            self.layno = self.layno.wrapping_add(1);
            self.resno = self.poc.resno0;
        }

        false
    }
}

impl PiIterator<'_> {
    /// Original C function: `opj_pi_next_rlcp` (openjpeg/src/lib/openjp2/pi.c:297).
    pub fn next_rlcp(&mut self) -> bool {
        if self.poc.compno0 >= self.numcomps || self.poc.compno1 > self.numcomps {
            self.emit(
                event::EventKind::Error,
                "opj_pi_next_rlcp(): invalid compno0/compno1",
            );
            return false;
        }

        if !self.first {
            self.precno = self.precno.wrapping_add(1);
        } else {
            self.first = false;
            self.resno = self.poc.resno0;
            self.layno = self.poc.layno0;
            self.compno = self.poc.compno0;
            self.precno = self.poc.precno0;
        }

        while self.resno < self.poc.resno1 {
            while self.layno < self.poc.layno1 {
                while self.compno < self.poc.compno1 {
                    let comp = &self.comps_storage[self.compno as usize];
                    if self.resno >= comp.numresolutions {
                        self.compno = self.compno.wrapping_add(1);
                        self.precno = self.poc.precno0;
                        continue;
                    }
                    let res = &comp.resolutions_storage[self.resno as usize];
                    let nb_precincts = res.pw.wrapping_mul(res.ph);
                    if self.tp_on == 0 {
                        self.poc.precno1 = nb_precincts;
                    }
                    // In tile-part mode `precno1` is the tile-wide maximum
                    // precinct count; C iterates up to it in every
                    // resolution and then fails ("accessing precno") or
                    // writes stray empty packets for precincts the
                    // resolution does not have. Stop at its own count.
                    let precno_end = self.poc.precno1.min(nb_precincts);
                    while self.precno < precno_end {
                        match self.try_include() {
                            None => return false,
                            Some(true) => return true,
                            Some(false) => {}
                        }
                        self.precno = self.precno.wrapping_add(1);
                    }
                    self.compno = self.compno.wrapping_add(1);
                    self.precno = self.poc.precno0;
                }
                self.layno = self.layno.wrapping_add(1);
                self.compno = self.poc.compno0;
            }
            self.resno = self.resno.wrapping_add(1);
            self.layno = self.poc.layno0;
        }

        false
    }
}

impl PiIterator<'_> {
    /// Original C function: `opj_pi_next_rpcl` (openjpeg/src/lib/openjp2/pi.c:350).
    pub fn next_rpcl(&mut self) -> bool {
        if self.poc.compno0 >= self.numcomps || self.poc.compno1 > self.numcomps {
            self.emit(
                event::EventKind::Error,
                "opj_pi_next_rpcl(): invalid compno0/compno1",
            );
            return false;
        }

        let first = self.first;
        if first {
            self.first = false;
            self.dx = 0;
            self.dy = 0;
            let (mut dx, mut dy) = (0u32, 0u32);
            for comp in self.comps_storage.iter().take(self.numcomps as usize) {
                Self::fold_min_step(&mut dx, &mut dy, comp);
            }
            self.dx = dx;
            self.dy = dy;
            if self.dx == 0 || self.dy == 0 {
                return false;
            }
        } else {
            self.layno = self.layno.wrapping_add(1);
        }

        if self.tp_on == 0 {
            self.poc.ty0 = self.ty0;
            self.poc.tx0 = self.tx0;
            self.poc.ty1 = self.ty1;
            self.poc.tx1 = self.tx1;
        }
        if first {
            self.resno = self.poc.resno0;
            self.y = self.poc.ty0;
            self.x = self.poc.tx0;
            self.compno = self.poc.compno0;
            self.layno = self.poc.layno0;
        }

        while self.resno < self.poc.resno1 {
            while self.y < self.poc.ty1 {
                while self.x < self.poc.tx1 {
                    while self.compno < self.poc.compno1 {
                        let comp = &self.comps_storage[self.compno as usize];
                        if self.resno >= comp.numresolutions {
                            self.compno = self.compno.wrapping_add(1);
                            continue;
                        }
                        let res = &comp.resolutions_storage[self.resno as usize];
                        let Some(precno) = self.position_precno(comp, res, self.resno) else {
                            self.compno = self.compno.wrapping_add(1);
                            continue;
                        };
                        self.precno = precno;
                        while self.layno < self.poc.layno1 {
                            match self.try_include() {
                                None => return false,
                                Some(true) => return true,
                                Some(false) => {}
                            }
                            self.layno = self.layno.wrapping_add(1);
                        }
                        self.layno = self.poc.layno0;
                        self.compno = self.compno.wrapping_add(1);
                    }
                    self.compno = self.poc.compno0;
                    self.step_x();
                }
                self.x = self.poc.tx0;
                self.step_y();
            }
            self.y = self.poc.ty0;
            self.resno = self.resno.wrapping_add(1);
        }

        false
    }
}

impl PiIterator<'_> {
    /// Original C function: `opj_pi_next_pcrl` (openjpeg/src/lib/openjp2/pi.c:485).
    pub fn next_pcrl(&mut self) -> bool {
        let mut skip_current = false;

        if self.poc.compno0 >= self.numcomps || self.poc.compno1 > self.numcomps {
            self.emit(
                event::EventKind::Error,
                "opj_pi_next_pcrl(): invalid compno0/compno1",
            );
            return false;
        }

        if !self.first {
            skip_current = true;
        } else {
            self.first = false;
            self.dx = 0;
            self.dy = 0;
            let (mut dx, mut dy) = (0u32, 0u32);
            for comp in self.comps_storage.iter().take(self.numcomps as usize) {
                Self::fold_min_step(&mut dx, &mut dy, comp);
            }
            self.dx = dx;
            self.dy = dy;
            if self.dx == 0 || self.dy == 0 {
                return false;
            }
            if self.tp_on == 0 {
                self.poc.ty0 = self.ty0;
                self.poc.tx0 = self.tx0;
                self.poc.ty1 = self.ty1;
                self.poc.tx1 = self.tx1;
            }
            self.y = self.poc.ty0;
            self.x = self.poc.tx0;
            self.compno = self.poc.compno0;
            self.resno = self.poc.resno0;
            self.layno = self.poc.layno0;
        }

        while self.y < self.poc.ty1 {
            while self.x < self.poc.tx1 {
                while self.compno < self.poc.compno1 {
                    let comp_nres = self.comps_storage[self.compno as usize].numresolutions;
                    while self.resno < self.poc.resno1.min(comp_nres) {
                        let comp = &self.comps_storage[self.compno as usize];
                        let res = &comp.resolutions_storage[self.resno as usize];
                        let Some(precno) = self.position_precno(comp, res, self.resno) else {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        };
                        self.precno = precno;

                        while self.layno < self.poc.layno1 {
                            if skip_current {
                                skip_current = false;
                                self.layno = self.layno.wrapping_add(1);
                                continue;
                            }
                            match self.try_include() {
                                None => return false,
                                Some(true) => return true,
                                Some(false) => {}
                            }
                            self.layno = self.layno.wrapping_add(1);
                        }
                        self.layno = self.poc.layno0;
                        self.resno = self.resno.wrapping_add(1);
                    }
                    self.resno = self.poc.resno0;
                    self.compno = self.compno.wrapping_add(1);
                }
                self.compno = self.poc.compno0;
                self.step_x();
            }
            self.x = self.poc.tx0;
            self.step_y();
        }

        false
    }
}

impl PiIterator<'_> {
    /// Original C function: `opj_pi_next_cprl` (openjpeg/src/lib/openjp2/pi.c:619).
    pub fn next_cprl(&mut self) -> bool {
        if self.poc.compno0 >= self.numcomps || self.poc.compno1 > self.numcomps {
            self.emit(
                event::EventKind::Error,
                "opj_pi_next_cprl(): invalid compno0/compno1",
            );
            return false;
        }

        if !self.first {
            self.layno = self.layno.wrapping_add(1);
        } else {
            self.first = false;
            self.compno = self.poc.compno0;
            // dx == 0 marks "entering a new component" below.
            self.dx = 0;
            self.dy = 0;
        }

        while self.compno < self.poc.compno1 {
            let comp_nres = self.comps_storage[self.compno as usize].numresolutions;
            if self.dx == 0 || self.dy == 0 {
                let (mut dx, mut dy) = (0u32, 0u32);
                Self::fold_min_step(&mut dx, &mut dy, &self.comps_storage[self.compno as usize]);
                self.dx = dx;
                self.dy = dy;
                if self.dx == 0 || self.dy == 0 {
                    return false;
                }
                if self.tp_on == 0 {
                    self.poc.ty0 = self.ty0;
                    self.poc.tx0 = self.tx0;
                    self.poc.ty1 = self.ty1;
                    self.poc.tx1 = self.tx1;
                }
                self.y = self.poc.ty0;
                self.x = self.poc.tx0;
                self.resno = self.poc.resno0;
                self.layno = self.poc.layno0;
            }
            while self.y < self.poc.ty1 {
                while self.x < self.poc.tx1 {
                    while self.resno < self.poc.resno1.min(comp_nres) {
                        let comp = &self.comps_storage[self.compno as usize];
                        let res = &comp.resolutions_storage[self.resno as usize];
                        let Some(precno) = self.position_precno(comp, res, self.resno) else {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        };
                        self.precno = precno;
                        while self.layno < self.poc.layno1 {
                            match self.try_include() {
                                None => return false,
                                Some(true) => return true,
                                Some(false) => {}
                            }
                            self.layno = self.layno.wrapping_add(1);
                        }
                        self.layno = self.poc.layno0;
                        self.resno = self.resno.wrapping_add(1);
                    }
                    self.resno = self.poc.resno0;
                    self.step_x();
                }
                self.x = self.poc.tx0;
                self.step_y();
            }
            self.y = self.poc.ty0;
            self.compno = self.compno.wrapping_add(1);
            self.dx = 0;
            self.dy = 0;
        }

        false
    }
}

/// Original C function: `opj_get_encoding_parameters` (openjpeg/src/lib/openjp2/pi.c:751).
pub fn opj_get_encoding_parameters(
    p_image: &openjpeg::opj_image,
    p_cp: &j2k::opj_cp,
    p_tileno: u32,
) -> EncodingParameters {
    opj_get_all_encoding_parameters(p_image, p_cp, p_tileno, None)
}

/// Original C function: `opj_get_all_encoding_parameters` (openjpeg/src/lib/openjp2/pi.c:878).
pub fn opj_get_all_encoding_parameters(
    p_image: &openjpeg::opj_image,
    p_cp: &j2k::opj_cp,
    tileno: u32,
    mut resolutions: Option<&mut [&mut [u32]]>,
) -> EncodingParameters {
    let tcp = &p_cp.tcps_storage[tileno as usize];
    let mut image_comps = p_image.comps_storage.iter();
    // C: tw >= 1 is guaranteed by the SIZ reader; avoid a division panic anyway.
    let tw = p_cp.tw.max(1);
    let p = tileno % tw;
    let q = tileno / tw;
    // C relies on unsigned wrap-around here ("can't be greater than x1").
    let l_tx0 = p_cp.tx0.wrapping_add(p.wrapping_mul(p_cp.tdx));
    let mut tx0 = l_tx0.max(p_image.x0);
    let mut tx1 = l_tx0.saturating_add(p_cp.tdx).min(p_image.x1);
    let l_ty0 = p_cp.ty0.wrapping_add(q.wrapping_mul(p_cp.tdy));
    let mut ty0 = l_ty0.max(p_image.y0);
    let mut ty1 = l_ty0.saturating_add(p_cp.tdy).min(p_image.y1);
    if let Some((h, v)) = p_cp.p2.tsso {
        // T.801 I-46 to I-49: overlapping tiles.
        (tx0, tx1) = crate::p2wave::tile_axis(p_cp.tx0, p_cp.tdx, p, p_image.x0, p_image.x1, Some(h));
        (ty0, ty1) = crate::p2wave::tile_axis(p_cp.ty0, p_cp.tdy, q, p_image.y0, p_image.y1, Some(v));
    }
    let mut max_prec = 0;
    let mut max_res = 0;
    // Step of the position loops when no precinct partition is finer: a
    // power of two, so that the loops visit 2^31 (coordinates reach 2^32).
    let mut dx_min = 1u32 << 31;
    let mut dy_min = 1u32 << 31;

    let mut compno = 0;
    while compno < p_image.numcomps {
        // Callers that handle untrusted input validate the component tables
        // first (`opj_pi_check_params`); stop rather than panic otherwise.
        let (Some(l_img_comp), Some(l_tccp)) =
            (image_comps.next(), tcp.tccps_storage.get(compno as usize))
        else {
            break;
        };
        let mut resolution_index = 0usize;
        let mut l_resolution_slice = resolutions
            .as_deref_mut()
            .map(|resolutions| &mut resolutions[compno as usize]);
        let (comp_dx, comp_dy) = (l_img_comp.dx.max(1), l_img_comp.dy.max(1));
        let l_tcx0 = tx0.div_ceil(comp_dx);
        let l_tcy0 = ty0.div_ceil(comp_dy);
        let l_tcx1 = tx1.div_ceil(comp_dx);
        let l_tcy1 = ty1.div_ceil(comp_dy);
        if l_tccp.numresolutions > max_res {
            max_res = l_tccp.numresolutions;
        }
        let mut l_level_no = l_tccp.numresolutions;
        let mut resno = 0;
        while resno < l_tccp.numresolutions {
            l_level_no -= 1;
            let l_pdx = l_tccp.prcw_storage[resno as usize];
            let l_pdy = l_tccp.prch_storage[resno as usize];
            // T.801 F-1: per-axis shifts (both `l_level_no` in Part 1).
            let (l_xs, l_ys) = p2wave::res_shifts(&l_tccp.p2, l_level_no);
            if let Some(l_resolution_slice) = l_resolution_slice.as_mut() {
                l_resolution_slice[resolution_index] = l_pdx;
                resolution_index += 1;
                l_resolution_slice[resolution_index] = l_pdy;
                resolution_index += 1;
            }
            if l_pdx + l_xs < 32 && l_img_comp.dx <= u32::MAX / (1u32 << (l_pdx + l_xs)) {
                dx_min = dx_min.min(l_img_comp.dx * (1u32 << (l_pdx + l_xs)));
            }
            if l_pdy + l_ys < 32 && l_img_comp.dy <= u32::MAX / (1u32 << (l_pdy + l_ys)) {
                dy_min = dy_min.min(l_img_comp.dy * (1u32 << (l_pdy + l_ys)));
            }
            let (x_scale, y_scale) = (1u64 << l_xs, 1u64 << l_ys);
            let l_rx0 = u64::from(l_tcx0).div_ceil(x_scale) as u32;
            let l_ry0 = u64::from(l_tcy0).div_ceil(y_scale) as u32;
            let l_rx1 = u64::from(l_tcx1).div_ceil(x_scale) as u32;
            let l_ry1 = u64::from(l_tcy1).div_ceil(y_scale) as u32;
            // Precinct grid in u64: the end can reach 2^32 + 2^15.
            let l_px0 = (u64::from(l_rx0) >> l_pdx) << l_pdx;
            let l_py0 = (u64::from(l_ry0) >> l_pdy) << l_pdy;
            let precinct_width_scale = 1u64 << l_pdx;
            let precinct_height_scale = 1u64 << l_pdy;
            let l_px1 = u64::from(l_rx1).div_ceil(precinct_width_scale) << l_pdx;
            let py1 = u64::from(l_ry1).div_ceil(precinct_height_scale) << l_pdy;
            let mut l_pw = if l_rx0 == l_rx1 {
                0
            } else {
                ((l_px1 - l_px0) >> l_pdx) as u32
            };
            let mut l_ph = if l_ry0 == l_ry1 {
                0
            } else {
                ((py1 - l_py0) >> l_pdy) as u32
            };
            // T.801 I.2.1: precincts anchored at (zx, zy).
            let (zx, zy) = p2wave::cbap(tcp.csty);
            if zx != 0 || zy != 0 {
                let nx = p2wave::prc_grid(i64::from(l_rx0), i64::from(l_rx1), l_pdx, zx).1;
                let ny = p2wave::prc_grid(i64::from(l_ry0), i64::from(l_ry1), l_pdy, zy).1;
                l_pw = u32::try_from(nx).unwrap_or(u32::MAX);
                l_ph = u32::try_from(ny).unwrap_or(u32::MAX);
            }
            if let Some(l_resolution_slice) = l_resolution_slice.as_mut() {
                l_resolution_slice[resolution_index] = l_pw;
                resolution_index += 1;
                l_resolution_slice[resolution_index] = l_ph;
                resolution_index += 1;
            }
            let l_product = l_pw.wrapping_mul(l_ph);
            if l_product > max_prec {
                max_prec = l_product;
            }
            resno += 1;
        }
        compno += 1;
    }

    EncodingParameters {
        tx0,
        tx1,
        ty0,
        ty1,
        dx_min,
        dy_min,
        max_prec,
        max_res,
    }
}

/// Validates every image / coding parameter that packet-iterator
/// construction indexes, shifts or divides with, so that a corrupt
/// codestream yields an error instead of a panic or wrapped arithmetic.
fn opj_pi_check_params(image: &openjpeg::opj_image, cp: &j2k::opj_cp, tileno: u32) -> bool {
    let Some(tcp) = cp.tcps_storage.get(tileno as usize) else {
        return false;
    };
    let numcomps = image.numcomps as usize;
    if image.comps_storage.len() < numcomps
        || tcp.tccps_storage.len() < numcomps
        || tcp.numpocs as usize >= tcp.pocs.len()
    {
        return false;
    }
    // T.801 I.2.3-I.2.5: position-driven progressions with code-block
    // anchor points are not supported.
    if tcp.csty & 0x18 != 0 {
        let position = |p: openjpeg::opj_prog_order| {
            !matches!(p, openjpeg::opj_prog_order::Lrcp | openjpeg::opj_prog_order::Rlcp)
        };
        if position(tcp.prg) || (tcp.poc && (0..=tcp.numpocs as usize).any(|i| position(tcp.pocs[i].prg))) {
            return false;
        }
    }
    for (img_comp, tccp) in image
        .comps_storage
        .iter()
        .zip(&tcp.tccps_storage)
        .take(numcomps)
    {
        let nres = tccp.numresolutions as usize;
        if img_comp.dx == 0
            || img_comp.dy == 0
            || tccp.numresolutions > OPJ_J2K_MAXRLVLS
            || tccp.prcw_storage.len() < nres
            || tccp.prch_storage.len() < nres
            || tccp.prcw_storage[..nres].iter().any(|&p| p >= 32)
            || tccp.prch_storage[..nres].iter().any(|&p| p >= 32)
        {
            return false;
        }
    }
    true
}

/// Allocates a zero-filled include table of `size` entries, or `None` if
/// the allocation fails (instead of aborting the process).
///
/// Uses `alloc_zeroed` so a large table only commits the pages actually used,
/// like `opj_calloc` in C.
fn opj_pi_alloc_include(size: u32) -> Option<Vec<i16>> {
    if size == 0 {
        return None;
    }
    let layout = std::alloc::Layout::array::<i16>(size as usize).ok()?;
    // SAFETY: `layout` has non-zero size (size > 0, i16 is 2 bytes).
    let ptr = unsafe { std::alloc::alloc_zeroed(layout) } as *mut i16;
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `ptr` was allocated by the global allocator with the layout of
    // `[i16; size]`, which is exactly what a `Vec<i16>` with capacity `size`
    // uses; all `size` elements are initialised (zeroed, a valid i16).
    Some(unsafe { Vec::from_raw_parts(ptr, size as usize, size as usize) })
}

/// Original C function: `opj_pi_create` (openjpeg/src/lib/openjp2/pi.c:1014).
pub fn opj_pi_create<'a>(
    image: &openjpeg::opj_image,
    cp: &j2k::opj_cp,
    tileno: u32,
    manager: &'a mut dyn event::EventReporter,
) -> Box<[PiIterator<'a>]> {
    let manager = NonNull::from(manager);
    let tcp = &cp.tcps_storage[tileno as usize];
    let l_poc_bound = tcp.numpocs + 1;
    (0..l_poc_bound)
        .map(|_| {
            let mut comps_storage: Vec<PiComp> = tcp
                .tccps_storage
                .iter()
                .take(image.numcomps as usize)
                .map(|tccp| {
                    let mut resolutions_storage =
                        vec![PiResolution::default(); tccp.numresolutions as usize];
                    PiComp {
                        dx: 0,
                        dy: 0,
                        numresolutions: tccp.numresolutions,
                        resolutions: resolutions_storage.as_mut_ptr(),
                        resolutions_storage,
                    }
                })
                .collect();
            PiIterator {
                tp_on: 0,
                include: ptr::null_mut(),
                include_storage: Vec::new(),
                include_size: 0,
                step_l: 0,
                step_r: 0,
                step_c: 0,
                step_p: 0,
                compno: 0,
                resno: 0,
                precno: 0,
                layno: 0,
                first: false,
                poc: openjpeg::opj_poc::default(),
                numcomps: comps_storage.len() as u32,
                comps: comps_storage.as_mut_ptr(),
                comps_storage,
                tx0: 0,
                ty0: 0,
                tx1: 0,
                ty1: 0,
                x: 0,
                y: 0,
                dx: 0,
                dy: 0,
                manager,
            }
        })
        .collect::<Vec<_>>()
        .into_boxed_slice()
}

/// Fills the per-iterator geometry shared by the decode and encode
/// constructors. `tmp` holds `4 * OPJ_J2K_MAXRLVLS` values per component
/// (pdx, pdy, pw, ph per resolution) as produced by
/// `opj_get_all_encoding_parameters`.
fn opj_pi_fill_geometry(
    pi: &mut PiIterator<'_>,
    image: &openjpeg::opj_image,
    encoding: &EncodingParameters,
    steps: (u32, u32, u32, u32),
    tmp: &[u32],
) {
    pi.tx0 = encoding.tx0;
    pi.ty0 = encoding.ty0;
    pi.tx1 = encoding.tx1;
    pi.ty1 = encoding.ty1;
    (pi.step_p, pi.step_c, pi.step_r, pi.step_l) = steps;
    let stride = (4 * OPJ_J2K_MAXRLVLS) as usize;
    for ((comp, img_comp), values) in pi
        .comps_storage
        .iter_mut()
        .zip(&image.comps_storage)
        .zip(tmp.chunks_exact(stride))
    {
        comp.dx = img_comp.dx;
        comp.dy = img_comp.dy;
        for (res, v) in comp
            .resolutions_storage
            .iter_mut()
            .zip(values.as_chunks::<4>().0)
        {
            [res.pdx, res.pdy, res.pw, res.ph] = *v;
        }
    }
}

/// Computes `(step_p, step_c, step_r, step_l)` and the include table size
/// `num_layer_slots * step_l`, or `None` if any of them overflows `u32`.
fn opj_pi_steps(
    encoding: &EncodingParameters,
    numcomps: u32,
    num_layer_slots: u32,
) -> Option<((u32, u32, u32, u32), u32)> {
    let step_p = 1u64;
    let step_c = u64::from(encoding.max_prec) * step_p;
    let step_r = u64::from(numcomps) * step_c;
    let step_l = u64::from(encoding.max_res) * step_r;
    let include_size = u64::from(num_layer_slots) * step_l;
    let steps = (
        u32::try_from(step_p).ok()?,
        u32::try_from(step_c).ok()?,
        u32::try_from(step_r).ok()?,
        u32::try_from(step_l).ok()?,
    );
    Some((steps, u32::try_from(include_size).ok()?))
}

/// Shared part of `opj_pi_create_decode` / `opj_pi_initialise_encode`.
fn opj_pi_build<'a>(
    p_image: &openjpeg::opj_image,
    p_cp: &j2k::opj_cp,
    p_tile_no: u32,
    num_layer_slots: impl Fn(&j2k::opj_tcp) -> u32,
    manager: &'a mut dyn event::EventReporter,
) -> Option<(Box<[PiIterator<'a>]>, EncodingParameters)> {
    if !opj_pi_check_params(p_image, p_cp, p_tile_no) {
        manager.emit(
            event::EventKind::Error,
            "opj_pi_create(): invalid tile coding parameters",
        );
        return None;
    }
    let tcp = &p_cp.tcps_storage[p_tile_no as usize];
    let numcomps = p_image.numcomps;
    let l_data_stride = (4 * OPJ_J2K_MAXRLVLS) as usize;
    let mut l_tmp_data = vec![0u32; l_data_stride * numcomps as usize];
    let encoding = {
        let mut l_tmp_ptr: Vec<&mut [u32]> = l_tmp_data.chunks_exact_mut(l_data_stride).collect();
        opj_get_all_encoding_parameters(p_image, p_cp, p_tile_no, Some(l_tmp_ptr.as_mut_slice()))
    };
    let (steps, include_size) = opj_pi_steps(&encoding, numcomps, num_layer_slots(tcp))?;
    let include = opj_pi_alloc_include(include_size)?;

    let mut l_pi = opj_pi_create(p_image, p_cp, p_tile_no, manager);
    for pi in l_pi.iter_mut() {
        opj_pi_fill_geometry(pi, p_image, &encoding, steps, &l_tmp_data);
        // T.801 DFS: per-axis resolution shifts.
        for (comp, tccp) in pi.comps_storage.iter_mut().zip(&tcp.tccps_storage) {
            if tccp.p2.no_hsplit == 0 && tccp.p2.no_vsplit == 0 {
                continue;
            }
            let numres = tccp.numresolutions;
            for (resno, res) in comp
                .resolutions_storage
                .iter_mut()
                .enumerate()
                .take(numres as usize)
            {
                let (xs, ys) = p2wave::res_shifts(&tccp.p2, numres - 1 - resno as u32);
                res.p2_shifts = true;
                res.xshift = xs;
                res.yshift = ys;
            }
        }
        // All iterators of a tile share one include table (C shares the
        // pointer). It lives in the first iterator; t2 hands it over with
        // `opj_pi_share_include` before iterating another one.
        pi.include_size = include_size;
    }
    l_pi[0].include_storage = include;
    let include_ptr = l_pi[0].include_storage.as_mut_ptr();
    for pi in l_pi.iter_mut() {
        pi.include = include_ptr;
    }
    Some((l_pi, encoding))
}

/// Moves the tile's shared include table into iterator `pino` so it can be
/// iterated. The C code shares one heap array between all iterators of a
/// tile through raw pointers; here exactly one iterator owns it at a time.
pub fn opj_pi_share_include(pis: &mut [PiIterator<'_>], pino: usize) {
    if pino >= pis.len() || !pis[pino].include_storage.is_empty() {
        return;
    }
    if let Some(owner) = pis.iter().position(|pi| !pi.include_storage.is_empty()) {
        let table = core::mem::take(&mut pis[owner].include_storage);
        pis[pino].include_storage = table;
    }
}

/// Number of precinct-position windows `opj_pi_create_encode` walks for a
/// position-driven progression (RPCL, PCRL, CPRL): `[tx_s, tx_e)` cut at
/// multiples of `dx`, times the same for y.
fn opj_pi_position_windows(tx0: u32, tx1: u32, ty0: u32, ty1: u32, dx: u32, dy: u32) -> u32 {
    let count = |a: u32, b: u32, d: u32| {
        let d = d.max(1);
        if b > a {
            (b - 1) / d - a / d + 1
        } else {
            1
        }
    };
    count(tx0, tx1, dx).saturating_mul(count(ty0, ty1, dy))
}

/// `prc_e` for one progression: the precinct count bound used by the
/// tile-part split (`opj_j2k_get_num_tp`) and by LRCP/RLCP tile-part
/// iteration.
///
/// For position-driven progressions the 'P' level of a tile-part split walks
/// spatial windows of the minimal precinct step, not precinct indices. C
/// still multiplies the tile-part count by the tile's maximal precinct count,
/// so when there are more windows than that (per-resolution precinct sizes)
/// the last windows / resolutions are never written: packets are dropped and
/// "lossless" output is lossy or undecodable; with fewer windows C pads with
/// tile-parts that repeat the last window's packets. The window count is the
/// exact number of tile-parts the 'P' level needs.
fn opj_pi_prc_e(
    prg: openjpeg::opj_prog_order,
    max_prec: u32,
    tx0: u32,
    tx1: u32,
    ty0: u32,
    ty1: u32,
    dx: u32,
    dy: u32,
) -> u32 {
    match prg {
        Rpcl | Pcrl | Cprl => opj_pi_position_windows(tx0, tx1, ty0, ty1, dx, dy),
        _ => max_prec,
    }
}

/// Marks every packet of progression `pino` as included in the tile's shared
/// include table, without producing packets.
///
/// The encoder builds a fresh packet iterator (and include table) for every
/// tile-part it writes, while the decoder walks all progressions of a tile
/// with one include table, skipping packets an earlier progression already
/// delivered. Before writing progression `p`, t2 replays progressions
/// `0..p` with this so that overlapping progressions do not write a packet
/// twice (C does, which desynchronises the decoder). Progressions that do
/// not overlap are unaffected.
pub fn opj_pi_mark_poc_included(
    pis: &mut [PiIterator<'_>],
    cp: &j2k::opj_cp,
    tileno: u32,
    pino: u32,
) {
    let Some(tcp) = cp
        .tcps_storage
        .get(tileno as usize)
        .and_then(|tcps| tcps.pocs.get(pino as usize))
    else {
        return;
    };
    if pino as usize >= pis.len() {
        return;
    }
    opj_pi_share_include(pis, pino as usize);
    let pi = &mut pis[pino as usize];
    pi.first = true;
    pi.poc.prg = tcp.prg;
    pi.poc.resno0 = tcp.res_s;
    pi.poc.resno1 = tcp.res_e;
    pi.poc.compno0 = tcp.comp_s;
    pi.poc.compno1 = tcp.comp_e;
    pi.poc.layno0 = tcp.lay_s;
    pi.poc.layno1 = tcp.lay_e;
    pi.poc.precno0 = tcp.prc_s;
    pi.poc.precno1 = tcp.prc_e;
    pi.poc.tx0 = tcp.tx_s;
    pi.poc.ty0 = tcp.ty_s;
    pi.poc.tx1 = tcp.tx_e;
    pi.poc.ty1 = tcp.ty_e;
    let tp_on = core::mem::replace(&mut pi.tp_on, 0);
    while pi.next() {}
    pi.tp_on = tp_on;
}

/// Original C function: `opj_pi_update_encode_poc_and_final` (openjpeg/src/lib/openjp2/pi.c:1081).
///
/// Unlike C, every progression's layer range starts at 0 (ISO 15444-1 POC
/// semantics: a progression covers layers `0..LYEpoc`, packets already sent
/// are skipped, which is also how the decoder walks it). C sets
/// `lay_s = lay_e` (an empty range) when a later POC raises the end layer,
/// so those packets were never written.
pub fn opj_pi_update_encode_poc_and_final(
    p_cp: &mut j2k::opj_cp,
    p_tileno: u32,
    p_tx0: u32,
    p_tx1: u32,
    p_ty0: u32,
    p_ty1: u32,
    p_max_prec: u32,
    _p_max_res: u32,
    p_dx_min: u32,
    p_dy_min: u32,
) {
    let l_tcp = &mut p_cp.tcps_storage[p_tileno as usize];
    let l_poc_bound = (l_tcp.numpocs + 1) as usize;
    {
        let poc = &mut l_tcp.pocs[0];
        poc.comp_s = poc.compno0;
        poc.comp_e = poc.compno1;
        poc.res_s = poc.resno0;
        poc.res_e = poc.resno1;
        poc.lay_e = poc.layno1;
        poc.lay_s = 0;
        poc.prg = poc.prg1;
        poc.prc_s = 0;
        poc.prc_e = opj_pi_prc_e(
            poc.prg, p_max_prec, p_tx0, p_tx1, p_ty0, p_ty1, p_dx_min, p_dy_min,
        );
        poc.tx_s = p_tx0;
        poc.tx_e = p_tx1;
        poc.ty_s = p_ty0;
        poc.ty_e = p_ty1;
        poc.dx = p_dx_min;
        poc.dy = p_dy_min;
    }
    for pino in 1..l_poc_bound {
        let poc = &mut l_tcp.pocs[pino];
        poc.comp_s = poc.compno0;
        poc.comp_e = poc.compno1;
        poc.res_s = poc.resno0;
        poc.res_e = poc.resno1;
        poc.lay_e = poc.layno1;
        poc.prg = poc.prg1;
        poc.prc_s = 0;
        poc.lay_s = 0;
        poc.prc_e = opj_pi_prc_e(
            poc.prg, p_max_prec, p_tx0, p_tx1, p_ty0, p_ty1, p_dx_min, p_dy_min,
        );
        poc.tx_s = p_tx0;
        poc.tx_e = p_tx1;
        poc.ty_s = p_ty0;
        poc.ty_e = p_ty1;
        poc.dx = p_dx_min;
        poc.dy = p_dy_min;
    }
}

/// Original C function: `opj_pi_update_encode_not_poc` (openjpeg/src/lib/openjp2/pi.c:1160).
pub fn opj_pi_update_encode_not_poc(
    p_cp: &mut j2k::opj_cp,
    p_num_comps: u32,
    p_tileno: u32,
    p_tx0: u32,
    p_tx1: u32,
    p_ty0: u32,
    p_ty1: u32,
    p_max_prec: u32,
    p_max_res: u32,
    p_dx_min: u32,
    p_dy_min: u32,
) {
    let l_tcp = &mut p_cp.tcps_storage[p_tileno as usize];
    let l_poc_bound = (l_tcp.numpocs + 1) as usize;
    let l_numlayers = l_tcp.numlayers;
    let l_prg = l_tcp.prg;
    for pino in 0..l_poc_bound {
        let poc = &mut l_tcp.pocs[pino];
        poc.comp_s = 0;
        poc.comp_e = p_num_comps;
        poc.res_s = 0;
        poc.res_e = p_max_res;
        poc.lay_s = 0;
        poc.lay_e = l_numlayers;
        poc.prg = l_prg;
        poc.prc_s = 0;
        poc.prc_e = opj_pi_prc_e(
            l_prg, p_max_prec, p_tx0, p_tx1, p_ty0, p_ty1, p_dx_min, p_dy_min,
        );
        poc.tx_s = p_tx0;
        poc.tx_e = p_tx1;
        poc.ty_s = p_ty0;
        poc.ty_e = p_ty1;
        poc.dx = p_dx_min;
        poc.dy = p_dy_min;
    }
}

/// Original C function: `opj_pi_update_decode_poc` (openjpeg/src/lib/openjp2/pi.c:1215).
pub fn opj_pi_update_decode_poc(
    p_pi: &mut [PiIterator<'_>],
    p_tcp: &j2k::opj_tcp,
    p_max_precision: u32,
    _p_max_res: u32,
) {
    let l_bound = (p_tcp.numpocs + 1) as usize;
    for pino in 0..l_bound {
        let l_current_pi = &mut p_pi[pino];
        let l_current_poc = &p_tcp.pocs[pino];
        l_current_pi.poc.prg = l_current_poc.prg;
        l_current_pi.first = true;
        l_current_pi.poc.resno0 = l_current_poc.resno0;
        l_current_pi.poc.compno0 = l_current_poc.compno0;
        l_current_pi.poc.layno0 = 0;
        l_current_pi.poc.precno0 = 0;
        l_current_pi.poc.resno1 = l_current_poc.resno1;
        l_current_pi.poc.compno1 = l_current_poc.compno1;
        l_current_pi.poc.layno1 = l_current_poc.layno1.min(p_tcp.numlayers);
        l_current_pi.poc.precno1 = p_max_precision;
    }
}

/// Original C function: `opj_pi_update_decode_not_poc` (openjpeg/src/lib/openjp2/pi.c:1262).
pub fn opj_pi_update_decode_not_poc(
    p_pi: &mut [PiIterator<'_>],
    p_tcp: &j2k::opj_tcp,
    p_max_precision: u32,
    p_max_res: u32,
) {
    let l_bound = (p_tcp.numpocs + 1) as usize;
    for pino in 0..l_bound {
        let l_current_pi = &mut p_pi[pino];
        l_current_pi.poc.prg = p_tcp.prg;
        l_current_pi.first = true;
        l_current_pi.poc.resno0 = 0;
        l_current_pi.poc.compno0 = 0;
        l_current_pi.poc.layno0 = 0;
        l_current_pi.poc.precno0 = 0;
        l_current_pi.poc.resno1 = p_max_res;
        l_current_pi.poc.compno1 = l_current_pi.numcomps;
        l_current_pi.poc.layno1 = p_tcp.numlayers;
        l_current_pi.poc.precno1 = p_max_precision;
    }
}

/// Original C function: `opj_pi_check_next_level` (openjpeg/src/lib/openjp2/pi.c:1299).
///
/// `tcp` is the progression record `cp->tcps[tileno].pocs[pino]` of C.
pub fn opj_pi_check_next_level(pos: i32, tcp: &openjpeg::opj_poc, prog: &[u8]) -> bool {
    if pos >= 0 {
        let mut i = pos;
        while i >= 0 {
            match prog.get(i as usize).copied().unwrap_or(0) {
                b'R' => {
                    if tcp.res_t == tcp.res_e {
                        return opj_pi_check_next_level(pos - 1, tcp, prog);
                    }
                    return true;
                }
                b'C' => {
                    if tcp.comp_t == tcp.comp_e {
                        return opj_pi_check_next_level(pos - 1, tcp, prog);
                    }
                    return true;
                }
                b'L' => {
                    if tcp.lay_t == tcp.lay_e {
                        return opj_pi_check_next_level(pos - 1, tcp, prog);
                    }
                    return true;
                }
                b'P' => match tcp.prg {
                    Lrcp | Rlcp => {
                        if tcp.prc_t == tcp.prc_e {
                            return opj_pi_check_next_level(i - 1, tcp, prog);
                        }
                        return true;
                    }
                    _ => {
                        // `>=` as in the stepping of opj_pi_create_encode:
                        // grid-aligned windows can end past the tile. C tests
                        // `==`, then wraps the lower levels of an exhausted
                        // progression and writes their packets again.
                        if tcp.tx0_t >= tcp.tx_e {
                            if tcp.ty0_t >= tcp.ty_e {
                                return opj_pi_check_next_level(i - 1, tcp, prog);
                            }
                            return true;
                        }
                        return true;
                    }
                },
                _ => {}
            }
            i -= 1;
        }
    }
    false
}

/// Original C function: `opj_pi_create_decode` (openjpeg/src/lib/openjp2/pi.c:1388).
pub fn opj_pi_create_decode<'a>(
    p_image: &openjpeg::opj_image,
    p_cp: &j2k::opj_cp,
    p_tile_no: u32,
    manager: &'a mut dyn event::EventReporter,
) -> Option<Box<[PiIterator<'a>]>> {
    // 0 < numlayers < 65536 (COD reader); C allocates numlayers + 1 slots.
    let (mut l_pi, encoding) = opj_pi_build(
        p_image,
        p_cp,
        p_tile_no,
        |tcp| tcp.numlayers.saturating_add(1),
        manager,
    )?;
    let tcp = &p_cp.tcps_storage[p_tile_no as usize];
    if tcp.poc {
        opj_pi_update_decode_poc(&mut l_pi, tcp, encoding.max_prec, encoding.max_res);
    } else {
        opj_pi_update_decode_not_poc(&mut l_pi, tcp, encoding.max_prec, encoding.max_res);
    }
    Some(l_pi)
}

/// Original C function: `opj_get_encoding_packet_count` (openjpeg/src/lib/openjp2/pi.c:1582).
pub fn opj_get_encoding_packet_count(
    p_image: &openjpeg::opj_image,
    p_cp: &j2k::opj_cp,
    p_tile_no: u32,
) -> u32 {
    let encoding = opj_get_all_encoding_parameters(p_image, p_cp, p_tile_no, None);
    let l_numlayers = p_cp.tcps_storage[p_tile_no as usize].numlayers;
    l_numlayers
        .wrapping_mul(encoding.max_prec)
        .wrapping_mul(p_image.numcomps)
        .wrapping_mul(encoding.max_res)
}

/// Original C function: `opj_pi_initialise_encode` (openjpeg/src/lib/openjp2/pi.c:1605).
pub fn opj_pi_initialise_encode<'a>(
    p_image: &openjpeg::opj_image,
    p_cp: &mut j2k::opj_cp,
    p_tile_no: u32,
    p_t2_mode: t2::T2Mode,
    manager: &'a mut dyn event::EventReporter,
) -> Option<Box<[PiIterator<'a>]>> {
    let numcomps = p_image.numcomps;
    let (mut l_pi, encoding) =
        opj_pi_build(p_image, p_cp, p_tile_no, |tcp| tcp.numlayers, manager)?;
    // C enables tile-part mode only in the first iterator, so the
    // iterators of later progressions ignored the tile-part's window /
    // precinct range and wrote all of it in every tile-part.
    for pi in l_pi.iter_mut() {
        pi.tp_on = p_cp.m_specific_param.m_enc.m_tp_on as u8;
        pi.dx = encoding.dx_min;
        pi.dy = encoding.dy_min;
    }
    let is_cinema = p_cp.rsiz >= OPJ_PROFILE_CINEMA_2K && p_cp.rsiz <= OPJ_PROFILE_CINEMA_S4K;
    if p_cp.tcps_storage[p_tile_no as usize].poc
        && (is_cinema || p_t2_mode == t2::T2Mode::FinalPass)
    {
        opj_pi_update_encode_poc_and_final(
            p_cp,
            p_tile_no,
            encoding.tx0,
            encoding.tx1,
            encoding.ty0,
            encoding.ty1,
            encoding.max_prec,
            encoding.max_res,
            encoding.dx_min,
            encoding.dy_min,
        );
    } else {
        opj_pi_update_encode_not_poc(
            p_cp,
            numcomps,
            p_tile_no,
            encoding.tx0,
            encoding.tx1,
            encoding.ty0,
            encoding.ty1,
            encoding.max_prec,
            encoding.max_res,
            encoding.dx_min,
            encoding.dy_min,
        );
    }
    Some(l_pi)
}

/// C `v + d - (v % d)` with unsigned wrap-around (next multiple of `d`).
/// `d` is the minimal precinct step, which is never 0; `max(1)` only keeps a
/// corrupt state from dividing by zero.
#[inline]
fn opj_pi_step_up(v: u32, d: u32) -> u32 {
    v.wrapping_add(d).wrapping_sub(v % d.max(1))
}

/// C `v - d - (v % d)` with unsigned wrap-around.
#[inline]
fn opj_pi_step_down(v: u32, d: u32) -> u32 {
    v.wrapping_sub(d).wrapping_sub(v % d.max(1))
}

/// Start of the position window ending at `end` (C: `end - d - end % d`),
/// clamped to the tile origin `start`.
#[inline]
fn opj_pi_window_start(end: u32, d: u32, start: u32) -> u32 {
    let v = opj_pi_step_down(end, d);
    if v < start || v > end {
        start
    } else {
        v
    }
}

/// Number of tile-parts the split of progression `tcp` at `tppos` steps
/// through: the product of the range lengths of its first `tppos + 1`
/// levels, in its own order `prog`.
fn opj_pi_tp_split_needed(tcp: &openjpeg::opj_poc, prog: &[u8], tppos: i32) -> u64 {
    let mut n = 1u64;
    for &c in prog.iter().take((tppos.max(-1) + 1) as usize) {
        let len = match c {
            b'C' => tcp.comp_e.saturating_sub(tcp.comp_s),
            b'R' => tcp.res_e.saturating_sub(tcp.res_s),
            b'P' => tcp.prc_e.saturating_sub(tcp.prc_s),
            b'L' => tcp.lay_e.saturating_sub(tcp.lay_s),
            _ => 1,
        };
        n = n.saturating_mul(u64::from(len));
    }
    n
}

/// Number of tile-parts `opj_j2k_get_num_tp` writes for progression `tcp`:
/// the product of the range ends of the first `tppos + 1` levels of the
/// tile's main progression `main_prg`.
fn opj_pi_tp_split_given(
    tcp: &openjpeg::opj_poc,
    main_prg: openjpeg::opj_prog_order,
    tppos: i32,
) -> u64 {
    let main = j2k::opj_j2k_convert_progression_order(main_prg).as_bytes();
    let mut n = 1u64;
    for &c in main.iter().take((tppos.max(-1) + 1) as usize) {
        let end = match c {
            b'C' => tcp.comp_e,
            b'R' => tcp.res_e,
            b'P' => tcp.prc_e,
            b'L' => tcp.lay_e,
            _ => 1,
        };
        n = n.saturating_mul(u64::from(end));
    }
    n
}

/// Original C function: `opj_pi_create_encode` (openjpeg/src/lib/openjp2/pi.c:1796).
///
/// Works on a copy of the progression record `cp.tcps[tileno].pocs[pino]`
/// (C's `tcp`), which is written back at the end; C mutates it in place and
/// `opj_pi_check_next_level` reads the same record, so this is equivalent.
/// Arithmetic wraps like C's unsigned arithmetic. Out-of-range `tileno` or
/// `pino` leave everything untouched.
pub fn opj_pi_create_encode(
    pi: &mut [PiIterator<'_>],
    cp: &mut j2k::opj_cp,
    tileno: u32,
    pino: u32,
    tpnum: u32,
    tppos: i32,
    t2_mode: t2::T2Mode,
) {
    let Some(current_pi) = pi.get_mut(pino as usize) else {
        return;
    };
    let Some(mut tcp) = cp
        .tcps_storage
        .get(tileno as usize)
        .and_then(|tcps| tcps.pocs.get(pino as usize))
        .copied()
    else {
        return;
    };
    let prog = j2k::opj_j2k_convert_progression_order(tcp.prg).as_bytes();
    let prog_at = |i: i32| prog.get(i as usize).copied().unwrap_or(0);
    let mut incr_top = 1;
    let mut reset_x: u32;
    // Set when the tile-part asks for a step past the last one at every
    // level (see below).
    let mut exhausted = false;
    current_pi.first = true;
    current_pi.poc.prg = tcp.prg;

    let is_cinema = cp.rsiz >= OPJ_PROFILE_CINEMA_2K && cp.rsiz <= OPJ_PROFILE_CINEMA_S4K;
    let is_imf = cp.rsiz >= OPJ_PROFILE_IMF_2K && cp.rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b);
    if !(cp.m_specific_param.m_enc.m_tp_on
        && (((!is_cinema && !is_imf) && t2_mode == t2::T2Mode::FinalPass) || is_cinema || is_imf))
    {
        current_pi.poc.resno0 = tcp.res_s;
        current_pi.poc.resno1 = tcp.res_e;
        current_pi.poc.compno0 = tcp.comp_s;
        current_pi.poc.compno1 = tcp.comp_e;
        current_pi.poc.layno0 = tcp.lay_s;
        current_pi.poc.layno1 = tcp.lay_e;
        current_pi.poc.precno0 = tcp.prc_s;
        current_pi.poc.precno1 = tcp.prc_e;
        current_pi.poc.tx0 = tcp.tx_s;
        current_pi.poc.ty0 = tcp.ty_s;
        current_pi.poc.tx1 = tcp.tx_e;
        current_pi.poc.ty1 = tcp.ty_e;
        return;
    }

    // `opj_j2k_get_num_tp` sizes the tile-part split with the tile's main
    // progression (and the range ends), while the split below steps the
    // levels of this progression's own order. When a POC uses another order
    // and needs more tile-parts than it was given, C silently drops the
    // packets of the missing tile-parts (or fails with "accessing precno").
    // Then put the whole progression in its first tile-part and leave the
    // others empty.
    if opj_pi_tp_split_needed(&tcp, prog, tppos)
        > opj_pi_tp_split_given(&tcp, cp.tcps_storage[tileno as usize].prg, tppos)
    {
        current_pi.poc.resno0 = tcp.res_s;
        current_pi.poc.resno1 = tcp.res_e;
        current_pi.poc.compno0 = tcp.comp_s;
        current_pi.poc.compno1 = tcp.comp_e;
        current_pi.poc.layno0 = tcp.lay_s;
        current_pi.poc.layno1 = if tpnum == 0 { tcp.lay_e } else { tcp.lay_s };
        current_pi.poc.precno0 = tcp.prc_s;
        current_pi.poc.precno1 = tcp.prc_e;
        current_pi.poc.tx0 = tcp.tx_s;
        current_pi.poc.ty0 = tcp.ty_s;
        current_pi.poc.tx1 = tcp.tx_e;
        current_pi.poc.ty1 = tcp.ty_e;
        return;
    }

    let mut i = tppos.saturating_add(1);
    while i < 4 {
        match prog_at(i) {
            b'R' => {
                current_pi.poc.resno0 = tcp.res_s;
                current_pi.poc.resno1 = tcp.res_e;
            }
            b'C' => {
                current_pi.poc.compno0 = tcp.comp_s;
                current_pi.poc.compno1 = tcp.comp_e;
            }
            b'L' => {
                current_pi.poc.layno0 = tcp.lay_s;
                current_pi.poc.layno1 = tcp.lay_e;
            }
            b'P' => match tcp.prg {
                Lrcp | Rlcp => {
                    current_pi.poc.precno0 = tcp.prc_s;
                    current_pi.poc.precno1 = tcp.prc_e;
                }
                _ => {
                    current_pi.poc.tx0 = tcp.tx_s;
                    current_pi.poc.ty0 = tcp.ty_s;
                    current_pi.poc.tx1 = tcp.tx_e;
                    current_pi.poc.ty1 = tcp.ty_e;
                }
            },
            _ => {}
        }
        i += 1;
    }

    if tpnum == 0 {
        let mut i = tppos;
        while i >= 0 {
            match prog_at(i) {
                b'C' => {
                    tcp.comp_t = tcp.comp_s;
                    current_pi.poc.compno0 = tcp.comp_t;
                    current_pi.poc.compno1 = tcp.comp_t.wrapping_add(1);
                    tcp.comp_t = tcp.comp_t.wrapping_add(1);
                }
                b'R' => {
                    tcp.res_t = tcp.res_s;
                    current_pi.poc.resno0 = tcp.res_t;
                    current_pi.poc.resno1 = tcp.res_t.wrapping_add(1);
                    tcp.res_t = tcp.res_t.wrapping_add(1);
                }
                b'L' => {
                    tcp.lay_t = tcp.lay_s;
                    current_pi.poc.layno0 = tcp.lay_t;
                    current_pi.poc.layno1 = tcp.lay_t.wrapping_add(1);
                    tcp.lay_t = tcp.lay_t.wrapping_add(1);
                }
                b'P' => match tcp.prg {
                    Lrcp | Rlcp => {
                        tcp.prc_t = tcp.prc_s;
                        current_pi.poc.precno0 = tcp.prc_t;
                        current_pi.poc.precno1 = tcp.prc_t.wrapping_add(1);
                        tcp.prc_t = tcp.prc_t.wrapping_add(1);
                    }
                    _ => {
                        tcp.tx0_t = tcp.tx_s;
                        tcp.ty0_t = tcp.ty_s;
                        current_pi.poc.tx0 = tcp.tx0_t;
                        current_pi.poc.tx1 = opj_pi_step_up(tcp.tx0_t, tcp.dx);
                        current_pi.poc.ty0 = tcp.ty0_t;
                        current_pi.poc.ty1 = opj_pi_step_up(tcp.ty0_t, tcp.dy);
                        tcp.tx0_t = current_pi.poc.tx1;
                        tcp.ty0_t = current_pi.poc.ty1;
                    }
                },
                _ => {}
            }
            i -= 1;
        }
    } else {
        let mut i = tppos;
        while i >= 0 {
            match prog_at(i) {
                b'C' => {
                    current_pi.poc.compno0 = tcp.comp_t.wrapping_sub(1);
                    current_pi.poc.compno1 = tcp.comp_t;
                }
                b'R' => {
                    current_pi.poc.resno0 = tcp.res_t.wrapping_sub(1);
                    current_pi.poc.resno1 = tcp.res_t;
                }
                b'L' => {
                    current_pi.poc.layno0 = tcp.lay_t.wrapping_sub(1);
                    current_pi.poc.layno1 = tcp.lay_t;
                }
                b'P' => match tcp.prg {
                    Lrcp | Rlcp => {
                        current_pi.poc.precno0 = tcp.prc_t.wrapping_sub(1);
                        current_pi.poc.precno1 = tcp.prc_t;
                    }
                    _ => {
                        // The current window ends at tx0_t; it starts one
                        // step before, but never before the tile (C: no
                        // clamp, so the first window of a tile whose origin
                        // is not on the step grid started outside the tile,
                        // where the precinct at the tile origin is not found
                        // or its index wraps: "accessing precno=4294967295").
                        current_pi.poc.tx0 = opj_pi_window_start(tcp.tx0_t, tcp.dx, tcp.tx_s);
                        current_pi.poc.tx1 = tcp.tx0_t;
                        current_pi.poc.ty0 = opj_pi_window_start(tcp.ty0_t, tcp.dy, tcp.ty_s);
                        current_pi.poc.ty1 = tcp.ty0_t;
                    }
                },
                _ => {}
            }
            if incr_top == 1 {
                match prog_at(i) {
                    b'R' => {
                        if tcp.res_t == tcp.res_e {
                            if opj_pi_check_next_level(i - 1, &tcp, prog) {
                                tcp.res_t = tcp.res_s;
                                current_pi.poc.resno0 = tcp.res_t;
                                current_pi.poc.resno1 = tcp.res_t.wrapping_add(1);
                                tcp.res_t = tcp.res_t.wrapping_add(1);
                                incr_top = 1;
                            } else {
                                incr_top = 0;
                                exhausted = true;
                            }
                        } else {
                            current_pi.poc.resno0 = tcp.res_t;
                            current_pi.poc.resno1 = tcp.res_t.wrapping_add(1);
                            tcp.res_t = tcp.res_t.wrapping_add(1);
                            incr_top = 0;
                        }
                    }
                    b'C' => {
                        if tcp.comp_t == tcp.comp_e {
                            if opj_pi_check_next_level(i - 1, &tcp, prog) {
                                tcp.comp_t = tcp.comp_s;
                                current_pi.poc.compno0 = tcp.comp_t;
                                current_pi.poc.compno1 = tcp.comp_t.wrapping_add(1);
                                tcp.comp_t = tcp.comp_t.wrapping_add(1);
                                incr_top = 1;
                            } else {
                                incr_top = 0;
                                exhausted = true;
                            }
                        } else {
                            current_pi.poc.compno0 = tcp.comp_t;
                            current_pi.poc.compno1 = tcp.comp_t.wrapping_add(1);
                            tcp.comp_t = tcp.comp_t.wrapping_add(1);
                            incr_top = 0;
                        }
                    }
                    b'L' => {
                        if tcp.lay_t == tcp.lay_e {
                            if opj_pi_check_next_level(i - 1, &tcp, prog) {
                                tcp.lay_t = tcp.lay_s;
                                current_pi.poc.layno0 = tcp.lay_t;
                                current_pi.poc.layno1 = tcp.lay_t.wrapping_add(1);
                                tcp.lay_t = tcp.lay_t.wrapping_add(1);
                                incr_top = 1;
                            } else {
                                incr_top = 0;
                                exhausted = true;
                            }
                        } else {
                            current_pi.poc.layno0 = tcp.lay_t;
                            current_pi.poc.layno1 = tcp.lay_t.wrapping_add(1);
                            tcp.lay_t = tcp.lay_t.wrapping_add(1);
                            incr_top = 0;
                        }
                    }
                    b'P' => match tcp.prg {
                        Lrcp | Rlcp => {
                            if tcp.prc_t == tcp.prc_e {
                                if opj_pi_check_next_level(i - 1, &tcp, prog) {
                                    tcp.prc_t = tcp.prc_s;
                                    current_pi.poc.precno0 = tcp.prc_t;
                                    current_pi.poc.precno1 = tcp.prc_t.wrapping_add(1);
                                    tcp.prc_t = tcp.prc_t.wrapping_add(1);
                                    incr_top = 1;
                                } else {
                                    incr_top = 0;
                                    exhausted = true;
                                }
                            } else {
                                current_pi.poc.precno0 = tcp.prc_t;
                                current_pi.poc.precno1 = tcp.prc_t.wrapping_add(1);
                                tcp.prc_t = tcp.prc_t.wrapping_add(1);
                                incr_top = 0;
                            }
                        }
                        _ => {
                            if tcp.tx0_t >= tcp.tx_e {
                                if tcp.ty0_t >= tcp.ty_e {
                                    if opj_pi_check_next_level(i - 1, &tcp, prog) {
                                        tcp.ty0_t = tcp.ty_s;
                                        current_pi.poc.ty0 = tcp.ty0_t;
                                        current_pi.poc.ty1 = opj_pi_step_up(tcp.ty0_t, tcp.dy);
                                        tcp.ty0_t = current_pi.poc.ty1;
                                        incr_top = 1;
                                        reset_x = 1;
                                    } else {
                                        incr_top = 0;
                                        exhausted = true;
                                        reset_x = 0;
                                    }
                                } else {
                                    current_pi.poc.ty0 = tcp.ty0_t;
                                    current_pi.poc.ty1 = opj_pi_step_up(tcp.ty0_t, tcp.dy);
                                    tcp.ty0_t = current_pi.poc.ty1;
                                    incr_top = 0;
                                    reset_x = 1;
                                }
                                if reset_x == 1 {
                                    tcp.tx0_t = tcp.tx_s;
                                    current_pi.poc.tx0 = tcp.tx0_t;
                                    current_pi.poc.tx1 = opj_pi_step_up(tcp.tx0_t, tcp.dx);
                                    tcp.tx0_t = current_pi.poc.tx1;
                                }
                            } else {
                                current_pi.poc.tx0 = tcp.tx0_t;
                                current_pi.poc.tx1 = opj_pi_step_up(tcp.tx0_t, tcp.dx);
                                tcp.tx0_t = current_pi.poc.tx1;
                                incr_top = 0;
                            }
                        }
                    },
                    _ => {}
                }
            }
            i -= 1;
        }
    }
    if exhausted {
        // Every level is at its end: this tile-part has nothing left to
        // carry. C re-runs the last tuple here, writing its packets a second
        // time (harmless only at the very end of a tile; between two
        // progressions it desynchronises the decoder). Emit no packets.
        current_pi.poc.layno1 = current_pi.poc.layno0;
    }
    cp.tcps_storage[tileno as usize].pocs[pino as usize] = tcp;
}

/// Original C function: `opj_pi_update_encoding_parameters` (openjpeg/src/lib/openjp2/pi.c:2091).
pub fn opj_pi_update_encoding_parameters(
    p_image: &openjpeg::opj_image,
    p_cp: &mut j2k::opj_cp,
    p_tile_no: u32,
) {
    let l_poc = p_cp.tcps_storage[p_tile_no as usize].poc;
    let encoding = opj_get_encoding_parameters(p_image, p_cp, p_tile_no);
    if l_poc {
        opj_pi_update_encode_poc_and_final(
            p_cp,
            p_tile_no,
            encoding.tx0,
            encoding.tx1,
            encoding.ty0,
            encoding.ty1,
            encoding.max_prec,
            encoding.max_res,
            encoding.dx_min,
            encoding.dy_min,
        );
    } else {
        opj_pi_update_encode_not_poc(
            p_cp,
            p_image.numcomps,
            p_tile_no,
            encoding.tx0,
            encoding.tx1,
            encoding.ty0,
            encoding.ty1,
            encoding.max_prec,
            encoding.max_res,
            encoding.dx_min,
            encoding.dy_min,
        );
    }
}

impl PiIterator<'_> {
    /// Original C function: `opj_pi_next` (openjpeg/src/lib/openjp2/pi.c:2124).
    ///
    /// # Invariants
    ///
    /// `pi` must reference a live packet iterator whose component, resolution, and
    /// include raw views still point into their backing vectors.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> bool {
        match self.poc.prg {
            Lrcp => self.next_lrcp(),
            Rlcp => self.next_rlcp(),
            Rpcl => self.next_rpcl(),
            Pcrl => self.next_pcrl(),
            Cprl => self.next_cprl(),
            Unknown => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iter_with(
        reporter: &mut event::NoopEventReporter,
        comps: Vec<PiComp>,
        include_size: u32,
    ) -> PiIterator<'_> {
        let mut it = PiIterator {
            tp_on: 0,
            include: ptr::null_mut(),
            include_storage: vec![0; include_size as usize],
            include_size,
            step_l: 0,
            step_r: 0,
            step_c: 0,
            step_p: 1,
            compno: 0,
            resno: 0,
            precno: 0,
            layno: 0,
            first: true,
            poc: openjpeg::opj_poc::default(),
            numcomps: comps.len() as u32,
            comps: ptr::null_mut(),
            comps_storage: comps,
            tx0: 0,
            ty0: 0,
            tx1: 0,
            ty1: 0,
            x: 0,
            y: 0,
            dx: 0,
            dy: 0,
            manager: NonNull::from(reporter as &mut dyn event::EventReporter),
        };
        it.step_c = 4;
        it.step_r = 4 * it.numcomps;
        it.step_l = it.step_r;
        it
    }

    fn comp(dx: u32, pw: u32, ph: u32) -> PiComp {
        PiComp {
            dx,
            dy: dx,
            numresolutions: 1,
            resolutions: ptr::null_mut(),
            resolutions_storage: vec![PiResolution {
                pdx: 1,
                pdy: 1,
                pw,
                ph,
                ..Default::default()
            }],
        }
    }

    #[test]
    fn include_index_overflow_is_rejected() {
        let mut r = event::NoopEventReporter;
        let mut it = iter_with(&mut r, vec![comp(1, 2, 2)], 8);
        it.layno = u32::MAX;
        it.step_l = u32::MAX; // would wrap to a small index in u32
        assert_eq!(it.try_include(), None);
        it.layno = 0;
        it.precno = 3;
        assert_eq!(it.try_include(), Some(true));
        assert_eq!(it.try_include(), Some(false));
        // An iterator without the shared table must not index it.
        it.include_storage.clear();
        it.precno = 0;
        assert_eq!(it.try_include(), None);
    }

    #[test]
    fn lrcp_starts_at_poc_origin() {
        let mut r = event::NoopEventReporter;
        let mut it = iter_with(&mut r, vec![comp(1, 2, 1), comp(1, 2, 1)], 16);
        it.poc.compno0 = 1;
        it.poc.compno1 = 2;
        it.poc.resno1 = 1;
        it.poc.layno1 = 1;
        let mut seen = Vec::new();
        while it.next_lrcp() {
            seen.push((it.compno, it.precno));
        }
        assert_eq!(seen, vec![(1, 0), (1, 1)]);
    }

    #[test]
    fn tile_part_lrcp_rlcp_stay_within_resolution_precincts() {
        // Tile-part mode keeps the tile-wide maximum in `precno1` (4 here);
        // component 0 only has 2 precincts and must not yield precno 2, 3.
        for rlcp in [false, true] {
            let mut r = event::NoopEventReporter;
            let mut it = iter_with(&mut r, vec![comp(1, 2, 1), comp(1, 2, 2)], 16);
            it.tp_on = 1;
            it.poc.compno1 = 2;
            it.poc.resno1 = 1;
            it.poc.layno1 = 1;
            it.poc.precno1 = 4;
            let mut seen = Vec::new();
            while if rlcp { it.next_rlcp() } else { it.next_lrcp() } {
                seen.push((it.compno, it.precno));
            }
            assert_eq!(seen, vec![(0, 0), (0, 1), (1, 0), (1, 1), (1, 2), (1, 3)]);
        }
    }

    #[test]
    fn position_precno_guards() {
        let mut r = event::NoopEventReporter;
        let mut it = iter_with(&mut r, vec![comp(1, 2, 2)], 16);
        (it.tx0, it.ty0, it.tx1, it.ty1) = (0, 0, 4, 4);
        let c = it.comps_storage[0].clone();
        let res = c.resolutions_storage[0];
        (it.x, it.y) = (2, 2);
        assert_eq!(it.position_precno(&c, &res, 0), Some(3));
        // Outside the precinct grid (C would index past the precincts).
        (it.x, it.y) = (4, 0);
        assert_eq!(it.position_precno(&c, &res, 0), None);
        // Zero sub-sampling must not divide by zero.
        let z = comp(0, 2, 2);
        assert_eq!(it.position_precno(&z, &z.resolutions_storage[0], 0), None);
    }

    #[test]
    fn position_steps_saturate() {
        let mut r = event::NoopEventReporter;
        let mut it = iter_with(&mut r, vec![comp(1, 1, 1)], 1);
        it.dx = 16;
        it.x = u32::MAX - 3;
        it.step_x();
        assert_eq!(it.x, u32::MAX);
    }

    #[test]
    fn include_table_is_shared_between_iterators() {
        let mut r1 = event::NoopEventReporter;
        let mut r2 = event::NoopEventReporter;
        let mut pis = vec![iter_with(&mut r1, vec![], 4), iter_with(&mut r2, vec![], 0)];
        pis[1].include_size = 4;
        pis[0].include_storage[2] = 1;
        opj_pi_share_include(&mut pis, 1);
        assert!(pis[0].include_storage.is_empty());
        assert_eq!(pis[1].include_storage, vec![0, 0, 1, 0]);
        opj_pi_share_include(&mut pis, 0);
        assert_eq!(pis[0].include_storage.len(), 4);
    }

    #[test]
    fn steps_overflow_is_rejected() {
        let enc = EncodingParameters {
            max_prec: u32::MAX,
            max_res: 33,
            ..Default::default()
        };
        assert!(opj_pi_steps(&enc, 3, 2).is_none());
        let enc = EncodingParameters {
            max_prec: 4,
            max_res: 2,
            ..Default::default()
        };
        assert_eq!(opj_pi_steps(&enc, 3, 2), Some(((1, 4, 12, 24), 48)));
        assert!(opj_pi_alloc_include(0).is_none());
        assert_eq!(opj_pi_alloc_include(3), Some(vec![0, 0, 0]));
    }

    #[test]
    fn create_encode_out_of_range_is_ignored() {
        let mut r = event::NoopEventReporter;
        let mut pis = vec![iter_with(&mut r, vec![comp(1, 1, 1)], 1)];
        let mut cp = j2k::opj_cp::default();
        // No tcps at all, and a pino past the iterators: no panic.
        opj_pi_create_encode(&mut pis, &mut cp, 0, 0, 0, 0, t2::T2Mode::FinalPass);
        opj_pi_create_encode(&mut pis, &mut cp, 0, 5, 1, 3, t2::T2Mode::FinalPass);
        assert!(pis[0].first); // untouched
    }

    #[test]
    fn check_next_level_follows_c() {
        let mut poc = openjpeg::opj_poc {
            prg: Lrcp,
            res_t: 2,
            res_e: 2,
            lay_t: 1,
            lay_e: 2,
            ..Default::default()
        };
        // "LRCP": R exhausted, L not -> next level exists.
        assert!(opj_pi_check_next_level(1, &poc, b"LRCP"));
        poc.lay_t = 2;
        assert!(!opj_pi_check_next_level(1, &poc, b"LRCP"));
        assert!(!opj_pi_check_next_level(-1, &poc, b"LRCP"));
        // Unknown progression ("") must not index out of bounds.
        assert!(!opj_pi_check_next_level(3, &poc, b""));
    }

    #[test]
    fn position_windows_and_prc_e() {
        // [0, 40) x [0, 40) cut every 32 x 16: 2 x 3 windows.
        assert_eq!(opj_pi_position_windows(0, 40, 0, 40, 32, 16), 6);
        // Unaligned origin: [20, 70) at step 32 -> [20,32) [32,64) [64,70).
        assert_eq!(opj_pi_position_windows(20, 70, 0, 1, 32, 32), 3);
        assert_eq!(opj_pi_position_windows(5, 5, 0, 0, 0, 0), 1);
        // Position progressions need one tile-part per window; LRCP/RLCP
        // keep the precinct count.
        assert_eq!(opj_pi_prc_e(Rpcl, 4, 0, 40, 0, 40, 32, 16), 6);
        assert_eq!(opj_pi_prc_e(Cprl, 9, 0, 40, 0, 40, 32, 16), 6);
        assert_eq!(opj_pi_prc_e(Lrcp, 4, 0, 40, 0, 40, 32, 16), 4);
        // Window start never precedes the tile origin.
        assert_eq!(opj_pi_window_start(32, 32, 20), 20);
        assert_eq!(opj_pi_window_start(64, 32, 20), 32);
    }

    #[test]
    fn later_poc_layer_range_starts_at_zero() {
        let mut cp = j2k::opj_cp {
            tcps_storage: vec![j2k::opj_tcp::default()],
            ..Default::default()
        };
        let tcp = &mut cp.tcps_storage[0];
        tcp.numpocs = 1;
        tcp.pocs[0].layno1 = 1;
        tcp.pocs[1].layno1 = 2;
        opj_pi_update_encode_poc_and_final(&mut cp, 0, 0, 8, 0, 8, 1, 1, 8, 8);
        let pocs = &cp.tcps_storage[0].pocs;
        assert_eq!((pocs[1].lay_s, pocs[1].lay_e), (0, 2));
    }

    /// Encodes `w x h` noise losslessly through the internal encoder API
    /// with `setup` applied to the parameters, and checks the public decoder
    /// returns the samples.
    fn encode_roundtrip(
        w: u32,
        h: u32,
        setup: impl FnOnce(&mut openjpeg::opj_cparameters),
    ) -> usize {
        use super::super::image as image_mod;
        let mut p = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut p);
        setup(&mut p);
        let parm = openjpeg::opj_image_comptparm {
            dx: 1,
            dy: 1,
            w,
            h,
            prec: 8,
            ..Default::default()
        };
        let mut im = image_mod::opj_image_create(&[parm], openjpeg::opj_color_space::Gray).unwrap();
        im.x1 = w;
        im.y1 = h;
        let mut seed = 12345u32;
        let mut samples = vec![];
        for v in im.comps_storage[0].data_storage.iter_mut() {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            *v = ((seed >> 16) & 0xff) as i32;
            samples.push(*v);
        }
        let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k).unwrap();
        openjpeg::opj_setup_encoder(&mut codec, &mut p, &im).unwrap();
        let mut out = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut im, &mut out).unwrap();
        openjpeg::opj_encode(&mut codec, &mut out).unwrap();
        openjpeg::opj_end_compress(&mut codec, &mut out).unwrap();
        let out = out.into_inner();
        let decoded = crate::Decoder::new().decode(&out).unwrap();
        assert_eq!(decoded.components[0].data, samples);
        out.len()
    }

    /// RPCL tile-parts split per component with per-resolution precincts:
    /// 6 position windows but only 4 precincts at most, so C wrote 12 of the
    /// 18 tile-parts and dropped resolution 2.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn rpcl_tile_parts_with_precincts_are_lossless() {
        encode_roundtrip(40, 40, |p| {
            p.numresolution = 3;
            p.prog_order = Rpcl;
            p.csty |= 1;
            p.res_spec = 3;
            p.prcw_init[..3].copy_from_slice(&[64, 128, 8]);
            p.prch_init[..3].copy_from_slice(&[64, 8, 8]);
            p.tp_on = 1;
            p.tp_flag = b'C' as i8;
        });
    }

    /// A second POC raising the end layer: C gave it an empty layer range.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn poc_raising_end_layer_is_lossless() {
        encode_roundtrip(16, 16, |p| {
            p.numresolution = 2;
            p.tcp_numlayers = 2;
            p.tcp_rates[..2].copy_from_slice(&[20.0, 0.0]);
            p.cp_disto_alloc = true;
            for (i, layno1) in [1u32, 2].into_iter().enumerate() {
                let q = &mut p.poc[i];
                q.tile = 1;
                q.resno1 = 2;
                q.compno1 = 1;
                q.layno1 = layno1;
                q.prg1 = Lrcp;
            }
            p.numpocs = 2;
        });
    }

    /// CPRL tile-parts per layer on a tile whose origin (20) is not on the
    /// precinct-step grid (16): C's windows started at 16, outside the tile,
    /// where the resolution-1 precinct (step 32) at the tile origin is never
    /// found.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn cprl_layer_tile_parts_on_unaligned_tile_are_lossless() {
        encode_roundtrip(40, 24, |p| {
            p.numresolution = 3;
            p.prog_order = Cprl;
            p.tile_size_on = true;
            p.cp_tdx = 20;
            p.cp_tdy = 24;
            p.csty |= 1;
            p.res_spec = 3;
            p.prcw_init[..3].copy_from_slice(&[16, 16, 16]);
            p.prch_init[..3].copy_from_slice(&[16, 16, 16]);
            p.tp_on = 1;
            p.tp_flag = b'L' as i8;
        });
    }

    /// Tile-parts per component (split sized with the main RLCP order) with
    /// a CPRL POC that has two precinct windows per resolution: C's split
    /// stepped C, P, R through only the R x L x C = 3 tile-parts it was
    /// given and failed ("accessing precno"); the POC now goes in one
    /// tile-part.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn poc_with_other_order_and_tile_parts_is_lossless() {
        encode_roundtrip(16, 32, |p| {
            p.numresolution = 3;
            p.prog_order = Rlcp;
            p.csty |= 1;
            p.res_spec = 3;
            p.prcw_init[..3].copy_from_slice(&[16, 16, 16]);
            p.prch_init[..3].copy_from_slice(&[16, 16, 16]);
            for (i, (resno1, prg1)) in [(1u32, Rlcp), (3, Cprl)].into_iter().enumerate() {
                let q = &mut p.poc[i];
                q.tile = 1;
                q.resno1 = resno1;
                q.compno1 = 1;
                q.layno1 = 1;
                q.prg1 = prg1;
            }
            p.numpocs = 2;
            p.tp_on = 1;
            p.tp_flag = b'C' as i8;
        });
    }

    /// RPCL tile-parts per position window with two RPCL progressions and
    /// 16x16 precincts (two windows): C left tile-part mode off in the
    /// iterator of the second progression, so each of its tile-parts wrote
    /// the packets of every window again (decodable, as the duplicates
    /// follow the complete progression, but bloated).
    #[test]
    #[cfg_attr(miri, ignore)]
    fn later_poc_tile_parts_split_its_packets() {
        let setup = |p: &mut openjpeg::opj_cparameters| {
            p.numresolution = 2;
            p.prog_order = Rpcl;
            p.csty |= 1;
            p.res_spec = 2;
            p.prcw_init[..2].copy_from_slice(&[16, 16]);
            p.prch_init[..2].copy_from_slice(&[16, 16]);
            for (i, resno1) in [1u32, 2].into_iter().enumerate() {
                let q = &mut p.poc[i];
                q.tile = 1;
                q.resno1 = resno1;
                q.compno1 = 1;
                q.layno1 = 1;
                q.prg1 = Rpcl;
            }
            p.numpocs = 2;
        };
        let whole = encode_roundtrip(16, 32, setup);
        let split = encode_roundtrip(16, 32, |p| {
            setup(p);
            p.tp_on = 1;
            p.tp_flag = b'P' as i8;
        });
        // 2 + 4 tile-parts instead of 1 + 1: four more SOT + SOD (14 bytes).
        assert_eq!(split, whole + 4 * 14);
    }

    /// LRCP tile-parts per resolution with a first POC over resolution 1
    /// only: the split hands it 2 tile-parts for 1 resolution. C re-ran the
    /// last step for the spare tile-part, writing the resolution-1 packet a
    /// second time where the decoder expects the next progression.
    #[test]
    #[cfg_attr(miri, ignore)]
    fn spare_tile_part_is_empty() {
        encode_roundtrip(16, 16, |p| {
            p.numresolution = 2;
            for (i, resno0) in [1u32, 0].into_iter().enumerate() {
                let q = &mut p.poc[i];
                q.tile = 1;
                q.resno0 = resno0;
                q.resno1 = 2;
                q.compno1 = 1;
                q.layno1 = 1;
                q.prg1 = Lrcp;
            }
            p.numpocs = 2;
            p.tp_on = 1;
            p.tp_flag = b'R' as i8;
        });
    }
}
