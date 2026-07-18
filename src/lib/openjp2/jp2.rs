use super::*;
use core::mem::size_of;
use core::ptr;
use std::io::Write;

// Translation scaffold for OpenJPEG core module `jp2`.

const JP2_JP: u32 = 0x6a50_2020;
const JP2_FTYP: u32 = 0x6674_7970;
const JP2_JP2H: u32 = 0x6a70_3268;
const JP2_IHDR: u32 = 0x6968_6472;
const JP2_COLR: u32 = 0x636f_6c72;
const JP2_JP2C: u32 = 0x6a70_3263;
const JP2_PCLR: u32 = 0x7063_6c72;
const JP2_CMAP: u32 = 0x636d_6170;
const JP2_CDEF: u32 = 0x6364_6566;
const JP2_BPCC: u32 = 0x6270_6363;
const JP2_JP2: u32 = 0x6a70_3220;
const JPIP_IPTR: u32 = 0x6970_7472;
const JPIP_FIDX: u32 = 0x6669_6478;
const JPIP_CIDX: u32 = 0x6369_6478;

const JP2_STATE_NONE: u32 = 0x0;
const JP2_STATE_SIGNATURE: u32 = 0x1;
const JP2_STATE_FILE_TYPE: u32 = 0x2;
const JP2_STATE_HEADER: u32 = 0x4;
const JP2_STATE_CODESTREAM: u32 = 0x8;
const JP2_STATE_UNKNOWN: u32 = 0x7fff_ffff;

const JP2_IMG_STATE_NONE: u32 = 0x0;
const JP2_IMG_STATE_UNKNOWN: u32 = 0x7fff_ffff;

const OPJ_DPARAMETERS_IGNORE_PCLR_CMAP_CDEF_FLAG: u32 = 0x0001;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_jp2_cdef_info {
    /// C type: `u16`
    pub cn: u16,
    /// C type: `u16`
    pub typ: u16,
    /// C type: `u16`
    pub asoc: u16,
}

#[derive(Clone, Debug, Default)]
pub struct opj_jp2_cdef {
    /// C type: `opj_jp2_cdef_info_t *`
    pub info: *mut opj_jp2_cdef_info,
    pub info_storage: Vec<opj_jp2_cdef_info>,
    /// C type: `u16`
    pub n: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_jp2_cmap_comp {
    /// C type: `u16`
    pub cmp: u16,
    /// C type: `u8`
    pub mtyp: u8,
    /// C type: `u8`
    pub pcol: u8,
}

#[derive(Clone, Debug, Default)]
pub struct opj_jp2_pclr {
    /// C type: `u32 *`
    pub entries: *mut u32,
    pub entries_storage: Vec<u32>,
    /// C type: `u8 *`
    pub channel_sign: *mut u8,
    pub channel_sign_storage: Vec<u8>,
    /// C type: `u8 *`
    pub channel_size: *mut u8,
    pub channel_size_storage: Vec<u8>,
    /// C type: `opj_jp2_cmap_comp_t *`
    pub cmap: *mut opj_jp2_cmap_comp,
    pub cmap_storage: Vec<opj_jp2_cmap_comp>,
    /// C type: `u16`
    pub nr_entries: u16,
    /// C type: `u8`
    pub nr_channels: u8,
}

#[derive(Clone, Debug, Default)]
pub struct opj_jp2_color {
    /// C type: `u8 *`
    pub icc_profile_buf: *mut u8,
    pub icc_profile_storage: Vec<u8>,
    /// C type: `u32`
    pub icc_profile_len: u32,
    /// C type: `opj_jp2_cdef_t *`
    pub jp2_cdef: *mut opj_jp2_cdef,
    /// C type: `opj_jp2_pclr_t *`
    pub jp2_pclr: *mut opj_jp2_pclr,
    /// C type: `u8`
    pub jp2_has_colr: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_jp2_comps {
    /// C type: `u32`
    pub depth: u32,
    /// C type: `u32`
    pub sgnd: u32,
    /// C type: `u32`
    pub bpcc: u32,
}

#[derive(Clone, Debug, Default)]
pub struct opj_jp2 {
    /// C type: `opj_j2k_t *`
    pub j2k: *mut j2k::opj_j2k,
    /// C type: `struct opj_procedure_list *`
    pub m_validation_list: Option<function_list::ProcedureList<opj_jp2>>,
    /// C type: `struct opj_procedure_list *`
    pub m_procedure_list: Option<function_list::ProcedureList<opj_jp2>>,
    /// C type: `u32`
    pub w: u32,
    /// C type: `u32`
    pub h: u32,
    /// C type: `u32`
    pub numcomps: u32,
    /// C type: `u32`
    pub bpc: u32,
    /// C type: `u32`
    pub c: u32,
    /// C type: `u32`
    pub unk_c: u32,
    /// C type: `u32`
    pub ipr: u32,
    /// C type: `u32`
    pub meth: u32,
    /// C type: `u32`
    pub approx: u32,
    /// C type: `u32`
    pub enumcs: u32,
    /// C type: `u32`
    pub precedence: u32,
    /// C type: `u32`
    pub brand: u32,
    /// C type: `u32`
    pub minversion: u32,
    /// C type: `u32`
    pub numcl: u32,
    /// C type: `u32 *`
    pub cl: *mut u32,
    pub cl_storage: Vec<u32>,
    /// C type: `opj_jp2_comps_t *`
    pub comps: *mut opj_jp2_comps,
    pub comps_storage: Vec<opj_jp2_comps>,
    /// C type: `i64`
    pub j2k_codestream_offset: i64,
    /// C type: `i64`
    pub jpip_iptr_offset: i64,
    /// C type: `OPJ_BOOL`
    pub jpip_on: bool,
    /// C type: `u32`
    pub jp2_state: u32,
    /// C type: `u32`
    pub jp2_img_state: u32,
    /// C type: `opj_jp2_color_t`
    pub color: opj_jp2_color,
    /// C type: `OPJ_BOOL`
    pub ignore_pclr_cmap_cdef: bool,
    /// C type: `u8`
    pub has_jp2h: u8,
    /// C type: `u8`
    pub has_ihdr: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_jp2_box {
    /// C type: `u32`
    pub length: u32,
    /// C type: `u32`
    pub type_: u32,
    /// C type: `i32`
    pub init_pos: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct opj_jp2_header_handler {
    /// C type: `u32`
    pub id: u32,
    /// C type: `OPJ_BOOL(*)(...)`
    pub handler: unsafe fn(*mut opj_jp2, *mut u8, u32, *mut event::opj_event_mgr) -> bool,
}

#[derive(Clone, Debug, Default)]
pub struct opj_jp2_img_header_writer_handler {
    /// C type: `u8*(*)(...)`
    pub handler: Option<unsafe fn(*mut opj_jp2) -> Vec<u8>>,
    /// C type: `u8 *`
    pub m_data: Vec<u8>,
    /// C type: `u32`
    pub m_size: u32,
}

/// Original C function: `opj_jp2_read_boxhdr` (openjpeg/src/lib/openjp2/jp2.c:473).
pub unsafe fn opj_jp2_read_boxhdr(
    box_: *mut opj_jp2_box,
    p_number_bytes_read: *mut u32,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut l_data_header = [0u8; 8];

    assert!(!cio.is_null());
    assert!(!box_.is_null());
    assert!(!p_number_bytes_read.is_null());
    assert!(!p_manager.is_null());

    *p_number_bytes_read =
        cio::opj_stream_read_data(cio, l_data_header.as_mut_ptr(), 8, p_manager) as u32;
    if *p_number_bytes_read != 8 {
        return false;
    }

    cio::opj_read_bytes_be(l_data_header.as_ptr(), &mut (*box_).length, 4);
    cio::opj_read_bytes_be(l_data_header.as_ptr().add(4), &mut (*box_).type_, 4);

    if (*box_).length == 0 {
        let bleft = cio::opj_stream_get_number_byte_left(&*cio);
        if bleft > (0xffff_ffffu32 - 8) as i64 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Cannot handle box sizes higher than 2^32\n".as_ptr(),
            );
            return false;
        }
        (*box_).length = bleft as u32 + 8;
        return true;
    }

    if (*box_).length == 1 {
        let mut l_xl_part_size = 0u32;
        let l_nb_bytes_read =
            cio::opj_stream_read_data(cio, l_data_header.as_mut_ptr(), 8, p_manager) as u32;
        if l_nb_bytes_read != 8 {
            if l_nb_bytes_read > 0 {
                *p_number_bytes_read += l_nb_bytes_read;
            }
            return false;
        }

        *p_number_bytes_read = 16;
        cio::opj_read_bytes_be(l_data_header.as_ptr(), &mut l_xl_part_size, 4);
        if l_xl_part_size != 0 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Cannot handle box sizes higher than 2^32\n".as_ptr(),
            );
            return false;
        }
        cio::opj_read_bytes_be(l_data_header.as_ptr().add(4), &mut (*box_).length, 4);
    }
    true
}

/// Original C function: `jp2_write_url` (openjpeg/src/lib/openjp2/jp2.c:537).
pub unsafe fn jp2_write_url(cio: *mut cio::Stream, idx_file: i8) {
    let _ = cio;
    let _ = idx_file;
}

/// Original C function: `opj_jp2_read_ihdr` (openjpeg/src/lib/openjp2/jp2.c:561).
pub unsafe fn opj_jp2_read_ihdr(
    jp2: *mut opj_jp2,
    mut p_image_header_data: *mut u8,
    p_image_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!p_image_header_data.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());

    if !(*jp2).comps.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Warning,
            c"Ignoring ihdr box. First ihdr box already read\n".as_ptr(),
        );
        return true;
    }

    if p_image_header_size != 14 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Bad image header box (bad size)\n".as_ptr(),
        );
        return false;
    }

    cio::opj_read_bytes_be(p_image_header_data, &mut (*jp2).h, 4);
    p_image_header_data = p_image_header_data.add(4);
    cio::opj_read_bytes_be(p_image_header_data, &mut (*jp2).w, 4);
    p_image_header_data = p_image_header_data.add(4);
    cio::opj_read_bytes_be(p_image_header_data, &mut (*jp2).numcomps, 2);
    p_image_header_data = p_image_header_data.add(2);

    if (*jp2).h < 1 || (*jp2).w < 1 || (*jp2).numcomps < 1 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Wrong values for w, h or numcomps (ihdr)\n".as_ptr(),
        );
        return false;
    }
    if ((*jp2).numcomps - 1) >= 16384 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Invalid number of components (ihdr)\n".as_ptr(),
        );
        return false;
    }

    (*jp2)
        .comps_storage
        .resize((*jp2).numcomps as usize, opj_jp2_comps::default());
    (*jp2).comps = (*jp2).comps_storage.as_mut_ptr();

    cio::opj_read_bytes_be(p_image_header_data, &mut (*jp2).bpc, 1);
    p_image_header_data = p_image_header_data.add(1);
    cio::opj_read_bytes_be(p_image_header_data, &mut (*jp2).c, 1);
    p_image_header_data = p_image_header_data.add(1);

    if (*jp2).c != 7 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Info,
            c"JP2 IHDR box: compression type indicates non-conforming JP2 file\n".as_ptr(),
        );
    }

    cio::opj_read_bytes_be(p_image_header_data, &mut (*jp2).unk_c, 1);
    p_image_header_data = p_image_header_data.add(1);
    cio::opj_read_bytes_be(p_image_header_data, &mut (*jp2).ipr, 1);

    if !(*jp2).j2k.is_null() {
        (*(*jp2).j2k).ihdr_w = (*jp2).w;
        (*(*jp2).j2k).ihdr_h = (*jp2).h;
    }
    (*jp2).has_ihdr = 1;

    true
}

