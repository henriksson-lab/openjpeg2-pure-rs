use super::*;
use core::mem::size_of;
use core::ptr;

// Translation scaffold for OpenJPEG core module `pi`.

const OPJ_PROG_UNKNOWN: OpjStubField = usize::MAX;
const OPJ_LRCP: OpjStubField = 0;
const OPJ_RLCP: OpjStubField = 1;
const OPJ_RPCL: OpjStubField = 2;
const OPJ_PCRL: OpjStubField = 3;
const OPJ_CPRL: OpjStubField = 4;
const OPJ_J2K_MAXRLVLS: u32 = 33;
const FINAL_PASS: OpjStubField = 1;
const OPJ_PROFILE_CINEMA_2K: u16 = 0x0003;
const OPJ_PROFILE_CINEMA_S4K: u16 = 0x0006;
const OPJ_PROFILE_IMF_2K: u16 = 0x0400;
const OPJ_PROFILE_IMF_8K_R: u16 = 0x0900;

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_pi_resolution {
    /// C type: `OPJ_UINT32`
    pub pdx: u32,
    /// C type: `OPJ_UINT32`
    pub pdy: u32,
    /// C type: `OPJ_UINT32`
    pub pw: u32,
    /// C type: `OPJ_UINT32`
    pub ph: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_pi_comp {
    /// C type: `OPJ_UINT32`
    pub dx: u32,
    /// C type: `OPJ_UINT32`
    pub dy: u32,
    /// C type: `OPJ_UINT32`
    pub numresolutions: u32,
    /// C type: `opj_pi_resolution_t *`
    pub resolutions: *mut opj_pi_resolution,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_pi_iterator {
    /// C type: `OPJ_BYTE`
    pub tp_on: u8,
    /// C type: `OPJ_INT16 *`
    pub include: *mut i16,
    /// C type: `OPJ_UINT32`
    pub include_size: u32,
    /// C type: `OPJ_UINT32`
    pub step_l: u32,
    /// C type: `OPJ_UINT32`
    pub step_r: u32,
    /// C type: `OPJ_UINT32`
    pub step_c: u32,
    /// C type: `OPJ_UINT32`
    pub step_p: u32,
    /// C type: `OPJ_UINT32`
    pub compno: u32,
    /// C type: `OPJ_UINT32`
    pub resno: u32,
    /// C type: `OPJ_UINT32`
    pub precno: u32,
    /// C type: `OPJ_UINT32`
    pub layno: u32,
    /// C type: `OPJ_BOOL`
    pub first: i32,
    /// C type: `opj_poc_t`
    pub poc: openjpeg::opj_poc,
    /// C type: `OPJ_UINT32`
    pub numcomps: u32,
    /// C type: `opj_pi_comp_t *`
    pub comps: *mut opj_pi_comp,
    /// C type: `OPJ_UINT32`
    pub tx0: u32,
    /// C type: `OPJ_UINT32`
    pub ty0: u32,
    /// C type: `OPJ_UINT32`
    pub tx1: u32,
    /// C type: `OPJ_UINT32`
    pub ty1: u32,
    /// C type: `OPJ_UINT32`
    pub x: u32,
    /// C type: `OPJ_UINT32`
    pub y: u32,
    /// C type: `OPJ_UINT32`
    pub dx: u32,
    /// C type: `OPJ_UINT32`
    pub dy: u32,
    /// C type: `opj_event_mgr_t *`
    pub manager: *mut event::opj_event_mgr,
}

/// Original C function: `opj_pi_next_lrcp` (openjpeg/src/lib/openjp2/pi.c:237).
pub unsafe fn opj_pi_next_lrcp(pi: *mut opj_pi_iterator) -> i32 {
    let mut index: u32;

    if (*pi).poc.compno0 >= (*pi).numcomps || (*pi).poc.compno1 >= (*pi).numcomps + 1 {
        event::opj_event_msg(
            (*pi).manager,
            event::EVT_ERROR,
            b"opj_pi_next_lrcp(): invalid compno0/compno1\n\0".as_ptr() as *const i8,
        );
        return 0;
    }

    if (*pi).first == 0 {
        (*pi).precno = (*pi).precno.wrapping_add(1);
    } else {
        (*pi).first = 0;
    }

    while (*pi).layno < (*pi).poc.layno1 {
        while (*pi).resno < (*pi).poc.resno1 {
            while (*pi).compno < (*pi).poc.compno1 {
                let comp = (*pi).comps.add((*pi).compno as usize);
                if (*pi).resno >= (*comp).numresolutions {
                    (*pi).compno = (*pi).compno.wrapping_add(1);
                    (*pi).precno = (*pi).poc.precno0;
                    continue;
                }
                let res = (*comp).resolutions.add((*pi).resno as usize);
                if (*pi).tp_on == 0 {
                    (*pi).poc.precno1 = (*res).pw.wrapping_mul((*res).ph);
                }
                while (*pi).precno < (*pi).poc.precno1 {
                    index = (*pi).layno * (*pi).step_l
                        + (*pi).resno * (*pi).step_r
                        + (*pi).compno * (*pi).step_c
                        + (*pi).precno * (*pi).step_p;
                    if index >= (*pi).include_size {
                        event::opj_event_msg(
                            (*pi).manager,
                            event::EVT_ERROR,
                            b"Invalid access to pi->include\0".as_ptr() as *const i8,
                        );
                        return 0;
                    }
                    if *(*pi).include.add(index as usize) == 0 {
                        *(*pi).include.add(index as usize) = 1;
                        return 1;
                    }
                    (*pi).precno = (*pi).precno.wrapping_add(1);
                }
                (*pi).compno = (*pi).compno.wrapping_add(1);
                (*pi).precno = (*pi).poc.precno0;
            }
            (*pi).resno = (*pi).resno.wrapping_add(1);
            (*pi).compno = (*pi).poc.compno0;
        }
        (*pi).layno = (*pi).layno.wrapping_add(1);
        (*pi).resno = (*pi).poc.resno0;
    }

    0
}

/// Original C function: `opj_pi_next_rlcp` (openjpeg/src/lib/openjp2/pi.c:297).
pub unsafe fn opj_pi_next_rlcp(pi: *mut opj_pi_iterator) -> i32 {
    let mut index: u32;

    if (*pi).poc.compno0 >= (*pi).numcomps || (*pi).poc.compno1 >= (*pi).numcomps + 1 {
        event::opj_event_msg(
            (*pi).manager,
            event::EVT_ERROR,
            b"opj_pi_next_rlcp(): invalid compno0/compno1\n\0".as_ptr() as *const i8,
        );
        return 0;
    }

    if (*pi).first == 0 {
        (*pi).precno = (*pi).precno.wrapping_add(1);
    } else {
        (*pi).first = 0;
    }

    while (*pi).resno < (*pi).poc.resno1 {
        while (*pi).layno < (*pi).poc.layno1 {
            while (*pi).compno < (*pi).poc.compno1 {
                let comp = (*pi).comps.add((*pi).compno as usize);
                if (*pi).resno >= (*comp).numresolutions {
                    (*pi).compno = (*pi).compno.wrapping_add(1);
                    (*pi).precno = (*pi).poc.precno0;
                    continue;
                }
                let res = (*comp).resolutions.add((*pi).resno as usize);
                if (*pi).tp_on == 0 {
                    (*pi).poc.precno1 = (*res).pw.wrapping_mul((*res).ph);
                }
                while (*pi).precno < (*pi).poc.precno1 {
                    index = (*pi).layno * (*pi).step_l
                        + (*pi).resno * (*pi).step_r
                        + (*pi).compno * (*pi).step_c
                        + (*pi).precno * (*pi).step_p;
                    if index >= (*pi).include_size {
                        event::opj_event_msg(
                            (*pi).manager,
                            event::EVT_ERROR,
                            b"Invalid access to pi->include\0".as_ptr() as *const i8,
                        );
                        return 0;
                    }
                    if *(*pi).include.add(index as usize) == 0 {
                        *(*pi).include.add(index as usize) = 1;
                        return 1;
                    }
                    (*pi).precno = (*pi).precno.wrapping_add(1);
                }
                (*pi).compno = (*pi).compno.wrapping_add(1);
                (*pi).precno = (*pi).poc.precno0;
            }
            (*pi).layno = (*pi).layno.wrapping_add(1);
            (*pi).compno = (*pi).poc.compno0;
        }
        (*pi).resno = (*pi).resno.wrapping_add(1);
        (*pi).layno = (*pi).poc.layno0;
    }

    0
}

/// Original C function: `opj_pi_next_rpcl` (openjpeg/src/lib/openjp2/pi.c:350).
pub unsafe fn opj_pi_next_rpcl(pi: *mut opj_pi_iterator) -> i32 {
    let mut index: u32;

    if (*pi).poc.compno0 >= (*pi).numcomps || (*pi).poc.compno1 >= (*pi).numcomps + 1 {
        event::opj_event_msg(
            (*pi).manager,
            event::EVT_ERROR,
            b"opj_pi_next_rpcl(): invalid compno0/compno1\n\0".as_ptr() as *const i8,
        );
        return 0;
    }

    if (*pi).first != 0 {
        (*pi).first = 0;
        (*pi).dx = 0;
        (*pi).dy = 0;
        let mut compno = 0;
        while compno < (*pi).numcomps {
            let comp = (*pi).comps.add(compno as usize);
            let mut resno = 0;
            while resno < (*comp).numresolutions {
                let res = (*comp).resolutions.add(resno as usize);
                let shift = (*res).pdx + (*comp).numresolutions - 1 - resno;
                if shift < 32 && (*comp).dx <= u32::MAX / (1u32 << shift) {
                    let dx = (*comp).dx * (1u32 << shift);
                    (*pi).dx = if (*pi).dx == 0 {
                        dx
                    } else {
                        opj_intmath::opj_uint_min((*pi).dx, dx)
                    };
                }
                let shift = (*res).pdy + (*comp).numresolutions - 1 - resno;
                if shift < 32 && (*comp).dy <= u32::MAX / (1u32 << shift) {
                    let dy = (*comp).dy * (1u32 << shift);
                    (*pi).dy = if (*pi).dy == 0 {
                        dy
                    } else {
                        opj_intmath::opj_uint_min((*pi).dy, dy)
                    };
                }
                resno += 1;
            }
            compno += 1;
        }
        if (*pi).dx == 0 || (*pi).dy == 0 {
            return 0;
        }
    } else {
        (*pi).layno = (*pi).layno.wrapping_add(1);
    }

    if (*pi).tp_on == 0 {
        (*pi).poc.ty0 = (*pi).ty0 as OpjStubField;
        (*pi).poc.tx0 = (*pi).tx0 as OpjStubField;
        (*pi).poc.ty1 = (*pi).ty1 as OpjStubField;
        (*pi).poc.tx1 = (*pi).tx1 as OpjStubField;
    }

    while (*pi).resno < (*pi).poc.resno1 {
        while (*pi).y < (*pi).poc.ty1 as u32 {
            while (*pi).x < (*pi).poc.tx1 as u32 {
                while (*pi).compno < (*pi).poc.compno1 {
                    let comp = (*pi).comps.add((*pi).compno as usize);
                    if (*pi).resno >= (*comp).numresolutions {
                        (*pi).compno = (*pi).compno.wrapping_add(1);
                        continue;
                    }
                    let res = (*comp).resolutions.add((*pi).resno as usize);
                    let levelno = (*comp).numresolutions - 1 - (*pi).resno;

                    if ((((*comp).dx as u64) << levelno) >> levelno) as u32 != (*comp).dx
                        || ((((*comp).dy as u64) << levelno) >> levelno) as u32 != (*comp).dy
                    {
                        (*pi).compno = (*pi).compno.wrapping_add(1);
                        continue;
                    }

                    let trx0 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).tx0 as u64,
                        ((*comp).dx as u64) << levelno,
                    );
                    let try0 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).ty0 as u64,
                        ((*comp).dy as u64) << levelno,
                    );
                    let trx1 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).tx1 as u64,
                        ((*comp).dx as u64) << levelno,
                    );
                    let try1 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).ty1 as u64,
                        ((*comp).dy as u64) << levelno,
                    );
                    let rpx = (*res).pdx + levelno;
                    let rpy = (*res).pdy + levelno;

                    if ((((*comp).dx as u64) << rpx) >> rpx) as u32 != (*comp).dx
                        || ((((*comp).dy as u64) << rpy) >> rpy) as u32 != (*comp).dy
                    {
                        (*pi).compno = (*pi).compno.wrapping_add(1);
                        continue;
                    }
                    if !(((*pi).y as u64 % (((*comp).dy as u64) << rpy) == 0)
                        || ((*pi).y == (*pi).ty0
                            && (((try0 as u64) << levelno) % (1u64 << rpy)) != 0))
                    {
                        (*pi).compno = (*pi).compno.wrapping_add(1);
                        continue;
                    }
                    if !(((*pi).x as u64 % (((*comp).dx as u64) << rpx) == 0)
                        || ((*pi).x == (*pi).tx0
                            && (((trx0 as u64) << levelno) % (1u64 << rpx)) != 0))
                    {
                        (*pi).compno = (*pi).compno.wrapping_add(1);
                        continue;
                    }
                    if (*res).pw == 0 || (*res).ph == 0 || trx0 == trx1 || try0 == try1 {
                        (*pi).compno = (*pi).compno.wrapping_add(1);
                        continue;
                    }

                    let prci = opj_intmath::opj_uint_floordivpow2(
                        opj_intmath::opj_uint64_ceildiv_res_uint32(
                            (*pi).x as u64,
                            ((*comp).dx as u64) << levelno,
                        ),
                        (*res).pdx,
                    ) - opj_intmath::opj_uint_floordivpow2(trx0, (*res).pdx);
                    let prcj = opj_intmath::opj_uint_floordivpow2(
                        opj_intmath::opj_uint64_ceildiv_res_uint32(
                            (*pi).y as u64,
                            ((*comp).dy as u64) << levelno,
                        ),
                        (*res).pdy,
                    ) - opj_intmath::opj_uint_floordivpow2(try0, (*res).pdy);
                    (*pi).precno = prci + prcj * (*res).pw;
                    while (*pi).layno < (*pi).poc.layno1 {
                        index = (*pi).layno * (*pi).step_l
                            + (*pi).resno * (*pi).step_r
                            + (*pi).compno * (*pi).step_c
                            + (*pi).precno * (*pi).step_p;
                        if index >= (*pi).include_size {
                            event::opj_event_msg(
                                (*pi).manager,
                                event::EVT_ERROR,
                                b"Invalid access to pi->include\0".as_ptr() as *const i8,
                            );
                            return 0;
                        }
                        if *(*pi).include.add(index as usize) == 0 {
                            *(*pi).include.add(index as usize) = 1;
                            return 1;
                        }
                        (*pi).layno = (*pi).layno.wrapping_add(1);
                    }
                    (*pi).layno = (*pi).poc.layno0;
                    (*pi).compno = (*pi).compno.wrapping_add(1);
                }
                (*pi).compno = (*pi).poc.compno0;
                (*pi).x = (*pi).x.wrapping_add((*pi).dx - ((*pi).x % (*pi).dx));
            }
            (*pi).x = (*pi).poc.tx0 as u32;
            (*pi).y = (*pi).y.wrapping_add((*pi).dy - ((*pi).y % (*pi).dy));
        }
        (*pi).y = (*pi).poc.ty0 as u32;
        (*pi).resno = (*pi).resno.wrapping_add(1);
    }

    0
}

