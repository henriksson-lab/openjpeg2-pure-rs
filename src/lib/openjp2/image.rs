use super::{j2k, openjpeg, opj_intmath};
use core::ptr;

// Translation scaffold for OpenJPEG core module `image`.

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
    image.comps = image.comps_storage.as_mut_ptr();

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
        comp.data_storage = vec![0; data_len];
        comp.data = comp.data_storage.as_mut_ptr();
        compno += 1;
    }

    Ok(image)
}

/// Original C function: `opj_image_comp_header_update` (openjpeg/src/lib/openjp2/image.c:121).
pub fn opj_image_comp_header_update(p_image_header: &mut openjpeg::opj_image, p_cp: &j2k::opj_cp) {
    let mut l_width: u32;
    let mut l_height: u32;
    let l_x0: u32;
    let l_y0: u32;
    let mut l_x1: u32;
    let mut l_y1: u32;
    let mut l_comp_x0: u32;
    let mut l_comp_y0: u32;
    let mut l_comp_x1: u32;
    let mut l_comp_y1: u32;

    l_x0 = opj_intmath::opj_uint_max(p_cp.tx0, p_image_header.x0);
    l_y0 = opj_intmath::opj_uint_max(p_cp.ty0, p_image_header.y0);
    l_x1 = p_cp
        .tx0
        .wrapping_add((p_cp.tw.wrapping_sub(1)).wrapping_mul(p_cp.tdx));
    l_y1 = p_cp
        .ty0
        .wrapping_add((p_cp.th.wrapping_sub(1)).wrapping_mul(p_cp.tdy));
    l_x1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_x1, p_cp.tdx),
        p_image_header.x1,
    );
    l_y1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_y1, p_cp.tdy),
        p_image_header.y1,
    );

    let mut i = 0usize;
    while i < p_image_header.numcomps as usize {
        let l_img_comp = &mut p_image_header.comps_storage[i];
        l_comp_x0 = opj_intmath::opj_uint_ceildiv(l_x0, l_img_comp.dx);
        l_comp_y0 = opj_intmath::opj_uint_ceildiv(l_y0, l_img_comp.dy);
        l_comp_x1 = opj_intmath::opj_uint_ceildiv(l_x1, l_img_comp.dx);
        l_comp_y1 = opj_intmath::opj_uint_ceildiv(l_y1, l_img_comp.dy);
        l_width = opj_intmath::opj_uint_ceildivpow2(l_comp_x1 - l_comp_x0, l_img_comp.factor);
        l_height = opj_intmath::opj_uint_ceildivpow2(l_comp_y1 - l_comp_y0, l_img_comp.factor);
        l_img_comp.w = l_width;
        l_img_comp.h = l_height;
        l_img_comp.x0 = l_comp_x0;
        l_img_comp.y0 = l_comp_y0;
        i += 1;
    }
    p_image_header.comps = p_image_header.comps_storage.as_mut_ptr();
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
    p_image_dest.comps = p_image_dest.comps_storage.as_mut_ptr();

    let mut compno = 0usize;
    while compno < p_image_dest.numcomps as usize {
        let dest_comp = &mut p_image_dest.comps_storage[compno];
        let src_comp = &p_image_src.comps_storage[compno];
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
            data: ptr::null_mut(),
            data_storage: Vec::new(),
        };
        compno += 1;
    }

    p_image_dest.color_space = p_image_src.color_space;
    p_image_dest.icc_profile_len = p_image_src.icc_profile_len;

    if p_image_dest.icc_profile_len != 0 {
        p_image_dest.icc_profile_storage =
            p_image_src.icc_profile_storage[..p_image_dest.icc_profile_len as usize].to_vec();
        p_image_dest.icc_profile_buf = p_image_dest.icc_profile_storage.as_mut_ptr();
    } else {
        p_image_dest.icc_profile_storage.clear();
        p_image_dest.icc_profile_buf = ptr::null_mut();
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
    image.comps = image.comps_storage.as_mut_ptr();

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
        comp.data = ptr::null_mut();
        compno += 1;
    }

    image
}