/// Original C function: `opj_jp2_write_ihdr` (openjpeg/src/lib/openjp2/jp2.c:636).
pub unsafe fn opj_jp2_write_ihdr(jp2: *mut opj_jp2) -> Vec<u8> {
    assert!(!jp2.is_null());

    let mut l_ihdr_data = vec![0u8; 22];
    let mut l_current_ihdr_ptr = l_ihdr_data.as_mut_ptr();

    cio::opj_write_bytes_be(l_current_ihdr_ptr, 22, 4);
    l_current_ihdr_ptr = l_current_ihdr_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ihdr_ptr, JP2_IHDR, 4);
    l_current_ihdr_ptr = l_current_ihdr_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ihdr_ptr, (*jp2).h, 4);
    l_current_ihdr_ptr = l_current_ihdr_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ihdr_ptr, (*jp2).w, 4);
    l_current_ihdr_ptr = l_current_ihdr_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ihdr_ptr, (*jp2).numcomps, 2);
    l_current_ihdr_ptr = l_current_ihdr_ptr.add(2);
    cio::opj_write_bytes_be(l_current_ihdr_ptr, (*jp2).bpc, 1);
    l_current_ihdr_ptr = l_current_ihdr_ptr.add(1);
    cio::opj_write_bytes_be(l_current_ihdr_ptr, (*jp2).c, 1);
    l_current_ihdr_ptr = l_current_ihdr_ptr.add(1);
    cio::opj_write_bytes_be(l_current_ihdr_ptr, (*jp2).unk_c, 1);
    l_current_ihdr_ptr = l_current_ihdr_ptr.add(1);
    cio::opj_write_bytes_be(l_current_ihdr_ptr, (*jp2).ipr, 1);

    l_ihdr_data
}

/// Original C function: `opj_jp2_write_bpcc` (openjpeg/src/lib/openjp2/jp2.c:688).
pub unsafe fn opj_jp2_write_bpcc(jp2: *mut opj_jp2) -> Vec<u8> {
    assert!(!jp2.is_null());

    let l_bpcc_size = 8 + (*jp2).numcomps;
    let mut l_bpcc_data = vec![0u8; l_bpcc_size as usize];

    let mut l_current_bpcc_ptr = l_bpcc_data.as_mut_ptr();
    cio::opj_write_bytes_be(l_current_bpcc_ptr, l_bpcc_size, 4);
    l_current_bpcc_ptr = l_current_bpcc_ptr.add(4);
    cio::opj_write_bytes_be(l_current_bpcc_ptr, JP2_BPCC, 4);
    l_current_bpcc_ptr = l_current_bpcc_ptr.add(4);

    let mut i = 0u32;
    while i < (*jp2).numcomps {
        cio::opj_write_bytes_be(l_current_bpcc_ptr, (*(*jp2).comps.add(i as usize)).bpcc, 1);
        l_current_bpcc_ptr = l_current_bpcc_ptr.add(1);
        i += 1;
    }

    l_bpcc_data
}

/// Original C function: `opj_jp2_read_bpcc` (openjpeg/src/lib/openjp2/jp2.c:727).
pub unsafe fn opj_jp2_read_bpcc(
    jp2: *mut opj_jp2,
    mut p_bpc_header_data: *mut u8,
    p_bpc_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!p_bpc_header_data.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());

    if (*jp2).bpc != 255 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Warning,
            c"A BPCC header box is available although IHDR indicates constant bit depth\n".as_ptr(),
        );
    }

    if p_bpc_header_size != (*jp2).numcomps {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Bad BPCC header box (bad size)\n".as_ptr(),
        );
        return false;
    }

    let mut i = 0u32;
    while i < (*jp2).numcomps {
        cio::opj_read_bytes_be(
            p_bpc_header_data,
            &mut (*(*jp2).comps.add(i as usize)).bpcc,
            1,
        );
        p_bpc_header_data = p_bpc_header_data.add(1);
        i += 1;
    }

    true
}

/// Original C function: `opj_jp2_write_cdef` (openjpeg/src/lib/openjp2/jp2.c:762).
pub unsafe fn opj_jp2_write_cdef(jp2: *mut opj_jp2) -> Vec<u8> {
    assert!(!jp2.is_null());
    assert!(!(*jp2).color.jp2_cdef.is_null());
    assert!(!(*(*jp2).color.jp2_cdef).info.is_null());
    assert!((*(*jp2).color.jp2_cdef).n > 0);

    let mut l_cdef_size = 10u32;
    l_cdef_size += 6 * (*(*jp2).color.jp2_cdef).n as u32;

    let mut l_cdef_data = vec![0u8; l_cdef_size as usize];

    let mut l_current_cdef_ptr = l_cdef_data.as_mut_ptr();
    cio::opj_write_bytes_be(l_current_cdef_ptr, l_cdef_size, 4);
    l_current_cdef_ptr = l_current_cdef_ptr.add(4);
    cio::opj_write_bytes_be(l_current_cdef_ptr, JP2_CDEF, 4);
    l_current_cdef_ptr = l_current_cdef_ptr.add(4);
    cio::opj_write_bytes_be(l_current_cdef_ptr, (*(*jp2).color.jp2_cdef).n as u32, 2);
    l_current_cdef_ptr = l_current_cdef_ptr.add(2);

    let mut i = 0u16;
    while i < (*(*jp2).color.jp2_cdef).n {
        let info = (*(*jp2).color.jp2_cdef).info.add(i as usize);
        cio::opj_write_bytes_be(l_current_cdef_ptr, (*info).cn as u32, 2);
        l_current_cdef_ptr = l_current_cdef_ptr.add(2);
        cio::opj_write_bytes_be(l_current_cdef_ptr, (*info).typ as u32, 2);
        l_current_cdef_ptr = l_current_cdef_ptr.add(2);
        cio::opj_write_bytes_be(l_current_cdef_ptr, (*info).asoc as u32, 2);
        l_current_cdef_ptr = l_current_cdef_ptr.add(2);
        i += 1;
    }

    l_cdef_data
}

/// Original C function: `opj_jp2_write_colr` (openjpeg/src/lib/openjp2/jp2.c:813).
pub unsafe fn opj_jp2_write_colr(jp2: *mut opj_jp2) -> Vec<u8> {
    assert!(!jp2.is_null());
    assert!((*jp2).meth == 1 || (*jp2).meth == 2);

    let mut l_colr_size = 11u32;
    match (*jp2).meth {
        1 => l_colr_size += 4,
        2 => l_colr_size += (*jp2).color.icc_profile_len,
        _ => return Vec::new(),
    }

    let mut l_colr_data = vec![0u8; l_colr_size as usize];
    let mut l_current_colr_ptr = l_colr_data.as_mut_ptr();

    cio::opj_write_bytes_be(l_current_colr_ptr, l_colr_size, 4);
    l_current_colr_ptr = l_current_colr_ptr.add(4);
    cio::opj_write_bytes_be(l_current_colr_ptr, JP2_COLR, 4);
    l_current_colr_ptr = l_current_colr_ptr.add(4);
    cio::opj_write_bytes_be(l_current_colr_ptr, (*jp2).meth, 1);
    l_current_colr_ptr = l_current_colr_ptr.add(1);
    cio::opj_write_bytes_be(l_current_colr_ptr, (*jp2).precedence, 1);
    l_current_colr_ptr = l_current_colr_ptr.add(1);
    cio::opj_write_bytes_be(l_current_colr_ptr, (*jp2).approx, 1);
    l_current_colr_ptr = l_current_colr_ptr.add(1);

    if (*jp2).meth == 1 {
        cio::opj_write_bytes_be(l_current_colr_ptr, (*jp2).enumcs, 4);
    } else if (*jp2).meth == 2 {
        let mut i = 0u32;
        while i < (*jp2).color.icc_profile_len {
            cio::opj_write_bytes_be(
                l_current_colr_ptr,
                *(*jp2).color.icc_profile_buf.add(i as usize) as u32,
                1,
            );
            l_current_colr_ptr = l_current_colr_ptr.add(1);
            i += 1;
        }
    }

    l_colr_data
}

/// Original C function: `opj_jp2_free_pclr` (openjpeg/src/lib/openjp2/jp2.c:880).
pub unsafe fn opj_jp2_free_pclr(color: *mut opj_jp2_color) {
    drop(Box::from_raw((*color).jp2_pclr));
    (*color).jp2_pclr = ptr::null_mut();
}

/// Original C function: `opj_jp2_check_color` (openjpeg/src/lib/openjp2/jp2.c:894).
pub unsafe fn opj_jp2_check_color(
    image: *mut openjpeg::opj_image,
    color: *mut opj_jp2_color,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    if !(*color).jp2_cdef.is_null() {
        let info = (*(*color).jp2_cdef).info;
        let n = (*(*color).jp2_cdef).n;
        let mut nr_channels = (*image).numcomps;

        if !(*color).jp2_pclr.is_null() && !(*(*color).jp2_pclr).cmap.is_null() {
            nr_channels = (*(*color).jp2_pclr).nr_channels as u32;
        }

        let mut i = 0u16;
        while i < n {
            if (*info.add(i as usize)).cn as u32 >= nr_channels {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Invalid component index.\n".as_ptr(),
                );
                return false;
            }
            if (*info.add(i as usize)).asoc != 65535
                && (*info.add(i as usize)).asoc > 0
                && ((*info.add(i as usize)).asoc - 1) as u32 >= nr_channels
            {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Invalid component index.\n".as_ptr(),
                );
                return false;
            }
            i += 1;
        }

        while nr_channels > 0 {
            i = 0;
            while i < n {
                if (*info.add(i as usize)).cn as u32 == nr_channels - 1 {
                    break;
                }
                i += 1;
            }
            if i == n {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Incomplete channel definitions.\n".as_ptr(),
                );
                return false;
            }
            nr_channels -= 1;
        }
    }

    if !(*color).jp2_pclr.is_null() && !(*(*color).jp2_pclr).cmap.is_null() {
        let nr_channels = (*(*color).jp2_pclr).nr_channels as u16;
        let cmap = (*(*color).jp2_pclr).cmap;
        let mut is_sane = 1;
        let mut i = 0u16;

        while i < nr_channels {
            if (*cmap.add(i as usize)).cmp as u32 >= (*image).numcomps {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Invalid component index.\n".as_ptr(),
                );
                is_sane = 0;
            }
            i += 1;
        }

        let mut pcol_usage = vec![false; nr_channels as usize];

        i = 0;
        while i < nr_channels {
            let mtyp = (*cmap.add(i as usize)).mtyp;
            let pcol = (*cmap.add(i as usize)).pcol;
            if mtyp != 0 && mtyp != 1 {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Invalid cmap mtyp.\n".as_ptr(),
                );
                is_sane = 0;
            } else if pcol as u16 >= nr_channels {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Invalid component/palette index for direct mapping.\n".as_ptr(),
                );
                is_sane = 0;
            } else if pcol_usage[pcol as usize] && mtyp == 1 {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Component is mapped twice.\n".as_ptr(),
                );
                is_sane = 0;
            } else if mtyp == 0 && pcol != 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Direct use has non-zero pcol.\n".as_ptr(),
                );
                is_sane = 0;
            } else if mtyp == 1 && pcol as u16 != i {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Implementation limitation: palette pcol should equal channel index.\n"
                        .as_ptr(),
                );
                is_sane = 0;
            } else {
                pcol_usage[pcol as usize] = true;
            }
            i += 1;
        }

        i = 0;
        while i < nr_channels {
            if !pcol_usage[i as usize] && (*cmap.add(i as usize)).mtyp != 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Component doesn't have a mapping.\n".as_ptr(),
                );
                is_sane = 0;
            }
            i += 1;
        }

        if is_sane != 0 && (*image).numcomps == 1 {
            i = 0;
            while i < nr_channels {
                if !pcol_usage[i as usize] {
                    is_sane = 0;
                    event::opj_event_msg(
                        p_manager,
                        event::EventKind::Warning,
                        c"Component mapping seems wrong. Trying to correct.\n".as_ptr(),
                    );
                    break;
                }
                i += 1;
            }
            if is_sane == 0 {
                is_sane = 1;
                i = 0;
                while i < nr_channels {
                    (*cmap.add(i as usize)).mtyp = 1;
                    (*cmap.add(i as usize)).pcol = i as u8;
                    i += 1;
                }
            }
        }

        if is_sane == 0 {
            return false;
        }
    }

    true
}

