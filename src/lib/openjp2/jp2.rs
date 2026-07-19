//! JP2 file-format container (boxes) wrapping a J2K codestream.
//!
//! Translated from the OpenJPEG core module `jp2`.

use super::{cio, event, function_list, j2k, openjpeg};
use core::ptr;
use std::ffi::CStr;
use std::io::Write;

// Translation scaffold for OpenJPEG core module `jp2`.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Error returned when a JP2 validation or procedure pipeline fails.
pub enum Jp2ProcedureError {
    ProcedureFailed,
}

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
/// One channel-definition entry from a JP2 CDEF box.
pub struct opj_jp2_cdef_info {
    /// C type: `u16`
    pub cn: u16,
    /// C type: `u16`
    pub typ: u16,
    /// C type: `u16`
    pub asoc: u16,
}

#[derive(Clone, Debug, Default)]
/// JP2 channel-definition box payload.
pub struct opj_jp2_cdef {
    /// C type: `opj_jp2_cdef_info_t *`
    pub info: *mut opj_jp2_cdef_info,
    pub info_storage: Vec<opj_jp2_cdef_info>,
    /// C type: `u16`
    pub n: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
/// One JP2 component-mapping entry from a CMAP box.
pub struct opj_jp2_cmap_comp {
    /// C type: `u16`
    pub cmp: u16,
    /// C type: `u8`
    pub mtyp: u8,
    /// C type: `u8`
    pub pcol: u8,
}

#[derive(Clone, Debug, Default)]
/// JP2 palette box state including palette entries and component mappings.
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
/// JP2 color metadata collected from COLR, CDEF, PCLR, and CMAP boxes.
pub struct opj_jp2_color {
    /// C type: `u8 *`
    pub icc_profile_buf: *mut u8,
    pub icc_profile_storage: Vec<u8>,
    /// C type: `u32`
    pub icc_profile_len: u32,
    /// Optional JP2 channel-definition box owned by the color metadata.
    pub jp2_cdef: Option<Box<opj_jp2_cdef>>,
    /// Optional JP2 palette box owned by the color metadata.
    pub jp2_pclr: Option<Box<opj_jp2_pclr>>,
    /// C type: `u8`
    pub jp2_has_colr: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
/// JP2 component bit-depth and sign metadata.
pub struct opj_jp2_comps {
    /// C type: `u32`
    pub depth: u32,
    /// C type: `u32`
    pub sgnd: u32,
    /// C type: `u32`
    pub bpcc: u32,
}

#[derive(Default)]
/// JP2 container codec state wrapping the owned J2K codestream codec.
pub struct opj_jp2 {
    /// Embedded codestream codec owned by this JP2 wrapper.
    pub j2k: Option<Box<j2k::opj_j2k>>,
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

macro_rules! jp2_procedure {
    ($procedure:ident, $function:ident) => {
        /// Zero-sized JP2 procedure command used in the container procedure pipeline.
        struct $procedure;

        impl function_list::Procedure<opj_jp2> for $procedure {
            fn run(
                &mut self,
                codec: &mut opj_jp2,
                stream: &mut dyn cio::CodecStream,
                events: &mut dyn event::EventReporter,
            ) -> Result<(), function_list::ProcedureError> {
                if unsafe { $function(codec, stream, events) } {
                    Ok(())
                } else {
                    Err(function_list::ProcedureError)
                }
            }
        }
    };
}

jp2_procedure!(Jp2WriteJp2c, opj_jp2_write_jp2c);
jp2_procedure!(Jp2ReadHeaderProcedure, opj_jp2_read_header_procedure);
jp2_procedure!(Jp2DefaultValidation, opj_jp2_default_validation);
jp2_procedure!(Jp2WriteJp, opj_jp2_write_jp);
jp2_procedure!(Jp2WriteFtyp, opj_jp2_write_ftyp);
jp2_procedure!(Jp2WriteJp2h, opj_jp2_write_jp2h);
jp2_procedure!(JpipSkipIptr, opj_jpip_skip_iptr);
jp2_procedure!(Jp2SkipJp2c, opj_jp2_skip_jp2c);

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
/// Generic JP2 box header with length, type, and stream position.
pub struct opj_jp2_box {
    /// C type: `u32`
    pub length: u32,
    /// C type: `u32`
    pub type_: u32,
    /// C type: `i32`
    pub init_pos: i32,
}

/// Parsed JP2 box header and the byte count consumed by that header.
#[derive(Clone, Copy, Debug, Default)]
pub struct BoxHeaderRead {
    pub box_: opj_jp2_box,
    pub bytes_read: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
/// Dispatch entry for parsing a specific JP2 top-level box.
pub struct opj_jp2_header_handler {
    /// C type: `u32`
    pub id: u32,
    /// C type: `OPJ_BOOL(*)(...)`
    pub handler: unsafe fn(&mut opj_jp2, &mut [u8], &mut dyn event::EventReporter) -> bool,
}

#[derive(Clone, Debug, Default)]
/// Writer entry for serializing one JP2 image-header child box.
pub struct opj_jp2_img_header_writer_handler {
    /// C type: `u8*(*)(...)`
    pub handler: Option<fn(&opj_jp2) -> Vec<u8>>,
    /// C type: `u8 *`
    pub m_data: Vec<u8>,
    /// C type: `u32`
    pub m_size: u32,
}

/// Original C function: `opj_jp2_read_boxhdr` (openjpeg/src/lib/openjp2/jp2.c:473).
pub unsafe fn opj_jp2_read_boxhdr(
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Option<BoxHeaderRead> {
    let mut l_data_header = [0u8; 8];

    let mut bytes_read = cio
        .read(&mut l_data_header[..8], p_manager)
        .unwrap_or(usize::MAX) as u32;
    if bytes_read != 8 {
        return None;
    }

    let mut box_ = opj_jp2_box {
        length: cio::opj_read_bytes_be_buf(&l_data_header[..], 4),
        type_: cio::opj_read_bytes_be_buf(&l_data_header[4..], 4),
        init_pos: 0,
    };

    if box_.length == 0 {
        let bleft = cio.remaining();
        if bleft > (0xffff_ffffu32 - 8) as i64 {
            p_manager.emit(
                event::EventKind::Error,
                c"Cannot handle box sizes higher than 2^32\n",
            );
            return None;
        }
        box_.length = bleft as u32 + 8;
        return Some(BoxHeaderRead { box_, bytes_read });
    }

    if box_.length == 1 {
        let l_nb_bytes_read = cio
            .read(&mut l_data_header[..8], p_manager)
            .unwrap_or(usize::MAX) as u32;
        if l_nb_bytes_read != 8 {
            return None;
        }

        bytes_read = 16;
        let l_xl_part_size = cio::opj_read_bytes_be_buf(&l_data_header[..], 4);
        if l_xl_part_size != 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Cannot handle box sizes higher than 2^32\n",
            );
            return None;
        }
        box_.length = cio::opj_read_bytes_be_buf(&l_data_header[4..], 4);
    }
    Some(BoxHeaderRead { box_, bytes_read })
}

/// Original C function: `opj_jp2_read_ihdr` (openjpeg/src/lib/openjp2/jp2.c:561).
pub unsafe fn opj_jp2_read_ihdr(
    jp2: &mut opj_jp2,
    p_image_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_image_header_size = p_image_header_data.len() as u32;

    if !jp2.comps.is_null() {
        p_manager.emit(
            event::EventKind::Warning,
            c"Ignoring ihdr box. First ihdr box already read\n",
        );
        return true;
    }

    if p_image_header_size != 14 {
        p_manager.emit(
            event::EventKind::Error,
            c"Bad image header box (bad size)\n",
        );
        return false;
    }

    let mut offset = 0usize;
    jp2.h = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 4);
    offset += 4;
    jp2.w = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 4);
    offset += 4;
    jp2.numcomps = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 2);
    offset += 2;

    if jp2.h < 1 || jp2.w < 1 || jp2.numcomps < 1 {
        p_manager.emit(
            event::EventKind::Error,
            c"Wrong values for w, h or numcomps (ihdr)\n",
        );
        return false;
    }
    if (jp2.numcomps - 1) >= 16384 {
        p_manager.emit(
            event::EventKind::Error,
            c"Invalid number of components (ihdr)\n",
        );
        return false;
    }

    jp2.comps_storage
        .resize(jp2.numcomps as usize, opj_jp2_comps::default());
    jp2.comps = jp2.comps_storage.as_mut_ptr();

    jp2.bpc = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 1);
    offset += 1;
    jp2.c = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 1);
    offset += 1;

    if jp2.c != 7 {
        p_manager.emit(
            event::EventKind::Info,
            c"JP2 IHDR box: compression type indicates non-conforming JP2 file\n",
        );
    }

    jp2.unk_c = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 1);
    offset += 1;
    jp2.ipr = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 1);

    if let Some(j2k) = jp2.j2k.as_mut() {
        j2k.ihdr_w = jp2.w;
        j2k.ihdr_h = jp2.h;
    }
    jp2.has_ihdr = 1;

    true
}

