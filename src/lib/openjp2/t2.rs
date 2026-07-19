//! Tier-2 coding: packet header/body encode and decode.
//!
//! Translated from the OpenJPEG core module `t2`.

use super::{bio, event, j2k, openjpeg, pi, tcd, tgt};
use core::{mem::size_of, ptr};
use openjpeg::opj_prog_order::Unknown;
const OPJ_PROFILE_CINEMA_4K: u16 = 0x0004;
const J2K_CP_CSTY_SOP: u32 = 0x02;
const J2K_CP_CSTY_EPH: u32 = 0x04;
const J2K_CCP_CBLKSTY_LAZY: u32 = 0x01;
const J2K_CCP_CBLKSTY_TERMALL: u32 = 0x04;
const J2K_CCP_CBLKSTY_HT: u32 = 0x40;
const OPJ_J2K_DEFAULT_NB_SEGS: u32 = 10;

// Translation scaffold for OpenJPEG core module `t2`.

/// Tier-2 packet encoding mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum T2Mode {
    ThresholdCalculation,
    FinalPass,
}

/// Errors returned while encoding or decoding tier-2 packets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum T2Error {
    PacketIterator,
    UnknownProgression,
    PacketHeader,
    SegmentTooLong,
    InsufficientOutputBuffer,
    InvalidPrecinct,
    ComponentSizeExceeded,
}

/// Result of parsing one packet header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PacketHeader {
    pub data_present: bool,
    pub bytes_read: u32,
}

/// Tier-2 packet coder state linking image geometry and coding parameters.
#[derive(Debug)]
pub struct T2<'a> {
    image: &'a mut openjpeg::opj_image,
    cp: &'a mut j2k::opj_cp,
}

/// Original C function: `opj_t2_putcommacode` (openjpeg/src/lib/openjp2/t2.c:167).
pub fn opj_t2_putcommacode(bio: &mut bio::Bio<'_>, mut n: i32) -> Result<(), bio::BioError> {
    n -= 1;
    while n >= 0 {
        bio::opj_bio_putbit(bio, 1)?;
        n -= 1;
    }
    bio::opj_bio_putbit(bio, 0)
}

/// Original C function: `opj_t2_getcommacode` (openjpeg/src/lib/openjp2/t2.c:175).
pub fn opj_t2_getcommacode(bio: &mut bio::Bio<'_>) -> Result<u32, bio::BioError> {
    let mut n = 0;
    while bio::opj_bio_read(bio, 1)? != 0 {
        n += 1;
    }
    Ok(n)
}

/// Original C function: `opj_t2_putnumpasses` (openjpeg/src/lib/openjp2/t2.c:184).
pub fn opj_t2_putnumpasses(bio: &mut bio::Bio<'_>, n: u32) -> Result<(), bio::BioError> {
    if n == 1 {
        bio::opj_bio_putbit(bio, 0)
    } else if n == 2 {
        bio::opj_bio_write(bio, 2, 2)
    } else if n <= 5 {
        bio::opj_bio_write(bio, 0xc | (n - 3), 4)
    } else if n <= 36 {
        bio::opj_bio_write(bio, 0x1e0 | (n - 6), 9)
    } else if n <= 164 {
        bio::opj_bio_write(bio, 0xff80 | (n - 37), 16)
    } else {
        Ok(())
    }
}

/// Original C function: `opj_t2_getnumpasses` (openjpeg/src/lib/openjp2/t2.c:199).
pub fn opj_t2_getnumpasses(bio: &mut bio::Bio<'_>) -> Result<u32, bio::BioError> {
    if bio::opj_bio_read(bio, 1)? == 0 {
        Ok(1)
    } else if bio::opj_bio_read(bio, 1)? == 0 {
        Ok(2)
    } else {
        let mut n = bio::opj_bio_read(bio, 2)?;
        if n != 3 {
            Ok(3 + n)
        } else {
            n = bio::opj_bio_read(bio, 5)?;
            if n != 31 {
                Ok(6 + n)
            } else {
                Ok(37 + bio::opj_bio_read(bio, 7)?)
            }
        }
    }
}