/// Original C function: `opj_jp2_apply_pclr` (openjpeg/src/lib/openjp2/jp2.c:1036).
pub unsafe fn opj_jp2_apply_pclr(
    image: *mut openjpeg::opj_image,
    color: *mut opj_jp2_color,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let channel_size = (*(*color).jp2_pclr).channel_size;
    let channel_sign = (*(*color).jp2_pclr).channel_sign;
    let entries = (*(*color).jp2_pclr).entries;
    let cmap = (*(*color).jp2_pclr).cmap;
    let nr_channels = (*(*color).jp2_pclr).nr_channels as u16;

    let mut i = 0u16;
    while i < nr_channels {
        let cmp = (*cmap.add(i as usize)).cmp;
        let comps = (*image).comps as *mut openjpeg::opj_image_comp;
        if (*comps.add(cmp as usize)).data.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"image component data is NULL in opj_jp2_apply_pclr().\n".as_ptr(),
            );
            return false;
        }
        i += 1;
    }

    let old_comps = (*image).comps as *mut openjpeg::opj_image_comp;
    let old_components =
        core::slice::from_raw_parts(old_comps, (*image).numcomps as usize).to_vec();
    let mut new_components = vec![openjpeg::opj_image_comp::default(); nr_channels as usize];

    i = 0;
    while i < nr_channels {
        let pcol = (*cmap.add(i as usize)).pcol as u16;
        let cmp = (*cmap.add(i as usize)).cmp;
        let dst_index = if (*cmap.add(i as usize)).mtyp == 0 {
            i
        } else {
            pcol
        };
        if (*cmap.add(i as usize)).mtyp == 0 {
            new_components[i as usize] = old_components[cmp as usize].clone();
        } else {
            new_components[dst_index as usize] = old_components[cmp as usize].clone();
        }

        let comp = &mut new_components[dst_index as usize];
        let samples = (*old_comps.add(cmp as usize))
            .w
            .checked_mul((*old_comps.add(cmp as usize)).h)
            .map(|value| value as usize);
        let Some(samples) = samples else {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Memory allocation failure in opj_jp2_apply_pclr().\n".as_ptr(),
            );
            return false;
        };
        comp.data_storage = vec![0; samples];
        comp.data = comp.data_storage.as_mut_ptr();
        comp.prec = *channel_size.add(i as usize) as u32;
        comp.sgnd = *channel_sign.add(i as usize) as u32;
        i += 1;
    }

    let top_k = (*(*color).jp2_pclr).nr_entries as i32 - 1;
    i = 0;
    while i < nr_channels {
        let cmp = (*cmap.add(i as usize)).cmp;
        let pcol = (*cmap.add(i as usize)).pcol as u16;
        let old_comp = &old_components[cmp as usize];
        let src = old_comp.data as *mut i32;
        let max = new_components[i as usize].w * new_components[i as usize].h;

        if (*cmap.add(i as usize)).mtyp == 0 {
            let dst = new_components[i as usize].data as *mut i32;
            let mut j = 0u32;
            while j < max {
                *dst.add(j as usize) = if old_comp.data_storage.is_empty() {
                    *src.add(j as usize)
                } else {
                    old_comp.data_storage[j as usize]
                };
                j += 1;
            }
        } else {
            let dst = new_components[pcol as usize].data as *mut i32;
            let mut j = 0u32;
            while j < max {
                let mut k = if old_comp.data_storage.is_empty() {
                    *src.add(j as usize)
                } else {
                    old_comp.data_storage[j as usize]
                };
                if k < 0 {
                    k = 0;
                } else if k > top_k {
                    k = top_k;
                }
                *dst.add(j as usize) =
                    *entries.add(k as usize * nr_channels as usize + pcol as usize) as i32;
                j += 1;
            }
        }
        i += 1;
    }

    (*image).comps_storage = new_components;
    (*image).comps = (*image).comps_storage.as_mut_ptr();
    (*image).numcomps = nr_channels as u32;

    true
}

/// Original C function: `opj_jp2_read_pclr` (openjpeg/src/lib/openjp2/jp2.c:1152).
pub unsafe fn opj_jp2_read_pclr(
    jp2: *mut opj_jp2,
    mut p_pclr_header_data: *mut u8,
    p_pclr_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let orig_header_data = p_pclr_header_data;
    assert!(!p_pclr_header_data.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());

    if !(*jp2).color.jp2_pclr.is_null() || p_pclr_header_size < 3 {
        return false;
    }

    let mut l_value = 0u32;
    cio::opj_read_bytes_be(p_pclr_header_data, &mut l_value, 2);
    p_pclr_header_data = p_pclr_header_data.add(2);
    let nr_entries = l_value as u16;
    if nr_entries == 0 || nr_entries > 1024 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Invalid PCLR box entries\n".as_ptr(),
        );
        return false;
    }

    cio::opj_read_bytes_be(p_pclr_header_data, &mut l_value, 1);
    p_pclr_header_data = p_pclr_header_data.add(1);
    let nr_channels = l_value as u16;
    if nr_channels == 0 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Invalid PCLR box. Reports 0 palette columns\n".as_ptr(),
        );
        return false;
    }

    if p_pclr_header_size < 3 + nr_channels as u32 {
        return false;
    }

    let mut jp2_pclr = Box::new(opj_jp2_pclr::default());
    jp2_pclr
        .entries_storage
        .resize(nr_channels as usize * nr_entries as usize, 0);
    jp2_pclr
        .channel_size_storage
        .resize(nr_channels as usize, 0);
    jp2_pclr
        .channel_sign_storage
        .resize(nr_channels as usize, 0);
    jp2_pclr.entries = jp2_pclr.entries_storage.as_mut_ptr();
    jp2_pclr.channel_size = jp2_pclr.channel_size_storage.as_mut_ptr();
    jp2_pclr.channel_sign = jp2_pclr.channel_sign_storage.as_mut_ptr();
    jp2_pclr.nr_entries = nr_entries;
    jp2_pclr.nr_channels = nr_channels as u8;
    jp2_pclr.cmap = ptr::null_mut();
    (*jp2).color.jp2_pclr = Box::into_raw(jp2_pclr);
    let entries = (*(*jp2).color.jp2_pclr).entries;
    let channel_size = (*(*jp2).color.jp2_pclr).channel_size;
    let channel_sign = (*(*jp2).color.jp2_pclr).channel_sign;

    let mut i = 0u16;
    while i < nr_channels {
        cio::opj_read_bytes_be(p_pclr_header_data, &mut l_value, 1);
        p_pclr_header_data = p_pclr_header_data.add(1);
        *channel_size.add(i as usize) = ((l_value & 0x7f) + 1) as u8;
        *channel_sign.add(i as usize) = if (l_value & 0x80) != 0 { 1 } else { 0 };
        i += 1;
    }

    let mut entry_ptr = entries;
    let mut j = 0u16;
    while j < nr_entries {
        i = 0;
        while i < nr_channels {
            let bytes_to_read = ((*channel_size.add(i as usize) as u32 + 7) >> 3).min(4);
            if p_pclr_header_data.offset_from(orig_header_data) as u32 + bytes_to_read
                > p_pclr_header_size
            {
                return false;
            }
            cio::opj_read_bytes_be(p_pclr_header_data, &mut l_value, bytes_to_read);
            p_pclr_header_data = p_pclr_header_data.add(bytes_to_read as usize);
            *entry_ptr = l_value;
            entry_ptr = entry_ptr.add(1);
            i += 1;
        }
        j += 1;
    }

    true
}

/// Original C function: `opj_jp2_read_cmap` (openjpeg/src/lib/openjp2/jp2.c:1266).
pub unsafe fn opj_jp2_read_cmap(
    jp2: *mut opj_jp2,
    mut p_cmap_header_data: *mut u8,
    p_cmap_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!jp2.is_null());
    assert!(!p_cmap_header_data.is_null());
    assert!(!p_manager.is_null());

    if (*jp2).color.jp2_pclr.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Need to read a PCLR box before the CMAP box.\n".as_ptr(),
        );
        return false;
    }

    if !(*(*jp2).color.jp2_pclr).cmap.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Only one CMAP box is allowed.\n".as_ptr(),
        );
        return false;
    }

    let nr_channels = (*(*jp2).color.jp2_pclr).nr_channels;
    if p_cmap_header_size < nr_channels as u32 * 4 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Insufficient data for CMAP box.\n".as_ptr(),
        );
        return false;
    }

    (*(*jp2).color.jp2_pclr)
        .cmap_storage
        .resize(nr_channels as usize, opj_jp2_cmap_comp::default());
    let cmap = (*(*jp2).color.jp2_pclr).cmap_storage.as_mut_ptr();

    let mut i = 0u8;
    let mut l_value = 0u32;
    while i < nr_channels {
        cio::opj_read_bytes_be(p_cmap_header_data, &mut l_value, 2);
        p_cmap_header_data = p_cmap_header_data.add(2);
        (*cmap.add(i as usize)).cmp = l_value as u16;
        cio::opj_read_bytes_be(p_cmap_header_data, &mut l_value, 1);
        p_cmap_header_data = p_cmap_header_data.add(1);
        (*cmap.add(i as usize)).mtyp = l_value as u8;
        cio::opj_read_bytes_be(p_cmap_header_data, &mut l_value, 1);
        p_cmap_header_data = p_cmap_header_data.add(1);
        (*cmap.add(i as usize)).pcol = l_value as u8;
        i += 1;
    }

    (*(*jp2).color.jp2_pclr).cmap = cmap;
    true
}

/// Original C function: `opj_jp2_apply_cdef` (openjpeg/src/lib/openjp2/jp2.c:1329).
pub unsafe fn opj_jp2_apply_cdef(
    image: *mut openjpeg::opj_image,
    color: *mut opj_jp2_color,
    manager: *mut event::opj_event_mgr,
) {
    let info = (*(*color).jp2_cdef).info;
    let n = (*(*color).jp2_cdef).n;
    let comps = (*image).comps as *mut openjpeg::opj_image_comp;

    let mut i = 0u16;
    while i < n {
        let asoc = (*info.add(i as usize)).asoc;
        let cn = (*info.add(i as usize)).cn;

        if cn as u32 >= (*image).numcomps {
            event::opj_event_msg(
                manager,
                event::EventKind::Warning,
                c"opj_jp2_apply_cdef: cn >= numcomps\n".as_ptr(),
            );
            i += 1;
            continue;
        }
        if asoc == 0 || asoc == 65535 {
            (*comps.add(cn as usize)).alpha = (*info.add(i as usize)).typ;
            i += 1;
            continue;
        }

        let acn = asoc - 1;
        if acn as u32 >= (*image).numcomps {
            event::opj_event_msg(
                manager,
                event::EventKind::Warning,
                c"opj_jp2_apply_cdef: acn >= numcomps\n".as_ptr(),
            );
            i += 1;
            continue;
        }

        if cn != acn && (*info.add(i as usize)).typ == 0 {
            ptr::swap(comps.add(cn as usize), comps.add(acn as usize));

            let mut j = i + 1;
            while j < n {
                if (*info.add(j as usize)).cn == cn {
                    (*info.add(j as usize)).cn = acn;
                } else if (*info.add(j as usize)).cn == acn {
                    (*info.add(j as usize)).cn = cn;
                }
                j += 1;
            }
        }

        (*comps.add(cn as usize)).alpha = (*info.add(i as usize)).typ;
        i += 1;
    }

    drop(Box::from_raw((*color).jp2_cdef));
    (*color).jp2_cdef = ptr::null_mut();
}