/// Original C function: `opj_jp2_write_ihdr` (openjpeg/src/lib/openjp2/jp2.c:636).
pub fn opj_jp2_write_ihdr(jp2: &opj_jp2) -> Vec<u8> {
    let mut l_ihdr_data = vec![0u8; 22];
    let mut offset = 0usize;

    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], 22, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], JP2_IHDR, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], jp2.h, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], jp2.w, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], jp2.numcomps, 2);
    offset += 2;
    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], jp2.bpc, 1);
    offset += 1;
    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], jp2.c, 1);
    offset += 1;
    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], jp2.unk_c, 1);
    offset += 1;
    cio::opj_write_bytes_be_buf(&mut l_ihdr_data[offset..], jp2.ipr, 1);

    l_ihdr_data
}

/// Original C function: `opj_jp2_write_bpcc` (openjpeg/src/lib/openjp2/jp2.c:688).
pub fn opj_jp2_write_bpcc(jp2: &opj_jp2) -> Vec<u8> {
    assert!(jp2.comps_storage.len() >= jp2.numcomps as usize);

    let l_bpcc_size = 8 + jp2.numcomps;
    let mut l_bpcc_data = vec![0u8; l_bpcc_size as usize];

    let mut offset = 0usize;
    cio::opj_write_bytes_be_buf(&mut l_bpcc_data[offset..], l_bpcc_size, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_bpcc_data[offset..], JP2_BPCC, 4);
    offset += 4;

    let mut i = 0u32;
    while i < jp2.numcomps {
        cio::opj_write_bytes_be_buf(
            &mut l_bpcc_data[offset..],
            jp2.comps_storage[i as usize].bpcc,
            1,
        );
        offset += 1;
        i += 1;
    }

    l_bpcc_data
}

/// Original C function: `opj_jp2_read_bpcc` (openjpeg/src/lib/openjp2/jp2.c:727).
pub unsafe fn opj_jp2_read_bpcc(
    jp2: &mut opj_jp2,
    p_bpc_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let p_bpc_header_size = p_bpc_header_data.len() as u32;

        if jp2.bpc != 255 {
            p_manager.emit(
                event::EventKind::Warning,
                c"A BPCC header box is available although IHDR indicates constant bit depth\n",
            );
        }

        if p_bpc_header_size != jp2.numcomps {
            p_manager.emit(event::EventKind::Error, c"Bad BPCC header box (bad size)\n");
            return false;
        }

        let mut i = 0u32;
        while i < jp2.numcomps {
            (*jp2.comps.add(i as usize)).bpcc =
                cio::opj_read_bytes_be_buf(&p_bpc_header_data[i as usize..], 1);
            i += 1;
        }

        true
    }
}

/// Original C function: `opj_jp2_write_cdef` (openjpeg/src/lib/openjp2/jp2.c:762).
pub fn opj_jp2_write_cdef(jp2: &opj_jp2) -> Vec<u8> {
    let cdef = jp2.color.jp2_cdef.as_ref().unwrap();
    assert!(cdef.n > 0);
    assert!(cdef.info_storage.len() >= cdef.n as usize);

    let mut l_cdef_size = 10u32;
    l_cdef_size += 6 * cdef.n as u32;

    let mut l_cdef_data = vec![0u8; l_cdef_size as usize];

    let mut offset = 0usize;
    cio::opj_write_bytes_be_buf(&mut l_cdef_data[offset..], l_cdef_size, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_cdef_data[offset..], JP2_CDEF, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_cdef_data[offset..], cdef.n as u32, 2);
    offset += 2;

    let mut i = 0u16;
    while i < cdef.n {
        let info = &cdef.info_storage[i as usize];
        cio::opj_write_bytes_be_buf(&mut l_cdef_data[offset..], info.cn as u32, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_cdef_data[offset..], info.typ as u32, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_cdef_data[offset..], info.asoc as u32, 2);
        offset += 2;
        i += 1;
    }

    l_cdef_data
}

/// Original C function: `opj_jp2_write_colr` (openjpeg/src/lib/openjp2/jp2.c:813).
pub fn opj_jp2_write_colr(jp2: &opj_jp2) -> Vec<u8> {
    assert!(jp2.meth == 1 || jp2.meth == 2);

    let l_colr_size = 11u32
        + match jp2.meth {
            1 => 4,
            2 => {
                assert!(jp2.color.icc_profile_storage.len() >= jp2.color.icc_profile_len as usize);
                jp2.color.icc_profile_len
            }
            _ => unreachable!(),
        };

    let mut l_colr_data = vec![0u8; l_colr_size as usize];
    let mut offset = 0usize;

    cio::opj_write_bytes_be_buf(&mut l_colr_data[offset..], l_colr_size, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_colr_data[offset..], JP2_COLR, 4);
    offset += 4;
    cio::opj_write_bytes_be_buf(&mut l_colr_data[offset..], jp2.meth, 1);
    offset += 1;
    cio::opj_write_bytes_be_buf(&mut l_colr_data[offset..], jp2.precedence, 1);
    offset += 1;
    cio::opj_write_bytes_be_buf(&mut l_colr_data[offset..], jp2.approx, 1);
    offset += 1;

    if jp2.meth == 1 {
        cio::opj_write_bytes_be_buf(&mut l_colr_data[offset..], jp2.enumcs, 4);
    } else {
        let mut i = 0u32;
        while i < jp2.color.icc_profile_len {
            cio::opj_write_bytes_be_buf(
                &mut l_colr_data[offset..],
                jp2.color.icc_profile_storage[i as usize] as u32,
                1,
            );
            offset += 1;
            i += 1;
        }
    }

    l_colr_data
}

/// Original C function: `opj_jp2_check_color` (openjpeg/src/lib/openjp2/jp2.c:894).
pub unsafe fn opj_jp2_check_color(
    image: &mut openjpeg::opj_image,
    color: &mut opj_jp2_color,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let image = image as *mut openjpeg::opj_image;
        if let Some(cdef) = color.jp2_cdef.as_ref() {
            let info = cdef.info;
            let n = cdef.n;
            let mut nr_channels = (*image).numcomps;

            if let Some(pclr) = color.jp2_pclr.as_ref() {
                if !pclr.cmap.is_null() {
                    nr_channels = pclr.nr_channels as u32;
                }
            }

            let mut i = 0u16;
            while i < n {
                if (*info.add(i as usize)).cn as u32 >= nr_channels {
                    p_manager.emit(event::EventKind::Error, c"Invalid component index.\n");
                    return false;
                }
                if (*info.add(i as usize)).asoc != 65535
                    && (*info.add(i as usize)).asoc > 0
                    && ((*info.add(i as usize)).asoc - 1) as u32 >= nr_channels
                {
                    p_manager.emit(event::EventKind::Error, c"Invalid component index.\n");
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
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Incomplete channel definitions.\n",
                    );
                    return false;
                }
                nr_channels -= 1;
            }
        }

        if let Some(pclr) = color.jp2_pclr.as_mut() {
            if pclr.cmap.is_null() {
                return true;
            }
            let nr_channels = pclr.nr_channels as u16;
            let cmap = pclr.cmap;
            let mut is_sane = 1;
            let mut i = 0u16;

            while i < nr_channels {
                if (*cmap.add(i as usize)).cmp as u32 >= (*image).numcomps {
                    p_manager.emit(event::EventKind::Error, c"Invalid component index.\n");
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
                    p_manager.emit(event::EventKind::Error, c"Invalid cmap mtyp.\n");
                    is_sane = 0;
                } else if pcol as u16 >= nr_channels {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Invalid component/palette index for direct mapping.\n",
                    );
                    is_sane = 0;
                } else if pcol_usage[pcol as usize] && mtyp == 1 {
                    p_manager.emit(event::EventKind::Error, c"Component is mapped twice.\n");
                    is_sane = 0;
                } else if mtyp == 0 && pcol != 0 {
                    p_manager.emit(event::EventKind::Error, c"Direct use has non-zero pcol.\n");
                    is_sane = 0;
                } else if mtyp == 1 && pcol as u16 != i {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Implementation limitation: palette pcol should equal channel index.\n",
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
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Component doesn't have a mapping.\n",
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
                        p_manager.emit(
                            event::EventKind::Warning,
                            c"Component mapping seems wrong. Trying to correct.\n",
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
}

/// Original C function: `opj_jp2_apply_pclr` (openjpeg/src/lib/openjp2/jp2.c:1036).
pub unsafe fn opj_jp2_apply_pclr(
    image: &mut openjpeg::opj_image,
    color: &mut opj_jp2_color,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let image = image as *mut openjpeg::opj_image;
        let pclr = color.jp2_pclr.as_ref().unwrap();
        let channel_size = pclr.channel_size;
        let channel_sign = pclr.channel_sign;
        let entries = pclr.entries;
        let cmap = pclr.cmap;
        let nr_channels = pclr.nr_channels as u16;

        let mut i = 0u16;
        while i < nr_channels {
            let cmp = (*cmap.add(i as usize)).cmp;
            let comps = (*image).comps;
            if (*comps.add(cmp as usize)).data.is_null() {
                p_manager.emit(
                    event::EventKind::Error,
                    c"image component data is NULL in opj_jp2_apply_pclr().\n",
                );
                return false;
            }
            i += 1;
        }

        let old_comps = (*image).comps;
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
                p_manager.emit(
                    event::EventKind::Error,
                    c"Memory allocation failure in opj_jp2_apply_pclr().\n",
                );
                return false;
            };
            comp.data_storage = vec![0; samples];
            comp.data = comp.data_storage.as_mut_ptr();
            comp.prec = *channel_size.add(i as usize) as u32;
            comp.sgnd = *channel_sign.add(i as usize) as u32;
            i += 1;
        }

        let top_k = pclr.nr_entries as i32 - 1;
        i = 0;
        while i < nr_channels {
            let cmp = (*cmap.add(i as usize)).cmp;
            let pcol = (*cmap.add(i as usize)).pcol as u16;
            let old_comp = &old_components[cmp as usize];
            let src = old_comp.data;
            let max = new_components[i as usize].w * new_components[i as usize].h;

            if (*cmap.add(i as usize)).mtyp == 0 {
                let dst = new_components[i as usize].data;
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
                let dst = new_components[pcol as usize].data;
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
}

/// Original C function: `opj_jp2_read_pclr` (openjpeg/src/lib/openjp2/jp2.c:1152).
pub unsafe fn opj_jp2_read_pclr(
    jp2: &mut opj_jp2,
    p_pclr_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let jp2 = jp2 as *mut opj_jp2;
        let p_pclr_header_size = p_pclr_header_data.len() as u32;

        if (*jp2).color.jp2_pclr.is_some() || p_pclr_header_size < 3 {
            return false;
        }

        let mut offset = 0usize;

        let l_value = cio::opj_read_bytes_be_buf(&p_pclr_header_data[offset..], 2);
        offset += 2;
        let nr_entries = l_value as u16;
        if nr_entries == 0 || nr_entries > 1024 {
            p_manager.emit(event::EventKind::Error, c"Invalid PCLR box entries\n");
            return false;
        }

        let l_value = cio::opj_read_bytes_be_buf(&p_pclr_header_data[offset..], 1);
        offset += 1;
        let nr_channels = l_value as u16;
        if nr_channels == 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid PCLR box. Reports 0 palette columns\n",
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
        let entries = jp2_pclr.entries;
        let channel_size = jp2_pclr.channel_size;
        let channel_sign = jp2_pclr.channel_sign;

        let mut i = 0u16;
        while i < nr_channels {
            let l_value = cio::opj_read_bytes_be_buf(&p_pclr_header_data[offset..], 1);
            offset += 1;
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
                if offset as u32 + bytes_to_read > p_pclr_header_size {
                    return false;
                }
                let l_value =
                    cio::opj_read_bytes_be_buf(&p_pclr_header_data[offset..], bytes_to_read);
                offset += bytes_to_read as usize;
                *entry_ptr = l_value;
                entry_ptr = entry_ptr.add(1);
                i += 1;
            }
            j += 1;
        }

        (*jp2).color.jp2_pclr = Some(jp2_pclr);
        true
    }
}

