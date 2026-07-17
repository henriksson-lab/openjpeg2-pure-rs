use super::*;
use core::{mem::size_of, ptr};

const OPJ_TRUE: OPJ_BOOL = 1;
const OPJ_FALSE: OPJ_BOOL = 0;
const OPJ_PROFILE_CINEMA_4K: OPJ_UINT16 = 0x0004;
const OPJ_PROG_UNKNOWN: OpjStubField = (-1_isize) as OpjStubField;
const J2K_CP_CSTY_SOP: OPJ_UINT32 = 0x02;
const J2K_CP_CSTY_EPH: OPJ_UINT32 = 0x04;
const J2K_CCP_CBLKSTY_LAZY: OPJ_UINT32 = 0x01;
const J2K_CCP_CBLKSTY_TERMALL: OPJ_UINT32 = 0x04;
const J2K_CCP_CBLKSTY_HT: OPJ_UINT32 = 0x40;
const OPJ_J2K_DEFAULT_NB_SEGS: OPJ_UINT32 = 10;
const THRESH_CALC: OpjStubField = 0;
const FINAL_PASS: OpjStubField = 1;

// Translation scaffold for OpenJPEG core module `t2`.

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_t2 {
    /// C type: `opj_image_t *`
    pub image: *mut openjpeg::opj_image,
    /// C type: `opj_cp_t *`
    pub cp: *mut j2k::opj_cp,
}

/// Original C function: `opj_t2_putcommacode` (openjpeg/src/lib/openjp2/t2.c:167).
pub unsafe fn opj_t2_putcommacode(bio: *mut bio::opj_bio, mut n: OPJ_INT32) {
    n -= 1;
    while n >= 0 {
        bio::opj_bio_putbit(bio as OpjStubField, 1);
        n -= 1;
    }
    bio::opj_bio_putbit(bio as OpjStubField, 0);
}

/// Original C function: `opj_t2_getcommacode` (openjpeg/src/lib/openjp2/t2.c:175).
pub unsafe fn opj_t2_getcommacode(bio: *mut bio::opj_bio) -> OPJ_UINT32 {
    let mut n = 0;
    while bio::opj_bio_read(bio as OpjStubField, 1) != 0 {
        n += 1;
    }
    n
}

/// Original C function: `opj_t2_putnumpasses` (openjpeg/src/lib/openjp2/t2.c:184).
pub unsafe fn opj_t2_putnumpasses(bio: *mut bio::opj_bio, n: OPJ_UINT32) {
    if n == 1 {
        bio::opj_bio_putbit(bio as OpjStubField, 0);
    } else if n == 2 {
        bio::opj_bio_write(bio as OpjStubField, 2, 2);
    } else if n <= 5 {
        bio::opj_bio_write(bio as OpjStubField, 0xc | (n - 3), 4);
    } else if n <= 36 {
        bio::opj_bio_write(bio as OpjStubField, 0x1e0 | (n - 6), 9);
    } else if n <= 164 {
        bio::opj_bio_write(bio as OpjStubField, 0xff80 | (n - 37), 16);
    }
}

/// Original C function: `opj_t2_getnumpasses` (openjpeg/src/lib/openjp2/t2.c:199).
pub unsafe fn opj_t2_getnumpasses(bio: *mut bio::opj_bio) -> OPJ_UINT32 {
    let mut n;
    if bio::opj_bio_read(bio as OpjStubField, 1) == 0 {
        return 1;
    }
    if bio::opj_bio_read(bio as OpjStubField, 1) == 0 {
        return 2;
    }
    n = bio::opj_bio_read(bio as OpjStubField, 2);
    if n != 3 {
        return 3 + n;
    }
    n = bio::opj_bio_read(bio as OpjStubField, 5);
    if n != 31 {
        return 6 + n;
    }
    37 + bio::opj_bio_read(bio as OpjStubField, 7)
}