/// Original C function: `opj_pi_next_pcrl` (openjpeg/src/lib/openjp2/pi.c:485).
pub unsafe fn opj_pi_next_pcrl(pi: *mut opj_pi_iterator) -> i32 {
    let mut index: u32;
    let mut skip_current = 0;

    if (*pi).poc.compno0 >= (*pi).numcomps || (*pi).poc.compno1 >= (*pi).numcomps + 1 {
        event::opj_event_msg(
            (*pi).manager,
            event::EVT_ERROR,
            b"opj_pi_next_pcrl(): invalid compno0/compno1\n\0".as_ptr() as *const i8,
        );
        return 0;
    }

    if (*pi).first == 0 {
        skip_current = 1;
    } else {
        (*pi).first = 0;
        (*pi).dx = 0;
        (*pi).dy = 0;
        let mut compno = 0u32;
        while compno < (*pi).numcomps {
            let comp = (*pi).comps.add(compno as usize);
            let mut resno = 0u32;
            while resno < (*comp).numresolutions {
                let res = (*comp).resolutions.add(resno as usize);
                let shift_x = (*res).pdx + (*comp).numresolutions - 1 - resno;
                if shift_x < 32 && (*comp).dx <= u32::MAX / (1u32 << shift_x) {
                    let dx = (*comp).dx * (1u32 << shift_x);
                    (*pi).dx = if (*pi).dx == 0 {
                        dx
                    } else {
                        opj_intmath::opj_uint_min((*pi).dx, dx)
                    };
                }
                let shift_y = (*res).pdy + (*comp).numresolutions - 1 - resno;
                if shift_y < 32 && (*comp).dy <= u32::MAX / (1u32 << shift_y) {
                    let dy = (*comp).dy * (1u32 << shift_y);
                    (*pi).dy = if (*pi).dy == 0 {
                        dy
                    } else {
                        opj_intmath::opj_uint_min((*pi).dy, dy)
                    };
                }
                resno += 1;
            }
            compno += 1;
        }
        if (*pi).dx == 0 || (*pi).dy == 0 {
            return 0;
        }
        if (*pi).tp_on == 0 {
            (*pi).poc.ty0 = (*pi).ty0 as OpjStubField;
            (*pi).poc.tx0 = (*pi).tx0 as OpjStubField;
            (*pi).poc.ty1 = (*pi).ty1 as OpjStubField;
            (*pi).poc.tx1 = (*pi).tx1 as OpjStubField;
        }
        (*pi).y = (*pi).poc.ty0 as u32;
        (*pi).x = (*pi).poc.tx0 as u32;
        (*pi).compno = (*pi).poc.compno0;
        (*pi).resno = (*pi).poc.resno0;
        (*pi).layno = (*pi).poc.layno0;
    }

    while (*pi).y < (*pi).poc.ty1 as u32 {
        while (*pi).x < (*pi).poc.tx1 as u32 {
            while (*pi).compno < (*pi).poc.compno1 {
                let comp = (*pi).comps.add((*pi).compno as usize);
                while (*pi).resno
                    < opj_intmath::opj_uint_min((*pi).poc.resno1, (*comp).numresolutions)
                {
                    let res = (*comp).resolutions.add((*pi).resno as usize);
                    let levelno = (*comp).numresolutions - 1 - (*pi).resno;

                    if ((((*comp).dx as u64) << levelno) >> levelno) as u32 != (*comp).dx
                        || ((((*comp).dy as u64) << levelno) >> levelno) as u32 != (*comp).dy
                    {
                        (*pi).resno = (*pi).resno.wrapping_add(1);
                        continue;
                    }

                    let trx0 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).tx0 as u64,
                        ((*comp).dx as u64) << levelno,
                    );
                    let try0 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).ty0 as u64,
                        ((*comp).dy as u64) << levelno,
                    );
                    let trx1 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).tx1 as u64,
                        ((*comp).dx as u64) << levelno,
                    );
                    let try1 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).ty1 as u64,
                        ((*comp).dy as u64) << levelno,
                    );
                    let rpx = (*res).pdx + levelno;
                    let rpy = (*res).pdy + levelno;

                    if ((((*comp).dx as u64) << rpx) >> rpx) as u32 != (*comp).dx
                        || ((((*comp).dy as u64) << rpy) >> rpy) as u32 != (*comp).dy
                    {
                        (*pi).resno = (*pi).resno.wrapping_add(1);
                        continue;
                    }

                    if !(((*pi).y as u64 % (((*comp).dy as u64) << rpy) == 0)
                        || ((*pi).y == (*pi).ty0
                            && (((try0 as u64) << levelno) % (1u64 << rpy)) != 0))
                    {
                        (*pi).resno = (*pi).resno.wrapping_add(1);
                        continue;
                    }
                    if !(((*pi).x as u64 % (((*comp).dx as u64) << rpx) == 0)
                        || ((*pi).x == (*pi).tx0
                            && (((trx0 as u64) << levelno) % (1u64 << rpx)) != 0))
                    {
                        (*pi).resno = (*pi).resno.wrapping_add(1);
                        continue;
                    }
                    if (*res).pw == 0 || (*res).ph == 0 || trx0 == trx1 || try0 == try1 {
                        (*pi).resno = (*pi).resno.wrapping_add(1);
                        continue;
                    }

                    let prci = opj_intmath::opj_uint_floordivpow2(
                        opj_intmath::opj_uint64_ceildiv_res_uint32(
                            (*pi).x as u64,
                            ((*comp).dx as u64) << levelno,
                        ),
                        (*res).pdx,
                    ) - opj_intmath::opj_uint_floordivpow2(trx0, (*res).pdx);
                    let prcj = opj_intmath::opj_uint_floordivpow2(
                        opj_intmath::opj_uint64_ceildiv_res_uint32(
                            (*pi).y as u64,
                            ((*comp).dy as u64) << levelno,
                        ),
                        (*res).pdy,
                    ) - opj_intmath::opj_uint_floordivpow2(try0, (*res).pdy);
                    (*pi).precno = prci + prcj * (*res).pw;

                    while (*pi).layno < (*pi).poc.layno1 {
                        if skip_current != 0 {
                            skip_current = 0;
                            (*pi).layno = (*pi).layno.wrapping_add(1);
                            continue;
                        }
                        index = (*pi).layno * (*pi).step_l
                            + (*pi).resno * (*pi).step_r
                            + (*pi).compno * (*pi).step_c
                            + (*pi).precno * (*pi).step_p;
                        if index >= (*pi).include_size {
                            event::opj_event_msg(
                                (*pi).manager,
                                event::EVT_ERROR,
                                b"Invalid access to pi->include\0".as_ptr() as *const i8,
                            );
                            return 0;
                        }
                        if *(*pi).include.add(index as usize) == 0 {
                            *(*pi).include.add(index as usize) = 1;
                            return 1;
                        }
                        (*pi).layno = (*pi).layno.wrapping_add(1);
                    }
                    (*pi).layno = (*pi).poc.layno0;
                    (*pi).resno = (*pi).resno.wrapping_add(1);
                }
                (*pi).resno = (*pi).poc.resno0;
                (*pi).compno = (*pi).compno.wrapping_add(1);
            }
            (*pi).compno = (*pi).poc.compno0;
            (*pi).x = (*pi).x.wrapping_add((*pi).dx - ((*pi).x % (*pi).dx));
        }
        (*pi).x = (*pi).poc.tx0 as u32;
        (*pi).y = (*pi).y.wrapping_add((*pi).dy - ((*pi).y % (*pi).dy));
    }

    0
}