/// Original C function: `opj_jp2_read_cdef` (openjpeg/src/lib/openjp2/jp2.c:1392).
pub unsafe fn opj_jp2_read_cdef(
    jp2: *mut opj_jp2,
    mut p_cdef_header_data: *mut u8,
    p_cdef_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!jp2.is_null());
    assert!(!p_cdef_header_data.is_null());
    assert!(!p_manager.is_null());

    if !(*jp2).color.jp2_cdef.is_null() {
        return false;
    }

    if p_cdef_header_size < 2 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Insufficient data for CDEF box.\n".as_ptr(),
        );
        return false;
    }

    let mut l_value = 0u32;
    cio::opj_read_bytes_be(p_cdef_header_data, &mut l_value, 2);
    p_cdef_header_data = p_cdef_header_data.add(2);

    if l_value as u16 == 0 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Number of channel description is equal to zero in CDEF box.\n".as_ptr(),
        );
        return false;
    }

    if p_cdef_header_size < 2 + (l_value as u16 as u32) * 6 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Insufficient data for CDEF box.\n".as_ptr(),
        );
        return false;
    }

    let mut cdef = Box::new(opj_jp2_cdef::default());
    cdef.info_storage
        .resize(l_value as usize, opj_jp2_cdef_info::default());
    cdef.info = cdef.info_storage.as_mut_ptr();
    cdef.n = l_value as u16;
    (*jp2).color.jp2_cdef = Box::into_raw(cdef);
    let cdef_info = (*(*jp2).color.jp2_cdef).info;

    let mut i = 0u16;
    while i < (*(*jp2).color.jp2_cdef).n {
        cio::opj_read_bytes_be(p_cdef_header_data, &mut l_value, 2);
        p_cdef_header_data = p_cdef_header_data.add(2);
        (*cdef_info.add(i as usize)).cn = l_value as u16;
        cio::opj_read_bytes_be(p_cdef_header_data, &mut l_value, 2);
        p_cdef_header_data = p_cdef_header_data.add(2);
        (*cdef_info.add(i as usize)).typ = l_value as u16;
        cio::opj_read_bytes_be(p_cdef_header_data, &mut l_value, 2);
        p_cdef_header_data = p_cdef_header_data.add(2);
        (*cdef_info.add(i as usize)).asoc = l_value as u16;
        i += 1;
    }

    true
}

/// Original C function: `opj_jp2_read_colr` (openjpeg/src/lib/openjp2/jp2.c:1464).
pub unsafe fn opj_jp2_read_colr(
    jp2: *mut opj_jp2,
    mut p_colr_header_data: *mut u8,
    p_colr_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!jp2.is_null());
    assert!(!p_colr_header_data.is_null());
    assert!(!p_manager.is_null());

    if p_colr_header_size < 3 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Bad COLR header box (bad size)\n".as_ptr(),
        );
        return false;
    }

    if (*jp2).color.jp2_has_colr != 0 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Info,
            c"Ignoring Colour Specification boxes after the first.\n".as_ptr(),
        );
        return true;
    }

    let mut l_value = 0u32;
    cio::opj_read_bytes_be(p_colr_header_data, &mut (*jp2).meth, 1);
    p_colr_header_data = p_colr_header_data.add(1);
    cio::opj_read_bytes_be(p_colr_header_data, &mut (*jp2).precedence, 1);
    p_colr_header_data = p_colr_header_data.add(1);
    cio::opj_read_bytes_be(p_colr_header_data, &mut (*jp2).approx, 1);
    p_colr_header_data = p_colr_header_data.add(1);

    if (*jp2).meth == 1 {
        if p_colr_header_size < 7 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Bad COLR header box (bad size)\n".as_ptr(),
            );
            return false;
        }
        if p_colr_header_size > 7 && (*jp2).enumcs != 14 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Warning,
                c"Bad COLR header box (bad size)\n".as_ptr(),
            );
        }

        cio::opj_read_bytes_be(p_colr_header_data, &mut (*jp2).enumcs, 4);
        p_colr_header_data = p_colr_header_data.add(4);

        if (*jp2).enumcs == 14 {
            (*jp2).color.icc_profile_storage = vec![0u8; 9 * size_of::<u32>()];
            let cielab = (*jp2).color.icc_profile_storage.as_mut_ptr() as *mut u32;
            let mut rl = 0u32;
            let mut ol = 0u32;
            let mut ra = 0u32;
            let mut oa = 0u32;
            let mut rb = 0u32;
            let mut ob = 0u32;
            let mut il = 0x0044_3530u32;
            *cielab.add(0) = 14;
            *cielab.add(1) = 0x4445_4600;

            if p_colr_header_size == 35 {
                cio::opj_read_bytes_be(p_colr_header_data, &mut rl, 4);
                p_colr_header_data = p_colr_header_data.add(4);
                cio::opj_read_bytes_be(p_colr_header_data, &mut ol, 4);
                p_colr_header_data = p_colr_header_data.add(4);
                cio::opj_read_bytes_be(p_colr_header_data, &mut ra, 4);
                p_colr_header_data = p_colr_header_data.add(4);
                cio::opj_read_bytes_be(p_colr_header_data, &mut oa, 4);
                p_colr_header_data = p_colr_header_data.add(4);
                cio::opj_read_bytes_be(p_colr_header_data, &mut rb, 4);
                p_colr_header_data = p_colr_header_data.add(4);
                cio::opj_read_bytes_be(p_colr_header_data, &mut ob, 4);
                p_colr_header_data = p_colr_header_data.add(4);
                cio::opj_read_bytes_be(p_colr_header_data, &mut il, 4);
                *cielab.add(1) = 0;
            } else if p_colr_header_size != 7 {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Warning,
                    c"Bad COLR header box (CIELab, bad size)\n".as_ptr(),
                );
            }
            *cielab.add(2) = rl;
            *cielab.add(4) = ra;
            *cielab.add(6) = rb;
            *cielab.add(3) = ol;
            *cielab.add(5) = oa;
            *cielab.add(7) = ob;
            *cielab.add(8) = il;

            (*jp2).color.icc_profile_buf = cielab as *mut u8;
            (*jp2).color.icc_profile_len = 0;
        }
        (*jp2).color.jp2_has_colr = 1;
    } else if (*jp2).meth == 2 {
        let icc_len = p_colr_header_size - 3;
        (*jp2).color.icc_profile_len = icc_len;
        (*jp2).color.icc_profile_storage = vec![0u8; icc_len as usize];
        (*jp2).color.icc_profile_buf = (*jp2).color.icc_profile_storage.as_mut_ptr();

        let mut it_icc_value = 0u32;
        while it_icc_value < icc_len {
            cio::opj_read_bytes_be(p_colr_header_data, &mut l_value, 1);
            p_colr_header_data = p_colr_header_data.add(1);
            *(*jp2).color.icc_profile_buf.add(it_icc_value as usize) = l_value as u8;
            it_icc_value += 1;
        }
        (*jp2).color.jp2_has_colr = 1;
    } else if (*jp2).meth > 2 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Info,
            c"COLR BOX meth value is not regular; ignoring Colour Specification box.\n".as_ptr(),
        );
    }

    true
}

/// Original C function: `opj_jp2_apply_color_postprocessing` (openjpeg/src/lib/openjp2/jp2.c:1597).
pub unsafe fn opj_jp2_apply_color_postprocessing(
    jp2: *mut opj_jp2,
    p_image: *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    if !(*jp2).ignore_pclr_cmap_cdef {
        if !opj_jp2_check_color(p_image, &mut (*jp2).color, p_manager) {
            return false;
        }

        if !(*jp2).color.jp2_pclr.is_null() {
            if (*(*jp2).color.jp2_pclr).cmap.is_null() {
                opj_jp2_free_pclr(&mut (*jp2).color);
            } else if !opj_jp2_apply_pclr(p_image, &mut (*jp2).color, p_manager) {
                return false;
            }
        }

        if !(*jp2).color.jp2_cdef.is_null() {
            opj_jp2_apply_cdef(p_image, &mut (*jp2).color, p_manager);
        }
    }

    true
}

/// Original C function: `opj_jp2_decode` (openjpeg/src/lib/openjp2/jp2.c:1631).
pub unsafe fn opj_jp2_decode(
    jp2: *mut opj_jp2,
    p_stream: *mut cio::Stream,
    p_image: *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    if p_image.is_null() {
        return false;
    }
    if !j2k::opj_j2k_decode((*jp2).j2k, p_stream, p_image, p_manager) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to decode the codestream in the JP2 file\n".as_ptr(),
        );
        return false;
    }
    opj_jp2_apply_color_postprocessing(jp2, p_image, p_manager)
}

/// Original C function: `opj_jp2_write_jp2h` (openjpeg/src/lib/openjp2/jp2.c:1650).
pub unsafe fn opj_jp2_write_jp2h(
    jp2: *mut opj_jp2,
    stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut l_writers: [opj_jp2_img_header_writer_handler; 4] =
        core::array::from_fn(|_| opj_jp2_img_header_writer_handler::default());
    let mut l_jp2h_size = 8u32;
    let mut l_result = true;
    let mut l_jp2h_data = [0u8; 8];

    assert!(!stream.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());

    let mut l_nb_pass: i32;
    if (*jp2).bpc == 255 {
        l_nb_pass = 3;
        l_writers[0].handler = Some(opj_jp2_write_ihdr);
        l_writers[1].handler = Some(opj_jp2_write_bpcc);
        l_writers[2].handler = Some(opj_jp2_write_colr);
    } else {
        l_nb_pass = 2;
        l_writers[0].handler = Some(opj_jp2_write_ihdr);
        l_writers[1].handler = Some(opj_jp2_write_colr);
    }

    if !(*jp2).color.jp2_cdef.is_null() {
        l_writers[l_nb_pass as usize].handler = Some(opj_jp2_write_cdef);
        l_nb_pass += 1;
    }

    cio::opj_write_bytes_be(l_jp2h_data.as_mut_ptr().add(4), JP2_JP2H, 4);

    let mut i = 0i32;
    while i < l_nb_pass {
        if let Some(handler) = l_writers[i as usize].handler {
            l_writers[i as usize].m_data = handler(jp2);
            l_writers[i as usize].m_size = l_writers[i as usize].m_data.len() as u32;
        }
        if l_writers[i as usize].m_data.is_empty() {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Not enough memory to hold JP2 Header data\n".as_ptr(),
            );
            l_result = false;
            break;
        }
        l_jp2h_size += l_writers[i as usize].m_size;
        i += 1;
    }

    if !l_result {
        return false;
    }

    cio::opj_write_bytes_be(l_jp2h_data.as_mut_ptr(), l_jp2h_size, 4);
    if cio::opj_stream_write_data(stream, l_jp2h_data.as_ptr(), 8, p_manager) != 8 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Stream error while writing JP2 Header box\n".as_ptr(),
        );
        l_result = false;
    }

    if l_result {
        i = 0;
        while i < l_nb_pass {
            if cio::opj_stream_write_data(
                stream,
                l_writers[i as usize].m_data.as_ptr(),
                l_writers[i as usize].m_size as usize,
                p_manager,
            ) != l_writers[i as usize].m_size as usize
            {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Stream error while writing JP2 Header box\n".as_ptr(),
                );
                l_result = false;
                break;
            }
            i += 1;
        }
    }

    l_result
}