/// Original C function: `opj_t2_encode_packets` (openjpeg/src/lib/openjp2/t2.c:219).
pub unsafe fn opj_t2_encode_packets(
    p_t2: *mut opj_t2,
    p_tile_no: OPJ_UINT32,
    p_tile: *mut tcd::opj_tcd_tile,
    p_maxlayers: OPJ_UINT32,
    p_dest: *mut OPJ_BYTE,
    p_data_written: *mut OPJ_UINT32,
    mut p_max_len: OPJ_UINT32,
    cstr_info: *mut openjpeg::opj_codestream_info,
    p_marker_info: *mut tcd::opj_tcd_marker_info,
    p_tp_num: OPJ_UINT32,
    p_tp_pos: OPJ_INT32,
    p_pino: OPJ_UINT32,
    p_t2_mode: OpjStubField,
    p_manager: *mut event::opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_current_data = p_dest;
    let mut l_nb_bytes: OPJ_UINT32;
    let l_image = (*p_t2).image;
    let l_cp = (*p_t2).cp;
    let l_tcp = ((*l_cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    let pocno = if (*l_cp).rsiz == OPJ_PROFILE_CINEMA_4K {
        2
    } else {
        1
    };
    let l_enc = &raw const (*l_cp).m_specific_param.m_enc;
    let l_max_comp = if (*l_enc).m_max_comp_size > 0 {
        (*l_image).numcomps
    } else {
        1
    };
    let l_nb_pocs = (*l_tcp).numpocs + 1;

    let l_pi = pi::opj_pi_initialise_encode(
        l_image as OpjStubField,
        l_cp as OpjStubField,
        p_tile_no,
        p_t2_mode,
        p_manager as OpjStubField,
    ) as *mut pi::opj_pi_iterator;
    if l_pi.is_null() {
        return OPJ_FALSE;
    }

    *p_data_written = 0;

    if p_t2_mode == THRESH_CALC {
        let mut compno = 0;
        while compno < l_max_comp {
            let mut l_comp_len = 0;
            let mut l_current_pi = l_pi;
            let mut poc = 0;
            while poc < pocno {
                let l_tp_num = compno;
                pi::opj_pi_create_encode(
                    l_pi as OpjStubField,
                    l_cp as OpjStubField,
                    p_tile_no,
                    poc,
                    l_tp_num,
                    p_tp_pos,
                    p_t2_mode,
                );

                if (*l_current_pi).poc.prg == OPJ_PROG_UNKNOWN {
                    pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
                    return OPJ_FALSE;
                }
                while pi::opj_pi_next(l_current_pi as OpjStubField) != 0 {
                    if (*l_current_pi).layno < p_maxlayers {
                        l_nb_bytes = 0;
                        if opj_t2_encode_packet(
                            p_tile_no,
                            p_tile,
                            l_tcp,
                            l_current_pi,
                            l_current_data,
                            &mut l_nb_bytes,
                            p_max_len,
                            cstr_info,
                            p_t2_mode,
                            p_manager,
                        ) == 0
                        {
                            pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
                            return OPJ_FALSE;
                        }
                        l_comp_len += l_nb_bytes;
                        l_current_data = l_current_data.add(l_nb_bytes as usize);
                        p_max_len -= l_nb_bytes;
                        *p_data_written += l_nb_bytes;
                    }
                }
                if (*l_enc).m_max_comp_size != 0 && l_comp_len > (*l_enc).m_max_comp_size {
                    pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
                    return OPJ_FALSE;
                }
                l_current_pi = l_current_pi.add(1);
                poc += 1;
            }
            compno += 1;
        }
    } else {
        pi::opj_pi_create_encode(
            l_pi as OpjStubField,
            l_cp as OpjStubField,
            p_tile_no,
            p_pino,
            p_tp_num,
            p_tp_pos,
            p_t2_mode,
        );

        let l_current_pi = l_pi.add(p_pino as usize);
        if (*l_current_pi).poc.prg == OPJ_PROG_UNKNOWN {
            pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
            return OPJ_FALSE;
        }

        if !p_marker_info.is_null() && (*p_marker_info).need_plt != 0 {
            assert!((*p_marker_info).packet_count == 0);
            assert!((*p_marker_info).p_packet_size.is_null());
            (*p_marker_info).p_packet_size = opj_malloc::opj_malloc(
                pi::opj_get_encoding_packet_count(
                    l_image as OpjStubField,
                    l_cp as OpjStubField,
                    p_tile_no,
                ) as usize
                    * size_of::<OPJ_UINT32>(),
            ) as *mut OPJ_UINT32;
            if (*p_marker_info).p_packet_size.is_null() {
                pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
                return OPJ_FALSE;
            }
        }

        while pi::opj_pi_next(l_current_pi as OpjStubField) != 0 {
            if (*l_current_pi).layno < p_maxlayers {
                l_nb_bytes = 0;
                if opj_t2_encode_packet(
                    p_tile_no,
                    p_tile,
                    l_tcp,
                    l_current_pi,
                    l_current_data,
                    &mut l_nb_bytes,
                    p_max_len,
                    cstr_info,
                    p_t2_mode,
                    p_manager,
                ) == 0
                {
                    pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
                    return OPJ_FALSE;
                }

                l_current_data = l_current_data.add(l_nb_bytes as usize);
                p_max_len -= l_nb_bytes;
                *p_data_written += l_nb_bytes;

                if !p_marker_info.is_null() && (*p_marker_info).need_plt != 0 {
                    *((*p_marker_info).p_packet_size as *mut OPJ_UINT32)
                        .add((*p_marker_info).packet_count as usize) = l_nb_bytes;
                    (*p_marker_info).packet_count += 1;
                }

                if !cstr_info.is_null() {
                    if (*cstr_info).index_write != 0 {
                        let info_tl = ((*cstr_info).tile as *mut openjpeg::opj_tile_info)
                            .add(p_tile_no as usize);
                        let info_pk = ((*info_tl).packet as *mut openjpeg::opj_packet_info)
                            .add((*cstr_info).packno as usize);
                        if (*cstr_info).packno == 0 {
                            (*info_pk).start_pos = ((*info_tl).end_header + 1) as OPJ_OFF_T;
                        } else {
                            let prev = ((*info_tl).packet as *mut openjpeg::opj_packet_info)
                                .add((*cstr_info).packno as usize - 1);
                            if (((*l_enc).m_tp_on | (*l_tcp).poc) != 0) && (*info_pk).start_pos != 0
                            {
                                (*info_pk).start_pos = (*info_pk).start_pos;
                            } else {
                                (*info_pk).start_pos = (*prev).end_pos + 1;
                            }
                        }
                        (*info_pk).end_pos = (*info_pk).start_pos + l_nb_bytes as OPJ_OFF_T - 1;
                        (*info_pk).end_ph_pos += (*info_pk).start_pos - 1;
                    }
                    (*cstr_info).packno += 1;
                }
                (*p_tile).packno += 1;
            }
        }
    }

    pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
    OPJ_TRUE
}

/// Original C function: `opj_null_jas_fprintf` (openjpeg/src/lib/openjp2/t2.c:385).
pub unsafe fn opj_null_jas_fprintf(file: *mut core::ffi::c_void, format: *const i8) {
    let _ = file;
    let _ = format;
}

/// Original C function: `opj_t2_decode_packets` (openjpeg/src/lib/openjp2/t2.c:393).
pub unsafe fn opj_t2_decode_packets(
    tcd: *mut tcd::opj_tcd,
    p_t2: *mut opj_t2,
    p_tile_no: OPJ_UINT32,
    p_tile: *mut tcd::opj_tcd_tile,
    p_src: *mut OPJ_BYTE,
    p_data_read: *mut OPJ_UINT32,
    mut p_max_len: OPJ_UINT32,
    p_cstr_index: *mut openjpeg::opj_codestream_info_v2,
    p_manager: *mut event::opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_current_data = p_src;
    let l_image = (*p_t2).image;
    let l_cp = (*p_t2).cp;
    let l_tcp = ((*(*p_t2).cp).tcps as *mut j2k::opj_tcp).add(p_tile_no as usize);
    let l_nb_pocs = (*l_tcp).numpocs + 1;
    let l_pack_info = ptr::null_mut();
    let _ = p_cstr_index;

    let l_pi = pi::opj_pi_create_decode(
        l_image as OpjStubField,
        l_cp as OpjStubField,
        p_tile_no,
        p_manager as OpjStubField,
    ) as *mut pi::opj_pi_iterator;
    if l_pi.is_null() {
        return OPJ_FALSE;
    }

    let mut l_current_pi = l_pi;
    let mut pino = 0;
    while pino <= (*l_tcp).numpocs {
        let mut l_img_comp: *mut openjpeg::opj_image_comp;
        let first_pass_failed =
            opj_malloc::opj_malloc((*l_image).numcomps as usize * size_of::<OPJ_BOOL>())
                as *mut OPJ_BOOL;

        if (*l_current_pi).poc.prg == OPJ_PROG_UNKNOWN {
            pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
            return OPJ_FALSE;
        }
        if first_pass_failed.is_null() {
            pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
            return OPJ_FALSE;
        }
        ptr::write_bytes(
            first_pass_failed,
            OPJ_TRUE as u8,
            (*l_image).numcomps as usize,
        );

        while pi::opj_pi_next(l_current_pi as OpjStubField) != 0 {
            let mut skip_packet;

            if (*l_current_pi).layno >= (*l_tcp).num_layers_to_decode {
                skip_packet = OPJ_TRUE;
            } else {
                let tilec = ((*p_tile).comps as *mut tcd::opj_tcd_tilecomp)
                    .add((*l_current_pi).compno as usize);
                if (*l_current_pi).resno >= (*tilec).minimum_num_resolutions {
                    skip_packet = OPJ_TRUE;
                } else {
                    let res = ((*tilec).resolutions as *mut tcd::opj_tcd_resolution)
                        .add((*l_current_pi).resno as usize);
                    skip_packet = OPJ_TRUE;
                    let mut bandno = 0;
                    while bandno < (*res).numbands {
                        let band = ((*res).bands.as_mut_ptr()).add(bandno as usize);
                        let prec = ((*band).precincts as *mut tcd::opj_tcd_precinct)
                            .add((*l_current_pi).precno as usize);
                        if tcd::opj_tcd_is_subband_area_of_interest(
                            tcd as OpjStubField,
                            (*l_current_pi).compno,
                            (*l_current_pi).resno,
                            (*band).bandno,
                            (*prec).x0 as OPJ_UINT32,
                            (*prec).y0 as OPJ_UINT32,
                            (*prec).x1 as OPJ_UINT32,
                            (*prec).y1 as OPJ_UINT32,
                        ) != 0
                        {
                            skip_packet = OPJ_FALSE;
                            break;
                        }
                        bandno += 1;
                    }
                }
            }

            let mut l_nb_bytes_read = 0;
            if skip_packet == 0 {
                *first_pass_failed.add((*l_current_pi).compno as usize) = OPJ_FALSE;
                if opj_t2_decode_packet(
                    p_t2,
                    p_tile,
                    l_tcp,
                    l_current_pi,
                    l_current_data,
                    &mut l_nb_bytes_read,
                    p_max_len,
                    l_pack_info,
                    p_manager,
                ) == 0
                {
                    pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
                    opj_malloc::opj_free(first_pass_failed as OpjStubField);
                    return OPJ_FALSE;
                }
                l_img_comp = ((*l_image).comps as *mut openjpeg::opj_image_comp)
                    .add((*l_current_pi).compno as usize);
                (*l_img_comp).resno_decoded =
                    opj_intmath::opj_uint_max((*l_current_pi).resno, (*l_img_comp).resno_decoded);
            } else if opj_t2_skip_packet(
                p_t2,
                p_tile,
                l_tcp,
                l_current_pi,
                l_current_data,
                &mut l_nb_bytes_read,
                p_max_len,
                l_pack_info,
                p_manager,
            ) == 0
            {
                pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
                opj_malloc::opj_free(first_pass_failed as OpjStubField);
                return OPJ_FALSE;
            }

            if *first_pass_failed.add((*l_current_pi).compno as usize) != 0 {
                l_img_comp = ((*l_image).comps as *mut openjpeg::opj_image_comp)
                    .add((*l_current_pi).compno as usize);
                if (*l_img_comp).resno_decoded == 0 {
                    let tilec = ((*p_tile).comps as *mut tcd::opj_tcd_tilecomp)
                        .add((*l_current_pi).compno as usize);
                    (*l_img_comp).resno_decoded = (*tilec).minimum_num_resolutions - 1;
                }
            }

            l_current_data = l_current_data.add(l_nb_bytes_read as usize);
            p_max_len -= l_nb_bytes_read;
        }
        l_current_pi = l_current_pi.add(1);
        opj_malloc::opj_free(first_pass_failed as OpjStubField);
        pino += 1;
    }

    pi::opj_pi_destroy(l_pi as OpjStubField, l_nb_pocs);
    *p_data_read = l_current_data.offset_from(p_src) as OPJ_UINT32;
    OPJ_TRUE
}

/// Original C function: `opj_t2_create` (openjpeg/src/lib/openjp2/t2.c:599).
pub unsafe fn opj_t2_create(
    p_image: *mut openjpeg::opj_image,
    p_cp: *mut j2k::opj_cp,
) -> *mut opj_t2 {
    let l_t2 = opj_malloc::opj_calloc(1, size_of::<opj_t2>()) as *mut opj_t2;
    if l_t2.is_null() {
        return ptr::null_mut();
    }
    (*l_t2).image = p_image;
    (*l_t2).cp = p_cp;
    l_t2
}

/// Original C function: `opj_t2_destroy` (openjpeg/src/lib/openjp2/t2.c:613).
pub unsafe fn opj_t2_destroy(t2: *mut opj_t2) {
    if !t2.is_null() {
        opj_malloc::opj_free(t2 as OpjStubField);
    }
}

/// Original C function: `opj_t2_decode_packet` (openjpeg/src/lib/openjp2/t2.c:620).
pub unsafe fn opj_t2_decode_packet(
    p_t2: *mut opj_t2,
    p_tile: *mut tcd::opj_tcd_tile,
    p_tcp: *mut j2k::opj_tcp,
    p_pi: *mut pi::opj_pi_iterator,
    mut p_src: *mut OPJ_BYTE,
    p_data_read: *mut OPJ_UINT32,
    mut p_max_length: OPJ_UINT32,
    p_pack_info: *mut openjpeg::opj_packet_info,
    p_manager: *mut event::opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_read_data = OPJ_FALSE;
    let mut l_nb_bytes_read = 0;
    let mut l_nb_total_bytes_read = 0;

    *p_data_read = 0;

    if opj_t2_read_packet_header(
        p_t2,
        p_tile,
        p_tcp,
        p_pi,
        &mut l_read_data,
        p_src,
        &mut l_nb_bytes_read,
        p_max_length,
        p_pack_info,
        p_manager,
    ) == 0
    {
        return OPJ_FALSE;
    }

    p_src = p_src.add(l_nb_bytes_read as usize);
    l_nb_total_bytes_read += l_nb_bytes_read;
    p_max_length -= l_nb_bytes_read;

    if l_read_data != 0 {
        l_nb_bytes_read = 0;
        if opj_t2_read_packet_data(
            p_t2,
            p_tile,
            p_pi,
            p_src,
            &mut l_nb_bytes_read,
            p_max_length,
            p_pack_info,
            p_manager,
        ) == 0
        {
            return OPJ_FALSE;
        }
        l_nb_total_bytes_read += l_nb_bytes_read;
    }

    *p_data_read = l_nb_total_bytes_read;
    OPJ_TRUE
}

/// Original C function: `opj_t2_encode_packet` (openjpeg/src/lib/openjp2/t2.c:662).
pub unsafe fn opj_t2_encode_packet(
    tileno: OPJ_UINT32,
    tile: *mut tcd::opj_tcd_tile,
    tcp: *mut j2k::opj_tcp,
    pi: *mut pi::opj_pi_iterator,
    dest: *mut OPJ_BYTE,
    p_data_written: *mut OPJ_UINT32,
    mut length: OPJ_UINT32,
    cstr_info: *mut openjpeg::opj_codestream_info,
    p_t2_mode: OpjStubField,
    p_manager: *mut event::opj_event_mgr,
) -> OPJ_BOOL {
    let mut c = dest;
    let compno = (*pi).compno;
    let resno = (*pi).resno;
    let precno = (*pi).precno;
    let layno = (*pi).layno;
    let tilec = ((*tile).comps as *mut tcd::opj_tcd_tilecomp).add(compno as usize);
    let res = ((*tilec).resolutions as *mut tcd::opj_tcd_resolution).add(resno as usize);
    let packet_empty = OPJ_FALSE;

    if ((*tcp).csty & J2K_CP_CSTY_SOP) != 0 {
        if length < 6 {
            if p_t2_mode == FINAL_PASS {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    b"opj_t2_encode_packet(): insufficient output buffer\n\0".as_ptr() as *const i8,
                );
            }
            return OPJ_FALSE;
        }
        *c.add(0) = 255;
        *c.add(1) = 145;
        *c.add(2) = 0;
        *c.add(3) = 4;
        *c.add(4) = (((*tile).packno >> 8) & 0xff) as OPJ_BYTE;
        *c.add(5) = ((*tile).packno & 0xff) as OPJ_BYTE;
        c = c.add(6);
        length -= 6;
    }

    if layno == 0 {
        let mut band = (*res).bands.as_mut_ptr();
        let mut bandno = 0;
        while bandno < (*res).numbands {
            if tcd::opj_tcd_is_band_empty(band as OpjStubField) == 0 {
                if precno >= (*res).pw * (*res).ph {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        b"opj_t2_encode_packet(): invalid precinct\n\0".as_ptr() as *const i8,
                    );
                    return OPJ_FALSE;
                }
                let prc = ((*band).precincts as *mut tcd::opj_tcd_precinct).add(precno as usize);
                tgt::opj_tgt_reset((*prc).incltree as OpjStubField);
                tgt::opj_tgt_reset((*prc).imsbtree as OpjStubField);
                let l_nb_blocks = (*prc).cw * (*prc).ch;
                let mut cblk = (*prc).cblks as *mut tcd::opj_tcd_cblk_enc;
                let mut cblkno = 0;
                while cblkno < l_nb_blocks {
                    (*cblk).numpasses = 0;
                    tgt::opj_tgt_setvalue(
                        (*prc).imsbtree as OpjStubField,
                        cblkno,
                        (*band).numbps - (*cblk).numbps as OPJ_INT32,
                    );
                    cblk = cblk.add(1);
                    cblkno += 1;
                }
            }
            band = band.add(1);
            bandno += 1;
        }
    }

    let bio = bio::opj_bio_create() as *mut bio::opj_bio;
    if bio.is_null() {
        return OPJ_FALSE;
    }
    bio::opj_bio_init_enc(bio as OpjStubField, c as OpjStubField, length);
    bio::opj_bio_putbit(bio as OpjStubField, if packet_empty != 0 { 0 } else { 1 });

    let mut band = (*res).bands.as_mut_ptr();
    let mut bandno = 0;
    while packet_empty == 0 && bandno < (*res).numbands {
        if tcd::opj_tcd_is_band_empty(band as OpjStubField) == 0 {
            if precno >= (*res).pw * (*res).ph {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    b"opj_t2_encode_packet(): invalid precinct\n\0".as_ptr() as *const i8,
                );
                bio::opj_bio_destroy(bio as OpjStubField);
                return OPJ_FALSE;
            }
            let prc = ((*band).precincts as *mut tcd::opj_tcd_precinct).add(precno as usize);
            let l_nb_blocks = (*prc).cw * (*prc).ch;
            let mut cblk = (*prc).cblks as *mut tcd::opj_tcd_cblk_enc;
            let mut cblkno = 0;
            while cblkno < l_nb_blocks {
                let layer = ((*cblk).layers as *mut tcd::opj_tcd_layer).add(layno as usize);
                if (*cblk).numpasses == 0 && (*layer).numpasses != 0 {
                    tgt::opj_tgt_setvalue(
                        (*prc).incltree as OpjStubField,
                        cblkno,
                        layno as OPJ_INT32,
                    );
                }
                cblk = cblk.add(1);
                cblkno += 1;
            }

            cblk = (*prc).cblks as *mut tcd::opj_tcd_cblk_enc;
            cblkno = 0;
            while cblkno < l_nb_blocks {
                let layer = ((*cblk).layers as *mut tcd::opj_tcd_layer).add(layno as usize);
                let mut increment = 0;
                let mut nump = 0;
                let mut len = 0;

                if (*cblk).numpasses == 0 {
                    tgt::opj_tgt_encode(
                        bio,
                        (*prc).incltree as OpjStubField,
                        cblkno,
                        (layno + 1) as OPJ_INT32,
                    );
                } else {
                    bio::opj_bio_putbit(
                        bio as OpjStubField,
                        ((*layer).numpasses != 0) as OPJ_UINT32,
                    );
                }

                if (*layer).numpasses == 0 {
                    cblk = cblk.add(1);
                    cblkno += 1;
                    continue;
                }

                if (*cblk).numpasses == 0 {
                    (*cblk).numlenbits = 3;
                    tgt::opj_tgt_encode(bio, (*prc).imsbtree as OpjStubField, cblkno, 999);
                }

                opj_t2_putnumpasses(bio, (*layer).numpasses);
                let l_nb_passes = (*cblk).numpasses + (*layer).numpasses;
                let mut pass =
                    ((*cblk).passes as *mut tcd::opj_tcd_pass).add((*cblk).numpasses as usize);
                let mut passno = (*cblk).numpasses;
                while passno < l_nb_passes {
                    nump += 1;
                    len += (*pass).len;
                    if (*pass).term != 0 || passno == ((*cblk).numpasses + (*layer).numpasses) - 1 {
                        increment = opj_intmath::opj_int_max(
                            increment as OPJ_INT32,
                            opj_intmath::opj_int_floorlog2(len as OPJ_INT32) + 1
                                - ((*cblk).numlenbits as OPJ_INT32
                                    + opj_intmath::opj_int_floorlog2(nump as OPJ_INT32)),
                        ) as OPJ_UINT32;
                        len = 0;
                        nump = 0;
                    }
                    pass = pass.add(1);
                    passno += 1;
                }
                opj_t2_putcommacode(bio, increment as OPJ_INT32);
                (*cblk).numlenbits += increment;

                pass = ((*cblk).passes as *mut tcd::opj_tcd_pass).add((*cblk).numpasses as usize);
                passno = (*cblk).numpasses;
                while passno < l_nb_passes {
                    nump += 1;
                    len += (*pass).len;
                    if (*pass).term != 0 || passno == ((*cblk).numpasses + (*layer).numpasses) - 1 {
                        bio::opj_bio_write(
                            bio as OpjStubField,
                            len,
                            (*cblk).numlenbits
                                + opj_intmath::opj_int_floorlog2(nump as OPJ_INT32) as OPJ_UINT32,
                        );
                        len = 0;
                        nump = 0;
                    }
                    pass = pass.add(1);
                    passno += 1;
                }
                cblk = cblk.add(1);
                cblkno += 1;
            }
        }
        band = band.add(1);
        bandno += 1;
    }

    if bio::opj_bio_flush(bio as OpjStubField) == 0 {
        bio::opj_bio_destroy(bio as OpjStubField);
        return OPJ_FALSE;
    }
    let l_nb_bytes = bio::opj_bio_numbytes(bio as OpjStubField) as OPJ_UINT32;
    c = c.add(l_nb_bytes as usize);
    length -= l_nb_bytes;
    bio::opj_bio_destroy(bio as OpjStubField);

    if ((*tcp).csty & J2K_CP_CSTY_EPH) != 0 {
        if length < 2 {
            if p_t2_mode == FINAL_PASS {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    b"opj_t2_encode_packet(): insufficient output buffer\n\0".as_ptr() as *const i8,
                );
            }
            return OPJ_FALSE;
        }
        *c.add(0) = 255;
        *c.add(1) = 146;
        c = c.add(2);
        length -= 2;
    }

    if !cstr_info.is_null() && (*cstr_info).index_write != 0 {
        let info_tl = ((*cstr_info).tile as *mut openjpeg::opj_tile_info).add(tileno as usize);
        let info_pk =
            ((*info_tl).packet as *mut openjpeg::opj_packet_info).add((*cstr_info).packno as usize);
        (*info_pk).end_ph_pos = c.offset_from(dest) as OPJ_OFF_T;
    }

    band = (*res).bands.as_mut_ptr();
    bandno = 0;
    while packet_empty == 0 && bandno < (*res).numbands {
        if tcd::opj_tcd_is_band_empty(band as OpjStubField) == 0 {
            let prc = ((*band).precincts as *mut tcd::opj_tcd_precinct).add(precno as usize);
            let l_nb_blocks = (*prc).cw * (*prc).ch;
            let mut cblk = (*prc).cblks as *mut tcd::opj_tcd_cblk_enc;
            let mut cblkno = 0;
            while cblkno < l_nb_blocks {
                let layer = ((*cblk).layers as *mut tcd::opj_tcd_layer).add(layno as usize);
                if (*layer).numpasses == 0 {
                    cblk = cblk.add(1);
                    cblkno += 1;
                    continue;
                }
                if (*layer).len > length {
                    if p_t2_mode == FINAL_PASS {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            b"opj_t2_encode_packet(): insufficient output buffer\n\0".as_ptr()
                                as *const i8,
                        );
                    }
                    return OPJ_FALSE;
                }
                if p_t2_mode == FINAL_PASS {
                    ptr::copy_nonoverlapping(
                        (*layer).data as *const OPJ_BYTE,
                        c,
                        (*layer).len as usize,
                    );
                }
                (*cblk).numpasses += (*layer).numpasses;
                c = c.add((*layer).len as usize);
                length -= (*layer).len;

                if !cstr_info.is_null() && (*cstr_info).index_write != 0 {
                    let info_tl =
                        ((*cstr_info).tile as *mut openjpeg::opj_tile_info).add(tileno as usize);
                    let info_pk = ((*info_tl).packet as *mut openjpeg::opj_packet_info)
                        .add((*cstr_info).packno as usize);
                    (*info_pk).disto += (*layer).disto;
                    if (*cstr_info).d_max < (*info_pk).disto {
                        (*cstr_info).d_max = (*info_pk).disto;
                    }
                }
                cblk = cblk.add(1);
                cblkno += 1;
            }
        }
        band = band.add(1);
        bandno += 1;
    }

    assert!(c >= dest);
    *p_data_written += c.offset_from(dest) as OPJ_UINT32;
    OPJ_TRUE
}