/// Original C function: `opj_pi_next_cprl` (openjpeg/src/lib/openjp2/pi.c:619).
pub unsafe fn opj_pi_next_cprl(pi: *mut opj_pi_iterator) -> i32 {
    let mut index: u32;

    if (*pi).poc.compno0 >= (*pi).numcomps || (*pi).poc.compno1 >= (*pi).numcomps + 1 {
        event::opj_event_msg(
            (*pi).manager,
            event::EVT_ERROR,
            b"opj_pi_next_cprl(): invalid compno0/compno1\n\0".as_ptr() as *const i8,
        );
        return 0;
    }

    if (*pi).first == 0 {
        (*pi).layno = (*pi).layno.wrapping_add(1);
    } else {
        (*pi).first = 0;
    }

    while (*pi).compno < (*pi).poc.compno1 {
        let comp = (*pi).comps.add((*pi).compno as usize);
        if (*pi).dx == 0 || (*pi).dy == 0 {
            (*pi).dx = 0;
            (*pi).dy = 0;
            let mut resno = 0;
            while resno < (*comp).numresolutions {
                let res = (*comp).resolutions.add(resno as usize);
                let shift = (*res).pdx + (*comp).numresolutions - 1 - resno;
                if shift < 32 && (*comp).dx <= u32::MAX / (1u32 << shift) {
                    let dx = (*comp).dx * (1u32 << shift);
                    (*pi).dx = if (*pi).dx == 0 {
                        dx
                    } else {
                        opj_intmath::opj_uint_min((*pi).dx, dx)
                    };
                }
                let shift = (*res).pdy + (*comp).numresolutions - 1 - resno;
                if shift < 32 && (*comp).dy <= u32::MAX / (1u32 << shift) {
                    let dy = (*comp).dy * (1u32 << shift);
                    (*pi).dy = if (*pi).dy == 0 {
                        dy
                    } else {
                        opj_intmath::opj_uint_min((*pi).dy, dy)
                    };
                }
                resno += 1;
            }
            if (*pi).dx == 0 || (*pi).dy == 0 {
                return 0;
            }
        }
        if (*pi).tp_on == 0 {
            (*pi).poc.ty0 = (*pi).ty0 as OpjStubField;
            (*pi).poc.tx0 = (*pi).tx0 as OpjStubField;
            (*pi).poc.ty1 = (*pi).ty1 as OpjStubField;
            (*pi).poc.tx1 = (*pi).tx1 as OpjStubField;
        }
        while (*pi).y < (*pi).poc.ty1 as u32 {
            while (*pi).x < (*pi).poc.tx1 as u32 {
                while (*pi).resno
                    < opj_intmath::opj_uint_min((*pi).poc.resno1, (*comp).numresolutions)
                {
                    let res = (*comp).resolutions.add((*pi).resno as usize);
                    let levelno = (*comp).numresolutions - 1 - (*pi).resno;
                    if ((((*comp).dx as u64) << levelno) >> levelno) as u32 != (*comp).dx
                        || ((((*comp).dy as u64) << levelno) >> levelno) as u32 != (*comp).dy
                    {
                        (*pi).resno = (*pi).resno.wrapping_add(1);
                        continue;
                    }
                    let trx0 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).tx0 as u64,
                        ((*comp).dx as u64) << levelno,
                    );
                    let try0 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).ty0 as u64,
                        ((*comp).dy as u64) << levelno,
                    );
                    let trx1 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).tx1 as u64,
                        ((*comp).dx as u64) << levelno,
                    );
                    let try1 = opj_intmath::opj_uint64_ceildiv_res_uint32(
                        (*pi).ty1 as u64,
                        ((*comp).dy as u64) << levelno,
                    );
                    let rpx = (*res).pdx + levelno;
                    let rpy = (*res).pdy + levelno;
                    if ((((*comp).dx as u64) << rpx) >> rpx) as u32 != (*comp).dx
                        || ((((*comp).dy as u64) << rpy) >> rpy) as u32 != (*comp).dy
                    {
                        (*pi).resno = (*pi).resno.wrapping_add(1);
                        continue;
                    }
                    if !(((*pi).y as u64 % (((*comp).dy as u64) << rpy) == 0)
                        || ((*pi).y == (*pi).ty0
                            && (((try0 as u64) << levelno) % (1u64 << rpy)) != 0))
                        || !(((*pi).x as u64 % (((*comp).dx as u64) << rpx) == 0)
                            || ((*pi).x == (*pi).tx0
                                && (((trx0 as u64) << levelno) % (1u64 << rpx)) != 0))
                        || (*res).pw == 0
                        || (*res).ph == 0
                        || trx0 == trx1
                        || try0 == try1
                    {
                        (*pi).resno = (*pi).resno.wrapping_add(1);
                        continue;
                    }
                    let prci = opj_intmath::opj_uint_floordivpow2(
                        opj_intmath::opj_uint64_ceildiv_res_uint32(
                            (*pi).x as u64,
                            ((*comp).dx as u64) << levelno,
                        ),
                        (*res).pdx,
                    ) - opj_intmath::opj_uint_floordivpow2(trx0, (*res).pdx);
                    let prcj = opj_intmath::opj_uint_floordivpow2(
                        opj_intmath::opj_uint64_ceildiv_res_uint32(
                            (*pi).y as u64,
                            ((*comp).dy as u64) << levelno,
                        ),
                        (*res).pdy,
                    ) - opj_intmath::opj_uint_floordivpow2(try0, (*res).pdy);
                    (*pi).precno = prci + prcj * (*res).pw;
                    while (*pi).layno < (*pi).poc.layno1 {
                        index = (*pi).layno * (*pi).step_l
                            + (*pi).resno * (*pi).step_r
                            + (*pi).compno * (*pi).step_c
                            + (*pi).precno * (*pi).step_p;
                        if index >= (*pi).include_size {
                            event::opj_event_msg(
                                (*pi).manager,
                                event::EVT_ERROR,
                                b"Invalid access to pi->include\0".as_ptr() as *const i8,
                            );
                            return 0;
                        }
                        if *(*pi).include.add(index as usize) == 0 {
                            *(*pi).include.add(index as usize) = 1;
                            return 1;
                        }
                        (*pi).layno = (*pi).layno.wrapping_add(1);
                    }
                    (*pi).layno = (*pi).poc.layno0;
                    (*pi).resno = (*pi).resno.wrapping_add(1);
                }
                (*pi).resno = (*pi).poc.resno0;
                (*pi).x = (*pi).x.wrapping_add((*pi).dx - ((*pi).x % (*pi).dx));
            }
            (*pi).x = (*pi).poc.tx0 as u32;
            (*pi).y = (*pi).y.wrapping_add((*pi).dy - ((*pi).y % (*pi).dy));
        }
        (*pi).y = (*pi).poc.ty0 as u32;
        (*pi).compno = (*pi).compno.wrapping_add(1);
        (*pi).dx = 0;
        (*pi).dy = 0;
    }

    0
}