/// Original C function: `opj_jp2_write_ftyp` (openjpeg/src/lib/openjp2/jp2.c:1757).
pub unsafe fn opj_jp2_write_ftyp(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!cio.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());

    let l_ftyp_size = 16 + 4 * (*jp2).numcl;
    let mut l_ftyp_data = vec![0u8; l_ftyp_size as usize];

    let mut l_current_data_ptr = l_ftyp_data.as_mut_ptr();
    cio::opj_write_bytes_be(l_current_data_ptr, l_ftyp_size, 4);
    l_current_data_ptr = l_current_data_ptr.add(4);
    cio::opj_write_bytes_be(l_current_data_ptr, JP2_FTYP, 4);
    l_current_data_ptr = l_current_data_ptr.add(4);
    cio::opj_write_bytes_be(l_current_data_ptr, (*jp2).brand, 4);
    l_current_data_ptr = l_current_data_ptr.add(4);
    cio::opj_write_bytes_be(l_current_data_ptr, (*jp2).minversion, 4);
    l_current_data_ptr = l_current_data_ptr.add(4);

    let mut i = 0u32;
    while i < (*jp2).numcl {
        cio::opj_write_bytes_be(l_current_data_ptr, *(*jp2).cl.add(i as usize), 4);
        l_current_data_ptr = l_current_data_ptr.add(4);
        i += 1;
    }

    let l_result = cio::opj_stream_write_data(
        cio,
        l_ftyp_data.as_mut_ptr(),
        l_ftyp_size as usize,
        p_manager,
    ) == l_ftyp_size as usize;
    if !l_result {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Error while writing ftyp data to stream\n".as_ptr(),
        );
    }

    l_result
}

/// Original C function: `opj_jp2_write_jp2c` (openjpeg/src/lib/openjp2/jp2.c:1809).
pub unsafe fn opj_jp2_write_jp2c(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut l_data_header = [0u8; 8];
    assert!(!jp2.is_null());
    assert!(!cio.is_null());
    assert!(!p_manager.is_null());
    assert!(cio::opj_stream_has_seek(&*cio));

    let j2k_codestream_exit = cio::opj_stream_tell(&*cio);
    cio::opj_write_bytes_be(
        l_data_header.as_mut_ptr(),
        (j2k_codestream_exit - (*jp2).j2k_codestream_offset) as u32,
        4,
    );
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr().add(4), JP2_JP2C, 4);

    if !cio::opj_stream_seek(&mut *cio, (*jp2).j2k_codestream_offset, p_manager) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    if cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 8, p_manager) != 8 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    if !cio::opj_stream_seek(&mut *cio, j2k_codestream_exit, p_manager) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    true
}

/// Original C function: `opj_jp2_write_jp` (openjpeg/src/lib/openjp2/jp2.c:1847).
pub unsafe fn opj_jp2_write_jp(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut l_signature_data = [0u8; 12];
    assert!(!cio.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());
    let _ = jp2;

    cio::opj_write_bytes_be(l_signature_data.as_mut_ptr(), 12, 4);
    cio::opj_write_bytes_be(l_signature_data.as_mut_ptr().add(4), JP2_JP, 4);
    cio::opj_write_bytes_be(l_signature_data.as_mut_ptr().add(8), 0x0d0a_870a, 4);

    cio::opj_stream_write_data(cio, l_signature_data.as_ptr(), 12, p_manager) == 12
}

/// Original C function: `opj_jp2_setup_decoder` (openjpeg/src/lib/openjp2/jp2.c:1879).
pub unsafe fn opj_jp2_setup_decoder(jp2: *mut opj_jp2, parameters: *mut openjpeg::opj_dparameters) {
    j2k::opj_j2k_setup_decoder((*jp2).j2k as *mut j2k::opj_j2k, parameters);
    (*jp2).color.jp2_has_colr = 0;
    (*jp2).ignore_pclr_cmap_cdef =
        ((*parameters).flags & OPJ_DPARAMETERS_IGNORE_PCLR_CMAP_CDEF_FLAG) != 0;
}

/// Original C function: `opj_jp2_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/jp2.c:1890).
pub unsafe fn opj_jp2_decoder_set_strict_mode(jp2: *mut opj_jp2, strict: bool) {
    j2k::opj_j2k_decoder_set_strict_mode((*jp2).j2k as *mut j2k::opj_j2k, strict);
}

/// Original C function: `opj_jp2_set_threads` (openjpeg/src/lib/openjp2/jp2.c:1895).
pub unsafe fn opj_jp2_set_threads(jp2: *mut opj_jp2, num_threads: u32) -> bool {
    j2k::opj_j2k_set_threads((*jp2).j2k as *mut j2k::opj_j2k, num_threads)
}

/// Original C function: `opj_jp2_setup_encoder` (openjpeg/src/lib/openjp2/jp2.c:1904).
pub unsafe fn opj_jp2_setup_encoder(
    jp2: *mut opj_jp2,
    parameters: *mut openjpeg::opj_cparameters,
    image: *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    if jp2.is_null() || parameters.is_null() || image.is_null() {
        return false;
    }

    if (*image).numcomps < 1 || (*image).numcomps > 16384 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Invalid number of components specified while setting up JP2 encoder\n".as_ptr(),
        );
        return false;
    }

    if !j2k::opj_j2k_setup_encoder((*jp2).j2k, parameters, image, p_manager) {
        return false;
    }

    (*jp2).brand = JP2_JP2;
    (*jp2).minversion = 0;
    (*jp2).numcl = 1;
    (*jp2).cl_storage = vec![JP2_JP2];
    (*jp2).cl = (*jp2).cl_storage.as_mut_ptr();
    *(*jp2).cl = JP2_JP2;

    (*jp2).numcomps = (*image).numcomps;
    (*jp2)
        .comps_storage
        .resize((*jp2).numcomps as usize, opj_jp2_comps::default());
    (*jp2).comps = (*jp2).comps_storage.as_mut_ptr();

    let comps = (*image).comps as *mut openjpeg::opj_image_comp;
    (*jp2).h = (*image).y1 - (*image).y0;
    (*jp2).w = (*image).x1 - (*image).x0;
    let depth_0 = (*comps).prec - 1;
    let sign = (*comps).sgnd;
    (*jp2).bpc = depth_0 + (sign << 7);
    let mut i = 1u32;
    while i < (*image).numcomps {
        let depth = (*comps.add(i as usize)).prec - 1;
        if depth_0 != depth {
            (*jp2).bpc = 255;
        }
        i += 1;
    }
    (*jp2).c = 7;
    (*jp2).unk_c = 0;
    (*jp2).ipr = 0;

    i = 0;
    while i < (*image).numcomps {
        (*(*jp2).comps.add(i as usize)).bpcc =
            (*comps.add(i as usize)).prec - 1 + ((*comps.add(i as usize)).sgnd << 7);
        i += 1;
    }

    if (*image).icc_profile_len != 0 {
        (*jp2).meth = 2;
        (*jp2).enumcs = 0;
        (*jp2).color.icc_profile_len = (*image).icc_profile_len;
        (*jp2).color.icc_profile_storage = core::slice::from_raw_parts(
            (*image).icc_profile_buf as *const u8,
            (*image).icc_profile_len as usize,
        )
        .to_vec();
        (*jp2).color.icc_profile_buf = (*jp2).color.icc_profile_storage.as_mut_ptr();
    } else {
        (*jp2).meth = 1;
        if (*image).color_space == openjpeg::opj_color_space::Srgb {
            (*jp2).enumcs = 16;
        } else if (*image).color_space == openjpeg::opj_color_space::Gray {
            (*jp2).enumcs = 17;
        } else if (*image).color_space == openjpeg::opj_color_space::Sycc {
            (*jp2).enumcs = 18;
        } else if (*image).color_space == openjpeg::opj_color_space::EycC {
            (*jp2).enumcs = 24;
        } else if (*image).color_space == openjpeg::opj_color_space::Cmyk {
            (*jp2).enumcs = 12;
        }
    }

    let mut alpha_count = 0u32;
    let mut alpha_channel = 0u32;
    i = 0;
    while i < (*image).numcomps {
        if (*comps.add(i as usize)).alpha != 0 {
            alpha_count += 1;
            alpha_channel = i;
        }
        i += 1;
    }
    let mut color_channels = 0u32;
    if alpha_count == 1 {
        match (*jp2).enumcs {
            16 | 18 => color_channels = 3,
            17 => color_channels = 1,
            _ => alpha_count = 0,
        }
        if alpha_count == 0 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Warning,
                c"Alpha channel specified but unknown enumcs. No cdef box will be created.\n"
                    .as_ptr(),
            );
        } else if (*image).numcomps < color_channels + 1 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Warning,
                c"Alpha channel specified but not enough image components for cdef.\n".as_ptr(),
            );
            alpha_count = 0;
        } else if alpha_channel < color_channels {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Warning,
                c"Alpha channel position conflicts with color channel. No cdef box will be created.\n"
                    .as_ptr(),
            );
            alpha_count = 0;
        }
    } else if alpha_count > 1 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Warning,
            c"Multiple alpha channels specified. No cdef box will be created.\n".as_ptr(),
        );
    }

    if alpha_count == 1 {
        let mut cdef = Box::new(opj_jp2_cdef::default());
        cdef.info_storage
            .resize((*image).numcomps as usize, opj_jp2_cdef_info::default());
        cdef.info = cdef.info_storage.as_mut_ptr();
        cdef.n = (*image).numcomps as u16;
        (*jp2).color.jp2_cdef = Box::into_raw(cdef);
        i = 0;
        while i < color_channels {
            let info = (*(*jp2).color.jp2_cdef).info.add(i as usize);
            (*info).cn = i as u16;
            (*info).typ = 0;
            (*info).asoc = (i + 1) as u16;
            i += 1;
        }
        while i < (*image).numcomps {
            let info = (*(*jp2).color.jp2_cdef).info.add(i as usize);
            (*info).cn = i as u16;
            if (*comps.add(i as usize)).alpha != 0 {
                (*info).typ = 1;
                (*info).asoc = 0;
            } else {
                (*info).typ = 65535;
                (*info).asoc = 65535;
            }
            i += 1;
        }
    }

    (*jp2).precedence = 0;
    (*jp2).approx = 0;
    (*jp2).jpip_on = (*parameters).jpip_on;
    true
}

/// Original C function: `opj_jp2_encode` (openjpeg/src/lib/openjp2/jp2.c:2101).
pub unsafe fn opj_jp2_encode(
    jp2: *mut opj_jp2,
    stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    j2k::opj_j2k_encode((*jp2).j2k, stream, p_manager)
}

/// Original C function: `opj_jp2_end_decompress` (openjpeg/src/lib/openjp2/jp2.c:2108).
pub unsafe fn opj_jp2_end_decompress(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let jp2_ptr = jp2;
    if !opj_jp2_setup_end_header_reading(jp2_ptr) {
        return false;
    }
    if !opj_jp2_exec(
        jp2_ptr,
        (*jp2_ptr).m_procedure_list.as_mut().unwrap(),
        cio,
        p_manager,
    ) {
        return false;
    }
    j2k::opj_j2k_end_decompress((*jp2_ptr).j2k, cio, p_manager)
}