/// Original C function: `opj_t2_skip_packet` (openjpeg/src/lib/openjp2/t2.c:1008).
pub unsafe fn opj_t2_skip_packet(
    p_t2: *mut opj_t2,
    p_tile: *mut tcd::opj_tcd_tile,
    p_tcp: *mut j2k::opj_tcp,
    p_pi: *mut pi::opj_pi_iterator,
    mut p_src: *mut OPJ_BYTE,
    p_data_read: *mut OPJ_UINT32,
    mut p_max_length: OPJ_UINT32,
    p_pack_info: *mut openjpeg::opj_packet_info,
    p_manager: *mut event::opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_read_data = OPJ_FALSE;
    let mut l_nb_bytes_read = 0;
    let mut l_nb_total_bytes_read = 0;

    *p_data_read = 0;
    if opj_t2_read_packet_header(
        p_t2,
        p_tile,
        p_tcp,
        p_pi,
        &mut l_read_data,
        p_src,
        &mut l_nb_bytes_read,
        p_max_length,
        p_pack_info,
        p_manager,
    ) == 0
    {
        return OPJ_FALSE;
    }

    p_src = p_src.add(l_nb_bytes_read as usize);
    let _ = p_src;
    l_nb_total_bytes_read += l_nb_bytes_read;
    p_max_length -= l_nb_bytes_read;

    if l_read_data != 0 {
        l_nb_bytes_read = 0;
        if opj_t2_skip_packet_data(
            p_t2,
            p_tile,
            p_pi,
            &mut l_nb_bytes_read,
            p_max_length,
            p_pack_info,
            p_manager,
        ) == 0
        {
            return OPJ_FALSE;
        }
        l_nb_total_bytes_read += l_nb_bytes_read;
    }
    *p_data_read = l_nb_total_bytes_read;
    OPJ_TRUE
}