/// Original C function: `opj_jp2_read_cmap` (openjpeg/src/lib/openjp2/jp2.c:1266).
pub unsafe fn opj_jp2_read_cmap(
    jp2: &mut opj_jp2,
    p_cmap_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let jp2 = jp2 as *mut opj_jp2;
        let p_cmap_header_size = p_cmap_header_data.len() as u32;

        let Some(pclr) = (*jp2).color.jp2_pclr.as_mut() else {
            p_manager.emit(
                event::EventKind::Error,
                c"Need to read a PCLR box before the CMAP box.\n",
            );
            return false;
        };

        if !pclr.cmap.is_null() {
            p_manager.emit(event::EventKind::Error, c"Only one CMAP box is allowed.\n");
            return false;
        }

        let nr_channels = pclr.nr_channels;
        if p_cmap_header_size < nr_channels as u32 * 4 {
            p_manager.emit(
                event::EventKind::Error,
                c"Insufficient data for CMAP box.\n",
            );
            return false;
        }

        pclr.cmap_storage
            .resize(nr_channels as usize, opj_jp2_cmap_comp::default());
        let cmap = pclr.cmap_storage.as_mut_ptr();

        let mut i = 0u8;
        let mut offset = 0usize;
        while i < nr_channels {
            (*cmap.add(i as usize)).cmp =
                cio::opj_read_bytes_be_buf(&p_cmap_header_data[offset..], 2) as u16;
            offset += 2;
            (*cmap.add(i as usize)).mtyp =
                cio::opj_read_bytes_be_buf(&p_cmap_header_data[offset..], 1) as u8;
            offset += 1;
            (*cmap.add(i as usize)).pcol =
                cio::opj_read_bytes_be_buf(&p_cmap_header_data[offset..], 1) as u8;
            offset += 1;
            i += 1;
        }

        pclr.cmap = cmap;
        true
    }
}

/// Original C function: `opj_jp2_apply_cdef` (openjpeg/src/lib/openjp2/jp2.c:1329).
pub unsafe fn opj_jp2_apply_cdef(
    image: &mut openjpeg::opj_image,
    color: &mut opj_jp2_color,
    manager: &mut dyn event::EventReporter,
) {
    unsafe {
        let image = image as *mut openjpeg::opj_image;
        let cdef = color.jp2_cdef.as_mut().unwrap();
        let info = cdef.info;
        let n = cdef.n;
        let comps = (*image).comps;

        let mut i = 0u16;
        while i < n {
            let asoc = (*info.add(i as usize)).asoc;
            let cn = (*info.add(i as usize)).cn;

            if cn as u32 >= (*image).numcomps {
                manager.emit(
                    event::EventKind::Warning,
                    c"opj_jp2_apply_cdef: cn >= numcomps\n",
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
                manager.emit(
                    event::EventKind::Warning,
                    c"opj_jp2_apply_cdef: acn >= numcomps\n",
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

        color.jp2_cdef.take();
    }
}

/// Original C function: `opj_jp2_read_cdef` (openjpeg/src/lib/openjp2/jp2.c:1392).
pub unsafe fn opj_jp2_read_cdef(
    jp2: &mut opj_jp2,
    p_cdef_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let jp2 = jp2 as *mut opj_jp2;
        let p_cdef_header_size = p_cdef_header_data.len() as u32;

        if (*jp2).color.jp2_cdef.is_some() {
            return false;
        }

        if p_cdef_header_size < 2 {
            p_manager.emit(
                event::EventKind::Error,
                c"Insufficient data for CDEF box.\n",
            );
            return false;
        }

        let mut offset = 0usize;

        let l_value = cio::opj_read_bytes_be_buf(&p_cdef_header_data[offset..], 2);
        offset += 2;

        if l_value as u16 == 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Number of channel description is equal to zero in CDEF box.\n",
            );
            return false;
        }

        if p_cdef_header_size < 2 + (l_value as u16 as u32) * 6 {
            p_manager.emit(
                event::EventKind::Error,
                c"Insufficient data for CDEF box.\n",
            );
            return false;
        }

        let mut cdef = Box::new(opj_jp2_cdef::default());
        cdef.info_storage
            .resize(l_value as usize, opj_jp2_cdef_info::default());
        cdef.info = cdef.info_storage.as_mut_ptr();
        cdef.n = l_value as u16;
        let cdef_info = cdef.info;

        let mut i = 0u16;
        while i < cdef.n {
            let l_value = cio::opj_read_bytes_be_buf(&p_cdef_header_data[offset..], 2);
            offset += 2;
            (*cdef_info.add(i as usize)).cn = l_value as u16;
            let l_value = cio::opj_read_bytes_be_buf(&p_cdef_header_data[offset..], 2);
            offset += 2;
            (*cdef_info.add(i as usize)).typ = l_value as u16;
            let l_value = cio::opj_read_bytes_be_buf(&p_cdef_header_data[offset..], 2);
            offset += 2;
            (*cdef_info.add(i as usize)).asoc = l_value as u16;
            i += 1;
        }

        (*jp2).color.jp2_cdef = Some(cdef);
        true
    }
}

/// Original C function: `opj_jp2_read_colr` (openjpeg/src/lib/openjp2/jp2.c:1464).
pub unsafe fn opj_jp2_read_colr(
    jp2: &mut opj_jp2,
    p_colr_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let jp2 = jp2 as *mut opj_jp2;
        let p_colr_header_size = p_colr_header_data.len() as u32;

        if p_colr_header_size < 3 {
            p_manager.emit(event::EventKind::Error, c"Bad COLR header box (bad size)\n");
            return false;
        }

        if (*jp2).color.jp2_has_colr != 0 {
            p_manager.emit(
                event::EventKind::Info,
                c"Ignoring Colour Specification boxes after the first.\n",
            );
            return true;
        }

        let mut offset = 0usize;

        (*jp2).meth = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 1);
        offset += 1;
        (*jp2).precedence = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 1);
        offset += 1;
        (*jp2).approx = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 1);
        offset += 1;

        if (*jp2).meth == 1 {
            if p_colr_header_size < 7 {
                p_manager.emit(event::EventKind::Error, c"Bad COLR header box (bad size)\n");
                return false;
            }
            (*jp2).enumcs = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
            offset += 4;
            if p_colr_header_size > 7 && (*jp2).enumcs != 14 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Bad COLR header box (bad size)\n",
                );
            }

            if (*jp2).enumcs == 14 {
                let mut rl = 0u32;
                let mut ol = 0u32;
                let mut ra = 0u32;
                let mut oa = 0u32;
                let mut rb = 0u32;
                let mut ob = 0u32;
                let mut il = 0x0044_3530u32;

                if p_colr_header_size == 35 {
                    rl = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
                    offset += 4;
                    ol = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
                    offset += 4;
                    ra = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
                    offset += 4;
                    oa = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
                    offset += 4;
                    rb = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
                    offset += 4;
                    ob = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
                    offset += 4;
                    il = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
                } else if p_colr_header_size != 7 {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"Bad COLR header box (CIELab, bad size)\n",
                    );
                }
                let def = if p_colr_header_size == 35 {
                    0
                } else {
                    0x4445_4600
                };
                let cielab = [14, def, rl, ol, ra, oa, rb, ob, il];
                let mut icc_profile_storage =
                    Vec::with_capacity(cielab.len() * core::mem::size_of::<u32>());
                for value in cielab {
                    icc_profile_storage.extend_from_slice(&value.to_ne_bytes());
                }
                (*jp2).color.icc_profile_storage = icc_profile_storage;
                (*jp2).color.icc_profile_buf = (*jp2).color.icc_profile_storage.as_mut_ptr();
                (*jp2).color.icc_profile_len = 0;
            }
            (*jp2).color.jp2_has_colr = 1;
        } else if (*jp2).meth == 2 {
            let icc_len = p_colr_header_size - 3;
            (*jp2).color.icc_profile_len = icc_len;
            (*jp2).color.icc_profile_storage =
                p_colr_header_data[offset..offset + icc_len as usize].to_vec();
            (*jp2).color.icc_profile_buf = (*jp2).color.icc_profile_storage.as_mut_ptr();
            (*jp2).color.jp2_has_colr = 1;
        } else if (*jp2).meth > 2 {
            p_manager.emit(
                event::EventKind::Info,
                c"COLR BOX meth value is not regular; ignoring Colour Specification box.\n",
            );
        }

        true
    }
}