/// Original C function: `opj_jp2_end_compress` (openjpeg/src/lib/openjp2/jp2.c:2131).
pub unsafe fn opj_jp2_end_compress(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let jp2_ptr = jp2;
    if !opj_jp2_setup_end_header_writing(jp2_ptr) {
        return false;
    }
    if !j2k::opj_j2k_end_compress((*jp2_ptr).j2k, cio, p_manager) {
        return false;
    }
    opj_jp2_exec(
        jp2_ptr,
        (*jp2_ptr).m_procedure_list.as_mut().unwrap(),
        cio,
        p_manager,
    )
}

/// Original C function: `opj_jp2_setup_end_header_writing` (openjpeg/src/lib/openjp2/jp2.c:2154).
pub unsafe fn opj_jp2_setup_end_header_writing(jp2: *mut opj_jp2) -> bool {
    (*jp2)
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(opj_jp2_write_jp2c);
    true
}

/// Original C function: `opj_jp2_setup_end_header_reading` (openjpeg/src/lib/openjp2/jp2.c:2189).
pub unsafe fn opj_jp2_setup_end_header_reading(jp2: *mut opj_jp2) -> bool {
    (*jp2)
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(opj_jp2_read_header_procedure);
    true
}

/// Original C function: `opj_jp2_default_validation` (openjpeg/src/lib/openjp2/jp2.c:2205).
pub unsafe fn opj_jp2_default_validation(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut l_is_valid = 1;
    let _ = p_manager;

    l_is_valid &= ((*jp2).jp2_state == JP2_STATE_NONE) as i32;
    l_is_valid &= ((*jp2).jp2_img_state == JP2_IMG_STATE_NONE) as i32;
    l_is_valid &= (!(*jp2).j2k.is_null()) as i32;
    l_is_valid &= ((*jp2).m_procedure_list.is_some()) as i32;
    l_is_valid &= ((*jp2).m_validation_list.is_some()) as i32;
    l_is_valid &= ((*jp2).numcl > 0) as i32;
    l_is_valid &= ((*jp2).h > 0) as i32;
    l_is_valid &= ((*jp2).w > 0) as i32;
    let mut i = 0u32;
    while i < (*jp2).numcomps {
        l_is_valid &= (((*(*jp2).comps.add(i as usize)).bpcc & 0x7f) < 38) as i32;
        i += 1;
    }
    l_is_valid &= (((*jp2).meth > 0) && ((*jp2).meth < 3)) as i32;
    l_is_valid &= cio::opj_stream_has_seek(&*cio) as i32;
    l_is_valid != 0
}

/// Original C function: `opj_jp2_read_header_procedure` (openjpeg/src/lib/openjp2/jp2.c:2262).
pub unsafe fn opj_jp2_read_header_procedure(
    jp2: *mut opj_jp2,
    stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut box_ = opj_jp2_box::default();
    let mut l_nb_bytes_read = 0u32;
    let mut l_last_data_size = 8u32;
    let mut l_current_data = vec![0u8; l_last_data_size as usize];

    while opj_jp2_read_boxhdr(&mut box_, &mut l_nb_bytes_read, stream, p_manager) {
        if box_.type_ == JP2_JP2C {
            if ((*jp2).jp2_state & JP2_STATE_HEADER) != 0 {
                (*jp2).jp2_state |= JP2_STATE_CODESTREAM;
                return true;
            }
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"bad placed jpeg codestream\n".as_ptr(),
            );
            return false;
        } else if box_.length == 0 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Cannot handle box of undefined sizes\n".as_ptr(),
            );
            return false;
        } else if box_.length < l_nb_bytes_read {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"invalid box size\n".as_ptr(),
            );
            return false;
        }

        let l_current_data_size = box_.length - l_nb_bytes_read;
        let l_current_handler = opj_jp2_find_handler(box_.type_);
        let l_current_handler_misplaced = opj_jp2_img_find_handler(box_.type_);
        let mut handler = l_current_handler;

        if l_current_handler.is_some() || l_current_handler_misplaced.is_some() {
            if handler.is_none() {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Warning,
                    c"Found a misplaced JP2 box outside jp2h box\n".as_ptr(),
                );
                if ((*jp2).jp2_state & JP2_STATE_HEADER) != 0 {
                    handler = l_current_handler_misplaced;
                } else {
                    (*jp2).jp2_state |= JP2_STATE_UNKNOWN;
                    if cio::opj_stream_skip(&mut *stream, l_current_data_size as i64, p_manager)
                        != l_current_data_size as i64
                    {
                        event::opj_event_msg(
                            p_manager,
                            event::EventKind::Error,
                            c"Problem with skipping JPEG2000 box, stream error\n".as_ptr(),
                        );
                        return false;
                    }
                    continue;
                }
            }
            if l_current_data_size as i64 > cio::opj_stream_get_number_byte_left(&*stream) {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Invalid box size for remaining stream data\n".as_ptr(),
                );
                return false;
            }
            if l_current_data_size > l_last_data_size {
                l_current_data.resize(l_current_data_size as usize, 0);
                l_last_data_size = l_current_data_size;
            }
            l_nb_bytes_read = cio::opj_stream_read_data(
                stream,
                l_current_data.as_mut_ptr(),
                l_current_data_size as usize,
                p_manager,
            ) as u32;
            if l_nb_bytes_read != l_current_data_size {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Problem with reading JPEG2000 box, stream error\n".as_ptr(),
                );
                return false;
            }
            let handler = handler.unwrap();
            if !(handler.handler)(
                jp2,
                l_current_data.as_mut_ptr(),
                l_current_data_size,
                p_manager,
            ) {
                return false;
            }
        } else {
            if ((*jp2).jp2_state & JP2_STATE_SIGNATURE) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Malformed JP2 file format: first box must be signature box\n".as_ptr(),
                );
                return false;
            }
            if ((*jp2).jp2_state & JP2_STATE_FILE_TYPE) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Malformed JP2 file format: second box must be file type box\n".as_ptr(),
                );
                return false;
            }
            (*jp2).jp2_state |= JP2_STATE_UNKNOWN;
            if cio::opj_stream_skip(&mut *stream, l_current_data_size as i64, p_manager)
                != l_current_data_size as i64
            {
                if ((*jp2).jp2_state & JP2_STATE_CODESTREAM) != 0 {
                    event::opj_event_msg(
                        p_manager,
                        event::EventKind::Warning,
                        c"Problem with skipping JPEG2000 box, stream error\n".as_ptr(),
                    );
                    return true;
                }
                event::opj_event_msg(
                    p_manager,
                    event::EventKind::Error,
                    c"Problem with skipping JPEG2000 box, stream error\n".as_ptr(),
                );
                return false;
            }
        }
    }

    true
}

/// Original C function: `opj_jp2_exec` (openjpeg/src/lib/openjp2/jp2.c:2427).
pub unsafe fn opj_jp2_exec(
    jp2: *mut opj_jp2,
    p_procedure_list: &mut function_list::ProcedureList<opj_jp2>,
    stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let procedures = &p_procedure_list.procedures;
    let mut l_result = true;

    for procedure in procedures {
        l_result &= procedure(jp2, stream, p_manager);
    }

    p_procedure_list.clear();
    l_result
}

/// Original C function: `opj_jp2_start_compress` (openjpeg/src/lib/openjp2/jp2.c:2459).
pub unsafe fn opj_jp2_start_compress(
    jp2: *mut opj_jp2,
    stream: *mut cio::Stream,
    p_image: *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let jp2_ptr = jp2;
    if !opj_jp2_setup_encoding_validation(jp2_ptr) {
        return false;
    }
    if !opj_jp2_exec(
        jp2_ptr,
        (*jp2_ptr).m_validation_list.as_mut().unwrap(),
        stream,
        p_manager,
    ) {
        return false;
    }
    if !opj_jp2_setup_header_writing(jp2_ptr) {
        return false;
    }
    if !opj_jp2_exec(
        jp2_ptr,
        (*jp2_ptr).m_procedure_list.as_mut().unwrap(),
        stream,
        p_manager,
    ) {
        return false;
    }
    j2k::opj_j2k_start_compress((*jp2_ptr).j2k, stream, p_image, p_manager)
}

/// Original C function: `opj_jp2_find_handler` (openjpeg/src/lib/openjp2/jp2.c:2493).
pub unsafe fn opj_jp2_find_handler(p_id: u32) -> Option<&'static opj_jp2_header_handler> {
    static JP2_HEADER: [opj_jp2_header_handler; 2] = [
        opj_jp2_header_handler {
            id: JP2_JP,
            handler: opj_jp2_read_jp,
        },
        opj_jp2_header_handler {
            id: JP2_FTYP,
            handler: opj_jp2_read_ftyp,
        },
    ];
    let mut i = 0usize;
    while i < JP2_HEADER.len() {
        if JP2_HEADER[i].id == p_id {
            return Some(&JP2_HEADER[i]);
        }
        i += 1;
    }
    None
}

/// Original C function: `opj_jp2_img_find_handler` (openjpeg/src/lib/openjp2/jp2.c:2513).
pub unsafe fn opj_jp2_img_find_handler(p_id: u32) -> Option<&'static opj_jp2_header_handler> {
    static JP2_IMG_HEADER: [opj_jp2_header_handler; 6] = [
        opj_jp2_header_handler {
            id: JP2_IHDR,
            handler: opj_jp2_read_ihdr,
        },
        opj_jp2_header_handler {
            id: JP2_COLR,
            handler: opj_jp2_read_colr,
        },
        opj_jp2_header_handler {
            id: JP2_BPCC,
            handler: opj_jp2_read_bpcc,
        },
        opj_jp2_header_handler {
            id: JP2_PCLR,
            handler: opj_jp2_read_pclr,
        },
        opj_jp2_header_handler {
            id: JP2_CMAP,
            handler: opj_jp2_read_cmap,
        },
        opj_jp2_header_handler {
            id: JP2_CDEF,
            handler: opj_jp2_read_cdef,
        },
    ];
    let mut i = 0usize;
    while i < JP2_IMG_HEADER.len() {
        if JP2_IMG_HEADER[i].id == p_id {
            return Some(&JP2_IMG_HEADER[i]);
        }
        i += 1;
    }
    None
}

/// Original C function: `opj_jp2_read_jp` (openjpeg/src/lib/openjp2/jp2.c:2537).
pub unsafe fn opj_jp2_read_jp(
    jp2: *mut opj_jp2,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!p_header_data.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());

    if (*jp2).jp2_state != JP2_STATE_NONE {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"The signature box must be the first box in the file.\n".as_ptr(),
        );
        return false;
    }
    if p_header_size != 4 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Error with JP signature Box size\n".as_ptr(),
        );
        return false;
    }

    let mut l_magic_number = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_magic_number, 4);
    if l_magic_number != 0x0d0a_870a {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Error with JP Signature : bad magic number\n".as_ptr(),
        );
        return false;
    }

    (*jp2).jp2_state |= JP2_STATE_SIGNATURE;
    true
}

