//! JP2 file-format container (boxes) wrapping a J2K codestream.
//!
//! Translated from the OpenJPEG core module `jp2`.

use super::{cio, event, function_list, j2k, openjpeg};
use core::ptr;
use std::io::{Read, Seek, SeekFrom, Write};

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
    pub cn: u16,
    pub typ: u16,
    pub asoc: u16,
}

#[derive(Clone, Debug, Default)]
/// JP2 channel-definition box payload.
pub struct opj_jp2_cdef {
    /// Channel-definition entries, owned directly (the C `info` raw pointer
    /// aliased this Vec, so it was removed).
    pub info_storage: Vec<opj_jp2_cdef_info>,
    pub n: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
/// One JP2 component-mapping entry from a CMAP box.
pub struct opj_jp2_cmap_comp {
    pub cmp: u16,
    pub mtyp: u8,
    pub pcol: u8,
}

#[derive(Clone, Debug, Default)]
/// JP2 palette box state including palette entries and component mappings.
pub struct opj_jp2_pclr {
    /// Palette entries, owned directly (aliasing raw pointer removed).
    pub entries_storage: Vec<u32>,
    /// Per-channel sign flags, owned directly (aliasing raw pointer removed).
    pub channel_sign_storage: Vec<u8>,
    /// Per-channel bit depths, owned directly (aliasing raw pointer removed).
    pub channel_size_storage: Vec<u8>,
    /// Component mappings, owned directly (aliasing raw pointer removed).
    /// Empty until a CMAP box has been read.
    pub cmap_storage: Vec<opj_jp2_cmap_comp>,
    pub nr_entries: u16,
    pub nr_channels: u8,
}

#[derive(Clone, Debug, Default)]
/// JP2 color metadata collected from COLR, CDEF, PCLR, and CMAP boxes.
pub struct opj_jp2_color {
    /// ICC profile bytes, owned directly. Non-empty exactly when a COLR box
    /// with a profile has been read (the C `icc_profile_buf` raw pointer that
    /// aliased this Vec was removed).
    pub icc_profile_storage: Vec<u8>,
    pub icc_profile_len: u32,
    /// Optional JP2 channel-definition box owned by the color metadata.
    pub jp2_cdef: Option<Box<opj_jp2_cdef>>,
    /// Optional JP2 palette box owned by the color metadata.
    pub jp2_pclr: Option<Box<opj_jp2_pclr>>,
    pub jp2_has_colr: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
/// JP2 component bit-depth and sign metadata.
pub struct opj_jp2_comps {
    pub depth: u32,
    pub sgnd: u32,
    pub bpcc: u32,
}

#[derive(Default)]
/// JP2 container codec state wrapping the owned J2K codestream codec.
pub struct opj_jp2 {
    /// Embedded codestream codec owned by this JP2 wrapper.
    pub j2k: Option<Box<j2k::opj_j2k>>,
    pub m_validation_list: Option<function_list::ProcedureList<opj_jp2>>,
    pub m_procedure_list: Option<function_list::ProcedureList<opj_jp2>>,
    pub w: u32,
    pub h: u32,
    pub numcomps: u32,
    pub bpc: u32,
    pub c: u32,
    pub unk_c: u32,
    pub ipr: u32,
    pub meth: u32,
    pub approx: u32,
    pub enumcs: u32,
    pub precedence: u32,
    pub brand: u32,
    pub minversion: u32,
    pub numcl: u32,
    /// Compatibility list, owned directly (aliasing raw pointer removed).
    pub cl_storage: Vec<u32>,
    /// Per-component metadata, owned directly (aliasing raw pointer removed).
    /// Empty until the IHDR box has been read.
    pub comps_storage: Vec<opj_jp2_comps>,
    pub j2k_codestream_offset: i64,
    pub jpip_iptr_offset: i64,
    pub jpip_on: bool,
    pub jp2_state: u32,
    pub jp2_img_state: u32,
    pub color: opj_jp2_color,
    pub ignore_pclr_cmap_cdef: bool,
    pub has_jp2h: u8,
    pub has_ihdr: u8,
}

macro_rules! jp2_procedure {
    ($procedure:ident, method $method:ident) => {
        /// Zero-sized JP2 procedure command used in the container procedure pipeline.
        struct $procedure;

        impl function_list::Procedure<opj_jp2> for $procedure {
            fn run(
                &mut self,
                codec: &mut opj_jp2,
                stream: &mut dyn cio::CodecStream,
                events: &mut dyn event::EventReporter,
            ) -> Result<(), function_list::ProcedureError> {
                // Some wrapped procedures are safe fns, others still `unsafe fn`;
                // the block covers both, so unused_unsafe is expected for the safe ones.
                #[allow(unused_unsafe)]
                let ok = unsafe { codec.$method(stream, events) };
                if ok {
                    Ok(())
                } else {
                    Err(function_list::ProcedureError)
                }
            }
        }
    };
    ($procedure:ident, fn $function:ident) => {
        /// Zero-sized JP2 procedure command used in the container procedure pipeline.
        struct $procedure;

        impl function_list::Procedure<opj_jp2> for $procedure {
            fn run(
                &mut self,
                codec: &mut opj_jp2,
                stream: &mut dyn cio::CodecStream,
                events: &mut dyn event::EventReporter,
            ) -> Result<(), function_list::ProcedureError> {
                // Some wrapped procedures are safe fns, others still `unsafe fn`;
                // the block covers both, so unused_unsafe is expected for the safe ones.
                #[allow(unused_unsafe)]
                let ok = unsafe { $function(codec, stream, events) };
                if ok {
                    Ok(())
                } else {
                    Err(function_list::ProcedureError)
                }
            }
        }
    };
}

jp2_procedure!(Jp2WriteJp2c, method write_jp2c);
jp2_procedure!(Jp2ReadHeaderProcedure, method read_header_procedure);
jp2_procedure!(Jp2DefaultValidation, method default_validation);
jp2_procedure!(Jp2WriteJp, method write_jp);
jp2_procedure!(Jp2WriteFtyp, method write_ftyp);
jp2_procedure!(Jp2WriteJp2h, method write_jp2h);
jp2_procedure!(JpipSkipIptr, fn opj_jpip_skip_iptr);
jp2_procedure!(Jp2SkipJp2c, method skip_jp2c);

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
/// Generic JP2 box header with length, type, and stream position.
pub struct opj_jp2_box {
    pub length: u32,
    pub type_: u32,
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
    pub id: u32,
    pub handler: fn(&mut opj_jp2, &mut [u8], &mut dyn event::EventReporter) -> bool,
}

#[derive(Clone, Debug, Default)]
/// Writer entry for serializing one JP2 image-header child box.
pub struct opj_jp2_img_header_writer_handler {
    pub handler: Option<fn(&opj_jp2) -> Vec<u8>>,
    pub m_data: Vec<u8>,
    pub m_size: u32,
}

/// Original C function: `opj_jp2_read_boxhdr` (openjpeg/src/lib/openjp2/jp2.c:473).
pub fn opj_jp2_read_boxhdr(
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Option<BoxHeaderRead> {
    let mut l_data_header = [0u8; 8];

    if cio.read_exact(&mut l_data_header[..8]).is_err() {
        return None;
    }
    let mut bytes_read = 8u32;

    let mut box_ = opj_jp2_box {
        length: cio::opj_read_bytes_be_buf(&l_data_header[..], 4),
        type_: cio::opj_read_bytes_be_buf(&l_data_header[4..], 4),
        init_pos: 0,
    };

    if box_.length == 0 {
        let bleft = cio.remaining().unwrap_or(0) as i64;
        if bleft > (0xffff_ffffu32 - 8) as i64 {
            p_manager.emit(
                event::EventKind::Error,
                "Cannot handle box sizes higher than 2^32",
            );
            return None;
        }
        box_.length = bleft as u32 + 8;
        return Some(BoxHeaderRead { box_, bytes_read });
    }

    if box_.length == 1 {
        if cio.read_exact(&mut l_data_header[..8]).is_err() {
            return None;
        }

        bytes_read = 16;
        let l_xl_part_size = cio::opj_read_bytes_be_buf(&l_data_header[..], 4);
        if l_xl_part_size != 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Cannot handle box sizes higher than 2^32",
            );
            return None;
        }
        box_.length = cio::opj_read_bytes_be_buf(&l_data_header[4..], 4);
    }
    Some(BoxHeaderRead { box_, bytes_read })
}

/// Original C function: `opj_jp2_read_ihdr` (openjpeg/src/lib/openjp2/jp2.c:561).
pub fn opj_jp2_read_ihdr(
    jp2: &mut opj_jp2,
    p_image_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_image_header_size = p_image_header_data.len() as u32;

    if !jp2.comps_storage.is_empty() {
        p_manager.emit(
            event::EventKind::Warning,
            "Ignoring ihdr box. First ihdr box already read",
        );
        return true;
    }

    if p_image_header_size != 14 {
        p_manager.emit(event::EventKind::Error, "Bad image header box (bad size)");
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
            "Wrong values for w, h or numcomps (ihdr)",
        );
        return false;
    }
    if (jp2.numcomps - 1) >= 16384 {
        p_manager.emit(
            event::EventKind::Error,
            "Invalid number of components (ihdr)",
        );
        return false;
    }

