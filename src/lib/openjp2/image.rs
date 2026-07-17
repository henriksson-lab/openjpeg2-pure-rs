use super::*;
use std::mem::size_of;
use std::ptr;

// Translation scaffold for OpenJPEG core module `image`.

/// Original C function: `opj_image_create0` (openjpeg/src/lib/openjp2/image.c:34).
pub unsafe fn opj_image_create0() -> *mut openjpeg::opj_image {
    opj_malloc::opj_calloc(1, size_of::<openjpeg::opj_image>()) as *mut openjpeg::opj_image
}

/// Original C function: `opj_image_create` (openjpeg/src/lib/openjp2/image.c:40).
pub unsafe fn opj_image_create(
    numcmpts: u32,
    cmptparms: *mut openjpeg::opj_image_comptparm,
    clrspc: OpjStubField,
) -> *mut openjpeg::opj_image {
    let mut compno: u32;

    let image =
        opj_malloc::opj_calloc(1, size_of::<openjpeg::opj_image>()) as *mut openjpeg::opj_image;
    if !image.is_null() {
        (*image).color_space = clrspc;
        (*image).numcomps = numcmpts;
        (*image).comps = opj_malloc::opj_calloc(
            (*image).numcomps as usize,
            size_of::<openjpeg::opj_image_comp>(),
        ) as *mut core::ffi::c_void;
        if (*image).comps.is_null() {
            opj_image_destroy(image);
            return ptr::null_mut();
        }

        compno = 0;
        while compno < numcmpts {
            let comp = ((*image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            let cmptparm = cmptparms.add(compno as usize);
            (*comp).dx = (*cmptparm).dx;
            (*comp).dy = (*cmptparm).dy;
            (*comp).w = (*cmptparm).w;
            (*comp).h = (*cmptparm).h;
            (*comp).x0 = (*cmptparm).x0;
            (*comp).y0 = (*cmptparm).y0;
            (*comp).prec = (*cmptparm).prec;
            (*comp).sgnd = (*cmptparm).sgnd;
            if (*comp).h != 0
                && ((*comp).w as usize) > usize::MAX / ((*comp).h as usize) / size_of::<OPJ_INT32>()
            {
                opj_image_destroy(image);
                return ptr::null_mut();
            }
            let data_size = ((*comp).w as usize)
                .wrapping_mul((*comp).h as usize)
                .wrapping_mul(size_of::<OPJ_INT32>());
            (*comp).data = opj_malloc::opj_aligned_malloc(data_size) as *mut core::ffi::c_void;
            if (*comp).data.is_null() {
                opj_image_destroy(image);
                return ptr::null_mut();
            }
            ptr::write_bytes((*comp).data as *mut u8, 0, data_size);
            compno += 1;
        }
    }

    image
}

/// Original C function: `opj_image_destroy` (openjpeg/src/lib/openjp2/image.c:91).
pub unsafe fn opj_image_destroy(image: *mut openjpeg::opj_image) {
    if !image.is_null() {
        if !(*image).comps.is_null() {
            let mut compno: u32;

            compno = 0;
            while compno < (*image).numcomps {
                let image_comp =
                    ((*image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
                if !(*image_comp).data.is_null() {
                    opj_malloc::opj_aligned_free((*image_comp).data as OpjStubField);
                }
                compno += 1;
            }
            opj_malloc::opj_free((*image).comps as OpjStubField);
        }

        if !(*image).icc_profile_buf.is_null() {
            opj_malloc::opj_free((*image).icc_profile_buf as OpjStubField);
        }

        opj_malloc::opj_free(image as OpjStubField);
    }
}

/// Original C function: `opj_image_comp_header_update` (openjpeg/src/lib/openjp2/image.c:121).
pub unsafe fn opj_image_comp_header_update(
    p_image_header: *mut openjpeg::opj_image,
    p_cp: *const j2k::opj_cp,
) {
    let mut i: u32;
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

    l_x0 = opj_intmath::opj_uint_max((*p_cp).tx0, (*p_image_header).x0);
    l_y0 = opj_intmath::opj_uint_max((*p_cp).ty0, (*p_image_header).y0);
    l_x1 = (*p_cp)
        .tx0
        .wrapping_add(((*p_cp).tw.wrapping_sub(1)).wrapping_mul((*p_cp).tdx));
    l_y1 = (*p_cp)
        .ty0
        .wrapping_add(((*p_cp).th.wrapping_sub(1)).wrapping_mul((*p_cp).tdy));
    l_x1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_x1, (*p_cp).tdx),
        (*p_image_header).x1,
    );
    l_y1 = opj_intmath::opj_uint_min(
        opj_intmath::opj_uint_adds(l_y1, (*p_cp).tdy),
        (*p_image_header).y1,
    );

    let mut l_img_comp = (*p_image_header).comps as *mut openjpeg::opj_image_comp;
    i = 0;
    while i < (*p_image_header).numcomps {
        l_comp_x0 = opj_intmath::opj_uint_ceildiv(l_x0, (*l_img_comp).dx);
        l_comp_y0 = opj_intmath::opj_uint_ceildiv(l_y0, (*l_img_comp).dy);
        l_comp_x1 = opj_intmath::opj_uint_ceildiv(l_x1, (*l_img_comp).dx);
        l_comp_y1 = opj_intmath::opj_uint_ceildiv(l_y1, (*l_img_comp).dy);
        l_width = opj_intmath::opj_uint_ceildivpow2(l_comp_x1 - l_comp_x0, (*l_img_comp).factor);
        l_height = opj_intmath::opj_uint_ceildivpow2(l_comp_y1 - l_comp_y0, (*l_img_comp).factor);
        (*l_img_comp).w = l_width;
        (*l_img_comp).h = l_height;
        (*l_img_comp).x0 = l_comp_x0;
        (*l_img_comp).y0 = l_comp_y0;
        l_img_comp = l_img_comp.add(1);
        i += 1;
    }
}

/// Original C function: `opj_copy_image_header` (openjpeg/src/lib/openjp2/image.c:164).
pub unsafe fn opj_copy_image_header(
    p_image_src: *const openjpeg::opj_image,
    p_image_dest: *mut openjpeg::opj_image,
) {
    let mut compno: u32;

    assert!(!p_image_src.is_null());
    assert!(!p_image_dest.is_null());

    (*p_image_dest).x0 = (*p_image_src).x0;
    (*p_image_dest).y0 = (*p_image_src).y0;
    (*p_image_dest).x1 = (*p_image_src).x1;
    (*p_image_dest).y1 = (*p_image_src).y1;

    if !(*p_image_dest).comps.is_null() {
        compno = 0;
        while compno < (*p_image_dest).numcomps {
            let image_comp =
                ((*p_image_dest).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            if !(*image_comp).data.is_null() {
                opj_malloc::opj_aligned_free((*image_comp).data as OpjStubField);
            }
            compno += 1;
        }
        opj_malloc::opj_free((*p_image_dest).comps as OpjStubField);
        (*p_image_dest).comps = ptr::null_mut();
    }

    (*p_image_dest).numcomps = (*p_image_src).numcomps;

    (*p_image_dest).comps = opj_malloc::opj_malloc(
        ((*p_image_dest).numcomps as usize).wrapping_mul(size_of::<openjpeg::opj_image_comp>()),
    ) as *mut core::ffi::c_void;
    if (*p_image_dest).comps.is_null() {
        (*p_image_dest).comps = ptr::null_mut();
        (*p_image_dest).numcomps = 0;
        return;
    }

    compno = 0;
    while compno < (*p_image_dest).numcomps {
        ptr::copy_nonoverlapping(
            ((*p_image_src).comps as *const openjpeg::opj_image_comp).add(compno as usize),
            ((*p_image_dest).comps as *mut openjpeg::opj_image_comp).add(compno as usize),
            1,
        );
        (*((*p_image_dest).comps as *mut openjpeg::opj_image_comp).add(compno as usize)).data =
            ptr::null_mut();
        compno += 1;
    }

    (*p_image_dest).color_space = (*p_image_src).color_space;
    (*p_image_dest).icc_profile_len = (*p_image_src).icc_profile_len;

    if (*p_image_dest).icc_profile_len != 0 {
        (*p_image_dest).icc_profile_buf =
            opj_malloc::opj_malloc((*p_image_dest).icc_profile_len as usize)
                as *mut core::ffi::c_void;
        if (*p_image_dest).icc_profile_buf.is_null() {
            (*p_image_dest).icc_profile_buf = ptr::null_mut();
            (*p_image_dest).icc_profile_len = 0;
            return;
        }
        ptr::copy_nonoverlapping(
            (*p_image_src).icc_profile_buf as *const u8,
            (*p_image_dest).icc_profile_buf as *mut u8,
            (*p_image_src).icc_profile_len as usize,
        );
    } else {
        (*p_image_dest).icc_profile_buf = ptr::null_mut();
    }
}

/// Original C function: `opj_image_tile_create` (openjpeg/src/lib/openjp2/image.c:228).
pub unsafe fn opj_image_tile_create(
    numcmpts: u32,
    cmptparms: *mut openjpeg::opj_image_comptparm,
    clrspc: OpjStubField,
) -> *mut openjpeg::opj_image {
    let mut compno: u32;

    let image =
        opj_malloc::opj_calloc(1, size_of::<openjpeg::opj_image>()) as *mut openjpeg::opj_image;
    if !image.is_null() {
        (*image).color_space = clrspc;
        (*image).numcomps = numcmpts;

        (*image).comps = opj_malloc::opj_calloc(
            (*image).numcomps as usize,
            size_of::<openjpeg::opj_image_comp>(),
        ) as *mut core::ffi::c_void;
        if (*image).comps.is_null() {
            opj_image_destroy(image);
            return ptr::null_mut();
        }

        compno = 0;
        while compno < numcmpts {
            let comp = ((*image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            let cmptparm = cmptparms.add(compno as usize);
            (*comp).dx = (*cmptparm).dx;
            (*comp).dy = (*cmptparm).dy;
            (*comp).w = (*cmptparm).w;
            (*comp).h = (*cmptparm).h;
            (*comp).x0 = (*cmptparm).x0;
            (*comp).y0 = (*cmptparm).y0;
            (*comp).prec = (*cmptparm).prec;
            (*comp).sgnd = (*cmptparm).sgnd;
            (*comp).data = ptr::null_mut();
            compno += 1;
        }
    }

    image
}