/// Original C function: `opj_get_encoding_parameters` (openjpeg/src/lib/openjp2/pi.c:751).
pub unsafe fn opj_get_encoding_parameters(
    p_image: *const openjpeg::opj_image,
    p_cp: *const j2k::opj_cp,
    p_tileno: u32,
    p_tx0: *mut u32,
    p_tx1: *mut u32,
    p_ty0: *mut u32,
    p_ty1: *mut u32,
    p_dx_min: *mut u32,
    p_dy_min: *mut u32,
    p_max_prec: *mut u32,
    p_max_res: *mut u32,
) {
    opj_get_all_encoding_parameters(
        p_image,
        p_cp,
        p_tileno,
        p_tx0,
        p_tx1,
        p_ty0,
        p_ty1,
        p_dx_min,
        p_dy_min,
        p_max_prec,
        p_max_res,
        ptr::null_mut(),
    );
}

/// Original C function: `opj_get_all_encoding_parameters` (openjpeg/src/lib/openjp2/pi.c:878).
pub unsafe fn opj_get_all_encoding_parameters(
    p_image: *const openjpeg::opj_image,
    p_cp: *const j2k::opj_cp,
    tileno: u32,
    p_tx0: *mut u32,
    p_tx1: *mut u32,
    p_ty0: *mut u32,
    p_ty1: *mut u32,
    p_dx_min: *mut u32,
    p_dy_min: *mut u32,
    p_max_prec: *mut u32,
    p_max_res: *mut u32,
    p_resolutions: *mut *mut u32,
) {
    let tcp = ((*p_cp).tcps as *const j2k::opj_tcp).add(tileno as usize);
    let mut l_tccp = (*tcp).tccps as *const j2k::opj_tccp;
    let mut l_img_comp = (*p_image).comps as *const openjpeg::opj_image_comp;
    let p = tileno % (*p_cp).tw;
    let q = tileno / (*p_cp).tw;
    let l_tx0 = (*p_cp).tx0 + p * (*p_cp).tdx;
    *p_tx0 = opj_intmath::opj_uint_max(l_tx0, (*p_image).x0);
    *p_tx1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_tx0, (*p_cp).tdx),
        (*p_image).x1,
    );
    let l_ty0 = (*p_cp).ty0 + q * (*p_cp).tdy;
    *p_ty0 = opj_intmath::opj_uint_max(l_ty0, (*p_image).y0);
    *p_ty1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_ty0, (*p_cp).tdy),
        (*p_image).y1,
    );
    *p_max_prec = 0;
    *p_max_res = 0;
    *p_dx_min = 0x7fffffff;
    *p_dy_min = 0x7fffffff;

    let mut compno = 0;
    while compno < (*p_image).numcomps {
        let mut l_resolution_ptr = if !p_resolutions.is_null() {
            *p_resolutions.add(compno as usize)
        } else {
            ptr::null_mut()
        };
        let l_tcx0 = opj_intmath::opj_uint_ceildiv(*p_tx0, (*l_img_comp).dx);
        let l_tcy0 = opj_intmath::opj_uint_ceildiv(*p_ty0, (*l_img_comp).dy);
        let l_tcx1 = opj_intmath::opj_uint_ceildiv(*p_tx1, (*l_img_comp).dx);
        let l_tcy1 = opj_intmath::opj_uint_ceildiv(*p_ty1, (*l_img_comp).dy);
        if (*l_tccp).numresolutions > *p_max_res {
            *p_max_res = (*l_tccp).numresolutions;
        }
        let mut l_level_no = (*l_tccp).numresolutions;
        let mut resno = 0;
        while resno < (*l_tccp).numresolutions {
            l_level_no -= 1;
            let l_pdx = *((*l_tccp).prcw as *const u32).add(resno as usize);
            let l_pdy = *((*l_tccp).prch as *const u32).add(resno as usize);
            if !l_resolution_ptr.is_null() {
                *l_resolution_ptr = l_pdx;
                l_resolution_ptr = l_resolution_ptr.add(1);
                *l_resolution_ptr = l_pdy;
                l_resolution_ptr = l_resolution_ptr.add(1);
            }
            if l_pdx + l_level_no < 32
                && (*l_img_comp).dx <= u32::MAX / (1u32 << (l_pdx + l_level_no))
            {
                *p_dx_min = opj_intmath::opj_uint_min(
                    *p_dx_min,
                    (*l_img_comp).dx * (1u32 << (l_pdx + l_level_no)),
                );
            }
            if l_pdy + l_level_no < 32
                && (*l_img_comp).dy <= u32::MAX / (1u32 << (l_pdy + l_level_no))
            {
                *p_dy_min = opj_intmath::opj_uint_min(
                    *p_dy_min,
                    (*l_img_comp).dy * (1u32 << (l_pdy + l_level_no)),
                );
            }
            let l_rx0 = opj_intmath::opj_uint_ceildivpow2(l_tcx0, l_level_no);
            let l_ry0 = opj_intmath::opj_uint_ceildivpow2(l_tcy0, l_level_no);
            let l_rx1 = opj_intmath::opj_uint_ceildivpow2(l_tcx1, l_level_no);
            let l_ry1 = opj_intmath::opj_uint_ceildivpow2(l_tcy1, l_level_no);
            let l_px0 = opj_intmath::opj_uint_floordivpow2(l_rx0, l_pdx) << l_pdx;
            let l_py0 = opj_intmath::opj_uint_floordivpow2(l_ry0, l_pdy) << l_pdy;
            let l_px1 = opj_intmath::opj_uint_ceildivpow2(l_rx1, l_pdx) << l_pdx;
            let py1 = opj_intmath::opj_uint_ceildivpow2(l_ry1, l_pdy) << l_pdy;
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
            if !l_resolution_ptr.is_null() {
                *l_resolution_ptr = l_pw;
                l_resolution_ptr = l_resolution_ptr.add(1);
                *l_resolution_ptr = l_ph;
                l_resolution_ptr = l_resolution_ptr.add(1);
            }
            let l_product = l_pw * l_ph;
            if l_product > *p_max_prec {
                *p_max_prec = l_product;
            }
            resno += 1;
        }
        l_tccp = l_tccp.add(1);
        l_img_comp = l_img_comp.add(1);
        compno += 1;
    }
}

/// Original C function: `opj_pi_create` (openjpeg/src/lib/openjp2/pi.c:1014).
pub unsafe fn opj_pi_create(
    image: *const openjpeg::opj_image,
    cp: *const j2k::opj_cp,
    tileno: u32,
    manager: *mut event::opj_event_mgr,
) -> *mut opj_pi_iterator {
    let tcp = ((*cp).tcps as *mut j2k::opj_tcp).add(tileno as usize);
    let l_poc_bound = (*tcp).numpocs + 1;
    let l_pi = opj_malloc::opj_calloc(l_poc_bound as usize, size_of::<opj_pi_iterator>())
        as *mut opj_pi_iterator;
    if l_pi.is_null() {
        return ptr::null_mut();
    }
    let mut pino = 0;
    while pino < l_poc_bound {
        let l_current_pi = l_pi.add(pino as usize);
        (*l_current_pi).manager = manager;
        (*l_current_pi).comps =
            opj_malloc::opj_calloc((*image).numcomps as usize, size_of::<opj_pi_comp>())
                as *mut opj_pi_comp;
        if (*l_current_pi).comps.is_null() {
            opj_pi_destroy(l_pi as OpjStubField, l_poc_bound);
            return ptr::null_mut();
        }
        (*l_current_pi).numcomps = (*image).numcomps;
        let mut compno = 0;
        while compno < (*image).numcomps {
            let comp = (*l_current_pi).comps.add(compno as usize);
            let tccp = ((*tcp).tccps as *const j2k::opj_tccp).add(compno as usize);
            (*comp).resolutions = opj_malloc::opj_calloc(
                (*tccp).numresolutions as usize,
                size_of::<opj_pi_resolution>(),
            ) as *mut opj_pi_resolution;
            if (*comp).resolutions.is_null() {
                opj_pi_destroy(l_pi as OpjStubField, l_poc_bound);
                return ptr::null_mut();
            }
            (*comp).numresolutions = (*tccp).numresolutions;
            compno += 1;
        }
        pino += 1;
    }
    l_pi
}