    jp2.comps_storage
        .resize(jp2.numcomps as usize, opj_jp2_comps::default());

    jp2.bpc = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 1);
    offset += 1;
    jp2.c = cio::opj_read_bytes_be_buf(&p_image_header_data[offset..], 1);
    offset += 1;

    if jp2.c != 7 {
        p_manager.emit(
            event::EventKind::Info,
            "JP2 IHDR box: compression type indicates non-conforming JP2 file",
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
pub fn opj_jp2_read_bpcc(
    jp2: &mut opj_jp2,
    p_bpc_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_bpc_header_size = p_bpc_header_data.len() as u32;

    if jp2.bpc != 255 {
        p_manager.emit(
            event::EventKind::Warning,
            "A BPCC header box is available although IHDR indicates constant bit depth",
        );
    }

    if p_bpc_header_size != jp2.numcomps {
        p_manager.emit(event::EventKind::Error, "Bad BPCC header box (bad size)");
        return false;
    }

    for i in 0..jp2.numcomps as usize {
        jp2.comps_storage[i].bpcc = cio::opj_read_bytes_be_buf(&p_bpc_header_data[i..], 1);
    }

    true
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
pub fn opj_jp2_check_color(
    image: &mut openjpeg::opj_image,
    color: &mut opj_jp2_color,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    if let Some(cdef) = color.jp2_cdef.as_ref() {
        let n = cdef.n;
        let mut nr_channels = image.numcomps;

        if let Some(pclr) = color.jp2_pclr.as_ref() {
            if !pclr.cmap_storage.is_empty() {
                nr_channels = pclr.nr_channels as u32;
            }
        }

        for i in 0..n as usize {
            if cdef.info_storage[i].cn as u32 >= nr_channels {
                p_manager.emit(event::EventKind::Error, "Invalid component index.");
                return false;
            }
            if cdef.info_storage[i].asoc != 65535
                && cdef.info_storage[i].asoc > 0
                && (cdef.info_storage[i].asoc - 1) as u32 >= nr_channels
            {
                p_manager.emit(event::EventKind::Error, "Invalid component index.");
                return false;
            }
        }

        while nr_channels > 0 {
            let found = (0..n as usize).any(|i| cdef.info_storage[i].cn as u32 == nr_channels - 1);
            if !found {
                p_manager.emit(event::EventKind::Error, "Incomplete channel definitions.");
                return false;
            }
            nr_channels -= 1;
        }
    }

    if let Some(pclr) = color.jp2_pclr.as_mut() {
        if pclr.cmap_storage.is_empty() {
            return true;
        }
        let nr_channels = pclr.nr_channels as usize;
        let mut is_sane = true;

        for i in 0..nr_channels {
            if pclr.cmap_storage[i].cmp as u32 >= image.numcomps {
                p_manager.emit(event::EventKind::Error, "Invalid component index.");
                is_sane = false;
            }
        }

        let mut pcol_usage = vec![false; nr_channels];

        for i in 0..nr_channels {
            let mtyp = pclr.cmap_storage[i].mtyp;
            let pcol = pclr.cmap_storage[i].pcol;
            if mtyp != 0 && mtyp != 1 {
                p_manager.emit(event::EventKind::Error, "Invalid cmap mtyp.");
                is_sane = false;
            } else if pcol as usize >= nr_channels {
                p_manager.emit(
                    event::EventKind::Error,
                    "Invalid component/palette index for direct mapping.",
                );
                is_sane = false;
            } else if pcol_usage[pcol as usize] && mtyp == 1 {
                p_manager.emit(event::EventKind::Error, "Component is mapped twice.");
                is_sane = false;
            } else if mtyp == 0 && pcol != 0 {
                p_manager.emit(event::EventKind::Error, "Direct use has non-zero pcol.");
                is_sane = false;
            } else if mtyp == 1 && pcol as usize != i {
                p_manager.emit(
                    event::EventKind::Error,
                    "Implementation limitation: palette pcol should equal channel index.",
                );
                is_sane = false;
            } else {
                pcol_usage[pcol as usize] = true;
            }
        }

        for i in 0..nr_channels {
            if !pcol_usage[i] && pclr.cmap_storage[i].mtyp != 0 {
                p_manager.emit(event::EventKind::Error, "Component doesn't have a mapping.");
                is_sane = false;
            }
        }

        if is_sane && image.numcomps == 1 {
            let all_used = pcol_usage.iter().all(|&used| used);
            if !all_used {
                p_manager.emit(
                    event::EventKind::Warning,
                    "Component mapping seems wrong. Trying to correct.",
                );
                for i in 0..nr_channels {
                    pclr.cmap_storage[i].mtyp = 1;
                    pclr.cmap_storage[i].pcol = i as u8;
                }
            }
        }

        if !is_sane {
            return false;
        }
    }

    true
}

/// Original C function: `opj_jp2_apply_pclr` (openjpeg/src/lib/openjp2/jp2.c:1036).
pub fn opj_jp2_apply_pclr(
    image: &mut openjpeg::opj_image,
    color: &mut opj_jp2_color,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let image = image as *mut openjpeg::opj_image;
        let pclr = color.jp2_pclr.as_ref().unwrap();
        let channel_size = &pclr.channel_size_storage;
        let channel_sign = &pclr.channel_sign_storage;
        let entries = &pclr.entries_storage;
        let cmap = &pclr.cmap_storage;
        let nr_channels = pclr.nr_channels as u16;

        let mut i = 0u16;
        while i < nr_channels {
            let cmp = cmap[i as usize].cmp;
            if (&(*image).comps_storage)[cmp as usize]
                .data_storage
                .is_empty()
            {
                p_manager.emit(
                    event::EventKind::Error,
                    "image component data is NULL in opj_jp2_apply_pclr().",
                );
                return false;
            }
            i += 1;
        }

        let old_components = (&(*image).comps_storage)[..(*image).numcomps as usize].to_vec();
        let mut new_components = vec![openjpeg::opj_image_comp::default(); nr_channels as usize];

        i = 0;
        while i < nr_channels {
            let pcol = cmap[i as usize].pcol as u16;
            let cmp = cmap[i as usize].cmp;
            let dst_index = if cmap[i as usize].mtyp == 0 { i } else { pcol };
            if cmap[i as usize].mtyp == 0 {
                new_components[i as usize] = old_components[cmp as usize].clone();
            } else {
                new_components[dst_index as usize] = old_components[cmp as usize].clone();
            }

            let comp = &mut new_components[dst_index as usize];
            let samples = old_components[cmp as usize]
                .w
                .checked_mul(old_components[cmp as usize].h)
                .map(|value| value as usize);
            let Some(samples) = samples else {
                p_manager.emit(
                    event::EventKind::Error,
                    "Memory allocation failure in opj_jp2_apply_pclr().",
                );
                return false;
            };
            comp.data_storage = vec![0; samples];
            comp.prec = channel_size[i as usize] as u32;
            comp.sgnd = channel_sign[i as usize] as u32;
            i += 1;
        }

        let top_k = pclr.nr_entries as i32 - 1;
        i = 0;
        while i < nr_channels {
            let cmp = cmap[i as usize].cmp;
            let pcol = cmap[i as usize].pcol as u16;
            let max = new_components[i as usize].w * new_components[i as usize].h;

            // The source palette-index component always has allocated data here
            // (verified non-empty by the NULL check above), so read it directly
            // from its owned buffer.
            if cmap[i as usize].mtyp == 0 {
                let mut j = 0u32;
                while j < max {
                    let value = old_components[cmp as usize].data_storage[j as usize];
                    new_components[i as usize].data_storage[j as usize] = value;
                    j += 1;
                }
            } else {
                let mut j = 0u32;
                while j < max {
                    let mut k = old_components[cmp as usize].data_storage[j as usize];
                    if k < 0 {
                        k = 0;
                    } else if k > top_k {
                        k = top_k;
                    }
                    new_components[pcol as usize].data_storage[j as usize] =
                        entries[k as usize * nr_channels as usize + pcol as usize] as i32;
                    j += 1;
                }
            }
            i += 1;
        }

        (*image).comps_storage = new_components;
        (*image).numcomps = nr_channels as u32;

        true
    }
}

/// Original C function: `opj_jp2_read_pclr` (openjpeg/src/lib/openjp2/jp2.c:1152).
pub fn opj_jp2_read_pclr(
    jp2: &mut opj_jp2,
    p_pclr_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_pclr_header_size = p_pclr_header_data.len() as u32;

    if jp2.color.jp2_pclr.is_some() || p_pclr_header_size < 3 {
        return false;
    }

    let mut offset = 0usize;

    let l_value = cio::opj_read_bytes_be_buf(&p_pclr_header_data[offset..], 2);
    offset += 2;
    let nr_entries = l_value as u16;
    if nr_entries == 0 || nr_entries > 1024 {
        p_manager.emit(event::EventKind::Error, "Invalid PCLR box entries");
        return false;
    }

    let l_value = cio::opj_read_bytes_be_buf(&p_pclr_header_data[offset..], 1);
    offset += 1;
    let nr_channels = l_value as u16;
    if nr_channels == 0 {
        p_manager.emit(
            event::EventKind::Error,
            "Invalid PCLR box. Reports 0 palette columns",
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
    jp2_pclr.nr_entries = nr_entries;
    jp2_pclr.nr_channels = nr_channels as u8;

    for i in 0..nr_channels as usize {
        let l_value = cio::opj_read_bytes_be_buf(&p_pclr_header_data[offset..], 1);
        offset += 1;
        jp2_pclr.channel_size_storage[i] = ((l_value & 0x7f) + 1) as u8;
        jp2_pclr.channel_sign_storage[i] = if (l_value & 0x80) != 0 { 1 } else { 0 };
    }

    let mut idx = 0usize;
    for _ in 0..nr_entries {
        for i in 0..nr_channels as usize {
            let bytes_to_read = ((jp2_pclr.channel_size_storage[i] as u32 + 7) >> 3).min(4);
            if offset as u32 + bytes_to_read > p_pclr_header_size {
                return false;
            }
            let l_value = cio::opj_read_bytes_be_buf(&p_pclr_header_data[offset..], bytes_to_read);
            offset += bytes_to_read as usize;
            jp2_pclr.entries_storage[idx] = l_value;
            idx += 1;
        }
    }

    jp2.color.jp2_pclr = Some(jp2_pclr);
    true
}

/// Original C function: `opj_jp2_read_cmap` (openjpeg/src/lib/openjp2/jp2.c:1266).
pub fn opj_jp2_read_cmap(
    jp2: &mut opj_jp2,
    p_cmap_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_cmap_header_size = p_cmap_header_data.len() as u32;

    let Some(pclr) = jp2.color.jp2_pclr.as_mut() else {
        p_manager.emit(
            event::EventKind::Error,
            "Need to read a PCLR box before the CMAP box.",
        );
        return false;
    };

    if !pclr.cmap_storage.is_empty() {
        p_manager.emit(event::EventKind::Error, "Only one CMAP box is allowed.");
        return false;
    }

    let nr_channels = pclr.nr_channels;
    if p_cmap_header_size < nr_channels as u32 * 4 {
        p_manager.emit(event::EventKind::Error, "Insufficient data for CMAP box.");
        return false;
    }

    pclr.cmap_storage
        .resize(nr_channels as usize, opj_jp2_cmap_comp::default());

    let mut offset = 0usize;
    for i in 0..nr_channels as usize {
        pclr.cmap_storage[i].cmp =
            cio::opj_read_bytes_be_buf(&p_cmap_header_data[offset..], 2) as u16;
        offset += 2;
        pclr.cmap_storage[i].mtyp =
            cio::opj_read_bytes_be_buf(&p_cmap_header_data[offset..], 1) as u8;
        offset += 1;
        pclr.cmap_storage[i].pcol =
            cio::opj_read_bytes_be_buf(&p_cmap_header_data[offset..], 1) as u8;
        offset += 1;
    }

    true
}

/// Original C function: `opj_jp2_apply_cdef` (openjpeg/src/lib/openjp2/jp2.c:1329).
pub fn opj_jp2_apply_cdef(
    image: &mut openjpeg::opj_image,
    color: &mut opj_jp2_color,
    manager: &mut dyn event::EventReporter,
) {
    let cdef = color.jp2_cdef.as_mut().unwrap();
    let n = cdef.n;

    for i in 0..n as usize {
        let asoc = cdef.info_storage[i].asoc;
        let cn = cdef.info_storage[i].cn;

        if cn as u32 >= image.numcomps {
            manager.emit(
                event::EventKind::Warning,
                "opj_jp2_apply_cdef: cn >= numcomps",
            );
            continue;
        }
        if asoc == 0 || asoc == 65535 {
            image.comps_storage[cn as usize].alpha = cdef.info_storage[i].typ;
            continue;
        }

        let acn = asoc - 1;
        if acn as u32 >= image.numcomps {
            manager.emit(
                event::EventKind::Warning,
                "opj_jp2_apply_cdef: acn >= numcomps",
            );
            continue;
        }

        if cn != acn && cdef.info_storage[i].typ == 0 {
            image.comps_storage.swap(cn as usize, acn as usize);

            for j in (i + 1)..n as usize {
                if cdef.info_storage[j].cn == cn {
                    cdef.info_storage[j].cn = acn;
                } else if cdef.info_storage[j].cn == acn {
                    cdef.info_storage[j].cn = cn;
                }
            }
        }

        image.comps_storage[cn as usize].alpha = cdef.info_storage[i].typ;
    }

    color.jp2_cdef.take();
}

/// Original C function: `opj_jp2_read_cdef` (openjpeg/src/lib/openjp2/jp2.c:1392).
pub fn opj_jp2_read_cdef(
    jp2: &mut opj_jp2,
    p_cdef_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_cdef_header_size = p_cdef_header_data.len() as u32;

    if jp2.color.jp2_cdef.is_some() {
        return false;
    }

    if p_cdef_header_size < 2 {
        p_manager.emit(event::EventKind::Error, "Insufficient data for CDEF box.");
        return false;
    }

    let mut offset = 0usize;

    let l_value = cio::opj_read_bytes_be_buf(&p_cdef_header_data[offset..], 2);
    offset += 2;

    if l_value as u16 == 0 {
        p_manager.emit(
            event::EventKind::Error,
            "Number of channel description is equal to zero in CDEF box.",
        );
        return false;
    }

    if p_cdef_header_size < 2 + (l_value as u16 as u32) * 6 {
        p_manager.emit(event::EventKind::Error, "Insufficient data for CDEF box.");
        return false;
    }

    let mut cdef = Box::new(opj_jp2_cdef::default());
    cdef.info_storage
        .resize(l_value as usize, opj_jp2_cdef_info::default());
    cdef.n = l_value as u16;

    for i in 0..cdef.n as usize {
        let cn = cio::opj_read_bytes_be_buf(&p_cdef_header_data[offset..], 2) as u16;
        offset += 2;
        let typ = cio::opj_read_bytes_be_buf(&p_cdef_header_data[offset..], 2) as u16;
        offset += 2;
        let asoc = cio::opj_read_bytes_be_buf(&p_cdef_header_data[offset..], 2) as u16;
        offset += 2;
        cdef.info_storage[i].cn = cn;
        cdef.info_storage[i].typ = typ;
        cdef.info_storage[i].asoc = asoc;
    }

    jp2.color.jp2_cdef = Some(cdef);
    true
}

/// Original C function: `opj_jp2_read_colr` (openjpeg/src/lib/openjp2/jp2.c:1464).
pub fn opj_jp2_read_colr(
    jp2: &mut opj_jp2,
    p_colr_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_colr_header_size = p_colr_header_data.len() as u32;

    if p_colr_header_size < 3 {
        p_manager.emit(event::EventKind::Error, "Bad COLR header box (bad size)");
        return false;
    }

    if jp2.color.jp2_has_colr != 0 {
        p_manager.emit(
            event::EventKind::Info,
            "Ignoring Colour Specification boxes after the first.",
        );
        return true;
    }

    let mut offset = 0usize;

    jp2.meth = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 1);
    offset += 1;
    jp2.precedence = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 1);
    offset += 1;
    jp2.approx = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 1);
    offset += 1;

    if jp2.meth == 1 {
        if p_colr_header_size < 7 {
            p_manager.emit(event::EventKind::Error, "Bad COLR header box (bad size)");
            return false;
        }
        jp2.enumcs = cio::opj_read_bytes_be_buf(&p_colr_header_data[offset..], 4);
        offset += 4;
        if p_colr_header_size > 7 && jp2.enumcs != 14 {
            p_manager.emit(event::EventKind::Warning, "Bad COLR header box (bad size)");
        }

        if jp2.enumcs == 14 {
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
                    "Bad COLR header box (CIELab, bad size)",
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
            jp2.color.icc_profile_storage = icc_profile_storage;
            jp2.color.icc_profile_len = 0;
        }
        jp2.color.jp2_has_colr = 1;
    } else if jp2.meth == 2 {
        let icc_len = p_colr_header_size - 3;
        jp2.color.icc_profile_len = icc_len;
        jp2.color.icc_profile_storage =
            p_colr_header_data[offset..offset + icc_len as usize].to_vec();
        jp2.color.jp2_has_colr = 1;
    } else if jp2.meth > 2 {
        p_manager.emit(
            event::EventKind::Info,
            "COLR BOX meth value is not regular; ignoring Colour Specification box.",
        );
    }

    true
}

impl opj_jp2 {
    /// Original C function: `opj_jp2_apply_color_postprocessing` (openjpeg/src/lib/openjp2/jp2.c:1597).
    pub fn apply_color_postprocessing(
        &mut self,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        if !jp2.ignore_pclr_cmap_cdef {
            if !opj_jp2_check_color(p_image, &mut jp2.color, p_manager) {
                return false;
            }

            if jp2.color.jp2_pclr.is_some() {
                if jp2.color.jp2_pclr.as_ref().unwrap().cmap_storage.is_empty() {
                    jp2.color.jp2_pclr.take();
                } else {
                    // Safety: opj_jp2_apply_pclr is still an unsafe function.
                    let ok = { opj_jp2_apply_pclr(p_image, &mut jp2.color, p_manager) };
                    if !ok {
                        return false;
                    }
                }
            }

            if jp2.color.jp2_cdef.is_some() {
                opj_jp2_apply_cdef(p_image, &mut jp2.color, p_manager);
            }
        }

        true
    }

    /// Original C function: `opj_jp2_decode` (openjpeg/src/lib/openjp2/jp2.c:1631).
    pub fn decode(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        let j2k = jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_decode is still an unsafe function.
        let ok = { j2k.decode(p_stream, p_image, p_manager) };
        if !ok {
            p_manager.emit(
                event::EventKind::Error,
                "Failed to decode the codestream in the JP2 file",
            );
            return false;
        }
        jp2.apply_color_postprocessing(p_image, p_manager)
    }

    /// Original C function: `opj_jp2_write_jp2h` (openjpeg/src/lib/openjp2/jp2.c:1650).
    pub fn write_jp2h(
        &mut self,
        stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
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
                    "Not enough memory to hold JP2 Header data",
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
        if stream.write_all(&l_jp2h_data[..8]).is_err() {
            p_manager.emit(
                event::EventKind::Error,
                "Stream error while writing JP2 Header box",
            );
            l_result = false;
        }

        if l_result {
            i = 0;
            while i < l_nb_pass {
                if stream
                    .write_all(
                        &l_writers[i as usize].m_data[..l_writers[i as usize].m_size as usize],
                    )
                    .is_err()
                {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Stream error while writing JP2 Header box",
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
    pub fn write_ftyp(
        &mut self,
        cio: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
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

        for i in 0..jp2.numcl as usize {
            cio::opj_write_bytes_be_buf(&mut l_ftyp_data[offset..], jp2.cl_storage[i], 4);
            offset += 4;
        }

        let l_result = cio.write_all(&l_ftyp_data[..l_ftyp_size as usize]).is_ok();
        if !l_result {
            p_manager.emit(
                event::EventKind::Error,
                "Error while writing ftyp data to stream",
            );
        }

        l_result
    }

    /// Original C function: `opj_jp2_write_jp2c` (openjpeg/src/lib/openjp2/jp2.c:1809).
    pub fn write_jp2c(
        &mut self,
        cio: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        let mut l_data_header = [0u8; 8];

        let j2k_codestream_exit = cio.stream_position().unwrap_or(0) as i64;
        cio::opj_write_bytes_be_buf(
            &mut l_data_header[..],
            (j2k_codestream_exit - jp2.j2k_codestream_offset) as u32,
            4,
        );
        cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JP2_JP2C, 4);

        if cio
            .seek(SeekFrom::Start(jp2.j2k_codestream_offset as u64))
            .is_err()
        {
            p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
            return false;
        }
        if cio.write_all(&l_data_header[..8]).is_err() {
            p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
            return false;
        }
        if cio
            .seek(SeekFrom::Start(j2k_codestream_exit as u64))
            .is_err()
        {
            p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
            return false;
        }
        true
    }

    /// Original C function: `opj_jp2_write_jp` (openjpeg/src/lib/openjp2/jp2.c:1847).
    pub fn write_jp(
        &mut self,
        cio: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        let mut l_signature_data = [0u8; 12];
        let _ = jp2;

        cio::opj_write_bytes_be_buf(&mut l_signature_data[..], 12, 4);
        cio::opj_write_bytes_be_buf(&mut l_signature_data[4..], JP2_JP, 4);
        cio::opj_write_bytes_be_buf(&mut l_signature_data[8..], 0x0d0a_870a, 4);

        cio.write_all(&l_signature_data[..12]).is_ok()
    }

    /// Original C function: `opj_jp2_setup_decoder` (openjpeg/src/lib/openjp2/jp2.c:1879).
    pub fn setup_decoder(&mut self, parameters: &openjpeg::opj_dparameters) {
        let jp2 = self;
        jp2.j2k.as_mut().unwrap().as_mut().setup_decoder(parameters);
        jp2.color.jp2_has_colr = 0;
        jp2.ignore_pclr_cmap_cdef =
            (parameters.flags & OPJ_DPARAMETERS_IGNORE_PCLR_CMAP_CDEF_FLAG) != 0;
    }

    /// Original C function: `opj_jp2_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/jp2.c:1890).
    pub fn decoder_set_strict_mode(&mut self, strict: bool) {
        let jp2 = self;
        jp2.j2k
            .as_mut()
            .unwrap()
            .as_mut()
            .decoder_set_strict_mode(strict);
    }

    /// Original C function: `opj_jp2_set_threads` (openjpeg/src/lib/openjp2/jp2.c:1895).
    ///
    /// # Safety
    ///
    /// `jp2.j2k` must point to the live J2K payload owned by this JP2 codec.
    pub fn set_threads(&mut self, num_threads: u32) -> Result<(), j2k::J2kThreadError> {
        let jp2 = self;
        jp2.j2k.as_mut().unwrap().as_mut().set_threads(num_threads)
    }

    /// Original C function: `opj_jp2_setup_encoder` (openjpeg/src/lib/openjp2/jp2.c:1904).
    pub fn setup_encoder(
        &mut self,
        parameters: &mut openjpeg::opj_cparameters,
        image: &openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        unsafe {
            if image.numcomps < 1 || image.numcomps > 16384 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Invalid number of components specified while setting up JP2 encoder",
                );
                return false;
            }

            let jp2 = jp2 as *mut opj_jp2;
            let j2k = (*jp2).j2k.as_mut().unwrap().as_mut();
            if !j2k.setup_encoder(parameters, image, p_manager) {
                return false;
            }

            (*jp2).brand = JP2_JP2;
            (*jp2).minversion = 0;
            (*jp2).numcl = 1;
            (*jp2).cl_storage = vec![JP2_JP2];

            (*jp2).numcomps = image.numcomps;
            (*jp2)
                .comps_storage
                .resize((*jp2).numcomps as usize, opj_jp2_comps::default());

            let comps = image.comps_storage.as_ptr();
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
            let jp2_comps = &mut (*jp2).comps_storage;
            while i < image.numcomps {
                jp2_comps[i as usize].bpcc =
                    (*comps.add(i as usize)).prec - 1 + ((*comps.add(i as usize)).sgnd << 7);
                i += 1;
            }

            if image.icc_profile_len != 0 {
                (*jp2).meth = 2;
                (*jp2).enumcs = 0;
                (*jp2).color.icc_profile_len = image.icc_profile_len;
                (*jp2).color.icc_profile_storage =
                    image.icc_profile_storage[..image.icc_profile_len as usize].to_vec();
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
                        "Alpha channel specified but unknown enumcs. No cdef box will be created.",
                    );
                } else if image.numcomps < color_channels + 1 {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "Alpha channel specified but not enough image components for cdef.",
                    );
                    alpha_count = 0;
                } else if alpha_channel < color_channels {
                    p_manager.emit(
                event::EventKind::Warning,
                "Alpha channel position conflicts with color channel. No cdef box will be created.",
            );
                    alpha_count = 0;
                }
            } else if alpha_count > 1 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "Multiple alpha channels specified. No cdef box will be created.",
                );
            }

            if alpha_count == 1 {
                let mut cdef = Box::new(opj_jp2_cdef::default());
                cdef.info_storage
                    .resize(image.numcomps as usize, opj_jp2_cdef_info::default());
                cdef.n = image.numcomps as u16;
                i = 0;
                while i < color_channels {
                    let info = &mut cdef.info_storage[i as usize];
                    info.cn = i as u16;
                    info.typ = 0;
                    info.asoc = (i + 1) as u16;
                    i += 1;
                }
                while i < image.numcomps {
                    let info = &mut cdef.info_storage[i as usize];
                    info.cn = i as u16;
                    if (*comps.add(i as usize)).alpha != 0 {
                        info.typ = 1;
                        info.asoc = 0;
                    } else {
                        info.typ = 65535;
                        info.asoc = 65535;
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
    pub fn encode(
        &mut self,
        stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        let j2k = jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_encode is still an unsafe function.
        j2k.encode(stream, p_manager)
    }

    /// Original C function: `opj_jp2_end_decompress` (openjpeg/src/lib/openjp2/jp2.c:2108).
    pub fn end_decompress(
        &mut self,
        cio: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        jp2.setup_end_header_reading();
        let mut procedure_list = jp2
            .m_procedure_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let procedure_result = jp2.exec(&mut procedure_list, cio, p_manager);
        jp2.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }
        j2k::opj_j2k_end_decompress()
    }

    /// Original C function: `opj_jp2_end_compress` (openjpeg/src/lib/openjp2/jp2.c:2131).
    pub fn end_compress(
        &mut self,
        cio: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        jp2.setup_end_header_writing();
        let j2k = jp2.j2k.as_mut().unwrap().as_mut();
        if !j2k.end_compress(cio, p_manager) {
            return false;
        }
        let mut procedure_list = jp2
            .m_procedure_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let ok = jp2.exec(&mut procedure_list, cio, p_manager).is_ok();
        jp2.m_procedure_list = Some(procedure_list);
        ok
    }

    /// Original C function: `opj_jp2_setup_end_header_writing` (openjpeg/src/lib/openjp2/jp2.c:2154).
    pub fn setup_end_header_writing(&mut self) {
        let jp2 = self;
        jp2.m_procedure_list.as_mut().unwrap().add(Jp2WriteJp2c);
    }

    /// Original C function: `opj_jp2_setup_end_header_reading` (openjpeg/src/lib/openjp2/jp2.c:2189).
    pub fn setup_end_header_reading(&mut self) {
        let jp2 = self;
        jp2.m_procedure_list
            .as_mut()
            .unwrap()
            .add(Jp2ReadHeaderProcedure);
    }

    /// Original C function: `opj_jp2_default_validation` (openjpeg/src/lib/openjp2/jp2.c:2205).
    pub fn default_validation(
        &mut self,
        _cio: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        let mut l_is_valid = true;

        if jp2.jp2_state != JP2_STATE_NONE {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid JP2 codec state for validation",
            );
            l_is_valid = false;
        }
        if jp2.jp2_img_state != JP2_IMG_STATE_NONE {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid JP2 image state for validation",
            );
            l_is_valid = false;
        }
        if jp2.j2k.is_none() {
            p_manager.emit(
                event::EventKind::Error,
                "Missing J2K codec in JP2 validation",
            );
            l_is_valid = false;
        }
        if jp2.m_procedure_list.is_none() {
            p_manager.emit(event::EventKind::Error, "Missing JP2 procedure list");
            l_is_valid = false;
        }
        if jp2.m_validation_list.is_none() {
            p_manager.emit(event::EventKind::Error, "Missing JP2 validation list");
            l_is_valid = false;
        }
        if jp2.numcl == 0 || jp2.h == 0 || jp2.w == 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid JP2 image dimensions or component count",
            );
            l_is_valid = false;
        }
        for i in 0..jp2.numcomps as usize {
            if (jp2.comps_storage[i].bpcc & 0x7f) >= 38 {
                p_manager.emit(event::EventKind::Error, "Invalid JP2 component precision");
                l_is_valid = false;
            }
        }
        if jp2.meth == 0 || jp2.meth >= 3 {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid JP2 colour specification method",
            );
            l_is_valid = false;
        }
        l_is_valid
    }

    /// Original C function: `opj_jp2_read_header_procedure` (openjpeg/src/lib/openjp2/jp2.c:2262).
    pub fn read_header_procedure(
        &mut self,
        stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        let mut l_last_data_size = 8u32;
        let mut l_current_data = vec![0u8; l_last_data_size as usize];

        while let Some(box_header) = opj_jp2_read_boxhdr(stream, p_manager) {
            let box_ = box_header.box_;
            let header_bytes_read = box_header.bytes_read;
            if box_.type_ == JP2_JP2C {
                if (jp2.jp2_state & JP2_STATE_HEADER) != 0 {
                    jp2.jp2_state |= JP2_STATE_CODESTREAM;
                    return true;
                }
                p_manager.emit(event::EventKind::Error, "bad placed jpeg codestream");
                return false;
            } else if box_.length == 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Cannot handle box of undefined sizes",
                );
                return false;
            } else if box_.length < header_bytes_read {
                p_manager.emit(event::EventKind::Error, "invalid box size");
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
                        "Found a misplaced JP2 box outside jp2h box",
                    );
                    if (jp2.jp2_state & JP2_STATE_HEADER) != 0 {
                        handler = l_current_handler_misplaced;
                    } else {
                        jp2.jp2_state |= JP2_STATE_UNKNOWN;
                        if stream
                            .seek(SeekFrom::Current(l_current_data_size as i64))
                            .is_err()
                        {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Problem with skipping JPEG2000 box, stream error",
                            );
                            return false;
                        }
                        continue;
                    }
                }
                if l_current_data_size as i64 > stream.remaining().unwrap_or(0) as i64 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Invalid box size for remaining stream data",
                    );
                    return false;
                }
                if l_current_data_size > l_last_data_size {
                    l_current_data.resize(l_current_data_size as usize, 0);
                    l_last_data_size = l_current_data_size;
                }
                if stream
                    .read_exact(&mut l_current_data[..l_current_data_size as usize])
                    .is_err()
                {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Problem with reading JPEG2000 box, stream error",
                    );
                    return false;
                }
                let handler = handler.unwrap();
                if !(handler.handler)(
                    jp2,
                    &mut l_current_data[..l_current_data_size as usize],
                    &mut *p_manager,
                ) {
                    return false;
                }
            } else {
                if (jp2.jp2_state & JP2_STATE_SIGNATURE) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Malformed JP2 file format: first box must be signature box",
                    );
                    return false;
                }
                if (jp2.jp2_state & JP2_STATE_FILE_TYPE) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Malformed JP2 file format: second box must be file type box",
                    );
                    return false;
                }
                jp2.jp2_state |= JP2_STATE_UNKNOWN;
                if stream
                    .seek(SeekFrom::Current(l_current_data_size as i64))
                    .is_err()
                {
                    if (jp2.jp2_state & JP2_STATE_CODESTREAM) != 0 {
                        p_manager.emit(
                            event::EventKind::Warning,
                            "Problem with skipping JPEG2000 box, stream error",
                        );
                        return true;
                    }
                    p_manager.emit(
                        event::EventKind::Error,
                        "Problem with skipping JPEG2000 box, stream error",
                    );
                    return false;
                }
            }
        }

        true
    }

    /// Original C function: `opj_jp2_exec` (openjpeg/src/lib/openjp2/jp2.c:2427).
    pub fn exec(
        &mut self,
        p_procedure_list: &mut function_list::ProcedureList<opj_jp2>,
        stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<(), Jp2ProcedureError> {
        let jp2 = self;
        let mut result = Ok(());

        for mut procedure in p_procedure_list.procedures.drain(..) {
            if procedure.run(jp2, stream, p_manager).is_err() {
                result = Err(Jp2ProcedureError::ProcedureFailed);
            }
        }

        result
    }

    /// Original C function: `opj_jp2_start_compress` (openjpeg/src/lib/openjp2/jp2.c:2459).
    pub fn start_compress(
        &mut self,
        stream: &mut dyn cio::CodecStream,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        jp2.setup_encoding_validation();
        let mut validation_list = jp2
            .m_validation_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let validation_result = jp2.exec(&mut validation_list, stream, p_manager);
        jp2.m_validation_list = Some(validation_list);
        if validation_result.is_err() {
            return false;
        }

        jp2.setup_header_writing();
        let mut procedure_list = jp2
            .m_procedure_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let procedure_result = jp2.exec(&mut procedure_list, stream, p_manager);
        jp2.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        let j2k = jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_start_compress is still an unsafe function.
        j2k.start_compress(stream, p_image, p_manager)
    }
}