/// Original C function: `opj_jp2_read_ftyp` (openjpeg/src/lib/openjp2/jp2.c:2586).
pub unsafe fn opj_jp2_read_ftyp(
    jp2: *mut opj_jp2,
    mut p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!p_header_data.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());

    if (*jp2).jp2_state != JP2_STATE_SIGNATURE {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"The ftyp box must be the second box in the file.\n".as_ptr(),
        );
        return false;
    }
    if p_header_size < 8 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Error with FTYP signature Box size\n".as_ptr(),
        );
        return false;
    }

    cio::opj_read_bytes_be(p_header_data, &mut (*jp2).brand, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut (*jp2).minversion, 4);
    p_header_data = p_header_data.add(4);

    let l_remaining_bytes = p_header_size - 8;
    if (l_remaining_bytes & 0x3) != 0 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Error with FTYP signature Box size\n".as_ptr(),
        );
        return false;
    }

    (*jp2).numcl = l_remaining_bytes >> 2;
    if (*jp2).numcl != 0 {
        (*jp2).cl_storage.resize((*jp2).numcl as usize, 0);
        (*jp2).cl = (*jp2).cl_storage.as_mut_ptr();
    } else {
        (*jp2).cl_storage.clear();
        (*jp2).cl = ptr::null_mut();
    }

    let mut i = 0u32;
    while i < (*jp2).numcl {
        cio::opj_read_bytes_be(p_header_data, &mut *(*jp2).cl.add(i as usize), 4);
        p_header_data = p_header_data.add(4);
        i += 1;
    }

    (*jp2).jp2_state |= JP2_STATE_FILE_TYPE;
    true
}

/// Original C function: `opj_jp2_skip_jp2c` (openjpeg/src/lib/openjp2/jp2.c:2645).
pub unsafe fn opj_jp2_skip_jp2c(
    jp2: *mut opj_jp2,
    stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    (*jp2).j2k_codestream_offset = cio::opj_stream_tell(&*stream);
    cio::opj_stream_skip(&mut *stream, 8, p_manager) == 8
}

/// Original C function: `opj_jpip_skip_iptr` (openjpeg/src/lib/openjp2/jp2.c:2663).
pub unsafe fn opj_jpip_skip_iptr(
    jp2: *mut opj_jp2,
    stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    (*jp2).jpip_iptr_offset = cio::opj_stream_tell(&*stream);
    cio::opj_stream_skip(&mut *stream, 24, p_manager) == 24
}

/// Original C function: `opj_jp2_read_jp2h` (openjpeg/src/lib/openjp2/jp2.c:2691).
pub unsafe fn opj_jp2_read_jp2h(
    jp2: *mut opj_jp2,
    mut p_header_data: *mut u8,
    mut p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut box_ = opj_jp2_box::default();
    let mut l_box_size = 0u32;
    let mut l_has_ihdr = 0;

    assert!(!p_header_data.is_null());
    assert!(!jp2.is_null());
    assert!(!p_manager.is_null());

    if ((*jp2).jp2_state & JP2_STATE_FILE_TYPE) != JP2_STATE_FILE_TYPE {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"The JP2 Header box must be after the file type box.\n".as_ptr(),
        );
        return false;
    }

    (*jp2).jp2_img_state = JP2_IMG_STATE_NONE;
    while p_header_size > 0 {
        if !opj_jp2_read_boxhdr_char(
            &mut box_,
            p_header_data,
            &mut l_box_size,
            p_header_size,
            p_manager,
        ) {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Stream error while reading JP2 Header box\n".as_ptr(),
            );
            return false;
        }
        if box_.length > p_header_size {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Stream error while reading JP2 Header box: box length is inconsistent.\n"
                    .as_ptr(),
            );
            return false;
        }

        let l_current_handler = opj_jp2_img_find_handler(box_.type_);
        let l_current_data_size = box_.length - l_box_size;
        p_header_data = p_header_data.add(l_box_size as usize);
        if let Some(handler) = l_current_handler {
            if !(handler.handler)(jp2, p_header_data, l_current_data_size, p_manager) {
                return false;
            }
        } else {
            (*jp2).jp2_img_state |= JP2_IMG_STATE_UNKNOWN;
        }
        if box_.type_ == JP2_IHDR {
            l_has_ihdr = 1;
        }
        p_header_data = p_header_data.add(l_current_data_size as usize);
        p_header_size -= box_.length;
    }

    if l_has_ihdr == 0 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Stream error while reading JP2 Header box: no 'ihdr' box.\n".as_ptr(),
        );
        return false;
    }
    (*jp2).jp2_state |= JP2_STATE_HEADER;
    (*jp2).has_jp2h = 1;
    true
}

/// Original C function: `opj_jp2_read_boxhdr_char` (openjpeg/src/lib/openjp2/jp2.c:2765).
pub unsafe fn opj_jp2_read_boxhdr_char(
    box_: *mut opj_jp2_box,
    mut p_data: *mut u8,
    p_number_bytes_read: *mut u32,
    p_box_max_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    assert!(!p_data.is_null());
    assert!(!box_.is_null());
    assert!(!p_number_bytes_read.is_null());
    assert!(!p_manager.is_null());

    if p_box_max_size < 8 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Cannot handle box of less than 8 bytes\n".as_ptr(),
        );
        return false;
    }

    let mut l_value = 0u32;
    cio::opj_read_bytes_be(p_data, &mut l_value, 4);
    p_data = p_data.add(4);
    (*box_).length = l_value;
    cio::opj_read_bytes_be(p_data, &mut l_value, 4);
    p_data = p_data.add(4);
    (*box_).type_ = l_value;
    *p_number_bytes_read = 8;

    if (*box_).length == 1 {
        let mut l_xl_part_size = 0u32;
        if p_box_max_size < 16 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Cannot handle XL box of less than 16 bytes\n".as_ptr(),
            );
            return false;
        }
        cio::opj_read_bytes_be(p_data, &mut l_xl_part_size, 4);
        p_data = p_data.add(4);
        *p_number_bytes_read += 4;
        if l_xl_part_size != 0 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Cannot handle box sizes higher than 2^32\n".as_ptr(),
            );
            return false;
        }
        cio::opj_read_bytes_be(p_data, &mut l_value, 4);
        *p_number_bytes_read += 4;
        (*box_).length = l_value;
        if (*box_).length == 0 {
            event::opj_event_msg(
                p_manager,
                event::EventKind::Error,
                c"Cannot handle box of undefined sizes\n".as_ptr(),
            );
            return false;
        }
    } else if (*box_).length == 0 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Cannot handle box of undefined sizes\n".as_ptr(),
        );
        return false;
    }

    if (*box_).length < *p_number_bytes_read {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Box length is inconsistent.\n".as_ptr(),
        );
        return false;
    }
    true
}

/// Original C function: `opj_jp2_read_header` (openjpeg/src/lib/openjp2/jp2.c:2836).
pub unsafe fn opj_jp2_read_header(
    p_stream: *mut cio::Stream,
    jp2: *mut opj_jp2,
    p_image: *mut *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let jp2_ptr = jp2;
    if !opj_jp2_setup_decoding_validation(jp2_ptr) {
        return false;
    }
    if !opj_jp2_setup_header_reading(jp2_ptr) {
        return false;
    }
    if !opj_jp2_exec(
        jp2_ptr,
        (*jp2_ptr).m_validation_list.as_mut().unwrap(),
        p_stream,
        p_manager,
    ) {
        return false;
    }
    if !opj_jp2_exec(
        jp2_ptr,
        (*jp2_ptr).m_procedure_list.as_mut().unwrap(),
        p_stream,
        p_manager,
    ) {
        return false;
    }
    if (*jp2_ptr).has_jp2h == 0 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"JP2H box missing. Required.\n".as_ptr(),
        );
        return false;
    }
    if (*jp2_ptr).has_ihdr == 0 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"IHDR box_missing. Required.\n".as_ptr(),
        );
        return false;
    }

    let ret = j2k::opj_j2k_read_header(p_stream, (*jp2_ptr).j2k, p_image, p_manager);
    if ret && !p_image.is_null() && !(*p_image).is_null() {
        let image = *p_image;
        (*image).color_space = if (*jp2_ptr).enumcs == 16 {
            openjpeg::opj_color_space::Srgb
        } else if (*jp2_ptr).enumcs == 17 {
            openjpeg::opj_color_space::Gray
        } else if (*jp2_ptr).enumcs == 18 {
            openjpeg::opj_color_space::Sycc
        } else if (*jp2_ptr).enumcs == 24 {
            openjpeg::opj_color_space::EycC
        } else if (*jp2_ptr).enumcs == 12 {
            openjpeg::opj_color_space::Cmyk
        } else {
            openjpeg::opj_color_space::Unknown
        };
        if !(*jp2_ptr).color.icc_profile_buf.is_null() {
            (*image).icc_profile_len = (*jp2_ptr).color.icc_profile_len;
            (*image).icc_profile_storage = (*jp2_ptr).color.icc_profile_storage.clone();
            (*image).icc_profile_buf = (*image).icc_profile_storage.as_mut_ptr();
            (*jp2_ptr).color.icc_profile_storage.clear();
            (*jp2_ptr).color.icc_profile_buf = ptr::null_mut();
            (*jp2_ptr).color.icc_profile_len = 0;
        }
    }
    ret
}

/// Original C function: `opj_jp2_setup_encoding_validation` (openjpeg/src/lib/openjp2/jp2.c:2907).
pub unsafe fn opj_jp2_setup_encoding_validation(jp2: *mut opj_jp2) -> bool {
    (*jp2)
        .m_validation_list
        .as_mut()
        .unwrap()
        .add(opj_jp2_default_validation);
    true
}

/// Original C function: `opj_jp2_setup_decoding_validation` (openjpeg/src/lib/openjp2/jp2.c:2923).
pub unsafe fn opj_jp2_setup_decoding_validation(jp2: *mut opj_jp2) -> bool {
    let _ = jp2;
    true
}

/// Original C function: `opj_jp2_setup_header_writing` (openjpeg/src/lib/openjp2/jp2.c:2938).
pub unsafe fn opj_jp2_setup_header_writing(jp2: *mut opj_jp2) -> bool {
    (*jp2)
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(opj_jp2_write_jp);
    (*jp2)
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(opj_jp2_write_ftyp);
    (*jp2)
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(opj_jp2_write_jp2h);
    if (*jp2).jpip_on {
        (*jp2)
            .m_procedure_list
            .as_mut()
            .unwrap()
            .add(opj_jpip_skip_iptr);
    }
    (*jp2)
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(opj_jp2_skip_jp2c);
    true
}

/// Original C function: `opj_jp2_setup_header_reading` (openjpeg/src/lib/openjp2/jp2.c:2973).
pub unsafe fn opj_jp2_setup_header_reading(jp2: *mut opj_jp2) -> bool {
    (*jp2)
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(opj_jp2_read_header_procedure);
    true
}

/// Original C function: `opj_jp2_read_tile_header` (openjpeg/src/lib/openjp2/jp2.c:2990).
pub unsafe fn opj_jp2_read_tile_header(
    p_jp2: *mut opj_jp2,
    p_tile_index: *mut u32,
    p_data_size: *mut u32,
    p_tile_x0: *mut i32,
    p_tile_y0: *mut i32,
    p_tile_x1: *mut i32,
    p_tile_y1: *mut i32,
    p_nb_comps: *mut u32,
    p_go_on: *mut bool,
    p_stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut go_on = 0;
    let result = j2k::opj_j2k_read_tile_header(
        (*p_jp2).j2k,
        p_tile_index,
        p_data_size,
        p_tile_x0,
        p_tile_y0,
        p_tile_x1,
        p_tile_y1,
        p_nb_comps,
        &mut go_on,
        p_stream,
        p_manager,
    );
    if !p_go_on.is_null() {
        *p_go_on = go_on != 0;
    }
    result
}

/// Original C function: `opj_jp2_write_tile` (openjpeg/src/lib/openjp2/jp2.c:3014).
pub unsafe fn opj_jp2_write_tile(
    p_jp2: *mut opj_jp2,
    p_tile_index: u32,
    p_data: *mut u8,
    p_data_size: u32,
    p_stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    j2k::opj_j2k_write_tile(
        (*p_jp2).j2k,
        p_tile_index,
        p_data,
        p_data_size,
        p_stream,
        p_manager,
    )
}

