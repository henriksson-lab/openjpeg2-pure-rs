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
/// JPX Fragment Table and Fragment List boxes (T.801 M.11.3, M.11.3.1).
const JP2_FTBL: u32 = 0x6674_626c;
const JP2_FLST: u32 = 0x666c_7374;
/// JPX Reader Requirements (M.11.1), Data Reference (M.11.2), Compositing
/// Layer Header (M.11.7) and Opacity (M.11.7.6) boxes, and the Data Entry
/// URL box (T.800 I.7.3.2).
const JPX_RREQ: u32 = 0x7272_6571;
const JPX_DTBL: u32 = 0x6474_626c;
const JPX_JPLH: u32 = 0x6a70_6c68;
const JPX_CREG: u32 = u32::from_be_bytes(*b"creg");
const JPX_OPCT: u32 = 0x6f70_6374;
const JP2_URL: u32 = 0x7572_6c20;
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
    /// Palette entries, owned directly (aliasing raw pointer removed): the
    /// raw `Bi`-bit values (up to 38 bits, ISO/IEC 15444-1 I.5.3.4).
    pub entries_storage: Vec<u64>,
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
    /// JPX (T.801 M.11.3): fragments (offset, length) of the first
    /// codestream when a Fragment Table box gives it, and the assembled
    /// codestream the J2K decoder then reads instead of the file.
    pub fragments: Vec<(u64, u32, u16)>,
    pub fragment_stream: Option<std::io::Cursor<Vec<u8>>>,
    /// JPX decoding requests and what was read for them.
    pub jpx: JpxState,
}

/// JPX (T.801 Annex M) decoding requests and file information.
#[derive(Clone, Debug, Default)]
pub struct JpxState {
    /// Index of the codestream to decode: Contiguous Codestream and
    /// Fragment Table boxes in file order (M.11.3).
    pub codestream: u32,
    /// Local files standing for Data Reference box entries (1-based
    /// indices), supplied by the caller; URLs in the file are never opened.
    pub data_refs: Vec<(u16, std::path::PathBuf)>,
    /// Upper bound on the assembled codestream, including in-file fragments.
    pub max_bytes: Option<u64>,
    /// The Reader Requirements box (M.11.1), if any.
    pub rreq: Option<ReaderRequirements>,
    /// Data Reference box URLs (M.11.2).
    pub urls: Vec<String>,
    /// Chroma-key values of an Opacity box with Otyp 2 (M.11.7.6).
    pub chroma_key: Option<Vec<i64>>,
}

/// The contents of a JPX Reader Requirements box (T.801 M.11.1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReaderRequirements {
    /// Fully Understand Aspects mask (FUAM).
    pub fully_understand_mask: u64,
    /// Decode Completely mask (DCM).
    pub decode_completely_mask: u64,
    /// Standard features (SF, Table M.14) with their masks.
    pub standard_features: Vec<(u16, u64)>,
    /// Vendor features (UUID) with their masks.
    pub vendor_features: Vec<([u8; 16], u64)>,
}

/// Parses a Reader Requirements box body (M.11.1, Figure M.7).
pub fn parse_rreq(d: &[u8]) -> Option<ReaderRequirements> {
    let ml = usize::from(*d.first()?);
    if !matches!(ml, 1 | 2 | 4 | 8) {
        return None;
    }
    let mut pos = 1usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = d.get(pos..pos + n)?;
        pos += n;
        Some(s)
    };
    let be = |s: &[u8]| s.iter().fold(0u64, |a, &b| a << 8 | u64::from(b));
    let fuam = be(take(ml)?);
    let dcm = be(take(ml)?);
    let nsf = be(take(2)?) as usize;
    let mut sf = Vec::new();
    for _ in 0..nsf {
        let f = be(take(2)?) as u16;
        let m = be(take(ml)?);
        sf.push((f, m));
    }
    let nvf = be(take(2)?) as usize;
    let mut vf = Vec::new();
    for _ in 0..nvf {
        let mut u = [0u8; 16];
        u.copy_from_slice(take(16)?);
        let m = be(take(ml)?);
        vf.push((u, m));
    }
    (pos == d.len()).then_some(ReaderRequirements {
        fully_understand_mask: fuam,
        decode_completely_mask: dcm,
        standard_features: sf,
        vendor_features: vf,
    })
}

/// Iterates the boxes `(type, body)` of a superbox body.
fn sub_boxes(body: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= body.len() {
        let len = u32::from_be_bytes([body[pos], body[pos + 1], body[pos + 2], body[pos + 3]]) as usize;
        let ty = u32::from_be_bytes([body[pos + 4], body[pos + 5], body[pos + 6], body[pos + 7]]);
        let (start, end) = match len {
            0 => (pos + 8, body.len()),
            1 => {
                let Some(x) = body.get(pos + 8..pos + 16) else { break };
                let l = u64::from_be_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]]);
                match usize::try_from(l) {
                    Ok(l) if l >= 16 && l <= body.len() - pos => (pos + 16, pos + l),
                    _ => break,
                }
            }
            l if l >= 8 && l <= body.len() - pos => (pos + 8, pos + l),
            _ => break,
        };
        out.push((ty, &body[start..end]));
        pos = end;
    }
    out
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
                let ok = codec.$method(stream, events);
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
                let ok = $function(codec, stream, events);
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

/// Skips `n` bytes forward, like C `opj_stream_skip` on a read stream: a skip
/// past end-of-stream positions the stream at its end and fails. (Plain
/// `Seek` happily positions past the end, which would let a bogus box length
/// go unnoticed.)
fn opj_jp2_skip(stream: &mut dyn cio::CodecStream, n: u32) -> bool {
    match stream.remaining() {
        Ok(left) if left >= u64::from(n) => stream.seek(SeekFrom::Current(i64::from(n))).is_ok(),
        _ => {
            let _ = stream.seek(SeekFrom::End(0));
            false
        }
    }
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
        j2k.m_cp.allow_different_bit_depth_sign = jp2.bpc == 255;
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
    // An empty buffer is reported as an error by `write_jp2h`.
    if jp2.comps_storage.len() < jp2.numcomps as usize {
        return Vec::new();
    }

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

    if p_bpc_header_size != jp2.numcomps || jp2.comps_storage.len() != jp2.numcomps as usize {
        p_manager.emit(event::EventKind::Error, "Bad BPCC header box (bad size)");
        return false;
    }

    for (comp, &bpcc) in jp2.comps_storage.iter_mut().zip(p_bpc_header_data.iter()) {
        comp.bpcc = u32::from(bpcc);
    }

    true
}