/// Original C function: `opj_jp2_find_handler` (openjpeg/src/lib/openjp2/jp2.c:2493).
pub fn opj_jp2_find_handler(p_id: u32) -> Option<&'static opj_jp2_header_handler> {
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
    JP2_HEADER.iter().find(|h| h.id == p_id)
}

/// Original C function: `opj_jp2_img_find_handler` (openjpeg/src/lib/openjp2/jp2.c:2513).
pub fn opj_jp2_img_find_handler(p_id: u32) -> Option<&'static opj_jp2_header_handler> {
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
    JP2_IMG_HEADER.iter().find(|h| h.id == p_id)
}

/// Original C function: `opj_jp2_read_jp` (openjpeg/src/lib/openjp2/jp2.c:2537).
pub fn opj_jp2_read_jp(
    jp2: &mut opj_jp2,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_header_size = p_header_data.len() as u32;

    if jp2.jp2_state != JP2_STATE_NONE {
        p_manager.emit(
            event::EventKind::Error,
            "The signature box must be the first box in the file.",
        );
        return false;
    }
    if p_header_size != 4 {
        p_manager.emit(event::EventKind::Error, "Error with JP signature Box size");
        return false;
    }

    let l_magic_number = cio::opj_read_bytes_be_buf(p_header_data, 4);
    if l_magic_number != 0x0d0a_870a {
        p_manager.emit(
            event::EventKind::Error,
            "Error with JP Signature : bad magic number",
        );
        return false;
    }

    jp2.jp2_state |= JP2_STATE_SIGNATURE;
    true
}