/// Original C function: `opj_pi_update_encode_poc_and_final` (openjpeg/src/lib/openjp2/pi.c:1081).
pub unsafe fn opj_pi_update_encode_poc_and_final(
    p_cp: *mut j2k::opj_cp,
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
    let l_tcp = ((*p_cp).tcps as *mut j2k::opj_tcp).add(p_tileno as usize);
    let l_poc_bound = (*l_tcp).numpocs + 1;
    let mut l_current_poc = (*l_tcp).pocs.as_mut_ptr();
    (*l_current_poc).comp_s = (*l_current_poc).compno0;
    (*l_current_poc).comp_e = (*l_current_poc).compno1;
    (*l_current_poc).res_s = (*l_current_poc).resno0;
    (*l_current_poc).res_e = (*l_current_poc).resno1;
    (*l_current_poc).lay_e = (*l_current_poc).layno1;
    (*l_current_poc).lay_s = 0;
    (*l_current_poc).prg = (*l_current_poc).prg1;
    (*l_current_poc).prc_s = 0;
    (*l_current_poc).prc_e = p_max_prec;
    (*l_current_poc).tx_s = p_tx0;
    (*l_current_poc).tx_e = p_tx1;
    (*l_current_poc).ty_s = p_ty0;
    (*l_current_poc).ty_e = p_ty1;
    (*l_current_poc).dx = p_dx_min;
    (*l_current_poc).dy = p_dy_min;
    l_current_poc = l_current_poc.add(1);
    let mut pino = 1;
    while pino < l_poc_bound {
        (*l_current_poc).comp_s = (*l_current_poc).compno0;
        (*l_current_poc).comp_e = (*l_current_poc).compno1;
        (*l_current_poc).res_s = (*l_current_poc).resno0;
        (*l_current_poc).res_e = (*l_current_poc).resno1;
        (*l_current_poc).lay_e = (*l_current_poc).layno1;
        (*l_current_poc).prg = (*l_current_poc).prg1;
        (*l_current_poc).prc_s = 0;
        (*l_current_poc).lay_s = if (*l_current_poc).lay_e > (*l_current_poc.sub(1)).lay_e {
            (*l_current_poc).lay_e
        } else {
            0
        };
        (*l_current_poc).prc_e = p_max_prec;
        (*l_current_poc).tx_s = p_tx0;
        (*l_current_poc).tx_e = p_tx1;
        (*l_current_poc).ty_s = p_ty0;
        (*l_current_poc).ty_e = p_ty1;
        (*l_current_poc).dx = p_dx_min;
        (*l_current_poc).dy = p_dy_min;
        l_current_poc = l_current_poc.add(1);
        pino += 1;
    }
}

/// Original C function: `opj_pi_update_encode_not_poc` (openjpeg/src/lib/openjp2/pi.c:1160).
pub unsafe fn opj_pi_update_encode_not_poc(
    p_cp: *mut j2k::opj_cp,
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
    let l_tcp = ((*p_cp).tcps as *mut j2k::opj_tcp).add(p_tileno as usize);
    let l_poc_bound = (*l_tcp).numpocs + 1;
    let mut l_current_poc = (*l_tcp).pocs.as_mut_ptr();
    let mut pino = 0;
    while pino < l_poc_bound {
        (*l_current_poc).comp_s = 0;
        (*l_current_poc).comp_e = p_num_comps;
        (*l_current_poc).res_s = 0;
        (*l_current_poc).res_e = p_max_res;
        (*l_current_poc).lay_s = 0;
        (*l_current_poc).lay_e = (*l_tcp).numlayers;
        (*l_current_poc).prg = (*l_tcp).prg;
        (*l_current_poc).prc_s = 0;
        (*l_current_poc).prc_e = p_max_prec;
        (*l_current_poc).tx_s = p_tx0;
        (*l_current_poc).tx_e = p_tx1;
        (*l_current_poc).ty_s = p_ty0;
        (*l_current_poc).ty_e = p_ty1;
        (*l_current_poc).dx = p_dx_min;
        (*l_current_poc).dy = p_dy_min;
        l_current_poc = l_current_poc.add(1);
        pino += 1;
    }
}

/// Original C function: `opj_pi_update_decode_poc` (openjpeg/src/lib/openjp2/pi.c:1215).
pub unsafe fn opj_pi_update_decode_poc(
    p_pi: *mut opj_pi_iterator,
    p_tcp: *mut j2k::opj_tcp,
    p_max_precision: u32,
    _p_max_res: u32,
) {
    let l_bound = (*p_tcp).numpocs + 1;
    let mut l_current_pi = p_pi;
    let mut l_current_poc = (*p_tcp).pocs.as_mut_ptr();
    let mut pino = 0;
    while pino < l_bound {
        (*l_current_pi).poc.prg = (*l_current_poc).prg;
        (*l_current_pi).first = 1;
        (*l_current_pi).poc.resno0 = (*l_current_poc).resno0;
        (*l_current_pi).poc.compno0 = (*l_current_poc).compno0;
        (*l_current_pi).poc.layno0 = 0;
        (*l_current_pi).poc.precno0 = 0;
        (*l_current_pi).poc.resno1 = (*l_current_poc).resno1;
        (*l_current_pi).poc.compno1 = (*l_current_poc).compno1;
        (*l_current_pi).poc.layno1 =
            opj_intmath::opj_uint_min((*l_current_poc).layno1, (*p_tcp).numlayers);
        (*l_current_pi).poc.precno1 = p_max_precision;
        l_current_pi = l_current_pi.add(1);
        l_current_poc = l_current_poc.add(1);
        pino += 1;
    }
}

/// Original C function: `opj_pi_update_decode_not_poc` (openjpeg/src/lib/openjp2/pi.c:1262).
pub unsafe fn opj_pi_update_decode_not_poc(
    p_pi: *mut opj_pi_iterator,
    p_tcp: *mut j2k::opj_tcp,
    p_max_precision: u32,
    p_max_res: u32,
) {
    let l_bound = (*p_tcp).numpocs + 1;
    let mut l_current_pi = p_pi;
    let mut pino = 0;
    while pino < l_bound {
        (*l_current_pi).poc.prg = (*p_tcp).prg;
        (*l_current_pi).first = 1;
        (*l_current_pi).poc.resno0 = 0;
        (*l_current_pi).poc.compno0 = 0;
        (*l_current_pi).poc.layno0 = 0;
        (*l_current_pi).poc.precno0 = 0;
        (*l_current_pi).poc.resno1 = p_max_res;
        (*l_current_pi).poc.compno1 = (*l_current_pi).numcomps;
        (*l_current_pi).poc.layno1 = (*p_tcp).numlayers;
        (*l_current_pi).poc.precno1 = p_max_precision;
        l_current_pi = l_current_pi.add(1);
        pino += 1;
    }
}

/// Original C function: `opj_pi_check_next_level` (openjpeg/src/lib/openjp2/pi.c:1299).
pub unsafe fn opj_pi_check_next_level(
    pos: i32,
    cp: *mut j2k::opj_cp,
    tileno: u32,
    pino: u32,
    prog: *const i8,
) -> i32 {
    let tcps = ((*cp).tcps as *mut j2k::opj_tcp).add(tileno as usize);
    let tcp = (*tcps).pocs.as_mut_ptr().add(pino as usize);
    if pos >= 0 {
        let mut i = pos;
        while i >= 0 {
            match *prog.add(i as usize) as u8 {
                b'R' => {
                    if (*tcp).res_t == (*tcp).res_e {
                        return opj_pi_check_next_level(pos - 1, cp, tileno, pino, prog);
                    }
                    return 1;
                }
                b'C' => {
                    if (*tcp).comp_t == (*tcp).comp_e {
                        return opj_pi_check_next_level(pos - 1, cp, tileno, pino, prog);
                    }
                    return 1;
                }
                b'L' => {
                    if (*tcp).lay_t == (*tcp).lay_e {
                        return opj_pi_check_next_level(pos - 1, cp, tileno, pino, prog);
                    }
                    return 1;
                }
                b'P' => match (*tcp).prg {
                    OPJ_LRCP | OPJ_RLCP => {
                        if (*tcp).prc_t == (*tcp).prc_e {
                            return opj_pi_check_next_level(i - 1, cp, tileno, pino, prog);
                        }
                        return 1;
                    }
                    _ => {
                        if (*tcp).tx0_t == (*tcp).tx_e {
                            if (*tcp).ty0_t == (*tcp).ty_e {
                                return opj_pi_check_next_level(i - 1, cp, tileno, pino, prog);
                            }
                            return 1;
                        }
                        return 1;
                    }
                },
                _ => {}
            }
            i -= 1;
        }
    }
    0
}