/// Original C function: `opj_t2_encode_packets` (openjpeg/src/lib/openjp2/t2.c:219).
///
/// # Safety
///
/// `p_t2` must expose live image and coding-parameter pointers. `p_tile`,
/// `p_dest`, and any optional codestream/marker-info pointers must be valid for
/// the packet encode operation and match the tile layout.
pub unsafe fn opj_t2_encode_packets(
    p_t2: &mut T2<'_>,
    p_tile_no: u32,
    p_tile: &mut tcd::opj_tcd_tile,
    p_maxlayers: u32,
    p_dest: &mut [u8],
    cstr_info: *mut openjpeg::opj_codestream_info,
    p_marker_info: *mut tcd::opj_tcd_marker_info,
    p_tp_num: u32,
    p_tp_pos: i32,
    p_pino: u32,
    p_t2_mode: T2Mode,
    p_manager: &mut dyn event::EventReporter,
) -> Result<u32, T2Error> {
    unsafe {
        let mut l_current_data = p_dest.as_mut_ptr();
        let mut p_max_len = p_dest.len() as u32;
        let mut data_written = 0;
        let l_image = p_t2.image as *mut openjpeg::opj_image;
        let l_cp = p_t2.cp as *mut j2k::opj_cp;
        let l_tcp = (*l_cp).tcps.add(p_tile_no as usize);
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
        let mut l_pi = match pi::opj_pi_initialise_encode(
            &*l_image,
            &mut *l_cp,
            p_tile_no,
            p_t2_mode,
            &mut *p_manager,
        ) {
            Some(pi) => pi,
            None => return Err(T2Error::PacketIterator),
        };
        let l_pi_ptr = l_pi.as_mut_ptr();

        if p_t2_mode == T2Mode::ThresholdCalculation {
            let mut compno = 0;
            while compno < l_max_comp {
                let mut l_comp_len = 0;
                let mut l_current_pi = l_pi_ptr;
                let mut poc = 0;
                while poc < pocno {
                    let l_tp_num = compno;
                    pi::opj_pi_create_encode(
                        l_pi_ptr, &mut *l_cp, p_tile_no, poc, l_tp_num, p_tp_pos, p_t2_mode,
                    );

                    if (*l_current_pi).poc.prg == Unknown {
                        return Err(T2Error::UnknownProgression);
                    }
                    while pi::opj_pi_next(&mut *l_current_pi) {
                        if (*l_current_pi).layno < p_maxlayers {
                            let l_nb_bytes = match opj_t2_encode_packet(
                                p_tile_no,
                                p_tile,
                                &mut *l_tcp,
                                &mut *l_current_pi,
                                core::slice::from_raw_parts_mut(l_current_data, p_max_len as usize),
                                cstr_info,
                                p_t2_mode,
                            ) {
                                Ok(bytes_written) => bytes_written,
                                Err(err) => {
                                    return Err(err);
                                }
                            };
                            l_comp_len += l_nb_bytes;
                            l_current_data = l_current_data.add(l_nb_bytes as usize);
                            p_max_len -= l_nb_bytes;
                            data_written += l_nb_bytes;
                        }
                    }
                    if (*l_enc).m_max_comp_size != 0 && l_comp_len > (*l_enc).m_max_comp_size {
                        return Err(T2Error::ComponentSizeExceeded);
                    }
                    l_current_pi = l_current_pi.add(1);
                    poc += 1;
                }
                compno += 1;
            }
        } else {
            pi::opj_pi_create_encode(
                l_pi_ptr, &mut *l_cp, p_tile_no, p_pino, p_tp_num, p_tp_pos, p_t2_mode,
            );

            let l_current_pi = l_pi_ptr.add(p_pino as usize);
            if (*l_current_pi).poc.prg == Unknown {
                return Err(T2Error::UnknownProgression);
            }

            if !p_marker_info.is_null() && (*p_marker_info).need_plt {
                assert!((*p_marker_info).packet_count == 0);
                assert!((*p_marker_info).p_packet_size.is_empty());
                (*p_marker_info).p_packet_size = vec![
                    0;
                    pi::opj_get_encoding_packet_count(&*l_image, &*l_cp, p_tile_no)
                        as usize
                ];
            }

            while pi::opj_pi_next(&mut *l_current_pi) {
                if (*l_current_pi).layno < p_maxlayers {
                    let l_nb_bytes = match opj_t2_encode_packet(
                        p_tile_no,
                        p_tile,
                        &mut *l_tcp,
                        &mut *l_current_pi,
                        core::slice::from_raw_parts_mut(l_current_data, p_max_len as usize),
                        cstr_info,
                        p_t2_mode,
                    ) {
                        Ok(bytes_written) => bytes_written,
                        Err(err) => {
                            return Err(err);
                        }
                    };

                    l_current_data = l_current_data.add(l_nb_bytes as usize);
                    p_max_len -= l_nb_bytes;
                    data_written += l_nb_bytes;

                    if !p_marker_info.is_null() && (*p_marker_info).need_plt {
                        let marker_info = &mut *p_marker_info;
                        (&mut marker_info.p_packet_size)[marker_info.packet_count as usize] =
                            l_nb_bytes;
                        marker_info.packet_count += 1;
                    }

                    if !cstr_info.is_null() {
                        if (*cstr_info).index_write != 0 {
                            let info_tl = (*cstr_info).tile.add(p_tile_no as usize);
                            let info_pk = (*info_tl).packet.add((*cstr_info).packno as usize);
                            if (*cstr_info).packno == 0 {
                                (*info_pk).start_pos = ((*info_tl).end_header + 1) as i64;
                            } else {
                                let prev = (*info_tl).packet.add((*cstr_info).packno as usize - 1);
                                // C ternary: keep start_pos when (tp_on|POC) && start_pos!=0,
                                // else take prev.end_pos+1. The keep branch is a no-op, so only
                                // assign in the else case.
                                if !(((*l_enc).m_tp_on || (*l_tcp).poc) && (*info_pk).start_pos != 0)
                                {
                                    (*info_pk).start_pos = (*prev).end_pos + 1;
                                }
                            }
                            (*info_pk).end_pos = (*info_pk).start_pos + l_nb_bytes as i64 - 1;
                            (*info_pk).end_ph_pos += (*info_pk).start_pos - 1;
                        }
                        (*cstr_info).packno += 1;
                    }
                    p_tile.packno += 1;
                }
            }
        }

        Ok(data_written)
    }
}

/// Original C function: `opj_null_jas_fprintf` (openjpeg/src/lib/openjp2/t2.c:385).
pub fn opj_null_jas_fprintf() {}