/// Original C function: `opj_jp2_read_ftyp` (openjpeg/src/lib/openjp2/jp2.c:2586).
pub fn opj_jp2_read_ftyp(
    jp2: &mut opj_jp2,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let p_header_size = p_header_data.len() as u32;

    if jp2.jp2_state != JP2_STATE_SIGNATURE {
        p_manager.emit(
            event::EventKind::Error,
            "The ftyp box must be the second box in the file.",
        );
        return false;
    }
    if p_header_size < 8 {
        p_manager.emit(
            event::EventKind::Error,
            "Error with FTYP signature Box size",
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
            "Error with FTYP signature Box size",
        );
        return false;
    }

    jp2.numcl = l_remaining_bytes >> 2;
    if jp2.numcl != 0 {
        jp2.cl_storage.resize(jp2.numcl as usize, 0);
    } else {
        jp2.cl_storage.clear();
    }

    for i in 0..jp2.numcl as usize {
        jp2.cl_storage[i] = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
    }

    jp2.jp2_state |= JP2_STATE_FILE_TYPE;
    true
}

impl opj_jp2 {
    /// Original C function: `opj_jp2_skip_jp2c` (openjpeg/src/lib/openjp2/jp2.c:2645).
    pub fn skip_jp2c(
        &mut self,
        stream: &mut dyn cio::CodecStream,
        _p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        jp2.j2k_codestream_offset = stream.stream_position().unwrap_or(0) as i64;
        stream.seek(SeekFrom::Current(8)).is_ok()
    }
}