/// Original C function: `opj_jp2_decode_tile` (openjpeg/src/lib/openjp2/jp2.c:3027).
pub unsafe fn opj_jp2_decode_tile(
    p_jp2: *mut opj_jp2,
    p_tile_index: u32,
    p_data: *mut u8,
    p_data_size: u32,
    p_stream: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    j2k::opj_j2k_decode_tile(
        (*p_jp2).j2k,
        p_tile_index,
        p_data,
        p_data_size,
        p_stream,
        p_manager,
    )
}

/// Original C function: `opj_jp2_destroy` (openjpeg/src/lib/openjp2/jp2.c:3039).
pub unsafe fn opj_jp2_destroy(jp2: *mut opj_jp2) {
    if jp2.is_null() {
        return;
    }
    j2k::opj_j2k_destroy((*jp2).j2k as *mut j2k::opj_j2k);
    (*jp2).j2k = ptr::null_mut();
    (*jp2).comps_storage.clear();
    (*jp2).comps = ptr::null_mut();
    (*jp2).cl_storage.clear();
    (*jp2).cl = ptr::null_mut();
    (*jp2).color.icc_profile_storage.clear();
    (*jp2).color.icc_profile_buf = ptr::null_mut();
    (*jp2).color.icc_profile_len = 0;
    if !(*jp2).color.jp2_cdef.is_null() {
        drop(Box::from_raw((*jp2).color.jp2_cdef));
        (*jp2).color.jp2_cdef = ptr::null_mut();
    }
    if !(*jp2).color.jp2_pclr.is_null() {
        drop(Box::from_raw((*jp2).color.jp2_pclr));
        (*jp2).color.jp2_pclr = ptr::null_mut();
    }
    if (*jp2).m_validation_list.is_some() {
        (*jp2).m_validation_list = None;
    }
    if (*jp2).m_procedure_list.is_some() {
        (*jp2).m_procedure_list = None;
    }
    drop(Box::from_raw(jp2));
}

/// Original C function: `opj_jp2_set_decoded_components` (openjpeg/src/lib/openjp2/jp2.c:3107).
pub unsafe fn opj_jp2_set_decoded_components(
    p_jp2: *mut opj_jp2,
    numcomps: u32,
    comps_indices: *const u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    j2k::opj_j2k_set_decoded_components((*p_jp2).j2k, numcomps, comps_indices, p_manager)
}

/// Original C function: `opj_jp2_set_decode_area` (openjpeg/src/lib/openjp2/jp2.c:3117).
pub unsafe fn opj_jp2_set_decode_area(
    p_jp2: *mut opj_jp2,
    p_image: *mut openjpeg::opj_image,
    p_start_x: i32,
    p_start_y: i32,
    p_end_x: i32,
    p_end_y: i32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    j2k::opj_j2k_set_decode_area(
        (*p_jp2).j2k,
        p_image,
        p_start_x,
        p_start_y,
        p_end_x,
        p_end_y,
        p_manager,
    )
}

/// Original C function: `opj_jp2_get_tile` (openjpeg/src/lib/openjp2/jp2.c:3128).
pub unsafe fn opj_jp2_get_tile(
    p_jp2: *mut opj_jp2,
    p_stream: *mut cio::Stream,
    p_image: *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
    tile_index: u32,
) -> bool {
    if p_image.is_null() {
        return false;
    }
    let p_jp2_ptr = p_jp2;
    event::opj_event_msg(
        p_manager,
        event::EventKind::Warning,
        c"JP2 boxes after the codestream will not be read by this function.\n".as_ptr(),
    );
    if !j2k::opj_j2k_get_tile((*p_jp2_ptr).j2k, p_stream, p_image, p_manager, tile_index) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to decode the codestream in the JP2 file\n".as_ptr(),
        );
        return false;
    }
    opj_jp2_apply_color_postprocessing(p_jp2_ptr, p_image, p_manager)
}

/// Original C function: `opj_jp2_create` (openjpeg/src/lib/openjp2/jp2.c:3155).
pub unsafe fn opj_jp2_create(p_is_decoder: bool) -> *mut opj_jp2 {
    let jp2 = Box::into_raw(Box::new(opj_jp2::default()));

    (*jp2).j2k = if p_is_decoder {
        j2k::opj_j2k_create_decompress()
    } else {
        j2k::opj_j2k_create_compress()
    };

    if (*jp2).j2k.is_null() {
        opj_jp2_destroy(jp2);
        return ptr::null_mut();
    }

    (*jp2).color.icc_profile_buf = ptr::null_mut();
    (*jp2).color.icc_profile_len = 0;
    (*jp2).color.jp2_cdef = ptr::null_mut();
    (*jp2).color.jp2_pclr = ptr::null_mut();
    (*jp2).color.jp2_has_colr = 0;

    (*jp2).m_validation_list = Some(function_list::ProcedureList::default());
    (*jp2).m_procedure_list = Some(function_list::ProcedureList::default());

    jp2
}

/// Original C function: `jp2_dump` (openjpeg/src/lib/openjp2/jp2.c:3197).
pub unsafe fn jp2_dump(p_jp2: *mut opj_jp2, flag: i32, out_stream: &mut dyn Write) {
    j2k::j2k_dump((*p_jp2).j2k, flag, out_stream)
}

/// Original C function: `jp2_get_cstr_index` (openjpeg/src/lib/openjp2/jp2.c:3207).
pub unsafe fn jp2_get_cstr_index(p_jp2: *mut opj_jp2) -> *mut openjpeg::opj_codestream_index {
    j2k::j2k_get_cstr_index((*p_jp2).j2k)
}

/// Original C function: `jp2_get_cstr_info` (openjpeg/src/lib/openjp2/jp2.c:3212).
pub unsafe fn jp2_get_cstr_info(p_jp2: *mut opj_jp2) -> *mut openjpeg::opj_codestream_info_v2 {
    j2k::j2k_get_cstr_info((*p_jp2).j2k)
}

/// Original C function: `opj_jp2_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/jp2.c:3217).
pub unsafe fn opj_jp2_set_decoded_resolution_factor(
    p_jp2: *mut opj_jp2,
    res_factor: u32,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    j2k::opj_j2k_set_decoded_resolution_factor(
        (*p_jp2).j2k as *mut j2k::opj_j2k,
        res_factor,
        p_manager,
    )
}

/// Original C function: `opj_jp2_encoder_set_extra_options` (openjpeg/src/lib/openjp2/jp2.c:3226).
pub unsafe fn opj_jp2_encoder_set_extra_options(
    p_jp2: *mut opj_jp2,
    p_options: *const *const i8,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    j2k::opj_j2k_encoder_set_extra_options((*p_jp2).j2k as *mut j2k::opj_j2k, p_options, p_manager)
}

/// Original C function: `opj_jpip_write_iptr` (openjpeg/src/lib/openjp2/jp2.c:3239).
pub unsafe fn opj_jpip_write_iptr(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let mut l_data_header = [0u8; 24];
    let j2k_codestream_exit = cio::opj_stream_tell(&*cio);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), 24, 4);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr().add(4), JPIP_IPTR, 4);
    cio::opj_write_double_be(l_data_header.as_mut_ptr().add(8), 0.0);
    cio::opj_write_double_be(l_data_header.as_mut_ptr().add(16), 0.0);

    if !cio::opj_stream_seek(&mut *cio, (*jp2).jpip_iptr_offset, p_manager) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    if cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 24, p_manager) != 24 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    if !cio::opj_stream_seek(&mut *cio, j2k_codestream_exit, p_manager) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    true
}

/// Original C function: `opj_jpip_write_fidx` (openjpeg/src/lib/openjp2/jp2.c:3282).
pub unsafe fn opj_jpip_write_fidx(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let _ = jp2;
    let mut l_data_header = [0u8; 24];
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), 24, 4);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr().add(4), JPIP_FIDX, 4);
    cio::opj_write_double_be(l_data_header.as_mut_ptr().add(8), 0.0);
    cio::opj_write_double_be(l_data_header.as_mut_ptr().add(16), 0.0);

    if cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 24, p_manager) != 24 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    let j2k_codestream_exit = cio::opj_stream_tell(&*cio);
    if !cio::opj_stream_seek(&mut *cio, j2k_codestream_exit, p_manager) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    true
}

/// Original C function: `opj_jpip_write_cidx` (openjpeg/src/lib/openjp2/jp2.c:3317).
pub unsafe fn opj_jpip_write_cidx(
    jp2: *mut opj_jp2,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> bool {
    let _ = jp2;
    let mut l_data_header = [0u8; 24];
    let j2k_codestream_exit = cio::opj_stream_tell(&*cio);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), 24, 4);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr().add(4), JPIP_CIDX, 4);
    cio::opj_write_double_be(l_data_header.as_mut_ptr().add(8), 0.0);
    cio::opj_write_double_be(l_data_header.as_mut_ptr().add(16), 0.0);

    if !cio::opj_stream_seek(&mut *cio, j2k_codestream_exit, p_manager) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    if cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 24, p_manager) != 24 {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    let j2k_codestream_exit = cio::opj_stream_tell(&*cio);
    if !cio::opj_stream_seek(&mut *cio, j2k_codestream_exit, p_manager) {
        event::opj_event_msg(
            p_manager,
            event::EventKind::Error,
            c"Failed to seek in the stream.\n".as_ptr(),
        );
        return false;
    }
    true
}

/// Original C function: `write_prxy` (openjpeg/src/lib/openjp2/jp2.c:3364).
pub unsafe fn write_prxy(
    offset_jp2c: i32,
    length_jp2c: i32,
    offset_idx: i32,
    length_idx: i32,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) {
    let mut l_data_header = [0u8; 8];
    let lenp = cio::opj_stream_tell(&*cio);
    cio::opj_stream_skip(&mut *cio, 4, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), 0x7072_7879, 4);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 4, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), offset_jp2c as u32, 4);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 4, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), length_jp2c as u32, 4);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr().add(4), JP2_JP2C, 4);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 8, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), 1, 1);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 1, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), offset_idx as u32, 4);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 4, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), length_idx as u32, 4);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr().add(4), JPIP_CIDX, 4);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 8, p_manager);
    let len = cio::opj_stream_tell(&*cio) - lenp;
    cio::opj_stream_seek(&mut *cio, lenp, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), len as u32, 4);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 4, p_manager);
    cio::opj_stream_seek(&mut *cio, lenp + len, p_manager);
}

/// Original C function: `write_fidx` (openjpeg/src/lib/openjp2/jp2.c:3401).
pub unsafe fn write_fidx(
    offset_jp2c: i32,
    length_jp2c: i32,
    offset_idx: i32,
    length_idx: i32,
    cio: *mut cio::Stream,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let mut l_data_header = [0u8; 4];
    let lenp = cio::opj_stream_tell(&*cio);
    cio::opj_stream_skip(&mut *cio, 4, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), JPIP_FIDX, 4);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 4, p_manager);
    write_prxy(
        offset_jp2c,
        length_jp2c,
        offset_idx,
        length_idx,
        cio,
        p_manager,
    );
    let len = cio::opj_stream_tell(&*cio) - lenp;
    cio::opj_stream_seek(&mut *cio, lenp, p_manager);
    cio::opj_write_bytes_be(l_data_header.as_mut_ptr(), len as u32, 4);
    cio::opj_stream_write_data(cio, l_data_header.as_ptr(), 4, p_manager);
    cio::opj_stream_seek(&mut *cio, lenp + len, p_manager);
    len as i32
}