/// Original C function: `opj_t2_read_packet_header` (openjpeg/src/lib/openjp2/t2.c:1050).
pub unsafe fn opj_t2_read_packet_header(
    p_t2: *mut opj_t2,
    p_tile: *mut tcd::opj_tcd_tile,
    p_tcp: *mut j2k::opj_tcp,
    p_pi: *mut pi::opj_pi_iterator,
    p_is_data_present: *mut OPJ_BOOL,
    p_src_data: *mut OPJ_BYTE,
    p_data_read: *mut OPJ_UINT32,
    p_max_length: OPJ_UINT32,
    p_pack_info: *mut openjpeg::opj_packet_info,
    p_manager: *mut event::opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_current_data = p_src_data;
    let l_cp = (*p_t2).cp;
    let l_res = ((*((*p_tile).comps as *mut tcd::opj_tcd_tilecomp).add((*p_pi).compno as usize))
        .resolutions as *mut tcd::opj_tcd_resolution)
        .add((*p_pi).resno as usize);

    if (*p_pi).layno == 0 {
        let mut l_band = (*l_res).bands.as_mut_ptr();
        let mut bandno = 0;
        while bandno < (*l_res).numbands {
            if tcd::opj_tcd_is_band_empty(l_band as OpjStubField) == 0 {
                if !((*p_pi).precno
                    < ((*l_band).precincts_data_size as usize / size_of::<tcd::opj_tcd_precinct>())
                        as OPJ_UINT32)
                {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        b"Invalid precinct\n\0".as_ptr() as *const i8,
                    );
                    return OPJ_FALSE;
                }
                let l_prc = ((*l_band).precincts as *mut tcd::opj_tcd_precinct)
                    .add((*p_pi).precno as usize);
                tgt::opj_tgt_reset((*l_prc).incltree as OpjStubField);
                tgt::opj_tgt_reset((*l_prc).imsbtree as OpjStubField);
                let mut l_cblk = (*l_prc).cblks as *mut tcd::opj_tcd_cblk_dec;
                let l_nb_code_blocks = (*l_prc).cw * (*l_prc).ch;
                let mut cblkno = 0;
                while cblkno < l_nb_code_blocks {
                    (*l_cblk).numsegs = 0;
                    (*l_cblk).real_num_segs = 0;
                    l_cblk = l_cblk.add(1);
                    cblkno += 1;
                }
            }
            l_band = l_band.add(1);
            bandno += 1;
        }
    }

    if ((*p_tcp).csty & J2K_CP_CSTY_SOP) != 0 {
        if p_max_length < 6 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                b"Not enough space for expected SOP marker\n\0".as_ptr() as *const i8,
            );
        } else if *l_current_data != 0xff || *l_current_data.add(1) != 0x91 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                b"Expected SOP marker\n\0".as_ptr() as *const i8,
            );
        } else {
            l_current_data = l_current_data.add(6);
        }
    }

    let l_bio = bio::opj_bio_create() as *mut bio::opj_bio;
    if l_bio.is_null() {
        return OPJ_FALSE;
    }

    let mut l_remaining_length;
    let l_header_data_start: *mut *mut OPJ_BYTE;
    let l_modified_length_ptr: *mut OPJ_UINT32;
    let mut l_header_data: *mut OPJ_BYTE;
    if (*l_cp).ppm == 1 {
        l_header_data_start = &mut (*l_cp).ppm_data as *mut _ as *mut *mut OPJ_BYTE;
        l_header_data = *l_header_data_start;
        l_modified_length_ptr = &mut (*l_cp).ppm_len;
    } else if (*p_tcp).ppt == 1 {
        l_header_data_start = &mut (*p_tcp).ppt_data as *mut _ as *mut *mut OPJ_BYTE;
        l_header_data = *l_header_data_start;
        l_modified_length_ptr = &mut (*p_tcp).ppt_len;
    } else {
        l_header_data_start = &mut l_current_data;
        l_header_data = *l_header_data_start;
        l_remaining_length = p_src_data
            .add(p_max_length as usize)
            .offset_from(l_header_data) as OPJ_UINT32;
        l_modified_length_ptr = &mut l_remaining_length;
    }

    bio::opj_bio_init_dec(
        l_bio as OpjStubField,
        l_header_data as OpjStubField,
        *l_modified_length_ptr,
    );
    let l_present = bio::opj_bio_read(l_bio as OpjStubField, 1);
    if l_present == 0 {
        bio::opj_bio_inalign(l_bio as OpjStubField);
        l_header_data = l_header_data.add(bio::opj_bio_numbytes(l_bio as OpjStubField) as usize);
        bio::opj_bio_destroy(l_bio as OpjStubField);
        if ((*p_tcp).csty & J2K_CP_CSTY_EPH) != 0 {
            if (*l_modified_length_ptr
                - l_header_data.offset_from(*l_header_data_start) as OPJ_UINT32)
                < 2
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    b"Not enough space for required EPH marker\n\0".as_ptr() as *const i8,
                );
                return OPJ_FALSE;
            } else if *l_header_data != 0xff || *l_header_data.add(1) != 0x92 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    b"Expected EPH marker\n\0".as_ptr() as *const i8,
                );
                return OPJ_FALSE;
            } else {
                l_header_data = l_header_data.add(2);
            }
        }
        let l_header_length = l_header_data.offset_from(*l_header_data_start) as OPJ_UINT32;
        *l_modified_length_ptr -= l_header_length;
        *l_header_data_start = (*l_header_data_start).add(l_header_length as usize);
        if !p_pack_info.is_null() {
            (*p_pack_info).end_ph_pos = l_current_data.offset_from(p_src_data) as OPJ_OFF_T;
        }
        *p_is_data_present = OPJ_FALSE;
        *p_data_read = l_current_data.offset_from(p_src_data) as OPJ_UINT32;
        return OPJ_TRUE;
    }

    let mut l_band = (*l_res).bands.as_mut_ptr();
    let mut bandno = 0;
    while bandno < (*l_res).numbands {
        let l_prc =
            ((*l_band).precincts as *mut tcd::opj_tcd_precinct).add((*p_pi).precno as usize);
        if tcd::opj_tcd_is_band_empty(l_band as OpjStubField) != 0 {
            l_band = l_band.add(1);
            bandno += 1;
            continue;
        }
        let l_nb_code_blocks = (*l_prc).cw * (*l_prc).ch;
        let mut l_cblk = (*l_prc).cblks as *mut tcd::opj_tcd_cblk_dec;
        let mut cblkno = 0;
        while cblkno < l_nb_code_blocks {
            let l_included = if (*l_cblk).numsegs == 0 {
                tgt::opj_tgt_decode(
                    l_bio,
                    (*l_prc).incltree as OpjStubField,
                    cblkno,
                    ((*p_pi).layno + 1) as OPJ_INT32,
                ) as OPJ_UINT32
            } else {
                bio::opj_bio_read(l_bio as OpjStubField, 1)
            };

            if l_included == 0 {
                (*l_cblk).numnewpasses = 0;
                l_cblk = l_cblk.add(1);
                cblkno += 1;
                continue;
            }

            if (*l_cblk).numsegs == 0 {
                let mut i = 0;
                while tgt::opj_tgt_decode(
                    l_bio,
                    (*l_prc).imsbtree as OpjStubField,
                    cblkno,
                    i as OPJ_INT32,
                ) == 0
                {
                    i += 1;
                }
                (*l_cblk).mb = (*l_band).numbps as OPJ_UINT32;
                if (*l_band).numbps as OPJ_UINT32 + 1 < i {
                    (*l_cblk).numbps = ((*l_band).numbps + 1 - i as OPJ_INT32) as OPJ_UINT32;
                } else {
                    (*l_cblk).numbps = (*l_band).numbps as OPJ_UINT32 + 1 - i;
                }
                (*l_cblk).numlenbits = 3;
            }

            (*l_cblk).numnewpasses = opj_t2_getnumpasses(l_bio);
            let l_increment = opj_t2_getcommacode(l_bio);
            (*l_cblk).numlenbits += l_increment;
            let mut l_segno = 0;
            let tccp = ((*p_tcp).tccps as *mut j2k::opj_tccp).add((*p_pi).compno as usize);

            if (*l_cblk).numsegs == 0 {
                if opj_t2_init_seg(l_cblk, l_segno, (*tccp).cblksty, 1) == 0 {
                    bio::opj_bio_destroy(l_bio as OpjStubField);
                    return OPJ_FALSE;
                }
            } else {
                l_segno = (*l_cblk).numsegs - 1;
                let seg = ((*l_cblk).segs as *mut tcd::opj_tcd_seg).add(l_segno as usize);
                if (*seg).numpasses == (*seg).maxpasses {
                    l_segno += 1;
                    if opj_t2_init_seg(l_cblk, l_segno, (*tccp).cblksty, 0) == 0 {
                        bio::opj_bio_destroy(l_bio as OpjStubField);
                        return OPJ_FALSE;
                    }
                }
            }

            let mut n = (*l_cblk).numnewpasses as OPJ_INT32;
            loop {
                let seg = ((*l_cblk).segs as *mut tcd::opj_tcd_seg).add(l_segno as usize);
                if ((*tccp).cblksty & J2K_CCP_CBLKSTY_HT) != 0 {
                    (*seg).numnewpasses = if l_segno == 0 { 1 } else { n as OPJ_UINT32 };
                } else {
                    (*seg).numnewpasses = opj_intmath::opj_int_min(
                        ((*seg).maxpasses - (*seg).numpasses) as OPJ_INT32,
                        n,
                    ) as OPJ_UINT32;
                }
                let bit_number =
                    (*l_cblk).numlenbits + opj_intmath::opj_uint_floorlog2((*seg).numnewpasses);
                if bit_number > 32 {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        b"Invalid bit number in opj_t2_read_packet_header()\n\0".as_ptr()
                            as *const i8,
                    );
                    bio::opj_bio_destroy(l_bio as OpjStubField);
                    return OPJ_FALSE;
                }
                (*seg).newlen = bio::opj_bio_read(l_bio as OpjStubField, bit_number);
                n -= (*seg).numnewpasses as OPJ_INT32;
                if n <= 0 {
                    break;
                }
                l_segno += 1;
                if opj_t2_init_seg(l_cblk, l_segno, (*tccp).cblksty, 0) == 0 {
                    bio::opj_bio_destroy(l_bio as OpjStubField);
                    return OPJ_FALSE;
                }
            }
            l_cblk = l_cblk.add(1);
            cblkno += 1;
        }
        l_band = l_band.add(1);
        bandno += 1;
    }

    if bio::opj_bio_inalign(l_bio as OpjStubField) == 0 {
        bio::opj_bio_destroy(l_bio as OpjStubField);
        return OPJ_FALSE;
    }
    l_header_data = l_header_data.add(bio::opj_bio_numbytes(l_bio as OpjStubField) as usize);
    bio::opj_bio_destroy(l_bio as OpjStubField);

    if ((*p_tcp).csty & J2K_CP_CSTY_EPH) != 0 {
        if (*l_modified_length_ptr - l_header_data.offset_from(*l_header_data_start) as OPJ_UINT32)
            < 2
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                b"Not enough space for required EPH marker\n\0".as_ptr() as *const i8,
            );
            return OPJ_FALSE;
        } else if *l_header_data != 0xff || *l_header_data.add(1) != 0x92 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                b"Expected EPH marker\n\0".as_ptr() as *const i8,
            );
            return OPJ_FALSE;
        } else {
            l_header_data = l_header_data.add(2);
        }
    }

    let l_header_length = l_header_data.offset_from(*l_header_data_start) as OPJ_UINT32;
    if l_header_length == 0 {
        return OPJ_FALSE;
    }
    *l_modified_length_ptr -= l_header_length;
    *l_header_data_start = (*l_header_data_start).add(l_header_length as usize);
    if !p_pack_info.is_null() {
        (*p_pack_info).end_ph_pos = l_current_data.offset_from(p_src_data) as OPJ_OFF_T;
    }
    *p_is_data_present = OPJ_TRUE;
    *p_data_read = l_current_data.offset_from(p_src_data) as OPJ_UINT32;
    OPJ_TRUE
}