/// Original C function: `opj_jpip_skip_iptr` (openjpeg/src/lib/openjp2/jp2.c:2663).
pub fn opj_jpip_skip_iptr(
    jp2: &mut opj_jp2,
    stream: &mut dyn cio::CodecStream,
    _p_manager: &mut dyn event::EventReporter,
) -> bool {
    jp2.jpip_iptr_offset = stream.stream_position().unwrap_or(0) as i64;
    stream.seek(SeekFrom::Current(24)).is_ok()
}

/// Original C function: `opj_jp2_read_jp2h` (openjpeg/src/lib/openjp2/jp2.c:2691).
pub fn opj_jp2_read_jp2h(
    jp2: &mut opj_jp2,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let mut l_has_ihdr = false;
    let p_header_size = p_header_data.len() as u32;

    if (jp2.jp2_state & JP2_STATE_FILE_TYPE) != JP2_STATE_FILE_TYPE {
        p_manager.emit(
            event::EventKind::Error,
            "The JP2 Header box must be after the file type box.",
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
                "Stream error while reading JP2 Header box",
            );
            return false;
        };
        let box_ = box_header.box_;
        let l_box_size = box_header.bytes_read;
        if box_.length > remaining_size {
            p_manager.emit(
                event::EventKind::Error,
                "Stream error while reading JP2 Header box: box length is inconsistent.",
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
            "Stream error while reading JP2 Header box: no 'ihdr' box.",
        );
        return false;
    }
    jp2.jp2_state |= JP2_STATE_HEADER;
    jp2.has_jp2h = 1;
    true
}