/// Original C function: `opj_t2_decode_packets` (openjpeg/src/lib/openjp2/t2.c:393).
///
/// # Safety
///
/// `p_t2`, `tcd`, `p_tile`, and packet source/destination pointers must refer
/// to live translated codec state. Packet buffers must be valid for the lengths
/// advertised by the surrounding codestream structures.
pub unsafe fn opj_t2_decode_packets(
    p_t2: &mut T2<'_>,
    p_tile_no: u32,
    p_tile: &mut tcd::opj_tcd_tile,
    win_x0: u32,
    win_y0: u32,
    win_x1: u32,
    win_y1: u32,
    p_src: &[u8],
    p_cstr_index: *mut openjpeg::opj_codestream_info_v2,
    p_manager: &mut dyn event::EventReporter,
) -> Result<u32, T2Error> {
    unsafe {
        let mut l_current_data = p_src.as_ptr() as *mut u8;
        let mut p_max_len = p_src.len() as u32;
        let p_src_ptr = p_src.as_ptr() as *mut u8;
        let l_image = p_t2.image as *mut openjpeg::opj_image;
        let l_cp = p_t2.cp as *mut j2k::opj_cp;
        let l_tcp = p_t2.cp.tcps.add(p_tile_no as usize);
        let l_pack_info = ptr::null_mut();
        let _ = p_cstr_index;

        let mut l_pi = match pi::opj_pi_create_decode(&*l_image, &*l_cp, p_tile_no, &mut *p_manager)
        {
            Some(pi) => pi,
            None => return Err(T2Error::PacketIterator),
        };
        let l_pi_ptr = l_pi.as_mut_ptr();

        let mut l_current_pi = l_pi_ptr;
        let mut pino = 0;
        while pino <= (*l_tcp).numpocs {
            let mut l_img_comp: *mut openjpeg::opj_image_comp;

            if (*l_current_pi).poc.prg == Unknown {
                return Err(T2Error::UnknownProgression);
            }
            let mut first_pass_failed = vec![true; (*l_image).numcomps as usize];

            while pi::opj_pi_next(&mut *l_current_pi) {
                let mut skip_packet;

                if (*l_current_pi).layno >= (*l_tcp).num_layers_to_decode {
                    skip_packet = true;
                } else {
                    let tilec = p_tile
                        .comps
                        .as_mut_ptr()
                        .add((*l_current_pi).compno as usize);
                    if (*l_current_pi).resno >= (*tilec).minimum_num_resolutions {
                        skip_packet = true;
                    } else {
                        let res = (*tilec).resolutions.add((*l_current_pi).resno as usize);
                        skip_packet = true;
                        let mut bandno = 0;
                        while bandno < (*res).numbands {
                            let band = ((*res).bands.as_mut_ptr()).add(bandno as usize);
                            let prec = (*band).precincts.add((*l_current_pi).precno as usize);
                            if tcd::opj_tcd_is_subband_area_of_interest(
                                &*l_tcp,
                                &*l_image,
                                p_tile,
                                win_x0,
                                win_y0,
                                win_x1,
                                win_y1,
                                (*l_current_pi).compno,
                                (*l_current_pi).resno,
                                (*band).bandno,
                                (*prec).x0 as u32,
                                (*prec).y0 as u32,
                                (*prec).x1 as u32,
                                (*prec).y1 as u32,
                            ) {
                                skip_packet = false;
                                break;
                            }
                            bandno += 1;
                        }
                    }
                }

                let l_nb_bytes_read = if !skip_packet {
                    first_pass_failed[(*l_current_pi).compno as usize] = false;
                    let bytes_read = match opj_t2_decode_packet(
                        p_t2,
                        p_tile,
                        &mut *l_tcp,
                        &mut *l_current_pi,
                        core::slice::from_raw_parts(l_current_data, p_max_len as usize),
                        l_pack_info,
                    ) {
                        Ok(bytes_read) => bytes_read,
                        Err(err) => {
                            return Err(err);
                        }
                    };
                    l_img_comp = (*l_image).comps.add((*l_current_pi).compno as usize);
                    (*l_img_comp).resno_decoded =
                        (*l_current_pi).resno.max((*l_img_comp).resno_decoded);
                    bytes_read
                } else {
                    match opj_t2_skip_packet(
                        p_t2,
                        p_tile,
                        &mut *l_tcp,
                        &mut *l_current_pi,
                        core::slice::from_raw_parts(l_current_data, p_max_len as usize),
                        l_pack_info,
                    ) {
                        Ok(bytes_read) => bytes_read,
                        Err(err) => {
                            return Err(err);
                        }
                    }
                };

                if first_pass_failed[(*l_current_pi).compno as usize] {
                    l_img_comp = (*l_image).comps.add((*l_current_pi).compno as usize);
                    if (*l_img_comp).resno_decoded == 0 {
                        let tilec = p_tile
                            .comps
                            .as_mut_ptr()
                            .add((*l_current_pi).compno as usize);
                        (*l_img_comp).resno_decoded = (*tilec).minimum_num_resolutions - 1;
                    }
                }

                l_current_data = l_current_data.add(l_nb_bytes_read as usize);
                p_max_len -= l_nb_bytes_read;
            }
            l_current_pi = l_current_pi.add(1);
            pino += 1;
        }

        Ok(l_current_data.offset_from(p_src_ptr) as u32)
    }
}

/// Original C function: `opj_t2_create` (openjpeg/src/lib/openjp2/t2.c:599).
pub fn opj_t2_create<'a>(
    p_image: &'a mut openjpeg::opj_image,
    p_cp: &'a mut j2k::opj_cp,
) -> Box<T2<'a>> {
    Box::new(T2 {
        image: p_image,
        cp: p_cp,
    })
}

/// Original C function: `opj_t2_decode_packet` (openjpeg/src/lib/openjp2/t2.c:620).
///
/// # Safety
///
/// Tile, TCP, PI, source-buffer, and data-read pointers must be live and
/// mutually consistent with the current packet iterator position.
pub unsafe fn opj_t2_decode_packet(
    p_t2: &mut T2<'_>,
    p_tile: &mut tcd::opj_tcd_tile,
    p_tcp: &mut j2k::opj_tcp,
    p_pi: &mut pi::PiIterator<'_>,
    p_src: &[u8],
    p_pack_info: *mut openjpeg::opj_packet_info,
) -> Result<u32, T2Error> {
    unsafe {
        let mut l_nb_total_bytes_read = 0;
        let header = match opj_t2_read_packet_header(p_t2, p_tile, p_tcp, p_pi, p_src, p_pack_info)
        {
            Ok(header) => header,
            Err(err) => return Err(err),
        };

        l_nb_total_bytes_read += header.bytes_read;

        if header.data_present {
            let l_nb_bytes_read = match opj_t2_read_packet_data(
                p_t2,
                p_tile,
                p_pi,
                &p_src[header.bytes_read as usize..],
            ) {
                Ok(bytes_read) => bytes_read,
                Err(_) => {
                    return Err(T2Error::SegmentTooLong);
                }
            };
            l_nb_total_bytes_read += l_nb_bytes_read;
        }

        Ok(l_nb_total_bytes_read)
    }
}