/// Original C function: `opj_t2_read_packet_data` (openjpeg/src/lib/openjp2/t2.c:1384).
pub unsafe fn opj_t2_read_packet_data(
    p_t2: *mut opj_t2,
    p_tile: *mut tcd::opj_tcd_tile,
    p_pi: *mut pi::opj_pi_iterator,
    p_src_data: *mut OPJ_BYTE,
    p_data_read: *mut OPJ_UINT32,
    p_max_length: OPJ_UINT32,
    pack_info: *mut openjpeg::opj_packet_info,
    p_manager: *mut event::opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_current_data = p_src_data;
    let l_res = ((*((*p_tile).comps as *mut tcd::opj_tcd_tilecomp).add((*p_pi).compno as usize))
        .resolutions as *mut tcd::opj_tcd_resolution)
        .add((*p_pi).resno as usize);
    let mut partial_buffer = OPJ_FALSE;
    let _ = pack_info;

    let mut l_band = (*l_res).bands.as_mut_ptr();
    let mut bandno = 0;
    while bandno < (*l_res).numbands {
        let l_prc =
            ((*l_band).precincts as *mut tcd::opj_tcd_precinct).add((*p_pi).precno as usize);
        if ((*l_band).x1 - (*l_band).x0 == 0) || ((*l_band).y1 - (*l_band).y0 == 0) {
            l_band = l_band.add(1);
            bandno += 1;
            continue;
        }
        let l_nb_code_blocks = (*l_prc).cw * (*l_prc).ch;
        let mut l_cblk = (*l_prc).cblks as *mut tcd::opj_tcd_cblk_dec;
        let mut cblkno = 0;
        while cblkno < l_nb_code_blocks {
            if (*l_cblk).numnewpasses == 0 {
                l_cblk = l_cblk.add(1);
                cblkno += 1;
                continue;
            }
            if partial_buffer != 0 || (*l_cblk).corrupted != 0 {
                (*l_cblk).numchunks = 0;
                (*l_cblk).corrupted = OPJ_TRUE;
                l_cblk = l_cblk.add(1);
                cblkno += 1;
                continue;
            }

            let mut l_seg;
            if (*l_cblk).numsegs == 0 {
                l_seg = (*l_cblk).segs as *mut tcd::opj_tcd_seg;
                (*l_cblk).numsegs += 1;
            } else {
                l_seg =
                    ((*l_cblk).segs as *mut tcd::opj_tcd_seg).add((*l_cblk).numsegs as usize - 1);
                if (*l_seg).numpasses == (*l_seg).maxpasses {
                    l_seg = l_seg.add(1);
                    (*l_cblk).numsegs += 1;
                }
            }

            loop {
                if (l_current_data as OPJ_SIZE_T).wrapping_add((*l_seg).newlen as OPJ_SIZE_T)
                    < l_current_data as OPJ_SIZE_T
                    || l_current_data.add((*l_seg).newlen as usize)
                        > p_src_data.add(p_max_length as usize)
                    || partial_buffer != 0
                {
                    if (*(*p_t2).cp).strict != 0 {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            b"read: segment too long\n\0".as_ptr() as *const i8,
                        );
                        return OPJ_FALSE;
                    } else {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_WARNING,
                            b"read: segment too long\n\0".as_ptr() as *const i8,
                        );
                        partial_buffer = OPJ_TRUE;
                        (*l_cblk).corrupted = OPJ_TRUE;
                        (*l_cblk).numchunks = 0;
                        break;
                    }
                }

                if (*l_cblk).numchunks == (*l_cblk).numchunksalloc {
                    let l_numchunksalloc = (*l_cblk).numchunksalloc * 2 + 1;
                    let l_chunks = opj_malloc::opj_realloc(
                        (*l_cblk).chunks as OpjStubField,
                        l_numchunksalloc as usize * size_of::<tcd::opj_tcd_seg_data_chunk>(),
                    ) as *mut tcd::opj_tcd_seg_data_chunk;
                    if l_chunks.is_null() {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            b"cannot allocate opj_tcd_seg_data_chunk_t* array\0".as_ptr()
                                as *const i8,
                        );
                        return OPJ_FALSE;
                    }
                    (*l_cblk).chunks = l_chunks;
                    (*l_cblk).numchunksalloc = l_numchunksalloc;
                }

                let chunk = ((*l_cblk).chunks as *mut tcd::opj_tcd_seg_data_chunk)
                    .add((*l_cblk).numchunks as usize);
                (*chunk).data = l_current_data;
                (*chunk).len = (*l_seg).newlen;
                (*l_cblk).numchunks += 1;
                l_current_data = l_current_data.add((*l_seg).newlen as usize);
                (*l_seg).len += (*l_seg).newlen;
                (*l_seg).numpasses += (*l_seg).numnewpasses;
                (*l_cblk).numnewpasses -= (*l_seg).numnewpasses;
                (*l_seg).real_num_passes = (*l_seg).numpasses;

                if (*l_cblk).numnewpasses == 0 {
                    break;
                }
                l_seg = l_seg.add(1);
                (*l_cblk).numsegs += 1;
            }
            (*l_cblk).real_num_segs = (*l_cblk).numsegs;
            l_cblk = l_cblk.add(1);
            cblkno += 1;
        }
        l_band = l_band.add(1);
        bandno += 1;
    }

    if partial_buffer != 0 {
        *p_data_read = p_max_length;
    } else {
        *p_data_read = l_current_data.offset_from(p_src_data) as OPJ_UINT32;
    }
    OPJ_TRUE
}