/// Original C function: `opj_jp2_read_boxhdr_char` (openjpeg/src/lib/openjp2/jp2.c:2765).
pub fn opj_jp2_read_boxhdr_char(
    p_data: &[u8],
    p_box_max_size: u32,
    p_manager: &mut dyn event::EventReporter,
) -> Option<BoxHeaderRead> {
    if p_box_max_size < 8 {
        p_manager.emit(
            event::EventKind::Error,
            "Cannot handle box of less than 8 bytes",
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
                "Cannot handle XL box of less than 16 bytes",
            );
            return None;
        }
        let l_xl_part_size = cio::opj_read_bytes_be_buf(&p_data[offset..], 4);
        offset += 4;
        bytes_read += 4;
        if l_xl_part_size != 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Cannot handle box sizes higher than 2^32",
            );
            return None;
        }
        box_.length = cio::opj_read_bytes_be_buf(&p_data[offset..], 4);
        bytes_read += 4;
        if box_.length == 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Cannot handle box of undefined sizes",
            );
            return None;
        }
    } else if box_.length == 0 {
        p_manager.emit(
            event::EventKind::Error,
            "Cannot handle box of undefined sizes",
        );
        return None;
    }

    if box_.length < bytes_read {
        p_manager.emit(event::EventKind::Error, "Box length is inconsistent.");
        return None;
    }
    Some(BoxHeaderRead { box_, bytes_read })
}