/// Original C function: `opj_jp2_write_cdef` (openjpeg/src/lib/openjp2/jp2.c:762).
pub fn opj_jp2_write_cdef(jp2: &opj_jp2) -> Vec<u8> {
    // An empty buffer is reported as an error by `write_jp2h`.
    let Some(cdef) = jp2.color.jp2_cdef.as_ref() else {
        return Vec::new();
    };
    if cdef.n == 0 || cdef.info_storage.len() < cdef.n as usize {
        return Vec::new();
    }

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
    // An empty buffer is reported as an error by `write_jp2h`.
    let l_colr_size = match jp2.meth {
        1 => 11u32 + 4,
        2 if jp2.color.icc_profile_storage.len() >= jp2.color.icc_profile_len as usize => {
            match 11u32.checked_add(jp2.color.icc_profile_len) {
                Some(size) => size,
                None => return Vec::new(),
            }
        }
        _ => return Vec::new(),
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
        let n = (cdef.n as usize).min(cdef.info_storage.len());
        let mut nr_channels = image.numcomps;

        // cdef describes the output channels, i.e. the CMAP entries if any.
        if let Some(pclr) = color.jp2_pclr.as_ref() {
            if !pclr.cmap_storage.is_empty() {
                nr_channels = pclr.cmap_storage.len() as u32;
            }
        }

        for i in 0..n {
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

        // C scans all `n` entries for every channel (issue 397), which is
        // O(n * nr_channels) ~ 1e9 steps for a 393 KB CDEF box. Every `cn` is
        // `< nr_channels` (checked above), so a presence table gives the same
        // answer in linear time.
        let mut defined = vec![false; nr_channels as usize];
        for info in &cdef.info_storage[..n] {
            defined[info.cn as usize] = true;
        }
        if !defined.iter().all(|&d| d) {
            p_manager.emit(event::EventKind::Error, "Incomplete channel definitions.");
            return false;
        }
    }

    if let Some(pclr) = color.jp2_pclr.as_ref() {
        if pclr.cmap_storage.is_empty() {
            return true;
        }
        // `nr_channels` is the palette column count (NPC); `nr_outputs` the
        // CMAP entry count, one per output channel (ISO 15444-1 I.5.3.5).
        // A direct channel can precede, follow or separate palette channels.
        let nr_channels = pclr.nr_channels as usize;
        let nr_outputs = pclr.cmap_storage.len();
        let mut is_sane = true;
        if nr_outputs < nr_channels {
            p_manager.emit(event::EventKind::Error, "Insufficient data for CMAP box.");
            return false;
        }
        // Each output channel is a full component plane (allocated
        // fallibly in `opj_jp2_apply_pclr`); cap the count at the
        // codestream component limit.
        if nr_outputs > 16384 {
            p_manager.emit(event::EventKind::Error, "Too many CMAP entries.");
            return false;
        }

        for i in 0..nr_outputs {
            if pclr.cmap_storage[i].cmp as u32 >= image.numcomps {
                p_manager.emit(event::EventKind::Error, "Invalid component index.");
                is_sane = false;
            }
        }

        let mut pcol_usage = vec![false; nr_channels];

        for i in 0..nr_outputs {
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
            } else if mtyp == 1 {
                pcol_usage[pcol as usize] = true;
            }
        }

        if !is_sane {
            return false;
        }
    }

    true
}

/// Source planes remain live while every CMAP output is materialized.
/// Called after component and column indices have been validated.
fn palette_peak_bytes(image: &openjpeg::opj_image, palette: &opj_jp2_pclr) -> Option<u64> {
    let source = j2k::opj_image_sample_bytes(image);
    palette.cmap_storage.iter().try_fold(source, |total, map| {
        let c = image.comps_storage.get(usize::from(map.cmp))?;
        let precision = if map.mtyp == 0 {
            c.prec
        } else {
            u32::from(*palette.channel_size_storage.get(usize::from(map.pcol))?)
        };
        Some(total.saturating_add(c.sample_bytes_at_precision(precision)))
    })
}

