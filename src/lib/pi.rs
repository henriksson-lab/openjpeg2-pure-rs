//! Packet iterator: walks packets in the configured progression order.
//!
//! Translated from the OpenJPEG core module `pi`.

use super::{event, j2k, openjpeg, t2};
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
    fn emit(&self, kind: event::EventKind, message: &str) {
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
    /// Original C function: `opj_pi_next_lrcp` (openjpeg/src/lib/openjp2/pi.c:237).
    ///
    /// # Safety
    ///
    /// `pi` must reference a live packet iterator whose component, resolution, and
    /// include raw views still point into their backing vectors.
    pub fn next_lrcp(&mut self) -> bool {
        let mut index: u32;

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
                    let (pw, ph) = (res.pw, res.ph);
                    if self.tp_on == 0 {
                        self.poc.precno1 = pw.wrapping_mul(ph);
                    }
                    while self.precno < self.poc.precno1 {
                        index = self.layno * self.step_l
                            + self.resno * self.step_r
                            + self.compno * self.step_c
                            + self.precno * self.step_p;
                        if index >= self.include_size {
                            self.emit(event::EventKind::Error, "Invalid access to pi->include");
                            return false;
                        }
                        if self.include_storage[index as usize] == 0 {
                            self.include_storage[index as usize] = 1;
                            return true;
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
    ///
    /// # Safety
    ///
    /// `pi` must reference a live packet iterator whose component, resolution, and
    /// include raw views still point into their backing vectors.
    pub fn next_rlcp(&mut self) -> bool {
        let mut index: u32;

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
                    let (pw, ph) = (res.pw, res.ph);
                    if self.tp_on == 0 {
                        self.poc.precno1 = pw.wrapping_mul(ph);
                    }
                    while self.precno < self.poc.precno1 {
                        index = self.layno * self.step_l
                            + self.resno * self.step_r
                            + self.compno * self.step_c
                            + self.precno * self.step_p;
                        if index >= self.include_size {
                            self.emit(event::EventKind::Error, "Invalid access to pi->include");
                            return false;
                        }
                        if self.include_storage[index as usize] == 0 {
                            self.include_storage[index as usize] = 1;
                            return true;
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
    ///
    /// # Safety
    ///
    /// `pi` must reference a live packet iterator whose component, resolution, and
    /// include raw views still point into their backing vectors.
    pub fn next_rpcl(&mut self) -> bool {
        let mut index: u32;

        if self.poc.compno0 >= self.numcomps || self.poc.compno1 > self.numcomps {
            self.emit(
                event::EventKind::Error,
                "opj_pi_next_rpcl(): invalid compno0/compno1",
            );
            return false;
        }

        if self.first {
            self.first = false;
            self.dx = 0;
            self.dy = 0;
            let mut compno = 0;
            while compno < self.numcomps {
                let comp = &self.comps_storage[compno as usize];
                let mut resno = 0;
                while resno < comp.numresolutions {
                    let res = &comp.resolutions_storage[resno as usize];
                    let shift = res.pdx + comp.numresolutions - 1 - resno;
                    if shift < 32 && comp.dx <= u32::MAX / (1u32 << shift) {
                        let dx = comp.dx * (1u32 << shift);
                        self.dx = if self.dx == 0 { dx } else { self.dx.min(dx) };
                    }
                    let shift = res.pdy + comp.numresolutions - 1 - resno;
                    if shift < 32 && comp.dy <= u32::MAX / (1u32 << shift) {
                        let dy = comp.dy * (1u32 << shift);
                        self.dy = if self.dy == 0 { dy } else { self.dy.min(dy) };
                    }
                    resno += 1;
                }
                compno += 1;
            }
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
                        let levelno = comp.numresolutions - 1 - self.resno;

                        if (((comp.dx as u64) << levelno) >> levelno) as u32 != comp.dx
                            || (((comp.dy as u64) << levelno) >> levelno) as u32 != comp.dy
                        {
                            self.compno = self.compno.wrapping_add(1);
                            continue;
                        }

                        let trx0 = (self.tx0 as u64).div_ceil((comp.dx as u64) << levelno) as u32;
                        let try0 = (self.ty0 as u64).div_ceil((comp.dy as u64) << levelno) as u32;
                        let trx1 = (self.tx1 as u64).div_ceil((comp.dx as u64) << levelno) as u32;
                        let try1 = (self.ty1 as u64).div_ceil((comp.dy as u64) << levelno) as u32;
                        let rpx = res.pdx + levelno;
                        let rpy = res.pdy + levelno;

                        if (((comp.dx as u64) << rpx) >> rpx) as u32 != comp.dx
                            || (((comp.dy as u64) << rpy) >> rpy) as u32 != comp.dy
                        {
                            self.compno = self.compno.wrapping_add(1);
                            continue;
                        }
                        if !((self.y as u64).is_multiple_of((comp.dy as u64) << rpy)
                            || (self.y == self.ty0
                                && !((try0 as u64) << levelno).is_multiple_of(1u64 << rpy)))
                        {
                            self.compno = self.compno.wrapping_add(1);
                            continue;
                        }
                        if !((self.x as u64).is_multiple_of((comp.dx as u64) << rpx)
                            || (self.x == self.tx0
                                && !((trx0 as u64) << levelno).is_multiple_of(1u64 << rpx)))
                        {
                            self.compno = self.compno.wrapping_add(1);
                            continue;
                        }
                        if res.pw == 0 || res.ph == 0 || trx0 == trx1 || try0 == try1 {
                            self.compno = self.compno.wrapping_add(1);
                            continue;
                        }

                        let prci = ((self.x as u64).div_ceil((comp.dx as u64) << levelno) as u32
                            >> res.pdx)
                            - (trx0 >> res.pdx);
                        let prcj = ((self.y as u64).div_ceil((comp.dy as u64) << levelno) as u32
                            >> res.pdy)
                            - (try0 >> res.pdy);
                        self.precno = prci + prcj * res.pw;
                        while self.layno < self.poc.layno1 {
                            index = self.layno * self.step_l
                                + self.resno * self.step_r
                                + self.compno * self.step_c
                                + self.precno * self.step_p;
                            if index >= self.include_size {
                                self.emit(event::EventKind::Error, "Invalid access to pi->include");
                                return false;
                            }
                            if self.include_storage[index as usize] == 0 {
                                self.include_storage[index as usize] = 1;
                                return true;
                            }
                            self.layno = self.layno.wrapping_add(1);
                        }
                        self.layno = self.poc.layno0;
                        self.compno = self.compno.wrapping_add(1);
                    }
                    self.compno = self.poc.compno0;
                    self.x = self.x.wrapping_add(self.dx - (self.x % self.dx));
                }
                self.x = self.poc.tx0;
                self.y = self.y.wrapping_add(self.dy - (self.y % self.dy));
            }
            self.y = self.poc.ty0;
            self.resno = self.resno.wrapping_add(1);
        }

        false
    }
}

impl PiIterator<'_> {
    /// Original C function: `opj_pi_next_pcrl` (openjpeg/src/lib/openjp2/pi.c:485).
    ///
    /// # Safety
    ///
    /// `pi` must reference a live packet iterator whose component, resolution, and
    /// include raw views still point into their backing vectors.
    pub fn next_pcrl(&mut self) -> bool {
        let mut index: u32;
        let mut skip_current = 0;

        if self.poc.compno0 >= self.numcomps || self.poc.compno1 > self.numcomps {
            self.emit(
                event::EventKind::Error,
                "opj_pi_next_pcrl(): invalid compno0/compno1",
            );
            return false;
        }

        if !self.first {
            skip_current = 1;
        } else {
            self.first = false;
            self.dx = 0;
            self.dy = 0;
            let mut compno = 0u32;
            while compno < self.numcomps {
                let comp = &self.comps_storage[compno as usize];
                let mut resno = 0u32;
                while resno < comp.numresolutions {
                    let res = &comp.resolutions_storage[resno as usize];
                    let shift_x = res.pdx + comp.numresolutions - 1 - resno;
                    if shift_x < 32 && comp.dx <= u32::MAX / (1u32 << shift_x) {
                        let dx = comp.dx * (1u32 << shift_x);
                        self.dx = if self.dx == 0 { dx } else { self.dx.min(dx) };
                    }
                    let shift_y = res.pdy + comp.numresolutions - 1 - resno;
                    if shift_y < 32 && comp.dy <= u32::MAX / (1u32 << shift_y) {
                        let dy = comp.dy * (1u32 << shift_y);
                        self.dy = if self.dy == 0 { dy } else { self.dy.min(dy) };
                    }
                    resno += 1;
                }
                compno += 1;
            }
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
                    let comp = &self.comps_storage[self.compno as usize];
                    while self.resno < self.poc.resno1.min(comp.numresolutions) {
                        let res = &comp.resolutions_storage[self.resno as usize];
                        let levelno = comp.numresolutions - 1 - self.resno;

                        if (((comp.dx as u64) << levelno) >> levelno) as u32 != comp.dx
                            || (((comp.dy as u64) << levelno) >> levelno) as u32 != comp.dy
                        {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        }

                        let trx0 = (self.tx0 as u64).div_ceil((comp.dx as u64) << levelno) as u32;
                        let try0 = (self.ty0 as u64).div_ceil((comp.dy as u64) << levelno) as u32;
                        let trx1 = (self.tx1 as u64).div_ceil((comp.dx as u64) << levelno) as u32;
                        let try1 = (self.ty1 as u64).div_ceil((comp.dy as u64) << levelno) as u32;
                        let rpx = res.pdx + levelno;
                        let rpy = res.pdy + levelno;

                        if (((comp.dx as u64) << rpx) >> rpx) as u32 != comp.dx
                            || (((comp.dy as u64) << rpy) >> rpy) as u32 != comp.dy
                        {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        }

                        if !((self.y as u64).is_multiple_of((comp.dy as u64) << rpy)
                            || (self.y == self.ty0
                                && !((try0 as u64) << levelno).is_multiple_of(1u64 << rpy)))
                        {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        }
                        if !((self.x as u64).is_multiple_of((comp.dx as u64) << rpx)
                            || (self.x == self.tx0
                                && !((trx0 as u64) << levelno).is_multiple_of(1u64 << rpx)))
                        {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        }
                        if res.pw == 0 || res.ph == 0 || trx0 == trx1 || try0 == try1 {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        }

                        let prci = ((self.x as u64).div_ceil((comp.dx as u64) << levelno) as u32
                            >> res.pdx)
                            - (trx0 >> res.pdx);
                        let prcj = ((self.y as u64).div_ceil((comp.dy as u64) << levelno) as u32
                            >> res.pdy)
                            - (try0 >> res.pdy);
                        self.precno = prci + prcj * res.pw;

                        while self.layno < self.poc.layno1 {
                            if skip_current != 0 {
                                skip_current = 0;
                                self.layno = self.layno.wrapping_add(1);
                                continue;
                            }
                            index = self.layno * self.step_l
                                + self.resno * self.step_r
                                + self.compno * self.step_c
                                + self.precno * self.step_p;
                            if index >= self.include_size {
                                self.emit(event::EventKind::Error, "Invalid access to pi->include");
                                return false;
                            }
                            if self.include_storage[index as usize] == 0 {
                                self.include_storage[index as usize] = 1;
                                return true;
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
                self.x = self.x.wrapping_add(self.dx - (self.x % self.dx));
            }
            self.x = self.poc.tx0;
            self.y = self.y.wrapping_add(self.dy - (self.y % self.dy));
        }

        false
    }
}

impl PiIterator<'_> {
    /// Original C function: `opj_pi_next_cprl` (openjpeg/src/lib/openjp2/pi.c:619).
    ///
    /// # Safety
    ///
    /// `pi` must reference a live packet iterator whose component, resolution, and
    /// include raw views still point into their backing vectors.
    pub fn next_cprl(&mut self) -> bool {
        let mut index: u32;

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
        }

        while self.compno < self.poc.compno1 {
            let comp = &self.comps_storage[self.compno as usize];
            if self.dx == 0 || self.dy == 0 {
                self.dx = 0;
                self.dy = 0;
                let mut resno = 0;
                while resno < comp.numresolutions {
                    let res = &comp.resolutions_storage[resno as usize];
                    let shift = res.pdx + comp.numresolutions - 1 - resno;
                    if shift < 32 && comp.dx <= u32::MAX / (1u32 << shift) {
                        let dx = comp.dx * (1u32 << shift);
                        self.dx = if self.dx == 0 { dx } else { self.dx.min(dx) };
                    }
                    let shift = res.pdy + comp.numresolutions - 1 - resno;
                    if shift < 32 && comp.dy <= u32::MAX / (1u32 << shift) {
                        let dy = comp.dy * (1u32 << shift);
                        self.dy = if self.dy == 0 { dy } else { self.dy.min(dy) };
                    }
                    resno += 1;
                }
                if self.dx == 0 || self.dy == 0 {
                    return false;
                }
            }
            if self.tp_on == 0 {
                self.poc.ty0 = self.ty0;
                self.poc.tx0 = self.tx0;
                self.poc.ty1 = self.ty1;
                self.poc.tx1 = self.tx1;
            }
            while self.y < self.poc.ty1 {
                while self.x < self.poc.tx1 {
                    while self.resno < self.poc.resno1.min(comp.numresolutions) {
                        let res = &comp.resolutions_storage[self.resno as usize];
                        let levelno = comp.numresolutions - 1 - self.resno;
                        if (((comp.dx as u64) << levelno) >> levelno) as u32 != comp.dx
                            || (((comp.dy as u64) << levelno) >> levelno) as u32 != comp.dy
                        {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        }
                        let trx0 = (self.tx0 as u64).div_ceil((comp.dx as u64) << levelno) as u32;
                        let try0 = (self.ty0 as u64).div_ceil((comp.dy as u64) << levelno) as u32;
                        let trx1 = (self.tx1 as u64).div_ceil((comp.dx as u64) << levelno) as u32;
                        let try1 = (self.ty1 as u64).div_ceil((comp.dy as u64) << levelno) as u32;
                        let rpx = res.pdx + levelno;
                        let rpy = res.pdy + levelno;
                        if (((comp.dx as u64) << rpx) >> rpx) as u32 != comp.dx
                            || (((comp.dy as u64) << rpy) >> rpy) as u32 != comp.dy
                        {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        }
                        if !((self.y as u64).is_multiple_of((comp.dy as u64) << rpy)
                            || (self.y == self.ty0
                                && !((try0 as u64) << levelno).is_multiple_of(1u64 << rpy)))
                            || !((self.x as u64).is_multiple_of((comp.dx as u64) << rpx)
                                || (self.x == self.tx0
                                    && !((trx0 as u64) << levelno).is_multiple_of(1u64 << rpx)))
                            || res.pw == 0
                            || res.ph == 0
                            || trx0 == trx1
                            || try0 == try1
                        {
                            self.resno = self.resno.wrapping_add(1);
                            continue;
                        }
                        let prci = ((self.x as u64).div_ceil((comp.dx as u64) << levelno) as u32
                            >> res.pdx)
                            - (trx0 >> res.pdx);
                        let prcj = ((self.y as u64).div_ceil((comp.dy as u64) << levelno) as u32
                            >> res.pdy)
                            - (try0 >> res.pdy);
                        self.precno = prci + prcj * res.pw;
                        while self.layno < self.poc.layno1 {
                            index = self.layno * self.step_l
                                + self.resno * self.step_r
                                + self.compno * self.step_c
                                + self.precno * self.step_p;
                            if index >= self.include_size {
                                self.emit(event::EventKind::Error, "Invalid access to pi->include");
                                return false;
                            }
                            if self.include_storage[index as usize] == 0 {
                                self.include_storage[index as usize] = 1;
                                return true;
                            }
                            self.layno = self.layno.wrapping_add(1);
                        }
                        self.layno = self.poc.layno0;
                        self.resno = self.resno.wrapping_add(1);
                    }
                    self.resno = self.poc.resno0;
                    self.x = self.x.wrapping_add(self.dx - (self.x % self.dx));
                }
                self.x = self.poc.tx0;
                self.y = self.y.wrapping_add(self.dy - (self.y % self.dy));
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
    let p = tileno % p_cp.tw;
    let q = tileno / p_cp.tw;
    let l_tx0 = p_cp.tx0 + p * p_cp.tdx;
    let tx0 = l_tx0.max(p_image.x0);
    let tx1 = l_tx0.saturating_add(p_cp.tdx).min(p_image.x1);
    let l_ty0 = p_cp.ty0 + q * p_cp.tdy;
    let ty0 = l_ty0.max(p_image.y0);
    let ty1 = l_ty0.saturating_add(p_cp.tdy).min(p_image.y1);
    let mut max_prec = 0;
    let mut max_res = 0;
    let mut dx_min = 0x7fffffff;
    let mut dy_min = 0x7fffffff;

    let mut compno = 0;
    while compno < p_image.numcomps {
        let l_img_comp = image_comps.next().unwrap();
        let l_tccp = &tcp.tccps_storage[compno as usize];
        let mut resolution_index = 0usize;
        let mut l_resolution_slice = resolutions
            .as_deref_mut()
            .map(|resolutions| &mut resolutions[compno as usize]);
        let l_tcx0 = tx0.div_ceil(l_img_comp.dx);
        let l_tcy0 = ty0.div_ceil(l_img_comp.dy);
        let l_tcx1 = tx1.div_ceil(l_img_comp.dx);
        let l_tcy1 = ty1.div_ceil(l_img_comp.dy);
        if l_tccp.numresolutions > max_res {
            max_res = l_tccp.numresolutions;
        }
        let mut l_level_no = l_tccp.numresolutions;
        let mut resno = 0;
        while resno < l_tccp.numresolutions {
            l_level_no -= 1;
            let l_pdx = l_tccp.prcw_storage[resno as usize];
            let l_pdy = l_tccp.prch_storage[resno as usize];
            if let Some(l_resolution_slice) = l_resolution_slice.as_mut() {
                l_resolution_slice[resolution_index] = l_pdx;
                resolution_index += 1;
                l_resolution_slice[resolution_index] = l_pdy;
                resolution_index += 1;
            }
            if l_pdx + l_level_no < 32 && l_img_comp.dx <= u32::MAX / (1u32 << (l_pdx + l_level_no))
            {
                dx_min = dx_min.min(l_img_comp.dx * (1u32 << (l_pdx + l_level_no)));
            }
            if l_pdy + l_level_no < 32 && l_img_comp.dy <= u32::MAX / (1u32 << (l_pdy + l_level_no))
            {
                dy_min = dy_min.min(l_img_comp.dy * (1u32 << (l_pdy + l_level_no)));
            }
            let resolution_scale = 1u64 << l_level_no;
            let l_rx0 = u64::from(l_tcx0).div_ceil(resolution_scale) as u32;
            let l_ry0 = u64::from(l_tcy0).div_ceil(resolution_scale) as u32;
            let l_rx1 = u64::from(l_tcx1).div_ceil(resolution_scale) as u32;
            let l_ry1 = u64::from(l_tcy1).div_ceil(resolution_scale) as u32;
            let l_px0 = (l_rx0 >> l_pdx) << l_pdx;
            let l_py0 = (l_ry0 >> l_pdy) << l_pdy;
            let precinct_width_scale = 1u64 << l_pdx;
            let precinct_height_scale = 1u64 << l_pdy;
            let l_px1 = (u64::from(l_rx1).div_ceil(precinct_width_scale) as u32) << l_pdx;
            let py1 = (u64::from(l_ry1).div_ceil(precinct_height_scale) as u32) << l_pdy;
            let l_pw = if l_rx0 == l_rx1 {
                0
            } else {
                (l_px1 - l_px0) >> l_pdx
            };
            let l_ph = if l_ry0 == l_ry1 {
                0
            } else {
                (py1 - l_py0) >> l_pdy
            };
            if let Some(l_resolution_slice) = l_resolution_slice.as_mut() {
                l_resolution_slice[resolution_index] = l_pw;
                resolution_index += 1;
                l_resolution_slice[resolution_index] = l_ph;
                resolution_index += 1;
            }
            let l_product = l_pw * l_ph;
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

/// Original C function: `opj_pi_create` (openjpeg/src/lib/openjp2/pi.c:1014).
pub fn opj_pi_create<'a>(
    image: &openjpeg::opj_image,
    cp: &j2k::opj_cp,
    tileno: u32,
    manager: &'a mut dyn event::EventReporter,
) -> Box<[PiIterator<'a>]> {
    unsafe {
        let manager = NonNull::from(manager);
        let tcp = cp.tcps.add(tileno as usize);
        let l_poc_bound = (*tcp).numpocs + 1;
        let mut l_pi_storage: Vec<PiIterator<'a>> = (0..l_poc_bound)
            .map(|_| PiIterator {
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
                numcomps: 0,
                comps: ptr::null_mut(),
                comps_storage: Vec::new(),
                tx0: 0,
                ty0: 0,
                tx1: 0,
                ty1: 0,
                x: 0,
                y: 0,
                dx: 0,
                dy: 0,
                manager,
            })
            .collect();
        let mut pino = 0;
        while pino < l_poc_bound {
            let l_current_pi = l_pi_storage.as_mut_ptr().add(pino as usize);
            (*l_current_pi).comps_storage = vec![PiComp::default(); image.numcomps as usize];
            (*l_current_pi).comps = (*l_current_pi).comps_storage.as_mut_ptr();
            (*l_current_pi).numcomps = image.numcomps;
            let mut compno = 0;
            while compno < image.numcomps {
                let comp = (*l_current_pi).comps.add(compno as usize);
                let tccp = ((*tcp).tccps as *const j2k::opj_tccp).add(compno as usize);
                (*comp).resolutions_storage =
                    vec![PiResolution::default(); (*tccp).numresolutions as usize];
                (*comp).resolutions = (*comp).resolutions_storage.as_mut_ptr();
                (*comp).numresolutions = (*tccp).numresolutions;
                compno += 1;
            }
            pino += 1;
        }
        l_pi_storage.into_boxed_slice()
    }
}

/// Original C function: `opj_pi_update_encode_poc_and_final` (openjpeg/src/lib/openjp2/pi.c:1081).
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
        poc.prc_e = p_max_prec;
        poc.tx_s = p_tx0;
        poc.tx_e = p_tx1;
        poc.ty_s = p_ty0;
        poc.ty_e = p_ty1;
        poc.dx = p_dx_min;
        poc.dy = p_dy_min;
    }
    for pino in 1..l_poc_bound {
        let prev_lay_e = l_tcp.pocs[pino - 1].lay_e;
        let poc = &mut l_tcp.pocs[pino];
        poc.comp_s = poc.compno0;
        poc.comp_e = poc.compno1;
        poc.res_s = poc.resno0;
        poc.res_e = poc.resno1;
        poc.lay_e = poc.layno1;
        poc.prg = poc.prg1;
        poc.prc_s = 0;
        poc.lay_s = if poc.lay_e > prev_lay_e { poc.lay_e } else { 0 };
        poc.prc_e = p_max_prec;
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
        poc.prc_e = p_max_prec;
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
pub fn opj_pi_check_next_level(
    pos: i32,
    cp: &j2k::opj_cp,
    tileno: u32,
    pino: u32,
    prog: &[u8],
) -> bool {
    let tcp = &cp.tcps_storage[tileno as usize].pocs[pino as usize];
    if pos >= 0 {
        let mut i = pos;
        while i >= 0 {
            match prog[i as usize] {
                b'R' => {
                    if tcp.res_t == tcp.res_e {
                        return opj_pi_check_next_level(pos - 1, cp, tileno, pino, prog);
                    }
                    return true;
                }
                b'C' => {
                    if tcp.comp_t == tcp.comp_e {
                        return opj_pi_check_next_level(pos - 1, cp, tileno, pino, prog);
                    }
                    return true;
                }
                b'L' => {
                    if tcp.lay_t == tcp.lay_e {
                        return opj_pi_check_next_level(pos - 1, cp, tileno, pino, prog);
                    }
                    return true;
                }
                b'P' => match tcp.prg {
                    Lrcp | Rlcp => {
                        if tcp.prc_t == tcp.prc_e {
                            return opj_pi_check_next_level(i - 1, cp, tileno, pino, prog);
                        }
                        return true;
                    }
                    _ => {
                        if tcp.tx0_t == tcp.tx_e {
                            if tcp.ty0_t == tcp.ty_e {
                                return opj_pi_check_next_level(i - 1, cp, tileno, pino, prog);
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
    unsafe {
        let numcomps = p_image.numcomps;
        let l_tcp = p_cp.tcps.add(p_tile_no as usize);
        let l_bound = (*l_tcp).numpocs + 1;
        let l_data_stride = 4 * OPJ_J2K_MAXRLVLS;
        let mut l_tmp_data = vec![0u32; (l_data_stride * numcomps) as usize];
        let mut l_pi = opj_pi_create(p_image, p_cp, p_tile_no, manager);
        let l_pi_ptr = l_pi.as_mut_ptr();
        let mut l_tmp_ptr: Vec<&mut [u32]> = l_tmp_data
            .chunks_exact_mut(l_data_stride as usize)
            .take(numcomps as usize)
            .collect();
        let encoding = opj_get_all_encoding_parameters(
            p_image,
            p_cp,
            p_tile_no,
            Some(l_tmp_ptr.as_mut_slice()),
        );
        let l_step_p = 1;
        let l_step_c = encoding.max_prec * l_step_p;
        let l_step_r = numcomps * l_step_c;
        let l_step_l = encoding.max_res * l_step_r;
        let l_current_pi = l_pi_ptr;
        (*l_current_pi).include = ptr::null_mut();
        if l_step_l <= u32::MAX / ((*l_tcp).numlayers + 1) {
            (*l_current_pi).include_size = ((*l_tcp).numlayers + 1) * l_step_l;
            if (*l_current_pi).include_size != 0 {
                (*l_current_pi).include_storage = vec![0; (*l_current_pi).include_size as usize];
                (*l_current_pi).include = (*l_current_pi).include_storage.as_mut_ptr();
            }
        }
        if (*l_current_pi).include.is_null() {
            return None;
        }
        let mut pino = 0;
        while pino < l_bound {
            let l_current_pi = l_pi_ptr.add(pino as usize);
            (*l_current_pi).tx0 = encoding.tx0;
            (*l_current_pi).ty0 = encoding.ty0;
            (*l_current_pi).tx1 = encoding.tx1;
            (*l_current_pi).ty1 = encoding.ty1;
            (*l_current_pi).step_p = l_step_p;
            (*l_current_pi).step_c = l_step_c;
            (*l_current_pi).step_r = l_step_r;
            (*l_current_pi).step_l = l_step_l;
            let mut l_current_comp = (*l_current_pi).comps;
            let mut image_comps = p_image.comps_storage.iter();
            let mut compno = 0;
            while compno < numcomps {
                let l_img_comp = image_comps.next().unwrap();
                let mut l_res = (*l_current_comp).resolutions;
                let mut l_encoding_values = l_tmp_ptr[compno as usize].iter();
                (*l_current_comp).dx = l_img_comp.dx;
                (*l_current_comp).dy = l_img_comp.dy;
                let mut resno = 0;
                while resno < (*l_current_comp).numresolutions {
                    (*l_res).pdx = *l_encoding_values.next().unwrap();
                    (*l_res).pdy = *l_encoding_values.next().unwrap();
                    (*l_res).pw = *l_encoding_values.next().unwrap();
                    (*l_res).ph = *l_encoding_values.next().unwrap();
                    l_res = l_res.add(1);
                    resno += 1;
                }
                l_current_comp = l_current_comp.add(1);
                compno += 1;
            }
            if pino != 0 {
                (*l_current_pi).include = (*l_current_pi.sub(1)).include;
                (*l_current_pi).include_size = (*l_current_pi.sub(1)).include_size;
            }
            pino += 1;
        }
        if (*l_tcp).poc {
            opj_pi_update_decode_poc(
                &mut l_pi,
                &p_cp.tcps_storage[p_tile_no as usize],
                encoding.max_prec,
                encoding.max_res,
            );
        } else {
            opj_pi_update_decode_not_poc(
                &mut l_pi,
                &p_cp.tcps_storage[p_tile_no as usize],
                encoding.max_prec,
                encoding.max_res,
            );
        }
        Some(l_pi)
    }
}

/// Original C function: `opj_get_encoding_packet_count` (openjpeg/src/lib/openjp2/pi.c:1582).
pub fn opj_get_encoding_packet_count(
    p_image: &openjpeg::opj_image,
    p_cp: &j2k::opj_cp,
    p_tile_no: u32,
) -> u32 {
    let encoding = opj_get_all_encoding_parameters(p_image, p_cp, p_tile_no, None);
    let l_numlayers = p_cp.tcps_storage[p_tile_no as usize].numlayers;
    l_numlayers * encoding.max_prec * p_image.numcomps * encoding.max_res
}

/// Original C function: `opj_pi_initialise_encode` (openjpeg/src/lib/openjp2/pi.c:1605).
pub fn opj_pi_initialise_encode<'a>(
    p_image: &openjpeg::opj_image,
    p_cp: &mut j2k::opj_cp,
    p_tile_no: u32,
    p_t2_mode: t2::T2Mode,
    manager: &'a mut dyn event::EventReporter,
) -> Option<Box<[PiIterator<'a>]>> {
    unsafe {
        let numcomps = p_image.numcomps;
        let l_tcp = p_cp.tcps.add(p_tile_no as usize);
        let l_bound = (*l_tcp).numpocs + 1;
        let l_data_stride = 4 * OPJ_J2K_MAXRLVLS;
        let mut l_tmp_data = vec![0u32; (l_data_stride * numcomps) as usize];
        let mut l_pi = opj_pi_create(p_image, p_cp, p_tile_no, manager);
        let l_pi_ptr = l_pi.as_mut_ptr();
        let mut l_tmp_ptr: Vec<&mut [u32]> = l_tmp_data
            .chunks_exact_mut(l_data_stride as usize)
            .take(numcomps as usize)
            .collect();
        let encoding = opj_get_all_encoding_parameters(
            p_image,
            p_cp,
            p_tile_no,
            Some(l_tmp_ptr.as_mut_slice()),
        );
        let l_step_p = 1;
        let l_step_c = encoding.max_prec * l_step_p;
        let l_step_r = numcomps * l_step_c;
        let l_step_l = encoding.max_res * l_step_r;
        (*l_pi_ptr).tp_on = p_cp.m_specific_param.m_enc.m_tp_on as u8;
        (*l_pi_ptr).include = ptr::null_mut();
        if (*l_tcp).numlayers != 0 && l_step_l <= u32::MAX / (*l_tcp).numlayers {
            (*l_pi_ptr).include_size = (*l_tcp).numlayers * l_step_l;
            if (*l_pi_ptr).include_size != 0 {
                (*l_pi_ptr).include_storage = vec![0; (*l_pi_ptr).include_size as usize];
                (*l_pi_ptr).include = (*l_pi_ptr).include_storage.as_mut_ptr();
            }
        }
        if (*l_pi_ptr).include.is_null() {
            return None;
        }

        let mut pino = 0;
        while pino < l_bound {
            let l_current_pi = l_pi_ptr.add(pino as usize);
            (*l_current_pi).tx0 = encoding.tx0;
            (*l_current_pi).ty0 = encoding.ty0;
            (*l_current_pi).tx1 = encoding.tx1;
            (*l_current_pi).ty1 = encoding.ty1;
            (*l_current_pi).dx = encoding.dx_min;
            (*l_current_pi).dy = encoding.dy_min;
            (*l_current_pi).step_p = l_step_p;
            (*l_current_pi).step_c = l_step_c;
            (*l_current_pi).step_r = l_step_r;
            (*l_current_pi).step_l = l_step_l;
            if pino != 0 {
                (*l_current_pi).include = (*l_current_pi.sub(1)).include;
                (*l_current_pi).include_size = (*l_current_pi.sub(1)).include_size;
            }
            let mut l_current_comp = (*l_current_pi).comps;
            let mut image_comps = p_image.comps_storage.iter();
            let mut compno = 0;
            while compno < numcomps {
                let l_img_comp = image_comps.next().unwrap();
                let mut l_res = (*l_current_comp).resolutions;
                let mut l_encoding_values = l_tmp_ptr[compno as usize].iter();
                (*l_current_comp).dx = l_img_comp.dx;
                (*l_current_comp).dy = l_img_comp.dy;
                let mut resno = 0;
                while resno < (*l_current_comp).numresolutions {
                    (*l_res).pdx = *l_encoding_values.next().unwrap();
                    (*l_res).pdy = *l_encoding_values.next().unwrap();
                    (*l_res).pw = *l_encoding_values.next().unwrap();
                    (*l_res).ph = *l_encoding_values.next().unwrap();
                    l_res = l_res.add(1);
                    resno += 1;
                }
                l_current_comp = l_current_comp.add(1);
                compno += 1;
            }
            pino += 1;
        }
        if (*l_tcp).poc && p_t2_mode == t2::T2Mode::FinalPass {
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
}

/// Original C function: `opj_pi_create_encode` (openjpeg/src/lib/openjp2/pi.c:1796).
pub fn opj_pi_create_encode(
    pi: &mut [PiIterator<'_>],
    cp: &mut j2k::opj_cp,
    tileno: u32,
    pino: u32,
    tpnum: u32,
    tppos: i32,
    t2_mode: t2::T2Mode,
) {
    unsafe {
        let tcps = cp.tcps.add(tileno as usize);
        let tcp = (*tcps).pocs.as_mut_ptr().add(pino as usize);
        let current_pi = &mut pi[pino as usize];
        let prog_cstr = j2k::opj_j2k_convert_progression_order((*tcp).prg);
        let prog = prog_cstr.as_bytes();
        let mut incr_top = 1;
        let mut reset_x: u32;
        current_pi.first = true;
        current_pi.poc.prg = (*tcp).prg;

        let is_cinema = cp.rsiz >= OPJ_PROFILE_CINEMA_2K && cp.rsiz <= OPJ_PROFILE_CINEMA_S4K;
        let is_imf = cp.rsiz >= OPJ_PROFILE_IMF_2K && cp.rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b);
        if !(cp.m_specific_param.m_enc.m_tp_on
            && (((!is_cinema && !is_imf) && t2_mode == t2::T2Mode::FinalPass)
                || is_cinema
                || is_imf))
        {
            current_pi.poc.resno0 = (*tcp).res_s;
            current_pi.poc.resno1 = (*tcp).res_e;
            current_pi.poc.compno0 = (*tcp).comp_s;
            current_pi.poc.compno1 = (*tcp).comp_e;
            current_pi.poc.layno0 = (*tcp).lay_s;
            current_pi.poc.layno1 = (*tcp).lay_e;
            current_pi.poc.precno0 = (*tcp).prc_s;
            current_pi.poc.precno1 = (*tcp).prc_e;
            current_pi.poc.tx0 = (*tcp).tx_s;
            current_pi.poc.ty0 = (*tcp).ty_s;
            current_pi.poc.tx1 = (*tcp).tx_e;
            current_pi.poc.ty1 = (*tcp).ty_e;
        } else {
            let mut i = tppos + 1;
            while i < 4 {
                match prog[i as usize] {
                    b'R' => {
                        current_pi.poc.resno0 = (*tcp).res_s;
                        current_pi.poc.resno1 = (*tcp).res_e;
                    }
                    b'C' => {
                        current_pi.poc.compno0 = (*tcp).comp_s;
                        current_pi.poc.compno1 = (*tcp).comp_e;
                    }
                    b'L' => {
                        current_pi.poc.layno0 = (*tcp).lay_s;
                        current_pi.poc.layno1 = (*tcp).lay_e;
                    }
                    b'P' => match (*tcp).prg {
                        Lrcp | Rlcp => {
                            current_pi.poc.precno0 = (*tcp).prc_s;
                            current_pi.poc.precno1 = (*tcp).prc_e;
                        }
                        _ => {
                            current_pi.poc.tx0 = (*tcp).tx_s;
                            current_pi.poc.ty0 = (*tcp).ty_s;
                            current_pi.poc.tx1 = (*tcp).tx_e;
                            current_pi.poc.ty1 = (*tcp).ty_e;
                        }
                    },
                    _ => {}
                }
                i += 1;
            }

            if tpnum == 0 {
                let mut i = tppos;
                while i >= 0 {
                    match prog[i as usize] {
                        b'C' => {
                            (*tcp).comp_t = (*tcp).comp_s;
                            current_pi.poc.compno0 = (*tcp).comp_t;
                            current_pi.poc.compno1 = (*tcp).comp_t + 1;
                            (*tcp).comp_t += 1;
                        }
                        b'R' => {
                            (*tcp).res_t = (*tcp).res_s;
                            current_pi.poc.resno0 = (*tcp).res_t;
                            current_pi.poc.resno1 = (*tcp).res_t + 1;
                            (*tcp).res_t += 1;
                        }
                        b'L' => {
                            (*tcp).lay_t = (*tcp).lay_s;
                            current_pi.poc.layno0 = (*tcp).lay_t;
                            current_pi.poc.layno1 = (*tcp).lay_t + 1;
                            (*tcp).lay_t += 1;
                        }
                        b'P' => match (*tcp).prg {
                            Lrcp | Rlcp => {
                                (*tcp).prc_t = (*tcp).prc_s;
                                current_pi.poc.precno0 = (*tcp).prc_t;
                                current_pi.poc.precno1 = (*tcp).prc_t + 1;
                                (*tcp).prc_t += 1;
                            }
                            _ => {
                                (*tcp).tx0_t = (*tcp).tx_s;
                                (*tcp).ty0_t = (*tcp).ty_s;
                                current_pi.poc.tx0 = (*tcp).tx0_t;
                                current_pi.poc.tx1 =
                                    (*tcp).tx0_t + (*tcp).dx - ((*tcp).tx0_t % (*tcp).dx);
                                current_pi.poc.ty0 = (*tcp).ty0_t;
                                current_pi.poc.ty1 =
                                    (*tcp).ty0_t + (*tcp).dy - ((*tcp).ty0_t % (*tcp).dy);
                                (*tcp).tx0_t = current_pi.poc.tx1;
                                (*tcp).ty0_t = current_pi.poc.ty1;
                            }
                        },
                        _ => {}
                    }
                    i -= 1;
                }
            } else {
                let mut i = tppos;
                while i >= 0 {
                    match prog[i as usize] {
                        b'C' => {
                            current_pi.poc.compno0 = (*tcp).comp_t - 1;
                            current_pi.poc.compno1 = (*tcp).comp_t;
                        }
                        b'R' => {
                            current_pi.poc.resno0 = (*tcp).res_t - 1;
                            current_pi.poc.resno1 = (*tcp).res_t;
                        }
                        b'L' => {
                            current_pi.poc.layno0 = (*tcp).lay_t - 1;
                            current_pi.poc.layno1 = (*tcp).lay_t;
                        }
                        b'P' => match (*tcp).prg {
                            Lrcp | Rlcp => {
                                current_pi.poc.precno0 = (*tcp).prc_t - 1;
                                current_pi.poc.precno1 = (*tcp).prc_t;
                            }
                            _ => {
                                current_pi.poc.tx0 =
                                    (*tcp).tx0_t - (*tcp).dx - ((*tcp).tx0_t % (*tcp).dx);
                                current_pi.poc.tx1 = (*tcp).tx0_t;
                                current_pi.poc.ty0 =
                                    (*tcp).ty0_t - (*tcp).dy - ((*tcp).ty0_t % (*tcp).dy);
                                current_pi.poc.ty1 = (*tcp).ty0_t;
                            }
                        },
                        _ => {}
                    }
                    if incr_top == 1 {
                        match prog[i as usize] {
                            b'R' => {
                                if (*tcp).res_t == (*tcp).res_e {
                                    if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog) {
                                        (*tcp).res_t = (*tcp).res_s;
                                        current_pi.poc.resno0 = (*tcp).res_t;
                                        current_pi.poc.resno1 = (*tcp).res_t + 1;
                                        (*tcp).res_t += 1;
                                        incr_top = 1;
                                    } else {
                                        incr_top = 0;
                                    }
                                } else {
                                    current_pi.poc.resno0 = (*tcp).res_t;
                                    current_pi.poc.resno1 = (*tcp).res_t + 1;
                                    (*tcp).res_t += 1;
                                    incr_top = 0;
                                }
                            }
                            b'C' => {
                                if (*tcp).comp_t == (*tcp).comp_e {
                                    if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog) {
                                        (*tcp).comp_t = (*tcp).comp_s;
                                        current_pi.poc.compno0 = (*tcp).comp_t;
                                        current_pi.poc.compno1 = (*tcp).comp_t + 1;
                                        (*tcp).comp_t += 1;
                                        incr_top = 1;
                                    } else {
                                        incr_top = 0;
                                    }
                                } else {
                                    current_pi.poc.compno0 = (*tcp).comp_t;
                                    current_pi.poc.compno1 = (*tcp).comp_t + 1;
                                    (*tcp).comp_t += 1;
                                    incr_top = 0;
                                }
                            }
                            b'L' => {
                                if (*tcp).lay_t == (*tcp).lay_e {
                                    if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog) {
                                        (*tcp).lay_t = (*tcp).lay_s;
                                        current_pi.poc.layno0 = (*tcp).lay_t;
                                        current_pi.poc.layno1 = (*tcp).lay_t + 1;
                                        (*tcp).lay_t += 1;
                                        incr_top = 1;
                                    } else {
                                        incr_top = 0;
                                    }
                                } else {
                                    current_pi.poc.layno0 = (*tcp).lay_t;
                                    current_pi.poc.layno1 = (*tcp).lay_t + 1;
                                    (*tcp).lay_t += 1;
                                    incr_top = 0;
                                }
                            }
                            b'P' => match (*tcp).prg {
                                Lrcp | Rlcp => {
                                    if (*tcp).prc_t == (*tcp).prc_e {
                                        if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog) {
                                            (*tcp).prc_t = (*tcp).prc_s;
                                            current_pi.poc.precno0 = (*tcp).prc_t;
                                            current_pi.poc.precno1 = (*tcp).prc_t + 1;
                                            (*tcp).prc_t += 1;
                                            incr_top = 1;
                                        } else {
                                            incr_top = 0;
                                        }
                                    } else {
                                        current_pi.poc.precno0 = (*tcp).prc_t;
                                        current_pi.poc.precno1 = (*tcp).prc_t + 1;
                                        (*tcp).prc_t += 1;
                                        incr_top = 0;
                                    }
                                }
                                _ => {
                                    if (*tcp).tx0_t >= (*tcp).tx_e {
                                        if (*tcp).ty0_t >= (*tcp).ty_e {
                                            if opj_pi_check_next_level(
                                                i - 1,
                                                cp,
                                                tileno,
                                                pino,
                                                prog,
                                            ) {
                                                (*tcp).ty0_t = (*tcp).ty_s;
                                                current_pi.poc.ty0 = (*tcp).ty0_t;
                                                current_pi.poc.ty1 = (*tcp).ty0_t + (*tcp).dy
                                                    - ((*tcp).ty0_t % (*tcp).dy);
                                                (*tcp).ty0_t = current_pi.poc.ty1;
                                                incr_top = 1;
                                                reset_x = 1;
                                            } else {
                                                incr_top = 0;
                                                reset_x = 0;
                                            }
                                        } else {
                                            current_pi.poc.ty0 = (*tcp).ty0_t;
                                            current_pi.poc.ty1 = (*tcp).ty0_t + (*tcp).dy
                                                - ((*tcp).ty0_t % (*tcp).dy);
                                            (*tcp).ty0_t = current_pi.poc.ty1;
                                            incr_top = 0;
                                            reset_x = 1;
                                        }
                                        if reset_x == 1 {
                                            (*tcp).tx0_t = (*tcp).tx_s;
                                            current_pi.poc.tx0 = (*tcp).tx0_t;
                                            current_pi.poc.tx1 = (*tcp).tx0_t + (*tcp).dx
                                                - ((*tcp).tx0_t % (*tcp).dx);
                                            (*tcp).tx0_t = current_pi.poc.tx1;
                                        }
                                    } else {
                                        current_pi.poc.tx0 = (*tcp).tx0_t;
                                        current_pi.poc.tx1 =
                                            (*tcp).tx0_t + (*tcp).dx - ((*tcp).tx0_t % (*tcp).dx);
                                        (*tcp).tx0_t = current_pi.poc.tx1;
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
        }
    }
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
    /// # Safety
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