impl opj_jp2 {
    /// Original C function: `opj_jp2_read_header` (openjpeg/src/lib/openjp2/jp2.c:2836).
    pub fn read_header(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Option<Box<openjpeg::opj_image>> {
        let jp2 = self;
        jp2.setup_decoding_validation();
        jp2.setup_header_reading();

        // Move each list out so exec can take &mut jp2 without aliasing the list.
        let mut validation_list = jp2
            .m_validation_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let validation_result = jp2.exec(&mut validation_list, p_stream, p_manager);
        jp2.m_validation_list = Some(validation_list);
        if validation_result.is_err() {
            return None;
        }

        let mut procedure_list = jp2
            .m_procedure_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let procedure_result = jp2.exec(&mut procedure_list, p_stream, p_manager);
        jp2.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return None;
        }

        if jp2.has_jp2h == 0 {
            p_manager.emit(event::EventKind::Error, "JP2H box missing. Required.");
            return None;
        }
        if jp2.has_ihdr == 0 {
            p_manager.emit(event::EventKind::Error, "IHDR box_missing. Required.");
            return None;
        }

        let enumcs = jp2.enumcs;
        let j2k = jp2.j2k.as_mut().unwrap().as_mut();
        let mut image = j2k.read_header(p_stream, p_manager)?;
        image.color_space = match enumcs {
            16 => openjpeg::opj_color_space::Srgb,
            17 => openjpeg::opj_color_space::Gray,
            18 => openjpeg::opj_color_space::Sycc,
            24 => openjpeg::opj_color_space::EycC,
            12 => openjpeg::opj_color_space::Cmyk,
            _ => openjpeg::opj_color_space::Unknown,
        };
        if !jp2.color.icc_profile_storage.is_empty() {
            image.icc_profile_len = jp2.color.icc_profile_len;
            image.icc_profile_storage = core::mem::take(&mut jp2.color.icc_profile_storage);
            jp2.color.icc_profile_len = 0;
        }
        Some(image)
    }

    /// Original C function: `opj_jp2_setup_encoding_validation` (openjpeg/src/lib/openjp2/jp2.c:2907).
    pub fn setup_encoding_validation(&mut self) {
        let jp2 = self;
        jp2.m_validation_list
            .as_mut()
            .unwrap()
            .add(Jp2DefaultValidation);
    }

    /// Original C function: `opj_jp2_setup_decoding_validation` (openjpeg/src/lib/openjp2/jp2.c:2923).
    pub fn setup_decoding_validation(&mut self) {
        let jp2 = self;
        let _ = jp2;
    }

    /// Original C function: `opj_jp2_setup_header_writing` (openjpeg/src/lib/openjp2/jp2.c:2938).
    pub fn setup_header_writing(&mut self) {
        let jp2 = self;
        jp2.m_procedure_list.as_mut().unwrap().add(Jp2WriteJp);
        jp2.m_procedure_list.as_mut().unwrap().add(Jp2WriteFtyp);
        jp2.m_procedure_list.as_mut().unwrap().add(Jp2WriteJp2h);
        if jp2.jpip_on {
            jp2.m_procedure_list.as_mut().unwrap().add(JpipSkipIptr);
        }
        jp2.m_procedure_list.as_mut().unwrap().add(Jp2SkipJp2c);
    }

    /// Original C function: `opj_jp2_setup_header_reading` (openjpeg/src/lib/openjp2/jp2.c:2973).
    pub fn setup_header_reading(&mut self) {
        let jp2 = self;
        jp2.m_procedure_list
            .as_mut()
            .unwrap()
            .add(Jp2ReadHeaderProcedure);
    }

    /// Original C function: `opj_jp2_read_tile_header` (openjpeg/src/lib/openjp2/jp2.c:2990).
    pub fn read_tile_header(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<openjpeg::TileHeader, ()> {
        let p_jp2 = self;
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_read_tile_header is still an unsafe function.
        j2k.read_tile_header(true, p_stream, p_manager)
    }

    /// Original C function: `opj_jp2_write_tile` (openjpeg/src/lib/openjp2/jp2.c:3014).
    pub fn write_tile(
        &mut self,
        p_tile_index: u32,
        p_data: &[u8],
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_jp2 = self;
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_write_tile is still an unsafe function.
        j2k.write_tile(p_tile_index, p_data, p_stream, p_manager)
    }

    /// Original C function: `opj_jp2_decode_tile` (openjpeg/src/lib/openjp2/jp2.c:3027).
    pub fn decode_tile(
        &mut self,
        p_tile_index: u32,
        p_data: Option<&mut [u8]>,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_jp2 = self;
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_decode_tile is still an unsafe function.
        j2k.decode_tile(p_tile_index, p_data, p_stream, p_manager)
    }

    /// Original C function: `opj_jp2_set_decoded_components` (openjpeg/src/lib/openjp2/jp2.c:3107).
    pub fn set_decoded_components(
        &mut self,
        comps_indices: &[u32],
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_jp2 = self;
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        j2k.set_decoded_components(comps_indices, p_manager)
    }

    /// Original C function: `opj_jp2_set_decode_area` (openjpeg/src/lib/openjp2/jp2.c:3117).
    pub fn set_decode_area(
        &mut self,
        p_image: &mut openjpeg::opj_image,
        p_start_x: i32,
        p_start_y: i32,
        p_end_x: i32,
        p_end_y: i32,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_jp2 = self;
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_set_decode_area is still an unsafe function.
        {
            j2k.set_decode_area(p_image, p_start_x, p_start_y, p_end_x, p_end_y, p_manager)
        }
    }

    /// Original C function: `opj_jp2_get_tile` (openjpeg/src/lib/openjp2/jp2.c:3128).
    pub fn get_tile(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
        tile_index: u32,
    ) -> bool {
        let p_jp2 = self;
        p_manager.emit(
            event::EventKind::Warning,
            "JP2 boxes after the codestream will not be read by this function.",
        );
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_get_tile is still an unsafe function.
        let ok = { j2k.get_tile(p_stream, p_image, p_manager, tile_index) };
        if !ok {
            p_manager.emit(
                event::EventKind::Error,
                "Failed to decode the codestream in the JP2 file",
            );
            return false;
        }
        p_jp2.apply_color_postprocessing(p_image, p_manager)
    }

    /// Original C function: `opj_jp2_create` (openjpeg/src/lib/openjp2/jp2.c:3155).
    pub fn create(p_is_decoder: bool) -> Option<Box<opj_jp2>> {
        let mut jp2 = Box::new(opj_jp2::default());

        // Safety: the j2k create functions are still unsafe.
        jp2.j2k = if p_is_decoder {
            j2k::opj_j2k::create_decompress()
        } else {
            Some(j2k::opj_j2k::create_compress())
        };

        jp2.j2k.as_ref()?;

        jp2.color.icc_profile_len = 0;
        jp2.color.jp2_has_colr = 0;

        jp2.m_validation_list = Some(function_list::ProcedureList::default());
        jp2.m_procedure_list = Some(function_list::ProcedureList::default());

        Some(jp2)
    }
}

/// Original C function: `jp2_dump` (openjpeg/src/lib/openjp2/jp2.c:3197).
pub fn jp2_dump(p_jp2: &mut opj_jp2, flag: i32, out_stream: &mut dyn Write) {
    let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
    j2k::j2k_dump(j2k, flag, out_stream)
}

/// Original C function: `jp2_get_cstr_index` (openjpeg/src/lib/openjp2/jp2.c:3207).
pub fn jp2_get_cstr_index(p_jp2: &mut opj_jp2) -> Box<openjpeg::opj_codestream_index> {
    let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
    j2k::j2k_get_cstr_index(j2k)
}

/// Original C function: `jp2_get_cstr_info` (openjpeg/src/lib/openjp2/jp2.c:3212).
pub fn jp2_get_cstr_info(p_jp2: &mut opj_jp2) -> Box<openjpeg::opj_codestream_info_v2> {
    let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
    // Safety: j2k_get_cstr_info is still an unsafe function.
    j2k::j2k_get_cstr_info(j2k)
}

impl opj_jp2 {
    /// Original C function: `opj_jp2_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/jp2.c:3217).
    pub fn set_decoded_resolution_factor(
        &mut self,
        res_factor: u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_jp2 = self;
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        j2k.set_decoded_resolution_factor(res_factor, p_manager)
    }