/// Original C function: `opj_jp2_apply_pclr` (openjpeg/src/lib/openjp2/jp2.c:1036).
///
/// Re-validates every palette/component index it uses (the C code relies on
/// `opj_jp2_check_color` having run, with `assert`s as the only backstop), so
/// a malformed PCLR/CMAP combination yields an error instead of an
/// out-of-bounds access.
pub fn opj_jp2_apply_pclr(
    image: &mut openjpeg::opj_image,
    color: &mut opj_jp2_color,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let Some(pclr) = color.jp2_pclr.as_ref() else {
        return false;
    };
    let channel_size = &pclr.channel_size_storage;
    let channel_sign = &pclr.channel_sign_storage;
    let entries = &pclr.entries_storage;
    let cmap = &pclr.cmap_storage;
    let nr_channels = pclr.nr_channels as usize;
    let nr_entries = pclr.nr_entries as usize;
    let numcomps = (image.numcomps as usize).min(image.comps_storage.len());

    if nr_channels == 0
        || nr_entries == 0
        || cmap.len() < nr_channels
        || channel_size.len() < nr_channels
        || channel_sign.len() < nr_channels
        || entries.len() < nr_entries * nr_channels
    {
        p_manager.emit(
            event::EventKind::Error,
            "Inconsistent palette in opj_jp2_apply_pclr().",
        );
        return false;
    }

    // CMAP order determines output order. PCOL selects the palette column.
    for map in cmap {
        let cmp = map.cmp as usize;
        let pcol = map.pcol as usize;
        let valid_mapping = match map.mtyp {
            0 => pcol == 0,
            1 => pcol < nr_channels,
            _ => false,
        };
        if cmp >= numcomps || !valid_mapping {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid component mapping in opj_jp2_apply_pclr().",
            );
            return false;
        }
        // Palette columns of 1 to 38 bits (I.5.3.4; `opj_jp2_read_pclr`
        // rejects wider ones). Columns of more than 31 bits produce wide
        // (`i64`) components; C reads 4 bytes of each entry and misparses
        // the rest of the box.
        // Prevent null pointer access (C) / short-buffer reads (here).
        let comp = &image.comps_storage[cmp];
        let samples = (comp.w as usize).checked_mul(comp.h as usize);
        let held = if comp.is_wide() {
            comp.data64_storage.len()
        } else {
            comp.data_storage.len()
        };
        match samples {
            Some(samples) if held != 0 && held >= samples => {}
            _ => {
                p_manager.emit(
                    event::EventKind::Error,
                    "image component data is NULL in opj_jp2_apply_pclr().",
                );
                return false;
            }
        }
    }

    let old_components = &image.comps_storage;
    let mut new_components = Vec::with_capacity(cmap.len());
    let top_k = nr_entries - 1;

    for map in cmap {
        let src = &old_components[map.cmp as usize];
        let max = src.w as usize * src.h as usize;
        // A direct-mapped channel is the component itself. C labels it
        // with the bit depth and sign of the palette column of the same
        // index instead.
        let (prec, sgnd) = if map.mtyp == 0 {
            (src.prec, src.sgnd)
        } else {
            let pcol = map.pcol as usize;
            (u32::from(channel_size[pcol]), u32::from(channel_sign[pcol]))
        };
        let wide_out = prec > 31;
        // Up to 255 output channels can be built from one decoded plane, so
        // a tiny palette box can multiply the image size by 255: allocate
        // fallibly instead of aborting the process.
        let mut data: Vec<i32> = Vec::new();
        let mut data64: Vec<i64> = Vec::new();
        let reserved = if wide_out {
            data64.try_reserve_exact(max)
        } else {
            data.try_reserve_exact(max)
        };
        if reserved.is_err() {
            p_manager.emit(
                event::EventKind::Error,
                "Not enough memory to apply the palette in opj_jp2_apply_pclr().",
            );
            return false;
        }
        if map.mtyp == 0 {
            if src.is_wide() {
                data64.extend_from_slice(&src.data64_storage[..max]);
            } else {
                data.extend_from_slice(&src.data_storage[..max]);
            }
        } else {
            let pcol = map.pcol as usize;
            // Signed palette columns hold `channel_size`-bit two's-complement
            // values (zero-padded to whole bytes in the box). C copies the raw
            // bits, so a signed 8-bit entry 0xFF came out as 255 instead of
            // -1, outside the range of the signed component it produces.
            let size = u32::from(channel_size[pcol]).min(64);
            let ext = if channel_sign[pcol] != 0 { 64 - size } else { 0 };
            let value = |k: i64| -> i64 {
                // Wide indices may exceed usize on 32-bit targets.
                let k = k.clamp(0, top_k as i64) as usize;
                ((entries[k * nr_channels + pcol] << ext) as i64) >> ext
            };
            if src.is_wide() {
                let idx = src.data64_storage[..max].iter().map(|&k| value(k));
                if wide_out {
                    data64.extend(idx);
                } else {
                    data.extend(idx.map(|v| v as i32));
                }
            } else {
                let idx = src.data_storage[..max].iter().map(|&k| value(i64::from(k)));
                if wide_out {
                    data64.extend(idx);
                } else {
                    data.extend(idx.map(|v| v as i32));
                }
            }
        }
        new_components.push(openjpeg::opj_image_comp {
            dx: src.dx,
            dy: src.dy,
            w: src.w,
            h: src.h,
            x0: src.x0,
            y0: src.y0,
            prec,
            bpp: src.bpp,
            sgnd,
            resno_decoded: src.resno_decoded,
            factor: src.factor,
            data_storage: data,
            data64_storage: data64,
            alpha: src.alpha,
        });
    }

    image.numcomps = new_components.len() as u32;
    image.comps_storage = new_components;

    true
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
        // I.5.3.4: Bi signals bit depths of 1 to 38 bits.
        if jp2_pclr.channel_size_storage[i] > 38 {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid PCLR box: palette column wider than 38 bits",
            );
            return false;
        }
        jp2_pclr.channel_sign_storage[i] = if (l_value & 0x80) != 0 { 1 } else { 0 };
    }

    let mut idx = 0usize;
    for _ in 0..nr_entries {
        for i in 0..nr_channels as usize {
            // Each entry takes ceil(B / 8) bytes (B <= 38, I.5.3.4). C caps
            // the read at 4 bytes, misparsing every later entry of a palette
            // with a 33..=38-bit column.
            let bytes_to_read = (jp2_pclr.channel_size_storage[i] as u32 + 7) >> 3;
            if offset as u32 + bytes_to_read > p_pclr_header_size {
                return false;
            }
            let mut l_value = 0u64;
            for &b in &p_pclr_header_data[offset..offset + bytes_to_read as usize] {
                l_value = (l_value << 8) | u64::from(b);
            }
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
    // One entry per output channel, as many as the box holds (ISO 15444-1
    // I.5.3.5). C reads only NPC entries and so drops direct-mapped channels
    // that follow the palette columns. At most 16384 output channels (the
    // codestream component limit) are accepted.
    let nr_entries = (p_cmap_header_size / 4) as usize;
    if nr_entries > 16384 {
        p_manager.emit(event::EventKind::Error, "Too many CMAP entries.");
        return false;
    }

    pclr.cmap_storage
        .resize(nr_entries, opj_jp2_cmap_comp::default());

    let mut offset = 0usize;
    for i in 0..nr_entries {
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
    let Some(cdef) = color.jp2_cdef.as_mut() else {
        return;
    };
    // `n` always equals `info_storage.len()` for boxes read by
    // `opj_jp2_read_cdef`; `min` keeps the loop in bounds regardless.
    let n = (cdef.n as usize).min(cdef.info_storage.len());
    let numcomps = image.numcomps.min(image.comps_storage.len() as u32);

    for i in 0..n {
        let asoc = cdef.info_storage[i].asoc;
        let cn = cdef.info_storage[i].cn;

        if cn as u32 >= numcomps {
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
        if acn as u32 >= numcomps {
            manager.emit(
                event::EventKind::Warning,
                "opj_jp2_apply_cdef: acn >= numcomps",
            );
            continue;
        }

        // The channel type travels with its plane. Writing it after the swap
        // would overwrite the type of the plane displaced from acn.
        image.comps_storage[cn as usize].alpha = cdef.info_storage[i].typ;
        if cn != acn && cdef.info_storage[i].typ == 0 {
            image.comps_storage.swap(cn as usize, acn as usize);

            for j in (i + 1)..n {
                if cdef.info_storage[j].cn == cn {
                    cdef.info_storage[j].cn = acn;
                } else if cdef.info_storage[j].cn == acn {
                    cdef.info_storage[j].cn = cn;
                }
            }
        }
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
    } else if jp2.meth == 3 {
        // JPX "Any ICC" method (T.801 M.11.7.2): an ICC profile of any
        // class, exposed like the restricted ICC method.
        let icc_len = p_colr_header_size - 3;
        jp2.color.icc_profile_len = icc_len;
        jp2.color.icc_profile_storage =
            p_colr_header_data[offset..offset + icc_len as usize].to_vec();
        jp2.color.jp2_has_colr = 1;
    } else if jp2.meth > 3 {
        p_manager.emit(
            event::EventKind::Info,
            "COLR BOX meth value is not regular; ignoring Colour Specification box.",
        );
    }

    true
}

impl opj_jp2 {
    /// Codestream component index of each channel the palette step of
    /// [`Self::apply_color_postprocessing`] will produce, or `None` if no
    /// palette will be applied (no PCLR+CMAP, PCLR/CMAP/CDEF ignored, or a
    /// component subset selected). Indices are as read from the CMAP box and
    /// not validated here.
    pub(crate) fn palette_component_map(&self) -> Option<Vec<u16>> {
        if self.ignore_pclr_cmap_cdef
            || self
                .j2k
                .as_ref()
                .is_some_and(|j2k| j2k.m_specific_param.m_decoder.m_numcomps_to_decode != 0)
        {
            return None;
        }
        let pclr = self.color.jp2_pclr.as_ref()?;
        let n = usize::from(pclr.nr_channels);
        if pclr.cmap_storage.len() < n || n == 0 {
            return None;
        }
        Some(pclr.cmap_storage.iter().map(|m| m.cmp).collect())
    }

    /// Original C function: `opj_jp2_apply_color_postprocessing` (openjpeg/src/lib/openjp2/jp2.c:1597).
    pub fn apply_color_postprocessing(
        &mut self,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        if jp2
            .j2k
            .as_ref()
            .is_some_and(|j2k| j2k.m_specific_param.m_decoder.m_numcomps_to_decode != 0)
        {
            // Bypass all JP2 component transforms: the image only holds the
            // caller-selected subset of components, so CMAP/CDEF component
            // indices no longer refer to the right planes (C does the same).
            return true;
        }
        if !jp2.ignore_pclr_cmap_cdef {
            if !opj_jp2_check_color(p_image, &mut jp2.color, p_manager) {
                return false;
            }

            if let Some(pclr) = jp2.color.jp2_pclr.as_ref() {
                if pclr.cmap_storage.is_empty() {
                    jp2.color.jp2_pclr.take();
                } else {
                    if let Some(j2k) = jp2.j2k.as_mut() {
                        let dec = &mut j2k.m_cp.m_specific_param.m_dec;
                        let limit = dec.m_max_memory;
                        if limit != 0 && palette_peak_bytes(p_image, pclr).is_some_and(|need| need > limit) {
                            dec.m_memory_limit_hit = true;
                            p_manager.emit(event::EventKind::Error, "Palette expansion exceeds the decoder memory limit.");
                            return false;
                        }
                    }
                    let ok = opj_jp2_apply_pclr(p_image, &mut jp2.color, p_manager);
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
        let p_stream: &mut dyn cio::CodecStream = match jp2.fragment_stream.as_mut() {
            Some(s) => s,
            None => p_stream,
        };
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
            let Some(size) = l_jp2h_size.checked_add(l_writers[i as usize].m_size) else {
                p_manager.emit(event::EventKind::Error, "JP2 Header box too large");
                l_result = false;
                break;
            };
            l_jp2h_size = size;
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
        // The 8-byte box header reserved by `skip_jp2c` can only hold a
        // 32-bit LBox. C truncates the length of a >= 4 GiB codestream box and
        // writes a corrupt file; fail instead.
        let Some(l_box_len) = j2k_codestream_exit
            .checked_sub(jp2.j2k_codestream_offset)
            .and_then(|len| u32::try_from(len).ok())
        else {
            p_manager.emit(
                event::EventKind::Error,
                "Codestream too large for a JP2 contiguous codestream box (4 GiB limit)",
            );
            return false;
        };
        cio::opj_write_bytes_be_buf(&mut l_data_header[..], l_box_len, 4);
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
    /// # Invariants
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
        if image.numcomps < 1 || image.numcomps > 16384 {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid number of components specified while setting up JP2 encoder",
            );
            return false;
        }
        let Some(comps) = image.comps_storage.get(..image.numcomps as usize) else {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid number of components specified while setting up JP2 encoder",
            );
            return false;
        };
        // IHDR/BPCC store `prec - 1` in 7 bits; C underflows for prec == 0.
        if comps
            .iter()
            .any(|c| c.prec == 0 || c.prec > 38 || c.sgnd > 1)
        {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid component precision specified while setting up JP2 encoder",
            );
            return false;
        }
        let (Some(h), Some(w)) = (
            image.y1.checked_sub(image.y0),
            image.x1.checked_sub(image.x0),
        ) else {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid image area specified while setting up JP2 encoder",
            );
            return false;
        };
        if image.icc_profile_len as usize > image.icc_profile_storage.len() {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid ICC profile length specified while setting up JP2 encoder",
            );
            return false;
        }

        // A repeated setup must not keep CDEF / ICC data from an earlier one.
        jp2.color = opj_jp2_color::default();

        let Some(j2k) = jp2.j2k.as_mut() else {
            return false;
        };
        if !j2k.setup_encoder(parameters, image, p_manager) {
            return false;
        }

        jp2.brand = JP2_JP2;
        jp2.minversion = 0;
        jp2.numcl = 1;
        jp2.cl_storage = vec![JP2_JP2];
        // An HTJ2K codestream (HT code-blocks) makes a JPH file: brand and
        // compatibility 'jph ' (ITU-T T.814 D.3).
        if (parameters.mode & 0x40) != 0 {
            jp2.brand = 0x6a70_6820;
            jp2.cl_storage = vec![0x6a70_6820];
        }

        jp2.numcomps = image.numcomps;
        jp2.comps_storage
            .resize(jp2.numcomps as usize, opj_jp2_comps::default());

        jp2.h = h;
        jp2.w = w;
        let depth_0 = comps[0].prec - 1;
        let sign = comps[0].sgnd;
        jp2.bpc = depth_0 + (sign << 7);
        // IHDR BPC may only carry a single value when depth *and* sign agree
        // for all components (ISO 15444-1 I.5.3.1). C compares the depth only,
        // so a mixed-signedness image got a BPC claiming one sign for all
        // components and no BPCC box.
        if comps[1..]
            .iter()
            .any(|c| c.prec - 1 != depth_0 || c.sgnd != sign)
        {
            jp2.bpc = 255;
        }
        jp2.c = 7;
        jp2.unk_c = 0;
        jp2.ipr = 0;

        for (jp2_comp, comp) in jp2.comps_storage.iter_mut().zip(comps) {
            jp2_comp.bpcc = comp.prec - 1 + (comp.sgnd << 7);
        }

        if image.icc_profile_len != 0 {
            jp2.meth = 2;
            jp2.enumcs = 0;
            jp2.color.icc_profile_len = image.icc_profile_len;
            jp2.color.icc_profile_storage =
                image.icc_profile_storage[..image.icc_profile_len as usize].to_vec();
        } else {
            jp2.meth = 1;
            // C leaves `enumcs` at its previous value (0 for a fresh codec)
            // for other colour spaces; reset it so a repeated setup cannot
            // write a stale value.
            jp2.enumcs = 0;
            if image.color_space == openjpeg::opj_color_space::Srgb {
                jp2.enumcs = 16;
            } else if image.color_space == openjpeg::opj_color_space::Gray {
                jp2.enumcs = 17;
            } else if image.color_space == openjpeg::opj_color_space::Sycc {
                jp2.enumcs = 18;
            } else if image.color_space == openjpeg::opj_color_space::EycC {
                jp2.enumcs = 24;
            } else if image.color_space == openjpeg::opj_color_space::Cmyk {
                jp2.enumcs = 12;
            }
        }

        let mut alpha_count = 0u32;
        let mut alpha_channel = 0u32;
        for (i, comp) in comps.iter().enumerate() {
            if comp.alpha != 0 {
                alpha_count += 1;
                alpha_channel = i as u32;
            }
        }
        let mut color_channels = 0u32;
        if alpha_count == 1 {
            match jp2.enumcs {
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
            for (i, (info, comp)) in cdef.info_storage.iter_mut().zip(comps).enumerate() {
                let i = i as u32;
                info.cn = i as u16;
                if i < color_channels {
                    info.typ = 0;
                    info.asoc = (i + 1) as u16;
                } else if comp.alpha != 0 {
                    info.typ = 1;
                    info.asoc = 0;
                } else {
                    info.typ = 65535;
                    info.asoc = 65535;
                }
            }
            jp2.color.jp2_cdef = Some(cdef);
        }

        jp2.precedence = 0;
        jp2.approx = 0;
        jp2.jpip_on = parameters.jpip_on;
        true
    }

    /// Original C function: `opj_jp2_encode` (openjpeg/src/lib/openjp2/jp2.c:2101).
    pub fn encode(
        &mut self,
        stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let jp2 = self;
        let j2k = jp2.j2k.as_mut().unwrap().as_mut();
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
        let Some(j2k) = jp2.j2k.as_deref_mut() else {
            return false;
        };
        // Reject before queueing the jp2c box writer (j2k re-checks).
        if !j2k.encoder_phase_is(&[j2k::EncoderPhase::Encoded, j2k::EncoderPhase::TilesWritten]) {
            p_manager.emit(event::EventKind::Error, "opj_end_compress() called out of order");
            return false;
        }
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
            // Missing component metadata (no `setup_encoder`) is invalid too.
            if jp2.comps_storage.get(i).is_none_or(|c| (c.bpcc & 0x7f) >= 38) {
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
        // JPX: codestreams (Contiguous Codestream and Fragment Table boxes)
        // passed so far, and whether a Compositing Layer Header box was read.
        let mut cs_seen = 0u32;
        let mut jplh_seen = false;
        // Called again by end_decompress for the boxes after the codestream
        // (JP2_STATE_UNKNOWN sets every state bit, so test it on entry).
        let before_cs = (jp2.jp2_state & JP2_STATE_CODESTREAM) == 0;

        while let Some(box_header) = opj_jp2_read_boxhdr(stream, p_manager) {
            let box_ = box_header.box_;
            let header_bytes_read = box_header.bytes_read;
            if box_.type_ == JP2_JP2C {
                if (jp2.jp2_state & JP2_STATE_HEADER) != 0 {
                    // A Fragment Table box before it gives the codestream.
                    if !jp2.fragments.is_empty() {
                        jp2.jp2_state |= JP2_STATE_CODESTREAM;
                        return jp2.assemble_fragments(stream, p_manager);
                    }
                    if cs_seen < jp2.jpx.codestream {
                        // JPX: not the requested codestream (M.11.3 numbering).
                        cs_seen += 1;
                        if !opj_jp2_skip(stream, box_.length.saturating_sub(header_bytes_read)) {
                            break;
                        }
                        continue;
                    }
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
            // (Not after the codestream: end_decompress reads the trailing
            // boxes with this procedure too.)
            if matches!(box_.type_, JP2_FTBL | JPX_RREQ | JPX_DTBL | JPX_JPLH)
                && (box_.type_ != JP2_FTBL || jp2.fragments.is_empty())
                && (jp2.jp2_state & JP2_STATE_FILE_TYPE) != 0
                && before_cs
            {
                let skip = match box_.type_ {
                    JP2_FTBL => {
                        cs_seen += 1;
                        cs_seen <= jp2.jpx.codestream
                    }
                    JPX_JPLH => jplh_seen,
                    _ => false,
                };
                if skip {
                    if !opj_jp2_skip(stream, l_current_data_size) {
                        break;
                    }
                    continue;
                }
                if l_current_data_size as i64 > stream.remaining().unwrap_or(0) as i64 {
                    p_manager.emit(event::EventKind::Error, "Invalid box size for remaining stream data");
                    return false;
                }
                let mut body = vec![0u8; l_current_data_size as usize];
                if stream.read_exact(&mut body).is_err() {
                    return false;
                }
                match box_.type_ {
                    JP2_FTBL => {
                        if !jp2.read_ftbl(&body, p_manager) {
                            return false;
                        }
                    }
                    JPX_RREQ => match parse_rreq(&body) {
                        Some(r) => jp2.jpx.rreq = Some(r),
                        None => p_manager.emit(event::EventKind::Warning, "Malformed JPX Reader Requirements box: ignored"),
                    },
                    JPX_DTBL => jp2.read_dtbl(&body, p_manager),
                    _ => {
                        jplh_seen = true;
                        if !jp2.read_jplh(&body, p_manager) {
                            return false;
                        }
                    }
                }
                continue;
            }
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
                        if !opj_jp2_skip(stream, l_current_data_size) {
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
                if !opj_jp2_skip(stream, l_current_data_size) {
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

        if !jp2.fragments.is_empty() && (jp2.jp2_state & JP2_STATE_HEADER) != 0 && before_cs {
            jp2.jp2_state |= JP2_STATE_CODESTREAM;
            return jp2.assemble_fragments(stream, p_manager);
        }
        if jp2.jpx.codestream > 0 && before_cs {
            p_manager.emit(
                event::EventKind::Error,
                &format!(
                    "Codestream {} requested, the file has {cs_seen} codestream(s)",
                    jp2.jpx.codestream
                ),
            );
            return false;
        }
        true
    }

    /// Data Reference box (T.801 M.11.2): the URLs of its Data Entry URL
    /// boxes (T.800 I.7.3.2), kept for messages only.
    fn read_dtbl(&mut self, body: &[u8], p_manager: &mut dyn event::EventReporter) {
        let Some(n) = body.get(..2).map(|b| usize::from(u16::from_be_bytes([b[0], b[1]]))) else {
            p_manager.emit(event::EventKind::Warning, "Malformed JPX Data Reference box: ignored");
            return;
        };
        let urls: Vec<String> = sub_boxes(&body[2..])
            .into_iter()
            .filter(|(t, d)| *t == JP2_URL && d.len() >= 4)
            .map(|(_, d)| {
                let s = &d[4..];
                let s = s.split(|&b| b == 0).next().unwrap_or(&[]);
                String::from_utf8_lossy(s).into_owned()
            })
            .collect();
        if urls.len() != n {
            p_manager.emit(event::EventKind::Warning, "JPX Data Reference box entry count mismatch");
        }
        self.jpx.urls = urls;
    }

    /// Compositing Layer Header box of the first compositing layer (T.801
    /// M.11.7): its Channel Definition box (M.11.7.5) or Opacity box
    /// (M.11.7.6) gives the channel roles; they replace those of the JP2
    /// Header box.
    fn read_jplh(&mut self, body: &[u8], p_manager: &mut dyn event::EventReporter) -> bool {
        // M.11.7.7: registration may follow the channel boxes. Without
        // CREG the first layer uses codestream 0. A layer assembled from
        // several codestreams has no single-stream channel assignment.
        let children = sub_boxes(body);
        let stream = match children.iter().find(|(ty, _)| *ty == JPX_CREG) {
            None => 0,
            Some((_, d)) if d.len() == 10 => u32::from(u16::from_be_bytes([d[4], d[5]])),
            Some(_) => return true,
        };
        if stream != self.jpx.codestream {
            return true;
        }
        for (ty, d) in children {
            match ty {
                JP2_CDEF => {
                    let saved = self.color.jp2_cdef.take();
                    let mut d = d.to_vec();
                    if !opj_jp2_read_cdef(self, &mut d, p_manager) {
                        self.color.jp2_cdef = saved;
                        return false;
                    }
                }
                JPX_OPCT => {
                    let Some(&otyp) = d.first() else {
                        p_manager.emit(event::EventKind::Error, "Malformed JPX Opacity box");
                        return false;
                    };
                    let nch = match self.color.jp2_pclr.as_ref() {
                        Some(p) if !p.cmap_storage.is_empty() => p.cmap_storage.len() as u32,
                        _ => self.numcomps,
                    };
                    match otyp {
                        0 | 1 if d.len() == 1 && nch >= 1 => {
                            // Table M.33: colour channels with association
                            // i + 1, then an opacity channel (Otyp 0) or a
                            // premultiplied opacity channel (Otyp 1).
                            let n = nch as usize;
                            let mut cdef = Box::new(opj_jp2_cdef::default());
                            cdef.info_storage = (0..n)
                                .map(|i| opj_jp2_cdef_info {
                                    cn: i as u16,
                                    typ: if i + 1 == n { u16::from(otyp) + 1 } else { 0 },
                                    asoc: if i + 1 == n { 0 } else { i as u16 + 1 },
                                })
                                .collect();
                            cdef.n = n as u16;
                            self.color.jp2_cdef = Some(cdef);
                        }
                        2 => {
                            // Chroma key: NCH, then each CV_i padded to whole
                            // bytes by the channel depth (sign-extended).
                            let n = usize::from(*d.get(1).unwrap_or(&0));
                            let mut pos = 2usize;
                            let mut key = Vec::with_capacity(n);
                            for i in 0..n {
                                let (depth, signed) = self.channel_depth(i);
                                let bytes = depth.div_ceil(8).max(1) as usize;
                                let Some(b) = d.get(pos..pos + bytes) else {
                                    p_manager.emit(event::EventKind::Error, "Malformed JPX Opacity box");
                                    return false;
                                };
                                pos += bytes;
                                let raw = b.iter().fold(0u64, |a, &x| a << 8 | u64::from(x));
                                let v = if signed && bytes < 8 {
                                    let sh = 64 - 8 * bytes as u32;
                                    ((raw << sh) as i64) >> sh
                                } else {
                                    raw as i64
                                };
                                key.push(v);
                            }
                            if n == 0 || n as u32 != nch || pos != d.len() {
                                p_manager.emit(event::EventKind::Error, "Malformed JPX Opacity box");
                                return false;
                            }
                            // OPCT replaces the inherited JP2 channel roles,
                            // including any alpha channel and colour swaps.
                            self.color.jp2_cdef = None;
                            self.jpx.chroma_key = Some(key);
                        }
                        _ => {
                            p_manager.emit(event::EventKind::Error, "Malformed JPX Opacity box");
                            return false;
                        }
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// CMAP chooses either a palette column or a direct codestream component.
    fn channel_depth(&self, mut i: usize) -> (u32, bool) {
        if let Some(p) = self.color.jp2_pclr.as_ref() {
            if let Some(map) = p.cmap_storage.get(i) {
                if map.mtyp == 1 {
                    let col = usize::from(map.pcol);
                    let depth = p.channel_size_storage.get(col).copied().unwrap_or(8);
                    let sign = p.channel_sign_storage.get(col).copied().unwrap_or(0);
                    return (u32::from(depth), sign != 0);
                }
                i = usize::from(map.cmp);
            }
        }
        let bpcc = if self.bpc == 255 {
            self.comps_storage.get(i).map_or(7, |c| c.bpcc)
        } else {
            self.bpc
        };
        ((bpcc & 0x7f) + 1, bpcc & 0x80 != 0)
    }

    /// Parse a Fragment Table box (T.801 M.11.3): its Fragment List box
    /// (M.11.3.1, Table M.21) gives the fragments of the codestream as
    /// (offset, length, data reference) triples. Fragments in other files
    /// (data reference > 0) are read only from local files the caller
    /// supplied for that data reference (`JpxState::data_refs`).
    fn read_ftbl(&mut self, body: &[u8], p_manager: &mut dyn event::EventReporter) -> bool {
        for (ty, d) in sub_boxes(body) {
            if ty == JP2_FLST {
                if d.len() < 2 {
                    break;
                }
                let nf = usize::from(u16::from_be_bytes([d[0], d[1]]));
                if nf == 0 || d.len() != 2 + 14 * nf {
                    break;
                }
                let mut frags = Vec::new();
                for k in 0..nf {
                    let e = &d[2 + 14 * k..2 + 14 * (k + 1)];
                    let off = u64::from_be_bytes([e[0], e[1], e[2], e[3], e[4], e[5], e[6], e[7]]);
                    let flen = u32::from_be_bytes([e[8], e[9], e[10], e[11]]);
                    let dr = u16::from_be_bytes([e[12], e[13]]);
                    frags.push((off, flen, dr));
                }
                self.fragments = frags;
                return true;
            }
        }
        p_manager.emit(event::EventKind::Error, "Malformed JPX Fragment Table box");
        false
    }

    /// Read the fragments of the first codestream into memory; the J2K
    /// decoder reads from them.
    fn assemble_fragments(
        &mut self,
        stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let end = stream.seek(SeekFrom::End(0)).unwrap_or(0);
        let total: u64 = self.fragments.iter().map(|&(_, l, _)| u64::from(l)).sum();
        let local: u64 = self.fragments.iter().filter(|f| f.2 == 0).map(|&(_, l, _)| u64::from(l)).sum();
        // External files: every data reference used must have been given a
        // local path by the caller (URLs in the file are never followed).
        let mut files: Vec<(u16, std::fs::File, u64)> = Vec::new();
        for &(_, _, dr) in &self.fragments {
            if dr == 0 || files.iter().any(|f| f.0 == dr) {
                continue;
            }
            let url = self.jpx.urls.get(usize::from(dr) - 1).map_or(String::new(), |u| format!(" ({u})"));
            let Some((_, path)) = self.jpx.data_refs.iter().find(|(i, _)| *i == dr) else {
                p_manager.emit(
                    event::EventKind::Error,
                    &format!(
                        "JPX codestream fragments in another file: data reference {dr}{url}; supply a local file for it (Decoder::data_reference)"
                    ),
                );
                return false;
            };
            match std::fs::File::open(path).and_then(|f| {
                let len = f.metadata()?.len();
                Ok((f, len))
            }) {
                Ok((f, len)) => files.push((dr, f, len)),
                Err(e) => {
                    p_manager.emit(
                        event::EventKind::Error,
                        &format!("Cannot open the file for JPX data reference {dr}: {e}"),
                    );
                    return false;
                }
            }
        }
        // Validate every range before reserving the assembled stream.
        let in_bounds = self.fragments.iter().all(|&(off, len, dr)| {
            let size = if dr == 0 {
                Some(end)
            } else {
                files.iter().find(|f| f.0 == dr).map(|f| f.2)
            };
            size.is_some_and(|size| off.checked_add(u64::from(len)).is_some_and(|e| e <= size))
        });
        if local > end || !in_bounds {
            p_manager.emit(event::EventKind::Error, "JPX codestream fragment outside its file");
            return false;
        }
        let mut data = Vec::new();
        if self.jpx.max_bytes.is_some_and(|limit| total > limit)
            || !usize::try_from(total).is_ok_and(|n| data.try_reserve_exact(n).is_ok())
        {
            if let Some(j2k) = self.j2k.as_mut() {
                j2k.m_cp.m_specific_param.m_dec.m_memory_limit_hit = true;
            }
            p_manager.emit(event::EventKind::Error, "Insufficient memory for JPX codestream fragments");
            return false;
        }
        for &(off, len, dr) in &self.fragments {
            let start = data.len();
            // The total was checked and reserved above, including on 32-bit hosts.
            data.resize(start + len as usize, 0);
            let ok = if dr == 0 {
                stream.seek(SeekFrom::Start(off)).is_ok()
                    && stream.read_exact(&mut data[start..]).is_ok()
            } else {
                let Some((_, f, _)) = files.iter_mut().find(|f| f.0 == dr) else {
                    return false;
                };
                f.seek(SeekFrom::Start(off)).is_ok()
                    && f.read_exact(&mut data[start..]).is_ok()
            };
            if !ok {
                p_manager.emit(event::EventKind::Error, "JPX codestream fragment outside its file");
                return false;
            }
        }
        self.fragment_stream = Some(std::io::Cursor::new(data));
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

        // C evaluates `l_result = l_result && proc(...)`: once a procedure
        // fails, the remaining ones are *not* run (but the list is emptied).
        for mut procedure in p_procedure_list.procedures.drain(..) {
            if result.is_ok() && procedure.run(jp2, stream, p_manager).is_err() {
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
        // Check the sequence before any JP2 box is written (the J2K codec
        // re-checks and records the phase).
        let Some(j2k) = jp2.j2k.as_deref() else {
            return false;
        };
        if !j2k.encoder_phase_is(&[j2k::EncoderPhase::Setup]) {
            p_manager.emit(
                event::EventKind::Error,
                "opj_start_compress() called out of order",
            );
            return false;
        }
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
        let p_stream: &mut dyn cio::CodecStream = match jp2.fragment_stream.as_mut() {
            Some(s) => s,
            None => p_stream,
        };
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
        let p_stream: &mut dyn cio::CodecStream = match p_jp2.fragment_stream.as_mut() {
            Some(s) => s,
            None => p_stream,
        };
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
        let p_stream: &mut dyn cio::CodecStream = match p_jp2.fragment_stream.as_mut() {
            Some(s) => s,
            None => p_stream,
        };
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
        p_start_x: i64,
        p_start_y: i64,
        p_end_x: i64,
        p_end_y: i64,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_jp2 = self;
        let j2k = p_jp2.j2k.as_mut().unwrap().as_mut();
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
        let p_stream: &mut dyn cio::CodecStream = match p_jp2.fragment_stream.as_mut() {
            Some(s) => s,
            None => p_stream,
        };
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

#[cfg(test)]
mod hardening_tests {
    use super::*;
    use std::io::Cursor;

    fn image_1comp(w: u32, h: u32, data: Vec<i32>) -> openjpeg::opj_image {
        openjpeg::opj_image {
            x1: w,
            y1: h,
            numcomps: 1,
            comps_storage: vec![openjpeg::opj_image_comp {
                w,
                h,
                dx: 1,
                dy: 1,
                prec: 8,
                data_storage: data,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn repeated_setup_encoder_drops_stale_color() {
        let mut jp2 = opj_jp2::create(false).unwrap();
        let mut params = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut params);
        params.numresolution = 1;
        let mut img = image_1comp(8, 8, vec![0; 64]);
        img.icc_profile_storage = vec![1; 16];
        img.icc_profile_len = 16;
        let mut mgr = event::NoopEventReporter;
        assert!(jp2.setup_encoder(&mut params, &img, &mut mgr));
        assert_eq!(jp2.color.icc_profile_len, 16);
        jp2.color.jp2_cdef = Some(Box::default());

        let img = image_1comp(8, 8, vec![0; 64]);
        assert!(jp2.setup_encoder(&mut params, &img, &mut mgr));
        assert_eq!(jp2.color.icc_profile_len, 0);
        assert!(jp2.color.icc_profile_storage.is_empty());
        assert!(jp2.color.jp2_cdef.is_none());
    }

    #[test]
    fn setup_encoder_bpc_and_enumcs() {
        let mut params = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut params);
        params.numresolution = 1;
        let mut mgr = event::NoopEventReporter;

        // Same depth, different sign: BPC must be 255 (BPCC box written).
        let mut img = image_1comp(8, 8, vec![0; 64]);
        let mut c1 = img.comps_storage[0].clone();
        c1.sgnd = 1;
        img.comps_storage.push(c1);
        img.numcomps = 2;
        let mut jp2 = opj_jp2::create(false).unwrap();
        assert!(jp2.setup_encoder(&mut params, &img, &mut mgr));
        assert_eq!(jp2.bpc, 255);
        assert_eq!(jp2.comps_storage[1].bpcc, 7 | 0x80);

        // A repeated setup with an unnamed colour space must not keep the
        // previous enumcs.
        let mut jp2 = opj_jp2::create(false).unwrap();
        let mut img = image_1comp(8, 8, vec![0; 64]);
        img.color_space = openjpeg::opj_color_space::Gray;
        assert!(jp2.setup_encoder(&mut params, &img, &mut mgr));
        assert_eq!((jp2.bpc, jp2.enumcs), (7, 17));
        img.color_space = openjpeg::opj_color_space::Unknown;
        assert!(jp2.setup_encoder(&mut params, &img, &mut mgr));
        assert_eq!(jp2.enumcs, 0);
    }

    fn palette(cmap: Vec<opj_jp2_cmap_comp>, entries: Vec<u32>) -> opj_jp2_color {
        let nr_channels = cmap.len() as u8;
        opj_jp2_color {
            jp2_pclr: Some(Box::new(opj_jp2_pclr {
                nr_entries: (entries.len() / nr_channels.max(1) as usize) as u16,
                nr_channels,
                channel_size_storage: vec![8; nr_channels as usize],
                channel_sign_storage: vec![0; nr_channels as usize],
                entries_storage: entries.into_iter().map(u64::from).collect(),
                cmap_storage: cmap,
            })),
            ..Default::default()
        }
    }

    #[test]
    fn apply_pclr_clamps_indices_and_rejects_bad_state() {
        let mut ev = event::NoopEventReporter;
        let map = |cmp, mtyp, pcol| opj_jp2_cmap_comp { cmp, mtyp, pcol };
        // Indices outside [0, nr_entries) are clamped, like C.
        let mut image = image_1comp(4, 1, vec![-5, 0, 1, 99]);
        let mut color = palette(vec![map(0, 1, 0), map(0, 1, 1)], vec![1, 2, 3, 4]);
        assert!(opj_jp2_apply_pclr(&mut image, &mut color, &mut ev));
        assert_eq!(image.numcomps, 2);
        assert_eq!(image.comps_storage[0].data_storage, vec![1, 1, 3, 3]);
        assert_eq!(image.comps_storage[1].data_storage, vec![2, 2, 4, 4]);

        // Out-of-range component / palette column, short component data,
        // truncated palette: all errors, no panic.
        for (cmap, entries, data) in [
            (vec![map(3, 1, 0)], vec![1, 2], vec![0; 4]),
            (vec![map(0, 1, 1)], vec![1, 2], vec![0; 4]),
            (vec![map(0, 0, 1)], vec![1, 2], vec![0; 4]),
            (vec![map(0, 1, 0)], vec![1, 2], vec![0; 3]),
            (vec![map(0, 1, 0), map(0, 1, 1)], vec![1], vec![0; 4]),
        ] {
            let mut image = image_1comp(4, 1, data);
            let mut color = palette(cmap, entries);
            if let Some(p) = color.jp2_pclr.as_mut() {
                p.nr_entries = p.nr_entries.max(1);
            }
            assert!(!opj_jp2_apply_pclr(&mut image, &mut color, &mut ev));
        }

        // Signed columns are sign-extended from their bit depth.
        let mut image = image_1comp(3, 1, vec![0, 1, 2]);
        let mut color = palette(
            vec![map(0, 1, 0), map(0, 1, 1)],
            vec![0x7f, 0x7f, 0x80, 0x80, 0xff, 0xff],
        );
        color.jp2_pclr.as_mut().unwrap().channel_sign_storage[1] = 1;
        assert!(opj_jp2_apply_pclr(&mut image, &mut color, &mut ev));
        assert_eq!(image.comps_storage[0].data_storage, vec![127, 128, 255]);
        assert_eq!(image.comps_storage[1].data_storage, vec![127, -128, -1]);
        assert_eq!(image.comps_storage[1].sgnd, 1);
    }

    #[test]
    fn cmap_entries_beyond_palette_columns_are_direct_channels() {
        let mut ev = event::NoopEventReporter;
        let mut jp2 = opj_jp2::default();
        // NPC = 2 (4-bit and 38-bit columns), 2 entries; the 38-bit entries
        // take 5 bytes each and are read whole.
        let mut pclr = vec![0, 2, 2, 3, 37];
        pclr.extend_from_slice(&[1, 0x20, 0, 0, 0, 9, 2, 0, 0, 0, 0, 7]);
        assert!(opj_jp2_read_pclr(&mut jp2, &mut pclr, &mut ev));
        assert_eq!(jp2.color.jp2_pclr.as_ref().unwrap().entries_storage, vec![1, 0x20_0000_0009, 2, 7]);
        // Palette column 0, then component 0 and component 1 used directly.
        let mut cmap = vec![0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0, 0];
        assert!(opj_jp2_read_cmap(&mut jp2, &mut cmap, &mut ev));
        assert_eq!(jp2.color.jp2_pclr.as_ref().unwrap().cmap_storage.len(), 3);
        // At most 16384 output channels.
        for (n, ok) in [(16385, false), (16384, true)] {
            let mut big = opj_jp2::default();
            big.color.jp2_pclr = jp2.color.jp2_pclr.clone();
            big.color.jp2_pclr.as_mut().unwrap().cmap_storage.clear();
            assert_eq!(opj_jp2_read_cmap(&mut big, &mut vec![0u8; 4 * n], &mut ev), ok);
        }

        let mut image = image_1comp(2, 1, vec![1, 0]);
        let mut second = image.comps_storage[0].clone();
        second.prec = 12;
        second.sgnd = 1;
        second.data_storage = vec![-5, 6];
        image.comps_storage.push(second);
        image.numcomps = 2;
        // Direct-mapped channels keep their component's precision and sign.
        assert!(opj_jp2_check_color(&mut image, &mut jp2.color, &mut ev));
        assert!(opj_jp2_apply_pclr(&mut image, &mut jp2.color, &mut ev));
        assert_eq!(image.numcomps, 3);
        let c = &image.comps_storage;
        assert_eq!((c[0].prec, c[0].sgnd, &c[0].data_storage[..]), (4, 0, &[2, 1][..]));
        assert_eq!((c[1].prec, c[1].sgnd, &c[1].data_storage[..]), (8, 0, &[1, 0][..]));
        assert_eq!((c[2].prec, c[2].sgnd, &c[2].data_storage[..]), (12, 1, &[-5, 6][..]));

        // A used 38-bit column produces a wide (i64) component.
        let pclr = jp2.color.jp2_pclr.as_mut().unwrap();
        pclr.cmap_storage.truncate(2);
        pclr.cmap_storage[1] = opj_jp2_cmap_comp { cmp: 0, mtyp: 1, pcol: 1 };
        let mut image = image_1comp(2, 1, vec![1, 0]);
        assert!(opj_jp2_apply_pclr(&mut image, &mut jp2.color, &mut ev));
        let c = &image.comps_storage;
        assert_eq!((c[1].prec, c[1].data_storage.len()), (38, 0));
        assert_eq!(c[1].data64_storage, vec![7, 0x20_0000_0009]);

        // Columns wider than 38 bits are rejected (I.5.3.4).
        let mut bad = opj_jp2::default();
        assert!(!opj_jp2_read_pclr(&mut bad, &mut [0, 1, 1, 38, 0, 0, 0, 0, 0], &mut ev));
    }

    #[test]
    fn write_jp2c_rejects_box_over_4gib() {
        let mut ev = event::NoopEventReporter;
        let mut jp2 = opj_jp2::default();
        let mut stream = Cursor::new(vec![0u8; 16]);
        jp2.j2k_codestream_offset = 0;
        // Seeking past the end does not allocate.
        stream.set_position(1u64 << 32);
        assert!(!jp2.write_jp2c(&mut stream, &mut ev));
        assert_eq!(stream.get_ref()[..8], [0u8; 8]);
        stream.set_position(12);
        assert!(jp2.write_jp2c(&mut stream, &mut ev));
        assert_eq!(stream.get_ref()[..8], [0, 0, 0, 12, b'j', b'p', b'2', b'c']);
        assert_eq!(stream.position(), 12);
    }

    #[test]
    fn skip_and_remaining_past_end() {
        let mut stream = Cursor::new(vec![0u8; 10]);
        assert!(opj_jp2_skip(&mut stream, 4));
        assert!(!opj_jp2_skip(&mut stream, 100));
        assert_eq!(stream.position(), 10);
        stream.set_position(50);
        assert_eq!(cio::CodecStream::remaining(&mut stream).unwrap(), 0);
    }

    #[test]
    fn apply_cdef_ignores_out_of_range_entries() {
        let mut ev = event::NoopEventReporter;
        let mut image = image_1comp(1, 1, vec![7]);
        let mut color = opj_jp2_color {
            jp2_cdef: Some(Box::new(opj_jp2_cdef {
                n: 3,
                info_storage: vec![
                    opj_jp2_cdef_info {
                        cn: 9,
                        typ: 0,
                        asoc: 1,
                    },
                    opj_jp2_cdef_info {
                        cn: 0,
                        typ: 0,
                        asoc: 40,
                    },
                    opj_jp2_cdef_info {
                        cn: 0,
                        typ: 1,
                        asoc: 0,
                    },
                ],
            })),
            ..Default::default()
        };
        opj_jp2_apply_cdef(&mut image, &mut color, &mut ev);
        assert_eq!(image.comps_storage[0].alpha, 1);
        assert!(color.jp2_cdef.is_none());
    }
}