/// Original C function: `opj_jp2_apply_color_postprocessing` (openjpeg/src/lib/openjp2/jp2.c:1597).
pub unsafe fn opj_jp2_apply_color_postprocessing(
    jp2: &mut opj_jp2,
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        if !jp2.ignore_pclr_cmap_cdef {
            if !opj_jp2_check_color(p_image, &mut jp2.color, p_manager) {
                return false;
            }

            if jp2.color.jp2_pclr.is_some() {
                if jp2.color.jp2_pclr.as_ref().unwrap().cmap.is_null() {
                    jp2.color.jp2_pclr.take();
                } else if !opj_jp2_apply_pclr(p_image, &mut jp2.color, p_manager) {
                    return false;
                }
            }

            if jp2.color.jp2_cdef.is_some() {
                opj_jp2_apply_cdef(p_image, &mut jp2.color, p_manager);
            }
        }

        true
    }
}

/// Original C function: `opj_jp2_decode` (openjpeg/src/lib/openjp2/jp2.c:1631).
pub unsafe fn opj_jp2_decode(
    jp2: &mut opj_jp2,
    p_stream: &mut dyn cio::CodecStream,
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let j2k = jp2.j2k.as_mut().unwrap().as_mut();
        if !j2k::opj_j2k_decode(j2k, p_stream, p_image, p_manager) {
            p_manager.emit(
                event::EventKind::Error,
                c"Failed to decode the codestream in the JP2 file\n",
            );
            return false;
        }
        opj_jp2_apply_color_postprocessing(jp2, p_image, p_manager)
    }
}

/// Original C function: `opj_jp2_write_jp2h` (openjpeg/src/lib/openjp2/jp2.c:1650).
pub unsafe fn opj_jp2_write_jp2h(
    jp2: &mut opj_jp2,
    stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let mut l_writers: [opj_jp2_img_header_writer_handler; 4] =
        core::array::from_fn(|_| opj_jp2_img_header_writer_handler::default());
    let mut l_jp2h_size = 8u32;
    let mut l_result = true;
    let mut l_jp2h_data = [0u8; 8];

    let mut l_nb_pass: i32;
    if jp2.bpc == 255 {
        l_nb_pass = 3;
        l_writers[0].handler = Some(opj_jp2_write_ihdr);
        l_writers[1].handler = Some(opj_jp2_write_bpcc);
        l_writers[2].handler = Some(opj_jp2_write_colr);
    } else {
        l_nb_pass = 2;
        l_writers[0].handler = Some(opj_jp2_write_ihdr);
        l_writers[1].handler = Some(opj_jp2_write_colr);
    }

    if jp2.color.jp2_cdef.is_some() {
        l_writers[l_nb_pass as usize].handler = Some(opj_jp2_write_cdef);
        l_nb_pass += 1;
    }

    cio::opj_write_bytes_be_buf(&mut l_jp2h_data[4..], JP2_JP2H, 4);

    let mut i = 0i32;
    while i < l_nb_pass {
        if let Some(handler) = l_writers[i as usize].handler {
            l_writers[i as usize].m_data = handler(jp2);
            l_writers[i as usize].m_size = l_writers[i as usize].m_data.len() as u32;
        }
        if l_writers[i as usize].m_data.is_empty() {
            p_manager.emit(
                event::EventKind::Error,
                c"Not enough memory to hold JP2 Header data\n",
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

    cio::opj_write_bytes_be_buf(&mut l_jp2h_data[..], l_jp2h_size, 4);
    if stream.write(&l_jp2h_data[..8], p_manager) != Ok(8) {
        p_manager.emit(
            event::EventKind::Error,
            c"Stream error while writing JP2 Header box\n",
        );
        l_result = false;
    }

    if l_result {
        i = 0;
        while i < l_nb_pass {
            if stream.write(
                &l_writers[i as usize].m_data[..l_writers[i as usize].m_size as usize],
                p_manager,
            ) != Ok(l_writers[i as usize].m_size as usize)
            {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Stream error while writing JP2 Header box\n",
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
    jp2: &mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_ftyp_size = 16 + 4 * jp2.numcl;
        let mut l_ftyp_data = vec![0u8; l_ftyp_size as usize];

        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_ftyp_data[offset..], l_ftyp_size, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_ftyp_data[offset..], JP2_FTYP, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_ftyp_data[offset..], jp2.brand, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_ftyp_data[offset..], jp2.minversion, 4);
        offset += 4;

        let mut i = 0u32;
        while i < jp2.numcl {
            cio::opj_write_bytes_be_buf(&mut l_ftyp_data[offset..], *jp2.cl.add(i as usize), 4);
            offset += 4;
            i += 1;
        }

        let l_result =
            cio.write(&l_ftyp_data[..l_ftyp_size as usize], p_manager) == Ok(l_ftyp_size as usize);
        if !l_result {
            p_manager.emit(
                event::EventKind::Error,
                c"Error while writing ftyp data to stream\n",
            );
        }

        l_result
    }
}

/// Original C function: `opj_jp2_write_jp2c` (openjpeg/src/lib/openjp2/jp2.c:1809).
pub unsafe fn opj_jp2_write_jp2c(
    jp2: &mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let mut l_data_header = [0u8; 8];
    assert!(cio.has_seek());

    let j2k_codestream_exit = cio.tell();
    cio::opj_write_bytes_be_buf(
        &mut l_data_header[..],
        (j2k_codestream_exit - jp2.j2k_codestream_offset) as u32,
        4,
    );
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JP2_JP2C, 4);

    if cio.seek(jp2.j2k_codestream_offset, p_manager).is_err() {
        p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
        return false;
    }
    if cio.write(&l_data_header[..8], p_manager) != Ok(8) {
        p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
        return false;
    }
    if cio.seek(j2k_codestream_exit, p_manager).is_err() {
        p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
        return false;
    }
    true
}

/// Original C function: `opj_jp2_write_jp` (openjpeg/src/lib/openjp2/jp2.c:1847).
pub unsafe fn opj_jp2_write_jp(
    jp2: &mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let mut l_signature_data = [0u8; 12];
    let _ = jp2;

    cio::opj_write_bytes_be_buf(&mut l_signature_data[..], 12, 4);
    cio::opj_write_bytes_be_buf(&mut l_signature_data[4..], JP2_JP, 4);
    cio::opj_write_bytes_be_buf(&mut l_signature_data[8..], 0x0d0a_870a, 4);

    cio.write(&l_signature_data[..12], p_manager) == Ok(12)
}

/// Original C function: `opj_jp2_setup_decoder` (openjpeg/src/lib/openjp2/jp2.c:1879).
pub fn opj_jp2_setup_decoder(jp2: &mut opj_jp2, parameters: &openjpeg::opj_dparameters) {
    j2k::opj_j2k_setup_decoder(jp2.j2k.as_mut().unwrap().as_mut(), parameters);
    jp2.color.jp2_has_colr = 0;
    jp2.ignore_pclr_cmap_cdef =
        (parameters.flags & OPJ_DPARAMETERS_IGNORE_PCLR_CMAP_CDEF_FLAG) != 0;
}

/// Original C function: `opj_jp2_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/jp2.c:1890).
pub fn opj_jp2_decoder_set_strict_mode(jp2: &mut opj_jp2, strict: bool) {
    j2k::opj_j2k_decoder_set_strict_mode(jp2.j2k.as_mut().unwrap().as_mut(), strict);
}

/// Original C function: `opj_jp2_set_threads` (openjpeg/src/lib/openjp2/jp2.c:1895).
///
/// # Safety
///
/// `jp2.j2k` must point to the live J2K payload owned by this JP2 codec.
pub unsafe fn opj_jp2_set_threads(
    jp2: &mut opj_jp2,
    num_threads: u32,
) -> Result<(), j2k::J2kThreadError> {
    j2k::opj_j2k_set_threads(jp2.j2k.as_mut().unwrap().as_mut(), num_threads)
}

/// Original C function: `opj_jp2_setup_encoder` (openjpeg/src/lib/openjp2/jp2.c:1904).
pub unsafe fn opj_jp2_setup_encoder(
    jp2: &mut opj_jp2,
    parameters: &mut openjpeg::opj_cparameters,
    image: &openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        if image.numcomps < 1 || image.numcomps > 16384 {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid number of components specified while setting up JP2 encoder\n",
            );
            return false;
        }

        let jp2 = jp2 as *mut opj_jp2;
        let j2k = (*jp2).j2k.as_mut().unwrap().as_mut();
        if !j2k::opj_j2k_setup_encoder(j2k, parameters, image, p_manager) {
            return false;
        }

        (*jp2).brand = JP2_JP2;
        (*jp2).minversion = 0;
        (*jp2).numcl = 1;
        (*jp2).cl_storage = vec![JP2_JP2];
        (*jp2).cl = (*jp2).cl_storage.as_mut_ptr();
        *(*jp2).cl = JP2_JP2;

        (*jp2).numcomps = image.numcomps;
        (*jp2)
            .comps_storage
            .resize((*jp2).numcomps as usize, opj_jp2_comps::default());
        (*jp2).comps = (*jp2).comps_storage.as_mut_ptr();

        let comps = image.comps;
        (*jp2).h = image.y1 - image.y0;
        (*jp2).w = image.x1 - image.x0;
        let depth_0 = (*comps).prec - 1;
        let sign = (*comps).sgnd;
        (*jp2).bpc = depth_0 + (sign << 7);
        let mut i = 1u32;
        while i < image.numcomps {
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
        while i < image.numcomps {
            (*(*jp2).comps.add(i as usize)).bpcc =
                (*comps.add(i as usize)).prec - 1 + ((*comps.add(i as usize)).sgnd << 7);
            i += 1;
        }

        if image.icc_profile_len != 0 {
            (*jp2).meth = 2;
            (*jp2).enumcs = 0;
            (*jp2).color.icc_profile_len = image.icc_profile_len;
            (*jp2).color.icc_profile_storage = core::slice::from_raw_parts(
                image.icc_profile_buf as *const u8,
                image.icc_profile_len as usize,
            )
            .to_vec();
            (*jp2).color.icc_profile_buf = (*jp2).color.icc_profile_storage.as_mut_ptr();
        } else {
            (*jp2).meth = 1;
            if image.color_space == openjpeg::opj_color_space::Srgb {
                (*jp2).enumcs = 16;
            } else if image.color_space == openjpeg::opj_color_space::Gray {
                (*jp2).enumcs = 17;
            } else if image.color_space == openjpeg::opj_color_space::Sycc {
                (*jp2).enumcs = 18;
            } else if image.color_space == openjpeg::opj_color_space::EycC {
                (*jp2).enumcs = 24;
            } else if image.color_space == openjpeg::opj_color_space::Cmyk {
                (*jp2).enumcs = 12;
            }
        }

        let mut alpha_count = 0u32;
        let mut alpha_channel = 0u32;
        i = 0;
        while i < image.numcomps {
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
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Alpha channel specified but unknown enumcs. No cdef box will be created.\n",
                );
            } else if image.numcomps < color_channels + 1 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Alpha channel specified but not enough image components for cdef.\n",
                );
                alpha_count = 0;
            } else if alpha_channel < color_channels {
                p_manager.emit(
                event::EventKind::Warning,
                c"Alpha channel position conflicts with color channel. No cdef box will be created.\n",
            );
                alpha_count = 0;
            }
        } else if alpha_count > 1 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Multiple alpha channels specified. No cdef box will be created.\n",
            );
        }

        if alpha_count == 1 {
            let mut cdef = Box::new(opj_jp2_cdef::default());
            cdef.info_storage
                .resize(image.numcomps as usize, opj_jp2_cdef_info::default());
            cdef.info = cdef.info_storage.as_mut_ptr();
            cdef.n = image.numcomps as u16;
            i = 0;
            while i < color_channels {
                let info = cdef.info.add(i as usize);
                (*info).cn = i as u16;
                (*info).typ = 0;
                (*info).asoc = (i + 1) as u16;
                i += 1;
            }
            while i < image.numcomps {
                let info = cdef.info.add(i as usize);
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
            (*jp2).color.jp2_cdef = Some(cdef);
        }

        (*jp2).precedence = 0;
        (*jp2).approx = 0;
        (*jp2).jpip_on = parameters.jpip_on;
        true
    }
}