/// Original C function: `opj_t2_encode_packet` (openjpeg/src/lib/openjp2/t2.c:662).
///
/// # Safety
///
/// Tile, TCP, PI, destination-buffer, and data-written pointers must be live and
/// mutually consistent with the current packet iterator position.
pub unsafe fn opj_t2_encode_packet(
    tileno: u32,
    tile: &mut tcd::opj_tcd_tile,
    tcp: &mut j2k::opj_tcp,
    pi: &mut pi::PiIterator<'_>,
    dest: &mut [u8],
    cstr_info: *mut openjpeg::opj_codestream_info,
    p_t2_mode: T2Mode,
) -> Result<u32, T2Error> {
    unsafe {
        let dest_ptr = dest.as_mut_ptr();
        let mut c = dest_ptr;
        let mut length = dest.len() as u32;
        let compno = pi.compno;
        let resno = pi.resno;
        let precno = pi.precno;
        let layno = pi.layno;
        let tilec = tile.comps.as_mut_ptr().add(compno as usize);
        let res = (*tilec).resolutions.add(resno as usize);
        let packet_empty = false;
        let mut manager = pi.manager;

        if (tcp.csty & J2K_CP_CSTY_SOP) != 0 {
            if length < 6 {
                if p_t2_mode == T2Mode::FinalPass {
                    manager.as_mut().emit(
                        event::EventKind::Error,
                        c"opj_t2_encode_packet(): insufficient output buffer\n",
                    );
                }
                return Err(T2Error::InsufficientOutputBuffer);
            }
            *c.add(0) = 255;
            *c.add(1) = 145;
            *c.add(2) = 0;
            *c.add(3) = 4;
            *c.add(4) = ((tile.packno >> 8) & 0xff) as u8;
            *c.add(5) = (tile.packno & 0xff) as u8;
            c = c.add(6);
            length -= 6;
        }

        if layno == 0 {
            let mut band = (*res).bands.as_mut_ptr();
            let mut bandno = 0;
            while bandno < (*res).numbands {
                if !tcd::opj_tcd_is_band_empty(&*band) {
                    if precno >= (*res).pw * (*res).ph {
                        manager.as_mut().emit(
                            event::EventKind::Error,
                            c"opj_t2_encode_packet(): invalid precinct\n",
                        );
                        return Err(T2Error::InvalidPrecinct);
                    }
                    let prc = (*band).precincts.add(precno as usize);
                    tgt::opj_tgt_reset((*prc).incltree.as_mut().unwrap());
                    tgt::opj_tgt_reset((*prc).imsbtree.as_mut().unwrap());
                    let l_nb_blocks = (*prc).cw * (*prc).ch;
                    let mut cblk = match (*prc).cblks {
                        tcd::TcdCblks::Enc(cblks) => cblks,
                        _ => ptr::null_mut(),
                    };
                    let mut cblkno = 0;
                    while cblkno < l_nb_blocks {
                        (*cblk).numpasses = 0;
                        tgt::opj_tgt_setvalue(
                            (*prc).imsbtree.as_mut().unwrap(),
                            cblkno,
                            (*band).numbps - (*cblk).numbps as i32,
                        );
                        cblk = cblk.add(1);
                        cblkno += 1;
                    }
                }
                band = band.add(1);
                bandno += 1;
            }
        }

        let mut empty_bio_header = [];
        let bio_header = if length == 0 {
            &mut empty_bio_header[..]
        } else {
            core::slice::from_raw_parts_mut(c, length as usize)
        };
        let mut bio = bio::Bio::encoder(bio_header);
        if bio::opj_bio_putbit(&mut bio, if packet_empty { 0 } else { 1 }).is_err() {
            return Err(T2Error::PacketHeader);
        }

        let mut band = (*res).bands.as_mut_ptr();
        let mut bandno = 0;
        while !packet_empty && bandno < (*res).numbands {
            if !tcd::opj_tcd_is_band_empty(&*band) {
                if precno >= (*res).pw * (*res).ph {
                    manager.as_mut().emit(
                        event::EventKind::Error,
                        c"opj_t2_encode_packet(): invalid precinct\n",
                    );
                    return Err(T2Error::InvalidPrecinct);
                }
                let prc = (*band).precincts.add(precno as usize);
                let l_nb_blocks = (*prc).cw * (*prc).ch;
                let mut cblk = match (*prc).cblks {
                    tcd::TcdCblks::Enc(cblks) => cblks,
                    _ => ptr::null_mut(),
                };
                let mut cblkno = 0;
                while cblkno < l_nb_blocks {
                    let layer = (*cblk).layers.add(layno as usize);
                    if (*cblk).numpasses == 0 && (*layer).numpasses != 0 {
                        tgt::opj_tgt_setvalue(
                            (*prc).incltree.as_mut().unwrap(),
                            cblkno,
                            layno as i32,
                        );
                    }
                    cblk = cblk.add(1);
                    cblkno += 1;
                }

                cblk = match (*prc).cblks {
                    tcd::TcdCblks::Enc(cblks) => cblks,
                    _ => ptr::null_mut(),
                };
                cblkno = 0;
                while cblkno < l_nb_blocks {
                    let layer = (*cblk).layers.add(layno as usize);
                    let mut increment = 0u32;
                    let mut nump = 0u32;
                    let mut len = 0u32;

                    if (*cblk).numpasses == 0 {
                        if tgt::opj_tgt_encode(
                            &mut bio,
                            (*prc).incltree.as_mut().unwrap(),
                            cblkno,
                            (layno + 1) as i32,
                        )
                        .is_err()
                        {
                            return Err(T2Error::PacketHeader);
                        }
                    } else {
                        if bio::opj_bio_putbit(&mut bio, ((*layer).numpasses != 0) as u32).is_err()
                        {
                            return Err(T2Error::PacketHeader);
                        }
                    }

                    if (*layer).numpasses == 0 {
                        cblk = cblk.add(1);
                        cblkno += 1;
                        continue;
                    }

                    if (*cblk).numpasses == 0 {
                        (*cblk).numlenbits = 3;
                        if tgt::opj_tgt_encode(
                            &mut bio,
                            (*prc).imsbtree.as_mut().unwrap(),
                            cblkno,
                            999,
                        )
                        .is_err()
                        {
                            return Err(T2Error::PacketHeader);
                        }
                    }

                    if opj_t2_putnumpasses(&mut bio, (*layer).numpasses).is_err() {
                        return Err(T2Error::PacketHeader);
                    }
                    let l_nb_passes = (*cblk).numpasses + (*layer).numpasses;
                    let mut pass = (*cblk).passes.add((*cblk).numpasses as usize);
                    let mut passno = (*cblk).numpasses;
                    while passno < l_nb_passes {
                        nump += 1;
                        len += (*pass).len;
                        if (*pass).term != 0
                            || passno == ((*cblk).numpasses + (*layer).numpasses) - 1
                        {
                            increment = (increment as i32).max(
                                len.checked_ilog2().unwrap_or(0) as i32 + 1
                                    - ((*cblk).numlenbits as i32
                                        + nump.checked_ilog2().unwrap_or(0) as i32),
                            ) as u32;
                            len = 0;
                            nump = 0;
                        }
                        pass = pass.add(1);
                        passno += 1;
                    }
                    if opj_t2_putcommacode(&mut bio, increment as i32).is_err() {
                        return Err(T2Error::PacketHeader);
                    }
                    (*cblk).numlenbits += increment;

                    pass = (*cblk).passes.add((*cblk).numpasses as usize);
                    passno = (*cblk).numpasses;
                    while passno < l_nb_passes {
                        nump += 1;
                        len += (*pass).len;
                        if (*pass).term != 0
                            || passno == ((*cblk).numpasses + (*layer).numpasses) - 1
                        {
                            if bio::opj_bio_write(
                                &mut bio,
                                len,
                                (*cblk).numlenbits + nump.checked_ilog2().unwrap_or(0),
                            )
                            .is_err()
                            {
                                return Err(T2Error::PacketHeader);
                            }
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

        if bio::opj_bio_flush(&mut bio).is_err() {
            return Err(T2Error::PacketHeader);
        }
        let l_nb_bytes = bio::opj_bio_numbytes(&bio) as u32;
        c = c.add(l_nb_bytes as usize);
        length -= l_nb_bytes;

        if (tcp.csty & J2K_CP_CSTY_EPH) != 0 {
            if length < 2 {
                if p_t2_mode == T2Mode::FinalPass {
                    manager.as_mut().emit(
                        event::EventKind::Error,
                        c"opj_t2_encode_packet(): insufficient output buffer\n",
                    );
                }
                return Err(T2Error::InsufficientOutputBuffer);
            }
            *c.add(0) = 255;
            *c.add(1) = 146;
            c = c.add(2);
            length -= 2;
        }

        if !cstr_info.is_null() && (*cstr_info).index_write != 0 {
            let info_tl = (*cstr_info).tile.add(tileno as usize);
            let info_pk = (*info_tl).packet.add((*cstr_info).packno as usize);
            (*info_pk).end_ph_pos = c.offset_from(dest_ptr) as i64;
        }

        band = (*res).bands.as_mut_ptr();
        bandno = 0;
        while !packet_empty && bandno < (*res).numbands {
            if !tcd::opj_tcd_is_band_empty(&*band) {
                let prc = (*band).precincts.add(precno as usize);
                let l_nb_blocks = (*prc).cw * (*prc).ch;
                let mut cblk = match (*prc).cblks {
                    tcd::TcdCblks::Enc(cblks) => cblks,
                    _ => ptr::null_mut(),
                };
                let mut cblkno = 0;
                while cblkno < l_nb_blocks {
                    let layer = (*cblk).layers.add(layno as usize);
                    if (*layer).numpasses == 0 {
                        cblk = cblk.add(1);
                        cblkno += 1;
                        continue;
                    }
                    if (*layer).len > length {
                        if p_t2_mode == T2Mode::FinalPass {
                            manager.as_mut().emit(
                                event::EventKind::Error,
                                c"opj_t2_encode_packet(): insufficient output buffer\n",
                            );
                        }
                        return Err(T2Error::InsufficientOutputBuffer);
                    }
                    if p_t2_mode == T2Mode::FinalPass {
                        ptr::copy_nonoverlapping(
                            (*layer).data as *const u8,
                            c,
                            (*layer).len as usize,
                        );
                    }
                    (*cblk).numpasses += (*layer).numpasses;
                    c = c.add((*layer).len as usize);
                    length -= (*layer).len;

                    if !cstr_info.is_null() && (*cstr_info).index_write != 0 {
                        let info_tl = (*cstr_info).tile.add(tileno as usize);
                        let info_pk = (*info_tl).packet.add((*cstr_info).packno as usize);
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

        assert!(c >= dest_ptr);
        Ok(c.offset_from(dest_ptr) as u32)
    }
}

/// Original C function: `opj_t2_skip_packet` (openjpeg/src/lib/openjp2/t2.c:1008).
///
/// # Safety
///
/// Tile, TCP, PI, source-buffer, and data-read pointers must be live and
/// mutually consistent with the current packet iterator position.
pub unsafe fn opj_t2_skip_packet(
    p_t2: &mut T2<'_>,
    p_tile: &mut tcd::opj_tcd_tile,
    p_tcp: &mut j2k::opj_tcp,
    p_pi: &mut pi::PiIterator<'_>,
    p_src: &[u8],
    p_pack_info: *mut openjpeg::opj_packet_info,
) -> Result<u32, T2Error> {
    unsafe {
        let mut l_nb_total_bytes_read = 0;

        let header = match opj_t2_read_packet_header(p_t2, p_tile, p_tcp, p_pi, p_src, p_pack_info)
        {
            Ok(header) => header,
            Err(err) => return Err(err),
        };

        l_nb_total_bytes_read += header.bytes_read;
        let p_max_length = (p_src.len() as u32) - header.bytes_read;

        if header.data_present {
            let l_nb_bytes_read = match opj_t2_skip_packet_data(p_t2, p_tile, p_pi, p_max_length) {
                Ok(bytes_read) => bytes_read,
                Err(_) => {
                    return Err(T2Error::SegmentTooLong);
                }
            };
            l_nb_total_bytes_read += l_nb_bytes_read;
        }
        Ok(l_nb_total_bytes_read)
    }
}

/// Original C function: `opj_t2_read_packet_header` (openjpeg/src/lib/openjp2/t2.c:1050).
///
/// # Safety
///
/// Tile, TCP, PI, packet-header, modified-length, and data-present pointers must
/// be valid for the packet header currently selected by the iterator.
pub unsafe fn opj_t2_read_packet_header(
    p_t2: &mut T2<'_>,
    p_tile: &mut tcd::opj_tcd_tile,
    p_tcp: &mut j2k::opj_tcp,
    p_pi: &mut pi::PiIterator<'_>,
    p_src_data: &[u8],
    p_pack_info: *mut openjpeg::opj_packet_info,
) -> Result<PacketHeader, T2Error> {
    unsafe {
        let p_src_ptr = p_src_data.as_ptr() as *mut u8;
        let p_max_length = p_src_data.len() as u32;
        let mut l_current_data = p_src_ptr;
        let l_cp = p_t2.cp as *mut j2k::opj_cp;
        let l_res = (*p_tile.comps.as_mut_ptr().add(p_pi.compno as usize))
            .resolutions
            .add(p_pi.resno as usize);
        let mut manager = p_pi.manager;

        if p_pi.layno == 0 {
            let mut l_band = (*l_res).bands.as_mut_ptr();
            let mut bandno = 0;
            while bandno < (*l_res).numbands {
                if !tcd::opj_tcd_is_band_empty(&*l_band) {
                    if !(p_pi.precno
                        < ((*l_band).precincts_data_size as usize
                            / size_of::<tcd::opj_tcd_precinct>()) as u32)
                    {
                        manager
                            .as_mut()
                            .emit(event::EventKind::Error, c"Invalid precinct\n");
                        return Err(T2Error::PacketHeader);
                    }
                    let l_prc = (*l_band).precincts.add(p_pi.precno as usize);
                    tgt::opj_tgt_reset((*l_prc).incltree.as_mut().unwrap());
                    tgt::opj_tgt_reset((*l_prc).imsbtree.as_mut().unwrap());
                    let mut l_cblk = match (*l_prc).cblks {
                        tcd::TcdCblks::Dec(cblks) => cblks,
                        _ => ptr::null_mut(),
                    };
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

        if (p_tcp.csty & J2K_CP_CSTY_SOP) != 0 {
            if p_max_length < 6 {
                manager.as_mut().emit(
                    event::EventKind::Warning,
                    c"Not enough space for expected SOP marker\n",
                );
            } else if *l_current_data != 0xff || *l_current_data.add(1) != 0x91 {
                manager
                    .as_mut()
                    .emit(event::EventKind::Warning, c"Expected SOP marker\n");
            } else {
                l_current_data = l_current_data.add(6);
            }
        }

        let mut l_remaining_length;
        let l_header_data_start: *mut *mut u8;
        let l_modified_length_ptr: *mut u32;
        let mut l_header_data: *mut u8;
        if (*l_cp).ppm {
            l_header_data_start = &mut (*l_cp).ppm_data;
            l_header_data = *l_header_data_start;
            l_modified_length_ptr = &mut (*l_cp).ppm_len;
        } else if p_tcp.ppt {
            l_header_data_start = &mut p_tcp.ppt_data;
            l_header_data = *l_header_data_start;
            l_modified_length_ptr = &mut p_tcp.ppt_len;
        } else {
            l_header_data_start = &mut l_current_data;
            l_header_data = *l_header_data_start;
            l_remaining_length = p_src_ptr
                .add(p_max_length as usize)
                .offset_from(l_header_data) as u32;
            l_modified_length_ptr = &mut l_remaining_length;
        }

        if l_header_data.is_null() && *l_modified_length_ptr != 0 {
            manager.as_mut().emit(
                event::EventKind::Error,
                c"opj_t2_decode_packet(): null packet header buffer\n",
            );
            return Err(T2Error::PacketHeader);
        }
        let mut l_empty_bio_header = [];
        let l_bio_header = if *l_modified_length_ptr == 0 {
            &mut l_empty_bio_header[..]
        } else {
            core::slice::from_raw_parts_mut(l_header_data, *l_modified_length_ptr as usize)
        };
        let mut l_bio = bio::Bio::decoder(l_bio_header);
        let l_present = match bio::opj_bio_read(&mut l_bio, 1) {
            Ok(value) => value,
            Err(_) => return Err(T2Error::PacketHeader),
        };
        if l_present == 0 {
            if bio::opj_bio_inalign(&mut l_bio).is_err() {
                return Err(T2Error::PacketHeader);
            }
            l_header_data = l_header_data.add(bio::opj_bio_numbytes(&l_bio) as usize);
            if (p_tcp.csty & J2K_CP_CSTY_EPH) != 0 {
                if (*l_modified_length_ptr - l_header_data.offset_from(*l_header_data_start) as u32)
                    < 2
                {
                    manager.as_mut().emit(
                        event::EventKind::Error,
                        c"Not enough space for required EPH marker\n",
                    );
                    return Err(T2Error::PacketHeader);
                } else if *l_header_data != 0xff || *l_header_data.add(1) != 0x92 {
                    manager
                        .as_mut()
                        .emit(event::EventKind::Error, c"Expected EPH marker\n");
                    return Err(T2Error::PacketHeader);
                } else {
                    l_header_data = l_header_data.add(2);
                }
            }
            let l_header_length = l_header_data.offset_from(*l_header_data_start) as u32;
            *l_modified_length_ptr -= l_header_length;
            *l_header_data_start = (*l_header_data_start).add(l_header_length as usize);
            if !p_pack_info.is_null() {
                (*p_pack_info).end_ph_pos = l_current_data.offset_from(p_src_ptr) as i64;
            }
            return Ok(PacketHeader {
                data_present: false,
                bytes_read: l_current_data.offset_from(p_src_ptr) as u32,
            });
        }

        let mut l_band = (*l_res).bands.as_mut_ptr();
        let mut bandno = 0;
        while bandno < (*l_res).numbands {
            let l_prc = (*l_band).precincts.add(p_pi.precno as usize);
            if tcd::opj_tcd_is_band_empty(&*l_band) {
                l_band = l_band.add(1);
                bandno += 1;
                continue;
            }
            let l_nb_code_blocks = (*l_prc).cw * (*l_prc).ch;
            let mut l_cblk = match (*l_prc).cblks {
                tcd::TcdCblks::Dec(cblks) => cblks,
                _ => ptr::null_mut(),
            };
            let mut cblkno = 0;
            while cblkno < l_nb_code_blocks {
                let l_included = if (*l_cblk).numsegs == 0 {
                    match tgt::opj_tgt_decode(
                        &mut l_bio,
                        (*l_prc).incltree.as_mut().unwrap(),
                        cblkno,
                        (p_pi.layno + 1) as i32,
                    ) {
                        Ok(value) => value,
                        Err(_) => return Err(T2Error::PacketHeader),
                    }
                } else {
                    match bio::opj_bio_read(&mut l_bio, 1) {
                        Ok(value) => value != 0,
                        Err(_) => return Err(T2Error::PacketHeader),
                    }
                };

                if !l_included {
                    (*l_cblk).numnewpasses = 0;
                    l_cblk = l_cblk.add(1);
                    cblkno += 1;
                    continue;
                }

                if (*l_cblk).numsegs == 0 {
                    let mut i = 0;
                    while !match tgt::opj_tgt_decode(
                        &mut l_bio,
                        (*l_prc).imsbtree.as_mut().unwrap(),
                        cblkno,
                        i as i32,
                    ) {
                        Ok(value) => value,
                        Err(_) => return Err(T2Error::PacketHeader),
                    } {
                        i += 1;
                    }
                    (*l_cblk).mb = (*l_band).numbps as u32;
                    if (*l_band).numbps as u32 + 1 < i {
                        (*l_cblk).numbps = ((*l_band).numbps + 1 - i as i32) as u32;
                    } else {
                        (*l_cblk).numbps = (*l_band).numbps as u32 + 1 - i;
                    }
                    (*l_cblk).numlenbits = 3;
                }

                (*l_cblk).numnewpasses = match opj_t2_getnumpasses(&mut l_bio) {
                    Ok(value) => value,
                    Err(_) => return Err(T2Error::PacketHeader),
                };
                let l_increment = match opj_t2_getcommacode(&mut l_bio) {
                    Ok(value) => value,
                    Err(_) => return Err(T2Error::PacketHeader),
                };
                (*l_cblk).numlenbits += l_increment;
                let mut l_segno = 0;
                let tccp = p_tcp.tccps.add(p_pi.compno as usize);

                if (*l_cblk).numsegs == 0 {
                    opj_t2_init_seg(&mut *l_cblk, l_segno, (*tccp).cblksty, true);
                } else {
                    l_segno = (*l_cblk).numsegs - 1;
                    let seg = (*l_cblk).segs.add(l_segno as usize);
                    if (*seg).numpasses == (*seg).maxpasses {
                        l_segno += 1;
                        opj_t2_init_seg(&mut *l_cblk, l_segno, (*tccp).cblksty, false);
                    }
                }

                let mut n = (*l_cblk).numnewpasses as i32;
                loop {
                    let seg = (*l_cblk).segs.add(l_segno as usize);
                    if ((*tccp).cblksty & J2K_CCP_CBLKSTY_HT) != 0 {
                        (*seg).numnewpasses = if l_segno == 0 { 1 } else { n as u32 };
                    } else {
                        (*seg).numnewpasses =
                            (((*seg).maxpasses - (*seg).numpasses) as i32).min(n) as u32;
                    }
                    let bit_number =
                        (*l_cblk).numlenbits + (*seg).numnewpasses.checked_ilog2().unwrap_or(0);
                    if bit_number > 32 {
                        manager.as_mut().emit(
                            event::EventKind::Error,
                            c"Invalid bit number in opj_t2_read_packet_header()\n",
                        );
                        return Err(T2Error::PacketHeader);
                    }
                    (*seg).newlen = match bio::opj_bio_read(&mut l_bio, bit_number) {
                        Ok(value) => value,
                        Err(_) => return Err(T2Error::PacketHeader),
                    };
                    n -= (*seg).numnewpasses as i32;
                    if n <= 0 {
                        break;
                    }
                    l_segno += 1;
                    opj_t2_init_seg(&mut *l_cblk, l_segno, (*tccp).cblksty, false);
                }
                l_cblk = l_cblk.add(1);
                cblkno += 1;
            }
            l_band = l_band.add(1);
            bandno += 1;
        }

        if bio::opj_bio_inalign(&mut l_bio).is_err() {
            return Err(T2Error::PacketHeader);
        }
        l_header_data = l_header_data.add(bio::opj_bio_numbytes(&l_bio) as usize);

        if (p_tcp.csty & J2K_CP_CSTY_EPH) != 0 {
            if (*l_modified_length_ptr - l_header_data.offset_from(*l_header_data_start) as u32) < 2
            {
                manager.as_mut().emit(
                    event::EventKind::Error,
                    c"Not enough space for required EPH marker\n",
                );
                return Err(T2Error::PacketHeader);
            } else if *l_header_data != 0xff || *l_header_data.add(1) != 0x92 {
                manager
                    .as_mut()
                    .emit(event::EventKind::Error, c"Expected EPH marker\n");
                return Err(T2Error::PacketHeader);
            } else {
                l_header_data = l_header_data.add(2);
            }
        }

        let l_header_length = l_header_data.offset_from(*l_header_data_start) as u32;
        if l_header_length == 0 {
            return Err(T2Error::PacketHeader);
        }
        *l_modified_length_ptr -= l_header_length;
        *l_header_data_start = (*l_header_data_start).add(l_header_length as usize);
        if !p_pack_info.is_null() {
            (*p_pack_info).end_ph_pos = l_current_data.offset_from(p_src_ptr) as i64;
        }
        Ok(PacketHeader {
            data_present: true,
            bytes_read: l_current_data.offset_from(p_src_ptr) as u32,
        })
    }
}

/// Original C function: `opj_t2_read_packet_data` (openjpeg/src/lib/openjp2/t2.c:1384).
///
/// # Safety
///
/// Tile, PI, packet source buffer, data-read, and optional packet-info pointers
/// must be valid and consistent with the packet header just decoded.
pub unsafe fn opj_t2_read_packet_data(
    p_t2: &mut T2<'_>,
    p_tile: &mut tcd::opj_tcd_tile,
    p_pi: &mut pi::PiIterator<'_>,
    p_src_data: &[u8],
) -> Result<u32, T2Error> {
    unsafe {
        let p_src_ptr = p_src_data.as_ptr() as *mut u8;
        let p_max_length = p_src_data.len() as u32;
        let mut l_current_data = p_src_ptr;
        let l_res = (*p_tile.comps.as_mut_ptr().add(p_pi.compno as usize))
            .resolutions
            .add(p_pi.resno as usize);
        let mut partial_buffer = false;
        let mut manager = p_pi.manager;

        let mut l_band = (*l_res).bands.as_mut_ptr();
        let mut bandno = 0;
        while bandno < (*l_res).numbands {
            let l_prc = (*l_band).precincts.add(p_pi.precno as usize);
            if ((*l_band).x1 - (*l_band).x0 == 0) || ((*l_band).y1 - (*l_band).y0 == 0) {
                l_band = l_band.add(1);
                bandno += 1;
                continue;
            }
            let l_nb_code_blocks = (*l_prc).cw * (*l_prc).ch;
            let mut l_cblk = match (*l_prc).cblks {
                tcd::TcdCblks::Dec(cblks) => cblks,
                _ => ptr::null_mut(),
            };
            let mut cblkno = 0;
            while cblkno < l_nb_code_blocks {
                if (*l_cblk).numnewpasses == 0 {
                    l_cblk = l_cblk.add(1);
                    cblkno += 1;
                    continue;
                }
                if partial_buffer || (*l_cblk).corrupted {
                    (*l_cblk).numchunks = 0;
                    (*l_cblk).corrupted = true;
                    l_cblk = l_cblk.add(1);
                    cblkno += 1;
                    continue;
                }

                let mut l_seg;
                if (*l_cblk).numsegs == 0 {
                    l_seg = (*l_cblk).segs;
                    (*l_cblk).numsegs += 1;
                } else {
                    l_seg = (*l_cblk).segs.add((*l_cblk).numsegs as usize - 1);
                    if (*l_seg).numpasses == (*l_seg).maxpasses {
                        l_seg = l_seg.add(1);
                        (*l_cblk).numsegs += 1;
                    }
                }

                loop {
                    if (l_current_data as usize).wrapping_add((*l_seg).newlen as usize)
                        < l_current_data as usize
                        || l_current_data.add((*l_seg).newlen as usize)
                            > p_src_ptr.add(p_max_length as usize)
                        || partial_buffer
                    {
                        if p_t2.cp.strict {
                            manager
                                .as_mut()
                                .emit(event::EventKind::Error, c"read: segment too long\n");
                            return Err(T2Error::SegmentTooLong);
                        } else {
                            manager
                                .as_mut()
                                .emit(event::EventKind::Warning, c"read: segment too long\n");
                            partial_buffer = true;
                            (*l_cblk).corrupted = true;
                            (*l_cblk).numchunks = 0;
                            break;
                        }
                    }

                    if (*l_cblk).numchunks == (*l_cblk).numchunksalloc {
                        let l_numchunksalloc = (*l_cblk).numchunksalloc * 2 + 1;
                        (*l_cblk).chunks_storage.resize(
                            l_numchunksalloc as usize,
                            tcd::opj_tcd_seg_data_chunk::default(),
                        );
                        (*l_cblk).chunks = (*l_cblk).chunks_storage.as_mut_ptr();
                        (*l_cblk).numchunksalloc = l_numchunksalloc;
                    }

                    let chunk = (*l_cblk).chunks.add((*l_cblk).numchunks as usize);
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

        let data_read = if partial_buffer {
            p_max_length
        } else {
            l_current_data.offset_from(p_src_ptr) as u32
        };
        Ok(data_read)
    }
}

/// Original C function: `opj_t2_skip_packet_data` (openjpeg/src/lib/openjp2/t2.c:1543).
///
/// # Safety
///
/// Tile, PI, source buffer, and data-read pointers must be valid and consistent
/// with the packet header just skipped.
pub unsafe fn opj_t2_skip_packet_data(
    p_t2: &mut T2<'_>,
    p_tile: &mut tcd::opj_tcd_tile,
    p_pi: &mut pi::PiIterator<'_>,
    p_max_length: u32,
) -> Result<u32, T2Error> {
    unsafe {
        let mut data_read = 0u32;
        let l_res = (*p_tile.comps.as_mut_ptr().add(p_pi.compno as usize))
            .resolutions
            .add(p_pi.resno as usize);
        let mut manager = p_pi.manager;
        let mut l_band = (*l_res).bands.as_mut_ptr();
        let mut bandno = 0;
        while bandno < (*l_res).numbands {
            let l_prc = (*l_band).precincts.add(p_pi.precno as usize);
            if ((*l_band).x1 - (*l_band).x0 == 0) || ((*l_band).y1 - (*l_band).y0 == 0) {
                l_band = l_band.add(1);
                bandno += 1;
                continue;
            }
            let l_nb_code_blocks = (*l_prc).cw * (*l_prc).ch;
            let mut l_cblk = match (*l_prc).cblks {
                tcd::TcdCblks::Dec(cblks) => cblks,
                _ => ptr::null_mut(),
            };
            let mut cblkno = 0;
            while cblkno < l_nb_code_blocks {
                if (*l_cblk).numnewpasses == 0 {
                    l_cblk = l_cblk.add(1);
                    cblkno += 1;
                    continue;
                }
                let mut l_seg;
                if (*l_cblk).numsegs == 0 {
                    l_seg = (*l_cblk).segs;
                    (*l_cblk).numsegs += 1;
                } else {
                    l_seg = (*l_cblk).segs.add((*l_cblk).numsegs as usize - 1);
                    if (*l_seg).numpasses == (*l_seg).maxpasses {
                        l_seg = l_seg.add(1);
                        (*l_cblk).numsegs += 1;
                    }
                }
                loop {
                    // C detected overflow with `a + b < a` (unsigned wrap); in Rust that
                    // panics in debug, so use checked_add: overflow == too long.
                    let too_long = match data_read.checked_add((*l_seg).newlen) {
                        None => true,
                        Some(sum) => sum > p_max_length,
                    };
                    if too_long {
                        if p_t2.cp.strict {
                            manager
                                .as_mut()
                                .emit(event::EventKind::Error, c"skip: segment too long\n");
                            return Err(T2Error::SegmentTooLong);
                        } else {
                            manager
                                .as_mut()
                                .emit(event::EventKind::Warning, c"skip: segment too long\n");
                            return Ok(p_max_length);
                        }
                    }
                    data_read += (*l_seg).newlen;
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
        Ok(data_read)
    }
}

/// Original C function: `opj_t2_init_seg` (openjpeg/src/lib/openjp2/t2.c:1659).
///
pub fn opj_t2_init_seg(cblk: &mut tcd::opj_tcd_cblk_dec, index: u32, cblksty: u32, first: bool) {
    let l_nb_segs = index + 1;
    if l_nb_segs > cblk.m_current_max_segs {
        let l_m_current_max_segs = cblk.m_current_max_segs + OPJ_J2K_DEFAULT_NB_SEGS;
        cblk.segs_storage
            .resize(l_m_current_max_segs as usize, tcd::opj_tcd_seg::default());
        cblk.segs = cblk.segs_storage.as_mut_ptr();
        cblk.m_current_max_segs = l_m_current_max_segs;
    }

    let previous_maxpasses = index
        .checked_sub(1)
        .map(|prev| cblk.segs_storage[prev as usize].maxpasses);
    let seg = &mut cblk.segs_storage[index as usize];
    tcd::opj_tcd_reinit_segment(seg);

    if (cblksty & J2K_CCP_CBLKSTY_TERMALL) != 0 {
        seg.maxpasses = 1;
    } else if (cblksty & J2K_CCP_CBLKSTY_LAZY) != 0 {
        if first {
            seg.maxpasses = 10;
        } else {
            let prev_maxpasses = previous_maxpasses.unwrap_or(10);
            seg.maxpasses = if prev_maxpasses == 1 || prev_maxpasses == 10 {
                2
            } else {
                1
            };
        }
    } else {
        seg.maxpasses = 109;
    }
}