/// Original C function: `opj_pi_create_decode` (openjpeg/src/lib/openjp2/pi.c:1388).
pub unsafe fn opj_pi_create_decode(
    p_image: OpjStubField,
    p_cp: OpjStubField,
    p_tile_no: u32,
    manager: OpjStubField,
) -> OpjStubField {
    let p_image = p_image as *mut openjpeg::opj_image;
    let p_cp = p_cp as *mut j2k::opj_cp;
    let manager = manager as *mut event::opj_event_mgr;
    let numcomps = (*p_image).numcomps;
    let l_tcp = ((*p_cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    let l_bound = (*l_tcp).numpocs + 1;
    let l_data_stride = 4 * OPJ_J2K_MAXRLVLS;
    let l_tmp_data =
        opj_malloc::opj_malloc((l_data_stride * numcomps) as usize * size_of::<u32>()) as *mut u32;
    if l_tmp_data.is_null() {
        return 0;
    }
    let l_tmp_ptr =
        opj_malloc::opj_malloc(numcomps as usize * size_of::<*mut u32>()) as *mut *mut u32;
    if l_tmp_ptr.is_null() {
        opj_malloc::opj_free(l_tmp_data as OpjStubField);
        return 0;
    }
    let l_pi = opj_pi_create(
        p_image as *const openjpeg::opj_image,
        p_cp,
        p_tile_no,
        manager,
    );
    if l_pi.is_null() {
        opj_malloc::opj_free(l_tmp_data as OpjStubField);
        opj_malloc::opj_free(l_tmp_ptr as OpjStubField);
        return 0;
    }
    let mut l_encoding_value_ptr = l_tmp_data;
    let mut compno = 0;
    while compno < numcomps {
        *l_tmp_ptr.add(compno as usize) = l_encoding_value_ptr;
        l_encoding_value_ptr = l_encoding_value_ptr.add(l_data_stride as usize);
        compno += 1;
    }
    let mut l_max_res = 0;
    let mut l_max_prec = 0;
    let mut l_tx0 = 0;
    let mut l_tx1 = 0;
    let mut l_ty0 = 0;
    let mut l_ty1 = 0;
    let mut l_dx_min = 0;
    let mut l_dy_min = 0;
    opj_get_all_encoding_parameters(
        p_image,
        p_cp,
        p_tile_no,
        &mut l_tx0,
        &mut l_tx1,
        &mut l_ty0,
        &mut l_ty1,
        &mut l_dx_min,
        &mut l_dy_min,
        &mut l_max_prec,
        &mut l_max_res,
        l_tmp_ptr,
    );
    let l_step_p = 1;
    let l_step_c = l_max_prec * l_step_p;
    let l_step_r = numcomps * l_step_c;
    let l_step_l = l_max_res * l_step_r;
    let l_current_pi = l_pi;
    (*l_current_pi).include = ptr::null_mut();
    if l_step_l <= u32::MAX / ((*l_tcp).numlayers + 1) {
        (*l_current_pi).include_size = ((*l_tcp).numlayers + 1) * l_step_l;
        (*l_current_pi).include =
            opj_malloc::opj_calloc((*l_current_pi).include_size as usize, size_of::<i16>())
                as *mut i16;
    }
    if (*l_current_pi).include.is_null() {
        opj_malloc::opj_free(l_tmp_data as OpjStubField);
        opj_malloc::opj_free(l_tmp_ptr as OpjStubField);
        opj_pi_destroy(l_pi as OpjStubField, l_bound);
        return 0;
    }
    let mut pino = 0;
    while pino < l_bound {
        let l_current_pi = l_pi.add(pino as usize);
        (*l_current_pi).tx0 = l_tx0;
        (*l_current_pi).ty0 = l_ty0;
        (*l_current_pi).tx1 = l_tx1;
        (*l_current_pi).ty1 = l_ty1;
        (*l_current_pi).step_p = l_step_p;
        (*l_current_pi).step_c = l_step_c;
        (*l_current_pi).step_r = l_step_r;
        (*l_current_pi).step_l = l_step_l;
        let mut l_current_comp = (*l_current_pi).comps;
        let mut l_img_comp = (*p_image).comps as *mut openjpeg::opj_image_comp;
        compno = 0;
        while compno < numcomps {
            let mut l_res = (*l_current_comp).resolutions;
            l_encoding_value_ptr = *l_tmp_ptr.add(compno as usize);
            (*l_current_comp).dx = (*l_img_comp).dx;
            (*l_current_comp).dy = (*l_img_comp).dy;
            let mut resno = 0;
            while resno < (*l_current_comp).numresolutions {
                (*l_res).pdx = *l_encoding_value_ptr;
                l_encoding_value_ptr = l_encoding_value_ptr.add(1);
                (*l_res).pdy = *l_encoding_value_ptr;
                l_encoding_value_ptr = l_encoding_value_ptr.add(1);
                (*l_res).pw = *l_encoding_value_ptr;
                l_encoding_value_ptr = l_encoding_value_ptr.add(1);
                (*l_res).ph = *l_encoding_value_ptr;
                l_encoding_value_ptr = l_encoding_value_ptr.add(1);
                l_res = l_res.add(1);
                resno += 1;
            }
            l_current_comp = l_current_comp.add(1);
            l_img_comp = l_img_comp.add(1);
            compno += 1;
        }
        if pino != 0 {
            (*l_current_pi).include = (*l_current_pi.sub(1)).include;
            (*l_current_pi).include_size = (*l_current_pi.sub(1)).include_size;
        }
        pino += 1;
    }
    opj_malloc::opj_free(l_tmp_data as OpjStubField);
    opj_malloc::opj_free(l_tmp_ptr as OpjStubField);
    if (*l_tcp).poc != 0 {
        opj_pi_update_decode_poc(l_pi, l_tcp, l_max_prec, l_max_res);
    } else {
        opj_pi_update_decode_not_poc(l_pi, l_tcp, l_max_prec, l_max_res);
    }
    l_pi as OpjStubField
}

/// Original C function: `opj_get_encoding_packet_count` (openjpeg/src/lib/openjp2/pi.c:1582).
pub unsafe fn opj_get_encoding_packet_count(
    p_image: OpjStubField,
    p_cp: OpjStubField,
    p_tile_no: u32,
) -> u32 {
    let p_image = p_image as *const openjpeg::opj_image;
    let p_cp = p_cp as *const j2k::opj_cp;
    let mut l_max_res = 0;
    let mut l_max_prec = 0;
    let mut l_tx0 = 0;
    let mut l_tx1 = 0;
    let mut l_ty0 = 0;
    let mut l_ty1 = 0;
    let mut l_dx_min = 0;
    let mut l_dy_min = 0;
    opj_get_all_encoding_parameters(
        p_image,
        p_cp,
        p_tile_no,
        &mut l_tx0,
        &mut l_tx1,
        &mut l_ty0,
        &mut l_ty1,
        &mut l_dx_min,
        &mut l_dy_min,
        &mut l_max_prec,
        &mut l_max_res,
        ptr::null_mut(),
    );
    let tcp = ((*p_cp).tcps as *const j2k::opj_tcp).add(p_tile_no as usize);
    (*tcp).numlayers * l_max_prec * (*p_image).numcomps * l_max_res
}

/// Original C function: `opj_pi_initialise_encode` (openjpeg/src/lib/openjp2/pi.c:1605).
pub unsafe fn opj_pi_initialise_encode(
    p_image: OpjStubField,
    p_cp: OpjStubField,
    p_tile_no: u32,
    p_t2_mode: OpjStubField,
    manager: OpjStubField,
) -> OpjStubField {
    let p_image = p_image as *const openjpeg::opj_image;
    let p_cp = p_cp as *mut j2k::opj_cp;
    let manager = manager as *mut event::opj_event_mgr;
    let numcomps = (*p_image).numcomps;
    let l_tcp = ((*p_cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    let l_bound = (*l_tcp).numpocs + 1;
    let l_data_stride = 4 * OPJ_J2K_MAXRLVLS;
    let l_tmp_data =
        opj_malloc::opj_malloc((l_data_stride * numcomps) as usize * size_of::<u32>()) as *mut u32;
    if l_tmp_data.is_null() {
        return 0;
    }
    let l_tmp_ptr =
        opj_malloc::opj_malloc(numcomps as usize * size_of::<*mut u32>()) as *mut *mut u32;
    if l_tmp_ptr.is_null() {
        opj_malloc::opj_free(l_tmp_data as OpjStubField);
        return 0;
    }
    let l_pi = opj_pi_create(p_image, p_cp, p_tile_no, manager);
    if l_pi.is_null() {
        opj_malloc::opj_free(l_tmp_data as OpjStubField);
        opj_malloc::opj_free(l_tmp_ptr as OpjStubField);
        return 0;
    }
    let mut l_encoding_value_ptr = l_tmp_data;
    let mut compno = 0;
    while compno < numcomps {
        *l_tmp_ptr.add(compno as usize) = l_encoding_value_ptr;
        l_encoding_value_ptr = l_encoding_value_ptr.add(l_data_stride as usize);
        compno += 1;
    }
    let mut l_max_res = 0;
    let mut l_max_prec = 0;
    let mut l_tx0 = 0;
    let mut l_tx1 = 0;
    let mut l_ty0 = 0;
    let mut l_ty1 = 0;
    let mut l_dx_min = 0;
    let mut l_dy_min = 0;
    opj_get_all_encoding_parameters(
        p_image,
        p_cp,
        p_tile_no,
        &mut l_tx0,
        &mut l_tx1,
        &mut l_ty0,
        &mut l_ty1,
        &mut l_dx_min,
        &mut l_dy_min,
        &mut l_max_prec,
        &mut l_max_res,
        l_tmp_ptr,
    );
    let l_step_p = 1;
    let l_step_c = l_max_prec * l_step_p;
    let l_step_r = numcomps * l_step_c;
    let l_step_l = l_max_res * l_step_r;
    (*l_pi).tp_on = ((*p_cp).m_specific_param.m_enc.m_tp_on != 0) as u8;
    (*l_pi).include = ptr::null_mut();
    if (*l_tcp).numlayers != 0 && l_step_l <= u32::MAX / (*l_tcp).numlayers {
        (*l_pi).include_size = (*l_tcp).numlayers * l_step_l;
        (*l_pi).include =
            opj_malloc::opj_calloc((*l_pi).include_size as usize, size_of::<i16>()) as *mut i16;
    }
    if (*l_pi).include.is_null() {
        opj_malloc::opj_free(l_tmp_data as OpjStubField);
        opj_malloc::opj_free(l_tmp_ptr as OpjStubField);
        opj_pi_destroy(l_pi as OpjStubField, l_bound);
        return 0;
    }

    let mut pino = 0;
    while pino < l_bound {
        let l_current_pi = l_pi.add(pino as usize);
        (*l_current_pi).tx0 = l_tx0;
        (*l_current_pi).ty0 = l_ty0;
        (*l_current_pi).tx1 = l_tx1;
        (*l_current_pi).ty1 = l_ty1;
        (*l_current_pi).dx = l_dx_min;
        (*l_current_pi).dy = l_dy_min;
        (*l_current_pi).step_p = l_step_p;
        (*l_current_pi).step_c = l_step_c;
        (*l_current_pi).step_r = l_step_r;
        (*l_current_pi).step_l = l_step_l;
        if pino != 0 {
            (*l_current_pi).include = (*l_current_pi.sub(1)).include;
            (*l_current_pi).include_size = (*l_current_pi.sub(1)).include_size;
        }
        let mut l_current_comp = (*l_current_pi).comps;
        let mut l_img_comp = (*p_image).comps as *mut openjpeg::opj_image_comp;
        compno = 0;
        while compno < numcomps {
            let mut l_res = (*l_current_comp).resolutions;
            l_encoding_value_ptr = *l_tmp_ptr.add(compno as usize);
            (*l_current_comp).dx = (*l_img_comp).dx;
            (*l_current_comp).dy = (*l_img_comp).dy;
            let mut resno = 0;
            while resno < (*l_current_comp).numresolutions {
                (*l_res).pdx = *l_encoding_value_ptr;
                l_encoding_value_ptr = l_encoding_value_ptr.add(1);
                (*l_res).pdy = *l_encoding_value_ptr;
                l_encoding_value_ptr = l_encoding_value_ptr.add(1);
                (*l_res).pw = *l_encoding_value_ptr;
                l_encoding_value_ptr = l_encoding_value_ptr.add(1);
                (*l_res).ph = *l_encoding_value_ptr;
                l_encoding_value_ptr = l_encoding_value_ptr.add(1);
                l_res = l_res.add(1);
                resno += 1;
            }
            l_current_comp = l_current_comp.add(1);
            l_img_comp = l_img_comp.add(1);
            compno += 1;
        }
        pino += 1;
    }
    opj_malloc::opj_free(l_tmp_data as OpjStubField);
    opj_malloc::opj_free(l_tmp_ptr as OpjStubField);
    if (*l_tcp).poc != 0 && p_t2_mode == FINAL_PASS {
        opj_pi_update_encode_poc_and_final(
            p_cp, p_tile_no, l_tx0, l_tx1, l_ty0, l_ty1, l_max_prec, l_max_res, l_dx_min, l_dy_min,
        );
    } else {
        opj_pi_update_encode_not_poc(
            p_cp, numcomps, p_tile_no, l_tx0, l_tx1, l_ty0, l_ty1, l_max_prec, l_max_res, l_dx_min,
            l_dy_min,
        );
    }
    l_pi as OpjStubField
}

/// Original C function: `opj_pi_create_encode` (openjpeg/src/lib/openjp2/pi.c:1796).
pub unsafe fn opj_pi_create_encode(
    pi: OpjStubField,
    cp: OpjStubField,
    tileno: u32,
    pino: u32,
    tpnum: u32,
    tppos: i32,
    t2_mode: OpjStubField,
) {
    let pi = pi as *mut opj_pi_iterator;
    let cp = cp as *mut j2k::opj_cp;
    let tcps = ((*cp).tcps as *mut j2k::opj_tcp).add(tileno as usize);
    let tcp = (*tcps).pocs.as_mut_ptr().add(pino as usize);
    let current_pi = pi.add(pino as usize);
    let prog = j2k::opj_j2k_convert_progression_order((*tcp).prg);
    let mut incr_top = 1;
    let mut reset_x: u32;
    (*current_pi).first = 1;
    (*current_pi).poc.prg = (*tcp).prg;

    let is_cinema = (*cp).rsiz >= OPJ_PROFILE_CINEMA_2K && (*cp).rsiz <= OPJ_PROFILE_CINEMA_S4K;
    let is_imf = (*cp).rsiz >= OPJ_PROFILE_IMF_2K && (*cp).rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b);
    if !((*cp).m_specific_param.m_enc.m_tp_on != 0
        && (((!is_cinema && !is_imf) && t2_mode == FINAL_PASS) || is_cinema || is_imf))
    {
        (*current_pi).poc.resno0 = (*tcp).res_s;
        (*current_pi).poc.resno1 = (*tcp).res_e;
        (*current_pi).poc.compno0 = (*tcp).comp_s;
        (*current_pi).poc.compno1 = (*tcp).comp_e;
        (*current_pi).poc.layno0 = (*tcp).lay_s;
        (*current_pi).poc.layno1 = (*tcp).lay_e;
        (*current_pi).poc.precno0 = (*tcp).prc_s;
        (*current_pi).poc.precno1 = (*tcp).prc_e;
        (*current_pi).poc.tx0 = (*tcp).tx_s as OpjStubField;
        (*current_pi).poc.ty0 = (*tcp).ty_s as OpjStubField;
        (*current_pi).poc.tx1 = (*tcp).tx_e as OpjStubField;
        (*current_pi).poc.ty1 = (*tcp).ty_e as OpjStubField;
    } else {
        let mut i = tppos + 1;
        while i < 4 {
            match *prog.add(i as usize) as u8 {
                b'R' => {
                    (*current_pi).poc.resno0 = (*tcp).res_s;
                    (*current_pi).poc.resno1 = (*tcp).res_e;
                }
                b'C' => {
                    (*current_pi).poc.compno0 = (*tcp).comp_s;
                    (*current_pi).poc.compno1 = (*tcp).comp_e;
                }
                b'L' => {
                    (*current_pi).poc.layno0 = (*tcp).lay_s;
                    (*current_pi).poc.layno1 = (*tcp).lay_e;
                }
                b'P' => match (*tcp).prg {
                    OPJ_LRCP | OPJ_RLCP => {
                        (*current_pi).poc.precno0 = (*tcp).prc_s;
                        (*current_pi).poc.precno1 = (*tcp).prc_e;
                    }
                    _ => {
                        (*current_pi).poc.tx0 = (*tcp).tx_s as OpjStubField;
                        (*current_pi).poc.ty0 = (*tcp).ty_s as OpjStubField;
                        (*current_pi).poc.tx1 = (*tcp).tx_e as OpjStubField;
                        (*current_pi).poc.ty1 = (*tcp).ty_e as OpjStubField;
                    }
                },
                _ => {}
            }
            i += 1;
        }

        if tpnum == 0 {
            let mut i = tppos;
            while i >= 0 {
                match *prog.add(i as usize) as u8 {
                    b'C' => {
                        (*tcp).comp_t = (*tcp).comp_s;
                        (*current_pi).poc.compno0 = (*tcp).comp_t;
                        (*current_pi).poc.compno1 = (*tcp).comp_t + 1;
                        (*tcp).comp_t += 1;
                    }
                    b'R' => {
                        (*tcp).res_t = (*tcp).res_s;
                        (*current_pi).poc.resno0 = (*tcp).res_t;
                        (*current_pi).poc.resno1 = (*tcp).res_t + 1;
                        (*tcp).res_t += 1;
                    }
                    b'L' => {
                        (*tcp).lay_t = (*tcp).lay_s;
                        (*current_pi).poc.layno0 = (*tcp).lay_t;
                        (*current_pi).poc.layno1 = (*tcp).lay_t + 1;
                        (*tcp).lay_t += 1;
                    }
                    b'P' => match (*tcp).prg {
                        OPJ_LRCP | OPJ_RLCP => {
                            (*tcp).prc_t = (*tcp).prc_s;
                            (*current_pi).poc.precno0 = (*tcp).prc_t;
                            (*current_pi).poc.precno1 = (*tcp).prc_t + 1;
                            (*tcp).prc_t += 1;
                        }
                        _ => {
                            (*tcp).tx0_t = (*tcp).tx_s;
                            (*tcp).ty0_t = (*tcp).ty_s;
                            (*current_pi).poc.tx0 = (*tcp).tx0_t as OpjStubField;
                            (*current_pi).poc.tx1 = ((*tcp).tx0_t + (*tcp).dx
                                - ((*tcp).tx0_t % (*tcp).dx))
                                as OpjStubField;
                            (*current_pi).poc.ty0 = (*tcp).ty0_t as OpjStubField;
                            (*current_pi).poc.ty1 = ((*tcp).ty0_t + (*tcp).dy
                                - ((*tcp).ty0_t % (*tcp).dy))
                                as OpjStubField;
                            (*tcp).tx0_t = (*current_pi).poc.tx1 as u32;
                            (*tcp).ty0_t = (*current_pi).poc.ty1 as u32;
                        }
                    },
                    _ => {}
                }
                i -= 1;
            }
            incr_top = 1;
        } else {
            let mut i = tppos;
            while i >= 0 {
                match *prog.add(i as usize) as u8 {
                    b'C' => {
                        (*current_pi).poc.compno0 = (*tcp).comp_t - 1;
                        (*current_pi).poc.compno1 = (*tcp).comp_t;
                    }
                    b'R' => {
                        (*current_pi).poc.resno0 = (*tcp).res_t - 1;
                        (*current_pi).poc.resno1 = (*tcp).res_t;
                    }
                    b'L' => {
                        (*current_pi).poc.layno0 = (*tcp).lay_t - 1;
                        (*current_pi).poc.layno1 = (*tcp).lay_t;
                    }
                    b'P' => match (*tcp).prg {
                        OPJ_LRCP | OPJ_RLCP => {
                            (*current_pi).poc.precno0 = (*tcp).prc_t - 1;
                            (*current_pi).poc.precno1 = (*tcp).prc_t;
                        }
                        _ => {
                            (*current_pi).poc.tx0 =
                                ((*tcp).tx0_t - (*tcp).dx - ((*tcp).tx0_t % (*tcp).dx))
                                    as OpjStubField;
                            (*current_pi).poc.tx1 = (*tcp).tx0_t as OpjStubField;
                            (*current_pi).poc.ty0 =
                                ((*tcp).ty0_t - (*tcp).dy - ((*tcp).ty0_t % (*tcp).dy))
                                    as OpjStubField;
                            (*current_pi).poc.ty1 = (*tcp).ty0_t as OpjStubField;
                        }
                    },
                    _ => {}
                }
                if incr_top == 1 {
                    match *prog.add(i as usize) as u8 {
                        b'R' => {
                            if (*tcp).res_t == (*tcp).res_e {
                                if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog) != 0 {
                                    (*tcp).res_t = (*tcp).res_s;
                                    (*current_pi).poc.resno0 = (*tcp).res_t;
                                    (*current_pi).poc.resno1 = (*tcp).res_t + 1;
                                    (*tcp).res_t += 1;
                                    incr_top = 1;
                                } else {
                                    incr_top = 0;
                                }
                            } else {
                                (*current_pi).poc.resno0 = (*tcp).res_t;
                                (*current_pi).poc.resno1 = (*tcp).res_t + 1;
                                (*tcp).res_t += 1;
                                incr_top = 0;
                            }
                        }
                        b'C' => {
                            if (*tcp).comp_t == (*tcp).comp_e {
                                if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog) != 0 {
                                    (*tcp).comp_t = (*tcp).comp_s;
                                    (*current_pi).poc.compno0 = (*tcp).comp_t;
                                    (*current_pi).poc.compno1 = (*tcp).comp_t + 1;
                                    (*tcp).comp_t += 1;
                                    incr_top = 1;
                                } else {
                                    incr_top = 0;
                                }
                            } else {
                                (*current_pi).poc.compno0 = (*tcp).comp_t;
                                (*current_pi).poc.compno1 = (*tcp).comp_t + 1;
                                (*tcp).comp_t += 1;
                                incr_top = 0;
                            }
                        }
                        b'L' => {
                            if (*tcp).lay_t == (*tcp).lay_e {
                                if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog) != 0 {
                                    (*tcp).lay_t = (*tcp).lay_s;
                                    (*current_pi).poc.layno0 = (*tcp).lay_t;
                                    (*current_pi).poc.layno1 = (*tcp).lay_t + 1;
                                    (*tcp).lay_t += 1;
                                    incr_top = 1;
                                } else {
                                    incr_top = 0;
                                }
                            } else {
                                (*current_pi).poc.layno0 = (*tcp).lay_t;
                                (*current_pi).poc.layno1 = (*tcp).lay_t + 1;
                                (*tcp).lay_t += 1;
                                incr_top = 0;
                            }
                        }
                        b'P' => match (*tcp).prg {
                            OPJ_LRCP | OPJ_RLCP => {
                                if (*tcp).prc_t == (*tcp).prc_e {
                                    if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog) != 0 {
                                        (*tcp).prc_t = (*tcp).prc_s;
                                        (*current_pi).poc.precno0 = (*tcp).prc_t;
                                        (*current_pi).poc.precno1 = (*tcp).prc_t + 1;
                                        (*tcp).prc_t += 1;
                                        incr_top = 1;
                                    } else {
                                        incr_top = 0;
                                    }
                                } else {
                                    (*current_pi).poc.precno0 = (*tcp).prc_t;
                                    (*current_pi).poc.precno1 = (*tcp).prc_t + 1;
                                    (*tcp).prc_t += 1;
                                    incr_top = 0;
                                }
                            }
                            _ => {
                                if (*tcp).tx0_t >= (*tcp).tx_e {
                                    if (*tcp).ty0_t >= (*tcp).ty_e {
                                        if opj_pi_check_next_level(i - 1, cp, tileno, pino, prog)
                                            != 0
                                        {
                                            (*tcp).ty0_t = (*tcp).ty_s;
                                            (*current_pi).poc.ty0 = (*tcp).ty0_t as OpjStubField;
                                            (*current_pi).poc.ty1 = ((*tcp).ty0_t + (*tcp).dy
                                                - ((*tcp).ty0_t % (*tcp).dy))
                                                as OpjStubField;
                                            (*tcp).ty0_t = (*current_pi).poc.ty1 as u32;
                                            incr_top = 1;
                                            reset_x = 1;
                                        } else {
                                            incr_top = 0;
                                            reset_x = 0;
                                        }
                                    } else {
                                        (*current_pi).poc.ty0 = (*tcp).ty0_t as OpjStubField;
                                        (*current_pi).poc.ty1 = ((*tcp).ty0_t + (*tcp).dy
                                            - ((*tcp).ty0_t % (*tcp).dy))
                                            as OpjStubField;
                                        (*tcp).ty0_t = (*current_pi).poc.ty1 as u32;
                                        incr_top = 0;
                                        reset_x = 1;
                                    }
                                    if reset_x == 1 {
                                        (*tcp).tx0_t = (*tcp).tx_s;
                                        (*current_pi).poc.tx0 = (*tcp).tx0_t as OpjStubField;
                                        (*current_pi).poc.tx1 = ((*tcp).tx0_t + (*tcp).dx
                                            - ((*tcp).tx0_t % (*tcp).dx))
                                            as OpjStubField;
                                        (*tcp).tx0_t = (*current_pi).poc.tx1 as u32;
                                    }
                                } else {
                                    (*current_pi).poc.tx0 = (*tcp).tx0_t as OpjStubField;
                                    (*current_pi).poc.tx1 = ((*tcp).tx0_t + (*tcp).dx
                                        - ((*tcp).tx0_t % (*tcp).dx))
                                        as OpjStubField;
                                    (*tcp).tx0_t = (*current_pi).poc.tx1 as u32;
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

/// Original C function: `opj_pi_destroy` (openjpeg/src/lib/openjp2/pi.c:2059).
pub unsafe fn opj_pi_destroy(p_pi: OpjStubField, p_nb_elements: u32) {
    let p_pi = p_pi as *mut opj_pi_iterator;
    if !p_pi.is_null() {
        if !(*p_pi).include.is_null() {
            opj_malloc::opj_free((*p_pi).include as OpjStubField);
            (*p_pi).include = ptr::null_mut();
        }
        let mut pino = 0;
        while pino < p_nb_elements {
            let l_current_pi = p_pi.add(pino as usize);
            if !(*l_current_pi).comps.is_null() {
                let mut compno = 0;
                while compno < (*l_current_pi).numcomps {
                    let l_current_component = (*l_current_pi).comps.add(compno as usize);
                    if !(*l_current_component).resolutions.is_null() {
                        opj_malloc::opj_free((*l_current_component).resolutions as OpjStubField);
                        (*l_current_component).resolutions = ptr::null_mut();
                    }
                    compno += 1;
                }
                opj_malloc::opj_free((*l_current_pi).comps as OpjStubField);
                (*l_current_pi).comps = ptr::null_mut();
            }
            pino += 1;
        }
        opj_malloc::opj_free(p_pi as OpjStubField);
    }
}

/// Original C function: `opj_pi_update_encoding_parameters` (openjpeg/src/lib/openjp2/pi.c:2091).
pub unsafe fn opj_pi_update_encoding_parameters(
    p_image: *const openjpeg::opj_image,
    p_cp: *mut j2k::opj_cp,
    p_tile_no: u32,
) {
    let mut l_max_res = 0;
    let mut l_max_prec = 0;
    let mut l_tx0 = 0;
    let mut l_tx1 = 0;
    let mut l_ty0 = 0;
    let mut l_ty1 = 0;
    let mut l_dx_min = 0;
    let mut l_dy_min = 0;
    let l_tcp = ((*p_cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    opj_get_encoding_parameters(
        p_image,
        p_cp,
        p_tile_no,
        &mut l_tx0,
        &mut l_tx1,
        &mut l_ty0,
        &mut l_ty1,
        &mut l_dx_min,
        &mut l_dy_min,
        &mut l_max_prec,
        &mut l_max_res,
    );
    if (*l_tcp).poc != 0 {
        opj_pi_update_encode_poc_and_final(
            p_cp, p_tile_no, l_tx0, l_tx1, l_ty0, l_ty1, l_max_prec, l_max_res, l_dx_min, l_dy_min,
        );
    } else {
        opj_pi_update_encode_not_poc(
            p_cp,
            (*p_image).numcomps,
            p_tile_no,
            l_tx0,
            l_tx1,
            l_ty0,
            l_ty1,
            l_max_prec,
            l_max_res,
            l_dx_min,
            l_dy_min,
        );
    }
}

/// Original C function: `opj_pi_next` (openjpeg/src/lib/openjp2/pi.c:2124).
pub unsafe fn opj_pi_next(pi: OpjStubField) -> i32 {
    let pi = pi as *mut opj_pi_iterator;
    match (*pi).poc.prg {
        OPJ_LRCP => opj_pi_next_lrcp(pi),
        OPJ_RLCP => opj_pi_next_rlcp(pi),
        OPJ_RPCL => opj_pi_next_rpcl(pi),
        OPJ_PCRL => opj_pi_next_pcrl(pi),
        OPJ_CPRL => opj_pi_next_cprl(pi),
        OPJ_PROG_UNKNOWN => 0,
        _ => 0,
    }
}