/// Original C function: `opj_jp2_encode` (openjpeg/src/lib/openjp2/jp2.c:2101).
pub unsafe fn opj_jp2_encode(
    jp2: &mut opj_jp2,
    stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let j2k = jp2.j2k.as_mut().unwrap().as_mut();
        j2k::opj_j2k_encode(j2k, stream, p_manager)
    }
}

/// Original C function: `opj_jp2_end_decompress` (openjpeg/src/lib/openjp2/jp2.c:2108).
pub unsafe fn opj_jp2_end_decompress(
    jp2: &mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let jp2_ptr = jp2 as *mut opj_jp2;
        opj_jp2_setup_end_header_reading(&mut *jp2_ptr);
        if opj_jp2_exec(
            jp2_ptr,
            (*jp2_ptr).m_procedure_list.as_mut().unwrap(),
            cio,
            p_manager,
        )
        .is_err()
        {
            return false;
        }
        j2k::opj_j2k_end_decompress()
    }
}

/// Original C function: `opj_jp2_end_compress` (openjpeg/src/lib/openjp2/jp2.c:2131).
pub unsafe fn opj_jp2_end_compress(
    jp2: &mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let jp2_ptr = jp2 as *mut opj_jp2;
        opj_jp2_setup_end_header_writing(&mut *jp2_ptr);
        let j2k = (*jp2_ptr).j2k.as_mut().unwrap().as_mut();
        if !j2k::opj_j2k_end_compress(j2k, cio, p_manager) {
            return false;
        }
        opj_jp2_exec(
            jp2_ptr,
            (*jp2_ptr).m_procedure_list.as_mut().unwrap(),
            cio,
            p_manager,
        )
        .is_ok()
    }
}

/// Original C function: `opj_jp2_setup_end_header_writing` (openjpeg/src/lib/openjp2/jp2.c:2154).
pub fn opj_jp2_setup_end_header_writing(jp2: &mut opj_jp2) {
    jp2.m_procedure_list.as_mut().unwrap().add(Jp2WriteJp2c);
}

/// Original C function: `opj_jp2_setup_end_header_reading` (openjpeg/src/lib/openjp2/jp2.c:2189).
pub fn opj_jp2_setup_end_header_reading(jp2: &mut opj_jp2) {
    jp2.m_procedure_list
        .as_mut()
        .unwrap()
        .add(Jp2ReadHeaderProcedure);
}

/// Original C function: `opj_jp2_default_validation` (openjpeg/src/lib/openjp2/jp2.c:2205).
pub unsafe fn opj_jp2_default_validation(
    jp2: &mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let mut l_is_valid = true;

        if jp2.jp2_state != JP2_STATE_NONE {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid JP2 codec state for validation\n",
            );
            l_is_valid = false;
        }
        if jp2.jp2_img_state != JP2_IMG_STATE_NONE {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid JP2 image state for validation\n",
            );
            l_is_valid = false;
        }
        if jp2.j2k.is_none() {
            p_manager.emit(
                event::EventKind::Error,
                c"Missing J2K codec in JP2 validation\n",
            );
            l_is_valid = false;
        }
        if jp2.m_procedure_list.is_none() {
            p_manager.emit(event::EventKind::Error, c"Missing JP2 procedure list\n");
            l_is_valid = false;
        }
        if jp2.m_validation_list.is_none() {
            p_manager.emit(event::EventKind::Error, c"Missing JP2 validation list\n");
            l_is_valid = false;
        }
        if jp2.numcl == 0 || jp2.h == 0 || jp2.w == 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid JP2 image dimensions or component count\n",
            );
            l_is_valid = false;
        }
        let mut i = 0u32;
        while i < jp2.numcomps {
            if ((*jp2.comps.add(i as usize)).bpcc & 0x7f) >= 38 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Invalid JP2 component precision\n",
                );
                l_is_valid = false;
            }
            i += 1;
        }
        if jp2.meth == 0 || jp2.meth >= 3 {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid JP2 colour specification method\n",
            );
            l_is_valid = false;
        }
        if !cio.has_seek() {
            p_manager.emit(
                event::EventKind::Error,
                c"JP2 validation requires a seekable stream\n",
            );
            l_is_valid = false;
        }
        l_is_valid
    }
}

