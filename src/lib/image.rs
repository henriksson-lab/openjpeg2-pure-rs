//! `opj_image` and per-component buffer creation and management.
//!
//! Translated from the OpenJPEG core module `image`.

use super::{j2k, openjpeg};
use core::ptr;

// Translation scaffold for OpenJPEG core module `image`.

/// Errors returned while creating or resizing image component buffers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageError {
    ComponentDataOverflow,
}

/// Original C function: `opj_image_create0` (openjpeg/src/lib/openjp2/image.c:34).
pub fn opj_image_create0() -> Box<openjpeg::opj_image> {
    Box::new(openjpeg::opj_image::default())
}

/// Original C function: `opj_image_create` (openjpeg/src/lib/openjp2/image.c:40).
pub fn opj_image_create(
    cmptparms: &[openjpeg::opj_image_comptparm],
    clrspc: openjpeg::opj_color_space,
) -> Result<Box<openjpeg::opj_image>, ImageError> {
    let mut image = Box::new(openjpeg::opj_image {
        color_space: clrspc,
        numcomps: cmptparms.len() as u32,
        ..Default::default()
    });
    image.comps_storage = vec![openjpeg::opj_image_comp::default(); cmptparms.len()];

    let mut compno = 0usize;
    while compno < cmptparms.len() {
        let comp = &mut image.comps_storage[compno];
        let cmptparm = cmptparms[compno];
        comp.dx = cmptparm.dx;
        comp.dy = cmptparm.dy;
        comp.w = cmptparm.w;
        comp.h = cmptparm.h;
        comp.x0 = cmptparm.x0;
        comp.y0 = cmptparm.y0;
        comp.prec = cmptparm.prec;
        comp.sgnd = cmptparm.sgnd;
        if comp.h != 0 && (comp.w as usize) > usize::MAX / (comp.h as usize) {
            return Err(ImageError::ComponentDataOverflow);
        }
        let data_len = (comp.w as usize).wrapping_mul(comp.h as usize);
        if comp.is_wide() {
            comp.data64_storage = vec![0; data_len];
        } else {
            comp.data_storage = vec![0; data_len];
        }
        compno += 1;
    }

    Ok(image)
}

/// Original C function: `opj_image_comp_header_update` (openjpeg/src/lib/openjp2/image.c:121).
pub fn opj_image_comp_header_update(p_image_header: &mut openjpeg::opj_image, p_cp: &j2k::opj_cp) {
    let mut l_width: u32;
    let mut l_height: u32;

    let mut l_x1: u32;
    let mut l_y1: u32;
    let mut l_comp_x0: u32;
    let mut l_comp_y0: u32;
    let mut l_comp_x1: u32;
    let mut l_comp_y1: u32;

    let l_x0: u32 = p_cp.tx0.max(p_image_header.x0);
    let l_y0: u32 = p_cp.ty0.max(p_image_header.y0);
    l_x1 = p_cp
        .tx0
        .wrapping_add((p_cp.tw.wrapping_sub(1)).wrapping_mul(p_cp.tdx));
    l_y1 = p_cp
        .ty0
        .wrapping_add((p_cp.th.wrapping_sub(1)).wrapping_mul(p_cp.tdy));
    l_x1 = l_x1.saturating_add(p_cp.tdx).min(p_image_header.x1);
    l_y1 = l_y1.saturating_add(p_cp.tdy).min(p_image_header.y1);

    let mut i = 0usize;
    while i < p_image_header.numcomps as usize {
        let Some(l_img_comp) = p_image_header.comps_storage.get_mut(i) else {
            break;
        };
        // SIZ parsing rejects dx/dy == 0; `max(1)` only keeps an inconsistent
        // header from panicking on a division by zero.
        let dx = l_img_comp.dx.max(1);
        let dy = l_img_comp.dy.max(1);
        l_comp_x0 = l_x0.div_ceil(dx);
        l_comp_y0 = l_y0.div_ceil(dy);
        l_comp_x1 = l_x1.div_ceil(dx);
        l_comp_y1 = l_y1.div_ceil(dy);
        // The reduce factor is validated against the number of resolutions
        // (<= 33); clamp so an out-of-contract value cannot overflow the shift.
        let scale = 1u64 << l_img_comp.factor.min(63);
        // C computes these differences in unsigned arithmetic (wrapping).
        l_width = u64::from(l_comp_x1.wrapping_sub(l_comp_x0)).div_ceil(scale) as u32;
        l_height = u64::from(l_comp_y1.wrapping_sub(l_comp_y0)).div_ceil(scale) as u32;
        l_img_comp.w = l_width;
        l_img_comp.h = l_height;
        l_img_comp.x0 = l_comp_x0;
        l_img_comp.y0 = l_comp_y0;
        i += 1;
    }
}