/// Original C function: `opj_t2_skip_packet_data` (openjpeg/src/lib/openjp2/t2.c:1543).
pub unsafe fn opj_t2_skip_packet_data(
    p_t2: *mut opj_t2,
    p_tile: *mut tcd::opj_tcd_tile,
    p_pi: *mut pi::opj_pi_iterator,
    p_data_read: *mut OPJ_UINT32,
    p_max_length: OPJ_UINT32,
    pack_info: *mut openjpeg::opj_packet_info,
    p_manager: *mut event::opj_event_mgr,
) -> OPJ_BOOL {
    let _ = pack_info;
    *p_data_read = 0;
    let l_res = ((*((*p_tile).comps as *mut tcd::opj_tcd_tilecomp).add((*p_pi).compno as usize))
        .resolutions as *mut tcd::opj_tcd_resolution)
        .add((*p_pi).resno as usize);
    let mut l_band = (*l_res).bands.as_mut_ptr();
    let mut bandno = 0;
    while bandno < (*l_res).numbands {
        let l_prc =
            ((*l_band).precincts as *mut tcd::opj_tcd_precinct).add((*p_pi).precno as usize);
        if ((*l_band).x1 - (*l_band).x0 == 0) || ((*l_band).y1 - (*l_band).y0 == 0) {
            l_band = l_band.add(1);
            bandno += 1;
            continue;
        }
        let l_nb_code_blocks = (*l_prc).cw * (*l_prc).ch;
        let mut l_cblk = (*l_prc).cblks as *mut tcd::opj_tcd_cblk_dec;
        let mut cblkno = 0;
        while cblkno < l_nb_code_blocks {
            if (*l_cblk).numnewpasses == 0 {
                l_cblk = l_cblk.add(1);
                cblkno += 1;
                continue;
            }
            let mut l_seg;
            if (*l_cblk).numsegs == 0 {
                l_seg = (*l_cblk).segs as *mut tcd::opj_tcd_seg;
                (*l_cblk).numsegs += 1;
            } else {
                l_seg =
                    ((*l_cblk).segs as *mut tcd::opj_tcd_seg).add((*l_cblk).numsegs as usize - 1);
                if (*l_seg).numpasses == (*l_seg).maxpasses {
                    l_seg = l_seg.add(1);
                    (*l_cblk).numsegs += 1;
                }
            }
            loop {
                if (*p_data_read + (*l_seg).newlen) < *p_data_read
                    || (*p_data_read + (*l_seg).newlen) > p_max_length
                {
                    if (*(*p_t2).cp).strict != 0 {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            b"skip: segment too long\n\0".as_ptr() as *const i8,
                        );
                        return OPJ_FALSE;
                    } else {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_WARNING,
                            b"skip: segment too long\n\0".as_ptr() as *const i8,
                        );
                        *p_data_read = p_max_length;
                        return OPJ_TRUE;
                    }
                }
                *p_data_read += (*l_seg).newlen;
                (*l_seg).numpasses += (*l_seg).numnewpasses;
                (*l_cblk).numnewpasses -= (*l_seg).numnewpasses;
                if (*l_cblk).numnewpasses == 0 {
                    break;
                }
                l_seg = l_seg.add(1);
                (*l_cblk).numsegs += 1;
            }
            l_cblk = l_cblk.add(1);
            cblkno += 1;
        }
        l_band = l_band.add(1);
        bandno += 1;
    }
    OPJ_TRUE
}