/// Original C function: `opj_jp2_read_header_procedure` (openjpeg/src/lib/openjp2/jp2.c:2262).
pub unsafe fn opj_jp2_read_header_procedure(
    jp2: &mut opj_jp2,
    stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let jp2 = jp2 as *mut opj_jp2;
        let mut l_last_data_size = 8u32;
        let mut l_current_data = vec![0u8; l_last_data_size as usize];

        while let Some(box_header) = opj_jp2_read_boxhdr(stream, p_manager) {
            let box_ = box_header.box_;
            let header_bytes_read = box_header.bytes_read;
            if box_.type_ == JP2_JP2C {
                if ((*jp2).jp2_state & JP2_STATE_HEADER) != 0 {
                    (*jp2).jp2_state |= JP2_STATE_CODESTREAM;
                    return true;
                }
                p_manager.emit(event::EventKind::Error, c"bad placed jpeg codestream\n");
                return false;
            } else if box_.length == 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Cannot handle box of undefined sizes\n",
                );
                return false;
            } else if box_.length < header_bytes_read {
                p_manager.emit(event::EventKind::Error, c"invalid box size\n");
                return false;
            }

            let l_current_data_size = box_.length - header_bytes_read;
            let l_current_handler = opj_jp2_find_handler(box_.type_);
            let l_current_handler_misplaced = opj_jp2_img_find_handler(box_.type_);
            let mut handler = l_current_handler;

            if l_current_handler.is_some() || l_current_handler_misplaced.is_some() {
                if handler.is_none() {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"Found a misplaced JP2 box outside jp2h box\n",
                    );
                    if ((*jp2).jp2_state & JP2_STATE_HEADER) != 0 {
                        handler = l_current_handler_misplaced;
                    } else {
                        (*jp2).jp2_state |= JP2_STATE_UNKNOWN;
                        if !matches!(
                            stream.skip(l_current_data_size as i64, &mut *p_manager),
                            Ok(skip) if skip.bytes == l_current_data_size as i64
                        ) {
                            p_manager.emit(
                                event::EventKind::Error,
                                c"Problem with skipping JPEG2000 box, stream error\n",
                            );
                            return false;
                        }
                        continue;
                    }
                }
                if l_current_data_size as i64 > stream.remaining() {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Invalid box size for remaining stream data\n",
                    );
                    return false;
                }
                if l_current_data_size > l_last_data_size {
                    l_current_data.resize(l_current_data_size as usize, 0);
                    l_last_data_size = l_current_data_size;
                }
                let l_nb_bytes_read = stream
                    .read(
                        &mut l_current_data[..l_current_data_size as usize],
                        &mut *p_manager,
                    )
                    .unwrap_or(usize::MAX) as u32;
                if l_nb_bytes_read != l_current_data_size {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Problem with reading JPEG2000 box, stream error\n",
                    );
                    return false;
                }
                let handler = handler.unwrap();
                if !(handler.handler)(
                    &mut *jp2,
                    &mut l_current_data[..l_current_data_size as usize],
                    &mut *p_manager,
                ) {
                    return false;
                }
            } else {
                if ((*jp2).jp2_state & JP2_STATE_SIGNATURE) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Malformed JP2 file format: first box must be signature box\n",
                    );
                    return false;
                }
                if ((*jp2).jp2_state & JP2_STATE_FILE_TYPE) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Malformed JP2 file format: second box must be file type box\n",
                    );
                    return false;
                }
                (*jp2).jp2_state |= JP2_STATE_UNKNOWN;
                if !matches!(
                    stream.skip(l_current_data_size as i64, &mut *p_manager),
                    Ok(skip) if skip.bytes == l_current_data_size as i64
                ) {
                    if ((*jp2).jp2_state & JP2_STATE_CODESTREAM) != 0 {
                        p_manager.emit(
                            event::EventKind::Warning,
                            c"Problem with skipping JPEG2000 box, stream error\n",
                        );
                        return true;
                    }
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Problem with skipping JPEG2000 box, stream error\n",
                    );
                    return false;
                }
            }
        }

        true
    }
}

/// Original C function: `opj_jp2_exec` (openjpeg/src/lib/openjp2/jp2.c:2427).
pub unsafe fn opj_jp2_exec(
    jp2: *mut opj_jp2,
    p_procedure_list: &mut function_list::ProcedureList<opj_jp2>,
    stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Result<(), Jp2ProcedureError> {
    unsafe {
        assert!(!jp2.is_null());
        let mut result = Ok(());

        for mut procedure in p_procedure_list.procedures.drain(..) {
            if procedure.run(&mut *jp2, stream, p_manager).is_err() {
                result = Err(Jp2ProcedureError::ProcedureFailed);
            }
        }

        result
    }
}

/// Original C function: `opj_jp2_start_compress` (openjpeg/src/lib/openjp2/jp2.c:2459).
pub unsafe fn opj_jp2_start_compress(
    jp2: &mut opj_jp2,
    stream: &mut dyn cio::CodecStream,
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let jp2_ptr = jp2 as *mut opj_jp2;
        opj_jp2_setup_encoding_validation(&mut *jp2_ptr);
        if opj_jp2_exec(
            jp2_ptr,
            (*jp2_ptr).m_validation_list.as_mut().unwrap(),
            stream,
            p_manager,
        )
        .is_err()
        {
            return false;
        }
        opj_jp2_setup_header_writing(&mut *jp2_ptr);
        if opj_jp2_exec(
            jp2_ptr,
            (*jp2_ptr).m_procedure_list.as_mut().unwrap(),
            stream,
            p_manager,
        )
        .is_err()
        {
            return false;
        }
        let j2k = (*jp2_ptr).j2k.as_mut().unwrap().as_mut();
        j2k::opj_j2k_start_compress(j2k, stream, p_image, p_manager)
    }
}

/// Original C function: `opj_jp2_find_handler` (openjpeg/src/lib/openjp2/jp2.c:2493).
pub unsafe fn opj_jp2_find_handler(p_id: u32) -> Option<&'static opj_jp2_header_handler> {
    static JP2_HEADER: [opj_jp2_header_handler; 3] = [
        opj_jp2_header_handler {
            id: JP2_JP,
            handler: opj_jp2_read_jp,
        },
        opj_jp2_header_handler {
            id: JP2_FTYP,
            handler: opj_jp2_read_ftyp,
        },
        opj_jp2_header_handler {
            id: JP2_JP2H,
            handler: opj_jp2_read_jp2h,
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
    jp2: &mut opj_jp2,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_header_size = p_header_data.len() as u32;

    if jp2.jp2_state != JP2_STATE_NONE {
        p_manager.emit(
            event::EventKind::Error,
            c"The signature box must be the first box in the file.\n",
        );
        return false;
    }
    if p_header_size != 4 {
        p_manager.emit(
            event::EventKind::Error,
            c"Error with JP signature Box size\n",
        );
        return false;
    }

    let l_magic_number = cio::opj_read_bytes_be_buf(p_header_data, 4);
    if l_magic_number != 0x0d0a_870a {
        p_manager.emit(
            event::EventKind::Error,
            c"Error with JP Signature : bad magic number\n",
        );
        return false;
    }

    jp2.jp2_state |= JP2_STATE_SIGNATURE;
    true
}

/// Original C function: `opj_jp2_read_ftyp` (openjpeg/src/lib/openjp2/jp2.c:2586).
pub unsafe fn opj_jp2_read_ftyp(
    jp2: &mut opj_jp2,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let p_header_size = p_header_data.len() as u32;

        if jp2.jp2_state != JP2_STATE_SIGNATURE {
            p_manager.emit(
                event::EventKind::Error,
                c"The ftyp box must be the second box in the file.\n",
            );
            return false;
        }
        if p_header_size < 8 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error with FTYP signature Box size\n",
            );
            return false;
        }

        let mut offset = 0usize;
        jp2.brand = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        jp2.minversion = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;

        let l_remaining_bytes = p_header_size - 8;
        if (l_remaining_bytes & 0x3) != 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error with FTYP signature Box size\n",
            );
            return false;
        }

        jp2.numcl = l_remaining_bytes >> 2;
        if jp2.numcl != 0 {
            jp2.cl_storage.resize(jp2.numcl as usize, 0);
            jp2.cl = jp2.cl_storage.as_mut_ptr();
        } else {
            jp2.cl_storage.clear();
            jp2.cl = ptr::null_mut();
        }

        let mut i = 0u32;
        while i < jp2.numcl {
            *jp2.cl.add(i as usize) = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
            offset += 4;
            i += 1;
        }

        jp2.jp2_state |= JP2_STATE_FILE_TYPE;
        true
    }
}

/// Original C function: `opj_jp2_skip_jp2c` (openjpeg/src/lib/openjp2/jp2.c:2645).
pub unsafe fn opj_jp2_skip_jp2c(
    jp2: &mut opj_jp2,
    stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    jp2.j2k_codestream_offset = stream.tell();
    matches!(stream.skip(8, p_manager), Ok(skip) if skip.bytes == 8)
}

/// Original C function: `opj_jpip_skip_iptr` (openjpeg/src/lib/openjp2/jp2.c:2663).
pub unsafe fn opj_jpip_skip_iptr(
    jp2: &mut opj_jp2,
    stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    jp2.jpip_iptr_offset = stream.tell();
    matches!(stream.skip(24, p_manager), Ok(skip) if skip.bytes == 24)
}