    /// Original C function: `opj_jp2_encoder_set_extra_options` (openjpeg/src/lib/openjp2/jp2.c:3226).
    pub fn encoder_set_extra_options(
        &mut self,
        p_options: &[&str],
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_jp2 = self;
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
        // Safety: opj_j2k_encoder_set_extra_options is still an unsafe function.
        j2k.encoder_set_extra_options(p_options, p_manager)
    }
}

/// Original C function: `opj_jpip_write_iptr` (openjpeg/src/lib/openjp2/jp2.c:3239).
pub fn opj_jpip_write_iptr(
    jp2: &opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let mut l_data_header = [0u8; 24];
    let j2k_codestream_exit = cio.stream_position().unwrap_or(0) as i64;
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 24, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JPIP_IPTR, 4);
    l_data_header[8..16].copy_from_slice(&0.0f64.to_be_bytes());
    l_data_header[16..24].copy_from_slice(&0.0f64.to_be_bytes());

    if cio
        .seek(SeekFrom::Start(jp2.jpip_iptr_offset as u64))
        .is_err()
    {
        p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
        return false;
    }
    if cio.write_all(&l_data_header[..24]).is_err() {
        p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
        return false;
    }
    if cio
        .seek(SeekFrom::Start(j2k_codestream_exit as u64))
        .is_err()
    {
        p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
        return false;
    }
    true
}

/// Original C function: `opj_jpip_write_fidx` (openjpeg/src/lib/openjp2/jp2.c:3282).
pub fn opj_jpip_write_fidx(
    jp2: *mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let _ = jp2;
    let mut l_data_header = [0u8; 24];
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 24, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JPIP_FIDX, 4);
    l_data_header[8..16].copy_from_slice(&0.0f64.to_be_bytes());
    l_data_header[16..24].copy_from_slice(&0.0f64.to_be_bytes());

    if cio.write_all(&l_data_header[..24]).is_err() {
        p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
        return false;
    }
    let j2k_codestream_exit = cio.stream_position().unwrap_or(0) as i64;
    if cio
        .seek(SeekFrom::Start(j2k_codestream_exit as u64))
        .is_err()
    {
        p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
        return false;
    }
    true
}

/// Original C function: `opj_jpip_write_cidx` (openjpeg/src/lib/openjp2/jp2.c:3317).
pub fn opj_jpip_write_cidx(
    jp2: *mut opj_jp2,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let _ = jp2;
    let mut l_data_header = [0u8; 24];
    let j2k_codestream_exit = cio.stream_position().unwrap_or(0) as i64;
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 24, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JPIP_CIDX, 4);
    l_data_header[8..16].copy_from_slice(&0.0f64.to_be_bytes());
    l_data_header[16..24].copy_from_slice(&0.0f64.to_be_bytes());

    if cio
        .seek(SeekFrom::Start(j2k_codestream_exit as u64))
        .is_err()
    {
        p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
        return false;
    }
    if cio.write_all(&l_data_header[..24]).is_err() {
        p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
        return false;
    }
    let j2k_codestream_exit = cio.stream_position().unwrap_or(0) as i64;
    if cio
        .seek(SeekFrom::Start(j2k_codestream_exit as u64))
        .is_err()
    {
        p_manager.emit(event::EventKind::Error, "Failed to seek in the stream.");
        return false;
    }
    true
}

/// Original C function: `write_prxy` (openjpeg/src/lib/openjp2/jp2.c:3364).
pub fn write_prxy(
    offset_jp2c: i32,
    length_jp2c: i32,
    offset_idx: i32,
    length_idx: i32,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) {
    let mut l_data_header = [0u8; 8];
    let lenp = cio.stream_position().unwrap_or(0) as i64;
    let _ = cio.seek(SeekFrom::Current(4));
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 0x7072_7879, 4);
    let _ = cio.write_all(&l_data_header[..4]);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], offset_jp2c as u32, 4);
    let _ = cio.write_all(&l_data_header[..4]);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], length_jp2c as u32, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JP2_JP2C, 4);
    let _ = cio.write_all(&l_data_header[..8]);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], 1, 1);
    let _ = cio.write_all(&l_data_header[..1]);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], offset_idx as u32, 4);
    let _ = cio.write_all(&l_data_header[..4]);
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], length_idx as u32, 4);
    cio::opj_write_bytes_be_buf(&mut l_data_header[4..], JPIP_CIDX, 4);
    let _ = cio.write_all(&l_data_header[..8]);
    let len = cio.stream_position().unwrap_or(0) as i64 - lenp;
    let _ = cio.seek(SeekFrom::Start(lenp as u64));
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], len as u32, 4);
    let _ = cio.write_all(&l_data_header[..4]);
    let _ = cio.seek(SeekFrom::Start((lenp + len) as u64));
}

/// Original C function: `write_fidx` (openjpeg/src/lib/openjp2/jp2.c:3401).
pub fn write_fidx(
    offset_jp2c: i32,
    length_jp2c: i32,
    offset_idx: i32,
    length_idx: i32,
    cio: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let mut l_data_header = [0u8; 4];
    let lenp = cio.stream_position().unwrap_or(0) as i64;
    let _ = cio.seek(SeekFrom::Current(4));
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], JPIP_FIDX, 4);
    let _ = cio.write_all(&l_data_header[..4]);
    write_prxy(
        offset_jp2c,
        length_jp2c,
        offset_idx,
        length_idx,
        cio,
        p_manager,
    );
    let len = cio.stream_position().unwrap_or(0) as i64 - lenp;
    let _ = cio.seek(SeekFrom::Start(lenp as u64));
    cio::opj_write_bytes_be_buf(&mut l_data_header[..], len as u32, 4);
    let _ = cio.write_all(&l_data_header[..4]);
    let _ = cio.seek(SeekFrom::Start((lenp + len) as u64));
    len as i32
}