/// Original C function: `opj_copy_image_header` (openjpeg/src/lib/openjp2/image.c:164).
pub fn opj_copy_image_header(
    p_image_src: &openjpeg::opj_image,
    p_image_dest: &mut openjpeg::opj_image,
) {
    p_image_dest.x0 = p_image_src.x0;
    p_image_dest.y0 = p_image_src.y0;
    p_image_dest.x1 = p_image_src.x1;
    p_image_dest.y1 = p_image_src.y1;

    p_image_dest.numcomps = p_image_src.numcomps;
    p_image_dest.comps_storage =
        vec![openjpeg::opj_image_comp::default(); p_image_dest.numcomps as usize];

    let mut compno = 0usize;
    while compno < p_image_dest.numcomps as usize {
        let dest_comp = &mut p_image_dest.comps_storage[compno];
        let Some(src_comp) = p_image_src.comps_storage.get(compno) else {
            break;
        };
        *dest_comp = openjpeg::opj_image_comp {
            dx: src_comp.dx,
            dy: src_comp.dy,
            w: src_comp.w,
            h: src_comp.h,
            x0: src_comp.x0,
            y0: src_comp.y0,
            prec: src_comp.prec,
            bpp: src_comp.bpp,
            sgnd: src_comp.sgnd,
            resno_decoded: src_comp.resno_decoded,
            factor: src_comp.factor,
            alpha: src_comp.alpha,
            data_storage: Vec::new(),
            data64_storage: Vec::new(),
        };
        compno += 1;
    }

    p_image_dest.color_space = p_image_src.color_space;
    p_image_dest.icc_profile_len = p_image_src.icc_profile_len;

    if p_image_dest.icc_profile_len != 0 {
        let len =
            (p_image_dest.icc_profile_len as usize).min(p_image_src.icc_profile_storage.len());
        p_image_dest.icc_profile_len = len as u32;
        p_image_dest.icc_profile_storage = p_image_src.icc_profile_storage[..len].to_vec();
    } else {
        p_image_dest.icc_profile_storage = Vec::new();
    }
}

/// Original C function: `opj_image_tile_create` (openjpeg/src/lib/openjp2/image.c:228).
pub fn opj_image_tile_create(
    cmptparms: &[openjpeg::opj_image_comptparm],
    clrspc: openjpeg::opj_color_space,
) -> Box<openjpeg::opj_image> {
    let mut image = Box::new(openjpeg::opj_image {
        color_space: clrspc,
        numcomps: cmptparms.len() as u32,
        ..Default::default()
    });

    image.comps_storage = vec![openjpeg::opj_image_comp::default(); cmptparms.len()];

    let mut compno = 0usize;
    while compno < cmptparms.len() {
        let comp = &mut image.comps_storage[compno];
        let cmptparm = cmptparms[compno];
        comp.dx = cmptparm.dx;
        comp.dy = cmptparm.dy;
        comp.w = cmptparm.w;
        comp.h = cmptparm.h;
        comp.x0 = cmptparm.x0;
        comp.y0 = cmptparm.y0;
        comp.prec = cmptparm.prec;
        comp.sgnd = cmptparm.sgnd;
        compno += 1;
    }

    image
}