/// Original C function: `opj_jp2_read_jp2h` (openjpeg/src/lib/openjp2/jp2.c:2691).
pub unsafe fn opj_jp2_read_jp2h(
    jp2: &mut opj_jp2,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let mut l_has_ihdr = false;
        let p_header_size = p_header_data.len() as u32;

        if (jp2.jp2_state & JP2_STATE_FILE_TYPE) != JP2_STATE_FILE_TYPE {
            p_manager.emit(
                event::EventKind::Error,
                c"The JP2 Header box must be after the file type box.\n",
            );
            return false;
        }

        jp2.jp2_img_state = JP2_IMG_STATE_NONE;
        let mut offset = 0usize;
        while offset < p_header_size as usize {
            let remaining_size = (p_header_size as usize - offset) as u32;
            let Some(box_header) =
                opj_jp2_read_boxhdr_char(&p_header_data[offset..], remaining_size, p_manager)
            else {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Stream error while reading JP2 Header box\n",
                );
                return false;
            };
            let box_ = box_header.box_;
            let l_box_size = box_header.bytes_read;
            if box_.length > remaining_size {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Stream error while reading JP2 Header box: box length is inconsistent.\n",
                );
                return false;
            }

            let l_current_handler = opj_jp2_img_find_handler(box_.type_);
            let l_current_data_size = box_.length - l_box_size;
            let data_offset = offset + l_box_size as usize;
            if let Some(handler) = l_current_handler {
                let data_end = data_offset + l_current_data_size as usize;
                if !(handler.handler)(jp2, &mut p_header_data[data_offset..data_end], p_manager) {
                    return false;
                }
            } else {
                jp2.jp2_img_state |= JP2_IMG_STATE_UNKNOWN;
            }
            if box_.type_ == JP2_IHDR {
                l_has_ihdr = true;
            }
            offset += box_.length as usize;
        }

        if !l_has_ihdr {
            p_manager.emit(
                event::EventKind::Error,
                c"Stream error while reading JP2 Header box: no 'ihdr' box.\n",
            );
            return false;
        }
        jp2.jp2_state |= JP2_STATE_HEADER;
        jp2.has_jp2h = 1;
        true
    }
}

/// Original C function: `opj_jp2_read_boxhdr_char` (openjpeg/src/lib/openjp2/jp2.c:2765).
pub unsafe fn opj_jp2_read_boxhdr_char(
    p_data: &[u8],
    p_box_max_size: u32,
    p_manager: &mut dyn event::EventReporter,
) -> Option<BoxHeaderRead> {
    if p_box_max_size < 8 {
        p_manager.emit(
            event::EventKind::Error,
            c"Cannot handle box of less than 8 bytes\n",
        );
        return None;
    }

    let mut offset = 0usize;
    let mut box_ = opj_jp2_box {
        length: cio::opj_read_bytes_be_buf(&p_data[offset..], 4),
        type_: 0,
        init_pos: 0,
    };
    offset += 4;
    box_.type_ = cio::opj_read_bytes_be_buf(&p_data[offset..], 4);
    offset += 4;
    let mut bytes_read = 8;

    if box_.length == 1 {
        if p_box_max_size < 16 {
            p_manager.emit(
                event::EventKind::Error,
                c"Cannot handle XL box of less than 16 bytes\n",
            );
            return None;
        }
        let l_xl_part_size = cio::opj_read_bytes_be_buf(&p_data[offset..], 4);
        offset += 4;
        bytes_read += 4;
        if l_xl_part_size != 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Cannot handle box sizes higher than 2^32\n",
            );
            return None;
        }
        box_.length = cio::opj_read_bytes_be_buf(&p_data[offset..], 4);
        bytes_read += 4;
        if box_.length == 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Cannot handle box of undefined sizes\n",
            );
            return None;
        }
    } else if box_.length == 0 {
        p_manager.emit(
            event::EventKind::Error,
            c"Cannot handle box of undefined sizes\n",
        );
        return None;
    }

    if box_.length < bytes_read {
        p_manager.emit(event::EventKind::Error, c"Box length is inconsistent.\n");
        return None;
    }
    Some(BoxHeaderRead { box_, bytes_read })
}

/// Original C function: `opj_jp2_read_header` (openjpeg/src/lib/openjp2/jp2.c:2836).
pub unsafe fn opj_jp2_read_header(
    p_stream: &mut dyn cio::CodecStream,
    jp2: &mut opj_jp2,
    p_manager: &mut dyn event::EventReporter,
) -> Option<Box<openjpeg::opj_image>> {
    unsafe {
        let jp2_ptr = jp2 as *mut opj_jp2;
        opj_jp2_setup_decoding_validation(&mut *jp2_ptr);
        opj_jp2_setup_header_reading(&mut *jp2_ptr);
        if opj_jp2_exec(
            jp2_ptr,
            (*jp2_ptr).m_validation_list.as_mut().unwrap(),
            p_stream,
            p_manager,
        )
        .is_err()
        {
            return None;
        }
        if opj_jp2_exec(
            jp2_ptr,
            (*jp2_ptr).m_procedure_list.as_mut().unwrap(),
            p_stream,
            p_manager,
        )
        .is_err()
        {
            return None;
        }
        if (*jp2_ptr).has_jp2h == 0 {
            p_manager.emit(event::EventKind::Error, c"JP2H box missing. Required.\n");
            return None;
        }
        if (*jp2_ptr).has_ihdr == 0 {
            p_manager.emit(event::EventKind::Error, c"IHDR box_missing. Required.\n");
            return None;
        }

        let j2k = (*jp2_ptr).j2k.as_mut().unwrap().as_mut();
        let mut image = j2k::opj_j2k_read_header(p_stream, j2k, p_manager)?;
        image.color_space = if (*jp2_ptr).enumcs == 16 {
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
            image.icc_profile_len = (*jp2_ptr).color.icc_profile_len;
            image.icc_profile_storage = core::mem::take(&mut (*jp2_ptr).color.icc_profile_storage);
            image.icc_profile_buf = image.icc_profile_storage.as_mut_ptr();
            (*jp2_ptr).color.icc_profile_buf = ptr::null_mut();
            (*jp2_ptr).color.icc_profile_len = 0;
        }
        Some(image)
    }
}

/// Original C function: `opj_jp2_setup_encoding_validation` (openjpeg/src/lib/openjp2/jp2.c:2907).
pub fn opj_jp2_setup_encoding_validation(jp2: &mut opj_jp2) {
    jp2.m_validation_list
        .as_mut()
        .unwrap()
        .add(Jp2DefaultValidation);
}

/// Original C function: `opj_jp2_setup_decoding_validation` (openjpeg/src/lib/openjp2/jp2.c:2923).
pub fn opj_jp2_setup_decoding_validation(jp2: &mut opj_jp2) {
    let _ = jp2;
}

/// Original C function: `opj_jp2_setup_header_writing` (openjpeg/src/lib/openjp2/jp2.c:2938).
pub fn opj_jp2_setup_header_writing(jp2: &mut opj_jp2) {
    jp2.m_procedure_list.as_mut().unwrap().add(Jp2WriteJp);
    jp2.m_procedure_list.as_mut().unwrap().add(Jp2WriteFtyp);
    jp2.m_procedure_list.as_mut().unwrap().add(Jp2WriteJp2h);
    if jp2.jpip_on {
        jp2.m_procedure_list.as_mut().unwrap().add(JpipSkipIptr);
    }
    jp2.m_procedure_list.as_mut().unwrap().add(Jp2SkipJp2c);
}

/// Original C function: `opj_jp2_setup_header_reading` (openjpeg/src/lib/openjp2/jp2.c:2973).
pub fn opj_jp2_setup_header_reading(jp2: &mut opj_jp2) {
    jp2.m_procedure_list
        .as_mut()
        .unwrap()
        .add(Jp2ReadHeaderProcedure);
}

/// Original C function: `opj_jp2_read_tile_header` (openjpeg/src/lib/openjp2/jp2.c:2990).
pub unsafe fn opj_jp2_read_tile_header(
    p_jp2: &mut opj_jp2,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Result<openjpeg::TileHeader, ()> {
    unsafe {
        j2k::opj_j2k_read_tile_header(
            p_jp2.j2k.as_mut().unwrap().as_mut(),
            true,
            p_stream,
            p_manager,
        )
    }
}

/// Original C function: `opj_jp2_write_tile` (openjpeg/src/lib/openjp2/jp2.c:3014).
pub unsafe fn opj_jp2_write_tile(
    p_jp2: &mut opj_jp2,
    p_tile_index: u32,
    p_data: &[u8],
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        j2k::opj_j2k_write_tile(j2k, p_tile_index, p_data, p_stream, p_manager)
    }
}

/// Original C function: `opj_jp2_decode_tile` (openjpeg/src/lib/openjp2/jp2.c:3027).
pub unsafe fn opj_jp2_decode_tile(
    p_jp2: &mut opj_jp2,
    p_tile_index: u32,
    p_data: Option<&mut [u8]>,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        j2k::opj_j2k_decode_tile(j2k, p_tile_index, p_data, p_stream, p_manager)
    }
}