/// Original C function: `opj_t2_init_seg` (openjpeg/src/lib/openjp2/t2.c:1659).
pub unsafe fn opj_t2_init_seg(
    cblk: *mut tcd::opj_tcd_cblk_dec,
    index: OPJ_UINT32,
    cblksty: OPJ_UINT32,
    first: OPJ_UINT32,
) -> OPJ_BOOL {
    let l_nb_segs = index + 1;
    if l_nb_segs > (*cblk).m_current_max_segs {
        let l_m_current_max_segs = (*cblk).m_current_max_segs + OPJ_J2K_DEFAULT_NB_SEGS;
        let new_segs = opj_malloc::opj_realloc(
            (*cblk).segs as OpjStubField,
            l_m_current_max_segs as usize * size_of::<tcd::opj_tcd_seg>(),
        ) as *mut tcd::opj_tcd_seg;
        if new_segs.is_null() {
            return OPJ_FALSE;
        }
        ptr::write_bytes(
            new_segs.add((*cblk).m_current_max_segs as usize),
            0,
            OPJ_J2K_DEFAULT_NB_SEGS as usize,
        );
        (*cblk).segs = new_segs;
        (*cblk).m_current_max_segs = l_m_current_max_segs;
    }

    let seg = ((*cblk).segs as *mut tcd::opj_tcd_seg).add(index as usize);
    tcd::opj_tcd_reinit_segment(seg as OpjStubField);

    if (cblksty & J2K_CCP_CBLKSTY_TERMALL) != 0 {
        (*seg).maxpasses = 1;
    } else if (cblksty & J2K_CCP_CBLKSTY_LAZY) != 0 {
        if first != 0 {
            (*seg).maxpasses = 10;
        } else {
            let prev = seg.sub(1);
            (*seg).maxpasses = if (*prev).maxpasses == 1 || (*prev).maxpasses == 10 {
                2
            } else {
                1
            };
        }
    } else {
        (*seg).maxpasses = 109;
    }
    OPJ_TRUE
}