/// Original C function: `opj_jp2_set_decoded_components` (openjpeg/src/lib/openjp2/jp2.c:3107).
pub unsafe fn opj_jp2_set_decoded_components(
    p_jp2: &mut opj_jp2,
    comps_indices: &[u32],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        j2k::opj_j2k_set_decoded_components(j2k, comps_indices, p_manager)
    }
}

/// Original C function: `opj_jp2_set_decode_area` (openjpeg/src/lib/openjp2/jp2.c:3117).
pub unsafe fn opj_jp2_set_decode_area(
    p_jp2: &mut opj_jp2,
    p_image: &mut openjpeg::opj_image,
    p_start_x: i32,
    p_start_y: i32,
    p_end_x: i32,
    p_end_y: i32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        j2k::opj_j2k_set_decode_area(
            j2k, p_image, p_start_x, p_start_y, p_end_x, p_end_y, p_manager,
        )
    }
}

/// Original C function: `opj_jp2_get_tile` (openjpeg/src/lib/openjp2/jp2.c:3128).
pub unsafe fn opj_jp2_get_tile(
    p_jp2: &mut opj_jp2,
    p_stream: &mut dyn cio::CodecStream,
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
    tile_index: u32,
) -> bool {
    unsafe {
        p_manager.emit(
            event::EventKind::Warning,
            c"JP2 boxes after the codestream will not be read by this function.\n",
        );
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        if !j2k::opj_j2k_get_tile(j2k, p_stream, p_image, p_manager, tile_index) {
            p_manager.emit(
                event::EventKind::Error,
                c"Failed to decode the codestream in the JP2 file\n",
            );
            return false;
        }
        opj_jp2_apply_color_postprocessing(p_jp2, p_image, p_manager)
    }
}

/// Original C function: `opj_jp2_create` (openjpeg/src/lib/openjp2/jp2.c:3155).
pub unsafe fn opj_jp2_create(p_is_decoder: bool) -> Option<Box<opj_jp2>> {
    unsafe {
        let mut jp2 = Box::new(opj_jp2::default());

        jp2.j2k = if p_is_decoder {
            j2k::opj_j2k_create_decompress()
        } else {
            Some(j2k::opj_j2k_create_compress())
        };

        if jp2.j2k.is_none() {
            return None;
        }

        jp2.color.icc_profile_buf = ptr::null_mut();
        jp2.color.icc_profile_len = 0;
        jp2.color.jp2_has_colr = 0;

        jp2.m_validation_list = Some(function_list::ProcedureList::default());
        jp2.m_procedure_list = Some(function_list::ProcedureList::default());

        Some(jp2)
    }
}

/// Original C function: `jp2_dump` (openjpeg/src/lib/openjp2/jp2.c:3197).
pub unsafe fn jp2_dump(p_jp2: &mut opj_jp2, flag: i32, out_stream: &mut dyn Write) {
    unsafe { j2k::j2k_dump(p_jp2.j2k.as_mut().unwrap().as_mut(), flag, out_stream) }
}

/// Original C function: `jp2_get_cstr_index` (openjpeg/src/lib/openjp2/jp2.c:3207).
pub unsafe fn jp2_get_cstr_index(p_jp2: &mut opj_jp2) -> Box<openjpeg::opj_codestream_index> {
    unsafe { j2k::j2k_get_cstr_index(p_jp2.j2k.as_mut().unwrap().as_mut()) }
}

/// Original C function: `jp2_get_cstr_info` (openjpeg/src/lib/openjp2/jp2.c:3212).
pub unsafe fn jp2_get_cstr_info(p_jp2: &mut opj_jp2) -> Box<openjpeg::opj_codestream_info_v2> {
    unsafe { j2k::j2k_get_cstr_info(p_jp2.j2k.as_mut().unwrap().as_mut()) }
}

/// Original C function: `opj_jp2_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/jp2.c:3217).
pub unsafe fn opj_jp2_set_decoded_resolution_factor(
    p_jp2: &mut opj_jp2,
    res_factor: u32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        j2k::opj_j2k_set_decoded_resolution_factor(
            p_jp2.j2k.as_mut().unwrap().as_mut(),
            res_factor,
            p_manager,
        )
    }
}

/// Original C function: `opj_jp2_encoder_set_extra_options` (openjpeg/src/lib/openjp2/jp2.c:3226).
pub unsafe fn opj_jp2_encoder_set_extra_options(
    p_jp2: &mut opj_jp2,
    p_options: &[&CStr],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        j2k::opj_j2k_encoder_set_extra_options(j2k, p_options, p_manager)
    }
}

/// Original C function: `opj_jpip_write_iptr` (openjpeg/src/lib/openjp2/jp2.c:3239).
pub unsafe fn opj_jpip_write_iptr(
    jp2: *mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let mut l_data_header = [0u8; 24];
        let j2k_codestream_exit = cio.tell();
        cio::opj_write_bytes_be_buf(&mut l_data_header[..], 24, 4);
        cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JPIP_IPTR, 4);
        cio::opj_write_double_be(&mut l_data_header[8..16], 0.0);
        cio::opj_write_double_be(&mut l_data_header[16..24], 0.0);

        if cio.seek((*jp2).jpip_iptr_offset, p_manager).is_err() {
            p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
            return false;
        }
        if cio.write(&l_data_header[..24], p_manager) != Ok(24) {
            p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
            return false;
        }
        if cio.seek(j2k_codestream_exit, p_manager).is_err() {
            p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
            return false;
        }
        true
    }
}

/// Original C function: `opj_jpip_write_fidx` (openjpeg/src/lib/openjp2/jp2.c:3282).
pub unsafe fn opj_jpip_write_fidx(
    jp2: *mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let _ = jp2;
    let mut l_data_header = [0u8; 24];
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 24, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JPIP_FIDX, 4);
    cio::opj_write_double_be(&mut l_data_header[8..16], 0.0);
    cio::opj_write_double_be(&mut l_data_header[16..24], 0.0);

    if cio.write(&l_data_header[..24], p_manager) != Ok(24) {
        p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
        return false;
    }
    let j2k_codestream_exit = cio.tell();
    if cio.seek(j2k_codestream_exit, p_manager).is_err() {
        p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
        return false;
    }
    true
}

/// Original C function: `opj_jpip_write_cidx` (openjpeg/src/lib/openjp2/jp2.c:3317).
pub unsafe fn opj_jpip_write_cidx(
    jp2: *mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let _ = jp2;
    let mut l_data_header = [0u8; 24];
    let j2k_codestream_exit = cio.tell();
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 24, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JPIP_CIDX, 4);
    cio::opj_write_double_be(&mut l_data_header[8..16], 0.0);
    cio::opj_write_double_be(&mut l_data_header[16..24], 0.0);

    if cio.seek(j2k_codestream_exit, p_manager).is_err() {
        p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
        return false;
    }
    if cio.write(&l_data_header[..24], p_manager) != Ok(24) {
        p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
        return false;
    }
    let j2k_codestream_exit = cio.tell();
    if cio.seek(j2k_codestream_exit, p_manager).is_err() {
        p_manager.emit(event::EventKind::Error, c"Failed to seek in the stream.\n");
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
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) {
    let mut l_data_header = [0u8; 8];
    let lenp = cio.tell();
    let _ = cio.skip(4, p_manager);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 0x7072_7879, 4);
    let _ = cio.write(&l_data_header[..4], p_manager);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], offset_jp2c as u32, 4);
    let _ = cio.write(&l_data_header[..4], p_manager);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], length_jp2c as u32, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JP2_JP2C, 4);
    let _ = cio.write(&l_data_header[..8], p_manager);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 1, 1);
    let _ = cio.write(&l_data_header[..1], p_manager);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], offset_idx as u32, 4);
    let _ = cio.write(&l_data_header[..4], p_manager);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], length_idx as u32, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JPIP_CIDX, 4);
    let _ = cio.write(&l_data_header[..8], p_manager);
    let len = cio.tell() - lenp;
    let _ = cio.seek(lenp, p_manager);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], len as u32, 4);
    let _ = cio.write(&l_data_header[..4], p_manager);
    let _ = cio.seek(lenp + len, p_manager);
}

/// Original C function: `write_fidx` (openjpeg/src/lib/openjp2/jp2.c:3401).
pub unsafe fn write_fidx(
    offset_jp2c: i32,
    length_jp2c: i32,
    offset_idx: i32,
    length_idx: i32,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let mut l_data_header = [0u8; 4];
        let lenp = cio.tell();
        let _ = cio.skip(4, p_manager);
        cio::opj_write_bytes_be_buf(&mut l_data_header[..], JPIP_FIDX, 4);
        let _ = cio.write(&l_data_header[..4], p_manager);
        write_prxy(
            offset_jp2c,
            length_jp2c,
            offset_idx,
            length_idx,
            cio,
            p_manager,
        );
        let len = cio.tell() - lenp;
        let _ = cio.seek(lenp, p_manager);
        cio::opj_write_bytes_be_buf(&mut l_data_header[..], len as u32, 4);
        let _ = cio.write(&l_data_header[..4], p_manager);
        let _ = cio.seek(lenp + len, p_manager);
        len as i32
    }
}
