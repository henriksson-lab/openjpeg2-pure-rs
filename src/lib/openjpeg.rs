//! Public OpenJPEG-style API surface (codec handles, parameters, encode/decode entry points).
//!
//! Translated from the OpenJPEG core module `openjpeg`.

use super::{cio, event, j2k, jp2};
use core::mem::size_of;
use core::ptr::{self, NonNull};
use std::io::Write;

// Translation scaffold for OpenJPEG core module `openjpeg`.

const OPJ_OFF: i32 = 0;
const OPJ_PROFILE_NONE: u16 = 0x0000;
const OPJ_PROFILE_PART2: u16 = 0x8000;
const OPJ_EXTENSION_MCT: u16 = 0x0100;
const OPJ_STD_RSIZ: i32 = 0;
const OPJ_COMP_PARAM_DEFAULT_CBLOCKW: i32 = 64;
const OPJ_COMP_PARAM_DEFAULT_CBLOCKH: i32 = 64;
const OPJ_COMP_PARAM_DEFAULT_NUMRESOLUTION: i32 = 6;
const OPJ_PATH_LEN: usize = 4096;
const OPJ_J2K_MAXRLVLS: usize = 33;
const OPJ_J2K_MAXBANDS: usize = 3 * OPJ_J2K_MAXRLVLS - 2;
const JPWL_MAX_NO_TILESPECS: usize = 16;
const JPWL_MAX_NO_PACKSPECS: usize = 16;
const JPWL_EXPECTED_COMPONENTS: i32 = 3;
const JPWL_MAXIMUM_TILES: i32 = 8192;

/// Owned codec payload selected by container/codec format.
#[derive(Default)]
pub(crate) enum CodecPayload {
    #[default]
    None,
    J2k(Box<j2k::opj_j2k>),
    Jp2(Box<jp2::opj_jp2>),
}

/// Top-level codec handle used by the public OpenJPEG-style wrapper API.
pub struct opj_codec_private {
    pub(crate) codec: CodecPayload,
    pub(crate) m_event_reporter: Box<dyn event::EventReporter>,
    pub(crate) is_decompressor: bool,
}

impl Default for opj_codec_private {
    fn default() -> Self {
        Self {
            codec: CodecPayload::None,
            m_event_reporter: Box::new(event::NoopEventReporter),
            is_decompressor: false,
        }
    }
}

/// Codec/container format used by the OpenJPEG-style constructor helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecFormat {
    /// Raw JPEG 2000 codestream.
    J2k,
    /// JP2/JPH container.
    Jp2,
}

/// Create a decompressor handle for the requested codec/container format.
pub fn opj_create_decompress(format: CodecFormat) -> Result<Box<opj_codec_private>, OpenJpegError> {
    let codec = match format {
        CodecFormat::J2k => CodecPayload::J2k(
            j2k::opj_j2k::create_decompress().ok_or(OpenJpegError::CodecCreation)?,
        ),
        CodecFormat::Jp2 => {
            CodecPayload::Jp2(jp2::opj_jp2::create(true).ok_or(OpenJpegError::CodecCreation)?)
        }
    };
    Ok(Box::new(opj_codec_private {
        codec,
        m_event_reporter: Box::new(event::NoopEventReporter),
        is_decompressor: true,
    }))
}

/// Create a compressor handle for the requested codec/container format.
pub fn opj_create_compress(format: CodecFormat) -> Result<Box<opj_codec_private>, OpenJpegError> {
    let codec = match format {
        CodecFormat::J2k => CodecPayload::J2k(j2k::opj_j2k::create_compress()),
        CodecFormat::Jp2 => {
            CodecPayload::Jp2(jp2::opj_jp2::create(false).ok_or(OpenJpegError::CodecCreation)?)
        }
    };
    Ok(Box::new(opj_codec_private {
        codec,
        m_event_reporter: Box::new(event::NoopEventReporter),
        is_decompressor: false,
    }))
}

/// Replace the event reporter attached to a codec handle.
pub fn opj_set_event_reporter<R>(p_codec: &mut opj_codec_private, reporter: R)
where
    R: event::EventReporter + 'static,
{
    p_codec.m_event_reporter = Box::new(reporter);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// Error cases returned by the safe OpenJPEG-style wrapper functions.
///
/// Marked `#[non_exhaustive]`: new failure cases may be added in minor
/// releases, so downstream `match`es need a wildcard arm.
pub enum OpenJpegError {
    CompressionFailed,
    DecodeAreaFailed,
    DecodeTileFailed,
    DecompressionFailed,
    DecodedComponentsFailed,
    DecodeFailed,
    EncodeFailed,
    ExtraOptionsFailed,
    InvalidMctInput,
    InvalidTileData,
    InvalidThreadCount,
    EncoderSetupFailed,
    HeaderReadFailed,
    MissingCodec,
    NotACompressor,
    NotADecompressor,
    TileHeaderReadFailed,
    ResolutionFactorFailed,
    ThreadSetupFailed,
    UnsupportedColorTransforms,
    WriteTileFailed,
    /// A codec object could not be constructed (facade).
    CodecCreation,
    /// `read_header` returned no image (facade).
    NoImage,
    /// The decode needed more working memory than the limit set with
    /// [`opj_set_decoder_memory_limit`] (not in C).
    MemoryLimitExceeded,
    /// The output stream could not be finalized into a byte buffer (facade).
    StreamFinalize,
    /// The container format could not be auto-detected from the leading bytes
    /// (facade, `Format::Auto`).
    UndetectableFormat,
    /// Decoded geometry did not match the caller's `ExpectedImage` (facade).
    DimensionMismatch,
    /// The caller-provided output buffer length is not exactly
    /// `width * height * channels` (facade, `decode_into_u8`).
    OutputBufferSize,
    /// The image has fewer components than the requested output format needs,
    /// or a component/channel index is out of range (facade).
    ComponentCountMismatch,
    /// A component's sub-sampled dimensions do not evenly divide the image
    /// dimensions, so nearest-neighbour packing is not well-defined (facade).
    UnsupportedSubsampling,
    /// A caller-supplied parameter is out of range (e.g. encode options such
    /// as the number of quality layers or rates, a thread count that does not
    /// fit the codec, or an invalid decode region) (facade).
    InvalidParameter,
    /// A caller-supplied image is internally inconsistent: component geometry
    /// that does not match the image grid, unsupported precision or
    /// sub-sampling, too many components, or sample values outside the
    /// declared precision (facade, encode path).
    InvalidImage,
    /// A buffer size derived from the image geometry overflows `usize`
    /// (facade).
    SizeOverflow,
}

impl core::fmt::Display for OpenJpegError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // The Debug name is a concise, stable description for each variant.
        write!(f, "{self:?}")
    }
}

impl std::error::Error for OpenJpegError {}

/// Tile-header information returned while incrementally reading a codestream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileHeader {
    pub tile_index: u32,
    pub data_size: u32,
    pub tile_x0: Option<i64>,
    pub tile_y0: Option<i64>,
    pub tile_x1: Option<i64>,
    pub tile_y1: Option<i64>,
    pub nb_comps: Option<u32>,
    pub should_go_on: bool,
}

/// Progression-order change record used by JPEG 2000 packet iteration.
#[derive(Clone, Copy, Debug, Default)]
pub struct opj_poc {
    pub resno0: u32,
    pub compno0: u32,
    pub layno1: u32,
    pub resno1: u32,
    pub compno1: u32,
    pub layno0: u32,
    pub precno0: u32,
    pub precno1: u32,
    pub prg1: opj_prog_order,
    pub prg: opj_prog_order,
    pub progorder: [i8; 5],
    pub tile: u32,
    pub tx0: u32,
    pub tx1: u32,
    pub ty0: u32,
    pub ty1: u32,
    pub lay_s: u32,
    pub res_s: u32,
    pub comp_s: u32,
    pub prc_s: u32,
    pub lay_e: u32,
    pub res_e: u32,
    pub comp_e: u32,
    pub prc_e: u32,
    pub tx_s: u32,
    pub tx_e: u32,
    pub ty_s: u32,
    pub ty_e: u32,
    pub dx: u32,
    pub dy: u32,
    pub lay_t: u32,
    pub res_t: u32,
    pub comp_t: u32,
    pub prc_t: u32,
    pub tx0_t: u32,
    pub ty0_t: u32,
}

#[derive(Clone, Debug)]
/// Encoder configuration translated from OpenJPEG's compression parameters.
pub struct opj_cparameters {
    pub tile_size_on: bool,
    pub cp_tx0: u32,
    pub cp_ty0: u32,
    pub cp_tdx: i32,
    pub cp_tdy: i32,
    pub cp_disto_alloc: bool,
    pub cp_fixed_alloc: bool,
    pub cp_fixed_quality: bool,
    /// Optional fixed-layer allocation matrix (used only when `cp_fixed_alloc`).
    pub cp_matrice: Option<Vec<i32>>,
    /// Optional codestream comment (COM marker). `None` uses a default.
    pub cp_comment: Option<String>,
    pub csty: i32,
    pub prog_order: opj_prog_order,
    pub poc: [opj_poc; 32],
    pub numpocs: u32,
    pub tcp_numlayers: i32,
    pub tcp_rates: [f32; 100],
    pub tcp_distoratio: [f32; 100],
    pub numresolution: i32,
    pub cblockw_init: i32,
    pub cblockh_init: i32,
    pub mode: i32,
    pub irreversible: bool,
    pub roi_compno: i32,
    pub roi_shift: i32,
    pub res_spec: i32,
    pub prcw_init: [i32; OPJ_J2K_MAXRLVLS],
    pub prch_init: [i32; OPJ_J2K_MAXRLVLS],
    pub infile: [i8; OPJ_PATH_LEN],
    pub outfile: [i8; OPJ_PATH_LEN],
    pub index_on: bool,
    pub index: [i8; OPJ_PATH_LEN],
    pub image_offset_x0: i32,
    pub image_offset_y0: i32,
    pub subsampling_dx: i32,
    pub subsampling_dy: i32,
    pub decod_format: i32,
    pub cod_format: i32,
    pub jpwl_epc_on: bool,
    pub jpwl_hprot_mh: i32,
    pub jpwl_hprot_tph_tileno: [i32; JPWL_MAX_NO_TILESPECS],
    pub jpwl_hprot_tph: [i32; JPWL_MAX_NO_TILESPECS],
    pub jpwl_pprot_tileno: [i32; JPWL_MAX_NO_PACKSPECS],
    pub jpwl_pprot_packno: [i32; JPWL_MAX_NO_PACKSPECS],
    pub jpwl_pprot: [i32; JPWL_MAX_NO_PACKSPECS],
    pub jpwl_sens_size: i32,
    pub jpwl_sens_addr: i32,
    pub jpwl_sens_range: i32,
    pub jpwl_sens_mh: i32,
    pub jpwl_sens_tph_tileno: [i32; JPWL_MAX_NO_TILESPECS],
    pub jpwl_sens_tph: [i32; JPWL_MAX_NO_TILESPECS],
    pub cp_cinema: i32,
    pub max_comp_size: i32,
    pub cp_rsiz: i32,
    pub tp_on: i8,
    pub tp_flag: i8,
    pub tcp_mct: i8,
    pub jpip_on: bool,
    pub mct_data_storage: Vec<u8>,
    pub max_cs_size: i32,
    pub rsiz: u16,
    /// JPEG 2000 Part 2 options (`Encoder::part2`).
    pub part2: Option<Box<crate::p2enc::Part2>>,
}

impl Default for opj_cparameters {
    fn default() -> Self {
        Self {
            tile_size_on: false,
            cp_tx0: 0,
            cp_ty0: 0,
            cp_tdx: 0,
            cp_tdy: 0,
            cp_disto_alloc: false,
            cp_fixed_alloc: false,
            cp_fixed_quality: false,
            cp_matrice: None,
            cp_comment: None,
            csty: 0,
            prog_order: opj_prog_order::Lrcp,
            poc: [opj_poc::default(); 32],
            numpocs: 0,
            tcp_numlayers: 0,
            tcp_rates: [0.0; 100],
            tcp_distoratio: [0.0; 100],
            numresolution: 0,
            cblockw_init: 0,
            cblockh_init: 0,
            mode: 0,
            irreversible: false,
            roi_compno: 0,
            roi_shift: 0,
            res_spec: 0,
            prcw_init: [0; OPJ_J2K_MAXRLVLS],
            prch_init: [0; OPJ_J2K_MAXRLVLS],
            infile: [0; OPJ_PATH_LEN],
            outfile: [0; OPJ_PATH_LEN],
            index_on: false,
            index: [0; OPJ_PATH_LEN],
            image_offset_x0: 0,
            image_offset_y0: 0,
            subsampling_dx: 0,
            subsampling_dy: 0,
            decod_format: 0,
            cod_format: 0,
            jpwl_epc_on: false,
            jpwl_hprot_mh: 0,
            jpwl_hprot_tph_tileno: [0; JPWL_MAX_NO_TILESPECS],
            jpwl_hprot_tph: [0; JPWL_MAX_NO_TILESPECS],
            jpwl_pprot_tileno: [0; JPWL_MAX_NO_PACKSPECS],
            jpwl_pprot_packno: [0; JPWL_MAX_NO_PACKSPECS],
            jpwl_pprot: [0; JPWL_MAX_NO_PACKSPECS],
            jpwl_sens_size: 0,
            jpwl_sens_addr: 0,
            jpwl_sens_range: 0,
            jpwl_sens_mh: 0,
            jpwl_sens_tph_tileno: [0; JPWL_MAX_NO_TILESPECS],
            jpwl_sens_tph: [0; JPWL_MAX_NO_TILESPECS],
            cp_cinema: 0,
            max_comp_size: 0,
            cp_rsiz: 0,
            tp_on: 0,
            tp_flag: 0,
            tcp_mct: 0,
            jpip_on: false,
            mct_data_storage: Vec::new(),
            max_cs_size: 0,
            rsiz: 0,
            part2: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
/// Decoder configuration translated from OpenJPEG's decompression parameters.
pub struct opj_dparameters {
    pub cp_reduce: u32,
    pub cp_layer: u32,
    pub infile: [i8; OPJ_PATH_LEN],
    pub outfile: [i8; OPJ_PATH_LEN],
    pub decod_format: i32,
    pub cod_format: i32,
    pub da_x0: u32,
    pub da_x1: u32,
    pub da_y0: u32,
    pub da_y1: u32,
    pub m_verbose: bool,
    pub tile_index: u32,
    pub nb_tile_to_decode: u32,
    pub jpwl_correct: bool,
    pub jpwl_exp_comps: i32,
    pub jpwl_max_tiles: i32,
    pub flags: u32,
}

impl Default for opj_dparameters {
    fn default() -> Self {
        Self {
            cp_reduce: 0,
            cp_layer: 0,
            infile: [0; OPJ_PATH_LEN],
            outfile: [0; OPJ_PATH_LEN],
            decod_format: 0,
            cod_format: 0,
            da_x0: 0,
            da_x1: 0,
            da_y0: 0,
            da_y1: 0,
            m_verbose: false,
            tile_index: 0,
            nb_tile_to_decode: 0,
            jpwl_correct: false,
            jpwl_exp_comps: 0,
            jpwl_max_tiles: 0,
            flags: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
/// One image component plane with sampling, precision, and owned sample storage.
pub struct opj_image_comp {
    pub dx: u32,
    pub dy: u32,
    pub w: u32,
    pub h: u32,
    pub x0: u32,
    pub y0: u32,
    pub prec: u32,
    pub bpp: u32,
    pub sgnd: u32,
    pub resno_decoded: u32,
    pub factor: u32,
    pub data_storage: Vec<i32>,
    /// Samples of a component wider than 31 bits (`prec` 32..=38, ITU-T
    /// T.800 Table A.11, or a JP2 palette column of more than 31 bits):
    /// used instead of `data_storage`, which is then empty.
    pub data64_storage: Vec<i64>,
    pub alpha: u16,
}

impl opj_image_comp {
    /// Whether the samples are kept in `data64_storage`.
    pub fn is_wide(&self) -> bool {
        self.prec > 31
    }

    /// Storage required for this plane, even before samples are allocated.
    pub fn sample_bytes(&self) -> u64 {
        self.sample_bytes_at_precision(self.prec)
    }

    pub(crate) fn sample_bytes_at_precision(&self, precision: u32) -> u64 {
        let bytes = if precision > 31 { 8 } else { 4 };
        (u64::from(self.w) * u64::from(self.h)).saturating_mul(bytes)
    }

    /// Whether the component holds samples (in either storage).
    pub fn has_data(&self) -> bool {
        !self.data_storage.is_empty() || !self.data64_storage.is_empty()
    }

    /// Drop the samples (both storages).
    pub fn clear_data(&mut self) {
        self.data_storage.clear();
        self.data64_storage.clear();
    }

    /// Move the samples (both storages) of `src` into `self`.
    pub fn take_data_from(&mut self, src: &mut opj_image_comp) {
        self.data_storage = core::mem::take(&mut src.data_storage);
        self.data64_storage = core::mem::take(&mut src.data64_storage);
    }
}

#[derive(Clone, Debug, Default)]
/// Decoded or input image buffer with component planes and optional ICC profile.
pub struct opj_image {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    pub numcomps: u32,
    pub color_space: opj_color_space,
    pub comps_storage: Vec<opj_image_comp>,
    pub icc_profile_storage: Vec<u8>,
    pub icc_profile_len: u32,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
/// Image color space signaled by codestream or JP2 metadata.
pub enum opj_color_space {
    #[default]
    Unknown = 0,
    Srgb = 1,
    Gray = 2,
    Sycc = 3,
    EycC = 4,
    Cmyk = 5,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
/// JPEG 2000 packet progression order.
pub enum opj_prog_order {
    Unknown = -1,
    #[default]
    Lrcp = 0,
    Rlcp = 1,
    Rpcl = 2,
    Pcrl = 3,
    Cprl = 4,
}

#[derive(Clone, Copy, Debug, Default)]
/// Parameters used to create one image component.
pub struct opj_image_comptparm {
    pub dx: u32,
    pub dy: u32,
    pub w: u32,
    pub h: u32,
    pub x0: u32,
    pub y0: u32,
    pub prec: u32,
    pub bpp: u32,
    pub sgnd: u32,
}

#[derive(Clone, Copy, Debug, Default)]
/// Packet index entry recording byte positions and distortion contribution.
pub struct opj_packet_info {
    pub start_pos: i64,
    pub end_ph_pos: i64,
    pub end_pos: i64,
    pub disto: f64,
}

#[derive(Clone, Copy, Debug, Default)]
/// Marker index entry recording marker type, byte position, and length.
pub struct opj_marker_info {
    pub type_: u16,
    pub pos: i64,
    pub len: i32,
}

#[derive(Clone, Copy, Debug, Default)]
/// Tile-part index information for legacy codestream info.
pub struct opj_tp_info {
    pub tp_start_pos: i32,
    pub tp_end_header: i32,
    pub tp_end_pos: i32,
    pub tp_start_pack: i32,
    pub tp_numpacks: i32,
}

#[derive(Clone, Debug)]
/// Legacy per-tile codestream information and marker/packet indexes.
pub struct opj_tile_info {
    pub thresh_storage: Vec<f64>,
    pub tileno: i32,
    pub start_pos: i32,
    pub end_header: i32,
    pub end_pos: i32,
    pub pw: [i32; OPJ_J2K_MAXRLVLS],
    pub ph: [i32; OPJ_J2K_MAXRLVLS],
    pub pdx: [i32; OPJ_J2K_MAXRLVLS],
    pub pdy: [i32; OPJ_J2K_MAXRLVLS],
    /// externally-managed packet array reached via `opj_codestream_info.tile`
    /// (written by t2.rs when legacy info is requested), not an owned Vec.
    pub packet: *mut opj_packet_info,
    pub numpix: i32,
    pub distotile: f64,
    pub marknum: i32,
    /// as part of the externally-managed legacy tile-info block.
    pub marker: *mut opj_marker_info,
    pub maxmarknum: i32,
    pub num_tps: i32,
    /// as part of the externally-managed legacy tile-info block.
    pub tp: *mut opj_tp_info,
}

impl Default for opj_tile_info {
    fn default() -> Self {
        Self {
            thresh_storage: Vec::new(),
            tileno: 0,
            start_pos: 0,
            end_header: 0,
            end_pos: 0,
            pw: [0; OPJ_J2K_MAXRLVLS],
            ph: [0; OPJ_J2K_MAXRLVLS],
            pdx: [0; OPJ_J2K_MAXRLVLS],
            pdy: [0; OPJ_J2K_MAXRLVLS],
            packet: ptr::null_mut(),
            numpix: 0,
            distotile: 0.0,
            marknum: 0,
            marker: ptr::null_mut(),
            maxmarknum: 0,
            num_tps: 0,
            tp: ptr::null_mut(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
/// Legacy codestream information structure populated for diagnostic dumps.
pub struct opj_codestream_info {
    pub d_max: f64,
    pub packno: i32,
    pub index_write: i32,
    pub image_w: i32,
    pub image_h: i32,
    pub prog: i32,
    pub tile_x: i32,
    pub tile_y: i32,
    pub tile_ox: i32,
    pub tile_oy: i32,
    pub tw: i32,
    pub th: i32,
    pub numcomps: i32,
    pub numlayers: i32,
    pub marknum: i32,
    pub maxmarknum: i32,
    pub main_head_start: i32,
    pub main_head_end: i32,
    pub codestream_size: i32,
    /// externally-managed tile-info array supplied by the caller (see
    /// tcd.rs), not an owned `_storage` Vec, so it cannot become a Vec. Only
    /// touched when the caller requested legacy codestream info (not exercised
    /// by the gates).
    pub tile: *mut opj_tile_info,
}

#[derive(Clone, Copy, Debug)]
/// Tile-component coding parameters exposed in codestream info v2.
pub struct opj_tccp_info {
    pub compno: u32,
    pub csty: u32,
    pub numresolutions: u32,
    pub cblkw: u32,
    pub cblkh: u32,
    pub cblksty: u32,
    pub qmfbid: u32,
    pub qntsty: u32,
    pub stepsizes_mant: [u32; OPJ_J2K_MAXBANDS],
    pub stepsizes_expn: [u32; OPJ_J2K_MAXBANDS],
    pub numgbits: u32,
    pub roishift: i32,
    pub prcw: [u32; OPJ_J2K_MAXRLVLS],
    pub prch: [u32; OPJ_J2K_MAXRLVLS],
}

impl Default for opj_tccp_info {
    fn default() -> Self {
        Self {
            compno: 0,
            csty: 0,
            numresolutions: 0,
            cblkw: 0,
            cblkh: 0,
            cblksty: 0,
            qmfbid: 0,
            qntsty: 0,
            stepsizes_mant: [0; OPJ_J2K_MAXBANDS],
            stepsizes_expn: [0; OPJ_J2K_MAXBANDS],
            numgbits: 0,
            roishift: 0,
            prcw: [0; OPJ_J2K_MAXRLVLS],
            prch: [0; OPJ_J2K_MAXRLVLS],
        }
    }
}

#[derive(Clone, Debug, Default)]
/// Per-tile codestream information used by the v2 index API.
pub struct opj_tile_v2_info {
    pub tileno: i32,
    pub csty: u32,
    pub prg: opj_prog_order,
    pub numlayers: u32,
    pub mct: u32,
    pub tccp_info_storage: Vec<opj_tccp_info>,
}

#[derive(Clone, Debug, Default)]
/// Codestream-level information used by the v2 index API.
pub struct opj_codestream_info_v2 {
    pub tx0: u32,
    pub ty0: u32,
    pub tdx: u32,
    pub tdy: u32,
    pub tw: u32,
    pub th: u32,
    pub nbcomps: u32,
    pub m_default_tile_info: opj_tile_v2_info,
    pub tile_info: Vec<opj_tile_v2_info>,
}

#[derive(Clone, Copy, Debug, Default)]
/// Tile-part byte range in a codestream index.
pub struct opj_tp_index {
    pub start_pos: i64,
    pub end_header: i64,
    pub end_pos: i64,
}

#[derive(Clone, Debug, Default)]
/// Per-tile codestream index with tile-part, marker, and packet indexes.
pub struct opj_tile_index {
    pub tileno: u32,
    pub nb_tps: u32,
    pub current_nb_tps: u32,
    pub current_tpsno: u32,
    pub tp_index_storage: Vec<opj_tp_index>,
    pub marknum: u32,
    pub marker_storage: Vec<opj_marker_info>,
    pub maxmarknum: u32,
    pub nb_packet: u32,
    pub packet_index: Vec<opj_packet_info>,
}

#[derive(Clone, Debug, Default)]
/// Full codestream index with main header and per-tile entries.
pub struct opj_codestream_index {
    pub main_head_start: i64,
    pub main_head_end: i64,
    pub codestream_size: u64,
    pub marknum: u32,
    pub marker_storage: Vec<opj_marker_info>,
    pub maxmarknum: u32,
    pub nb_of_tiles: u32,
    pub tile_index_storage: Vec<opj_tile_index>,
}

#[derive(Clone, Copy, Debug, Default)]
/// Placeholder for JP2 metadata fields not yet modeled by the translation.
pub struct opj_jp2_metadata {
    pub not_used: i32,
}

#[derive(Clone, Copy, Debug, Default)]
/// Placeholder for JP2 index fields not yet modeled by the translation.
pub struct opj_jp2_index {
    pub not_used: i32,
}

/// Original C function: `DllMain` (openjpeg/src/lib/openjp2/openjpeg.c:152).
pub fn dll_main() {}

/// Original C function: `opj_set_default_decoder_parameters` (openjpeg/src/lib/openjp2/openjpeg.c:387).
pub fn opj_set_default_decoder_parameters(parameters: &mut opj_dparameters) {
    *parameters = opj_dparameters {
        cp_layer: 0,
        cp_reduce: 0,
        decod_format: -1,
        cod_format: -1,
        flags: 0,
        jpwl_correct: false,
        jpwl_exp_comps: JPWL_EXPECTED_COMPONENTS,
        jpwl_max_tiles: JPWL_MAXIMUM_TILES,
        ..Default::default()
    };
}

/// Original C function: `opj_codec_set_threads` (openjpeg/src/lib/openjp2/openjpeg.c:410).
pub fn opj_codec_set_threads(
    p_codec: &mut opj_codec_private,
    num_threads: i32,
) -> Result<(), OpenJpegError> {
    // Upper bound: every thread is a real OS thread spawned up front, so an
    // absurd count would exhaust the system before failing. C has no cap.
    const MAX_THREADS: i32 = 1024;
    if !(0..=MAX_THREADS).contains(&num_threads) {
        return Err(OpenJpegError::InvalidThreadCount);
    }

    match &mut p_codec.codec {
        CodecPayload::J2k(j2k) => j2k.as_mut().set_threads(num_threads as u32),
        CodecPayload::Jp2(jp2) => jp2.as_mut().set_threads(num_threads as u32),
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    }
    .map_err(|_| OpenJpegError::ThreadSetupFailed)
}

/// Original C function: `opj_setup_decoder` (openjpeg/src/lib/openjp2/openjpeg.c:421).
pub fn opj_setup_decoder(
    p_codec: &mut opj_codec_private,
    parameters: &opj_dparameters,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        l_codec.m_event_reporter.emit(
            event::EventKind::Error,
            "Codec provided to the opj_setup_decoder function is not a decompressor handler.",
        );
        return Err(OpenJpegError::NotADecompressor);
    }

    match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut().setup_decoder(parameters);
            Ok(())
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut().setup_decoder(parameters);
            Ok(())
        }
        CodecPayload::None => Err(OpenJpegError::MissingCodec),
    }
}

/// Original C function: `opj_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/openjpeg.c:441).
pub fn opj_decoder_set_strict_mode(
    p_codec: &mut opj_codec_private,
    strict: bool,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        l_codec.m_event_reporter.emit(
            event::EventKind::Error,
            "Codec provided to the opj_decoder_set_strict_mode function is not a decompressor handler.",
        );
        return Err(OpenJpegError::NotADecompressor);
    }

    match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut().decoder_set_strict_mode(strict);
            Ok(())
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut().decoder_set_strict_mode(strict);
            Ok(())
        }
        CodecPayload::None => Err(OpenJpegError::MissingCodec),
    }
}

/// Original C function: `opj_read_header` (openjpeg/src/lib/openjp2/openjpeg.c:461).
pub fn opj_read_header(
    p_stream: &mut dyn cio::CodecStream,
    p_codec: &mut opj_codec_private,
) -> Result<Option<Box<opj_image>>, OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        l_codec.m_event_reporter.emit(
            event::EventKind::Error,
            "Codec provided to the opj_read_header function is not a decompressor handler.",
        );
        return Err(OpenJpegError::NotADecompressor);
    }

    let image = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => j2k
            .as_mut()
            .read_header(p_stream, &mut *l_codec.m_event_reporter),
        CodecPayload::Jp2(jp2) => jp2
            .as_mut()
            .read_header(p_stream, &mut *l_codec.m_event_reporter),
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    match image {
        Some(image) => Ok(Some(image)),
        None if decoder_memory_limit_hit(l_codec) => Err(OpenJpegError::MemoryLimitExceeded),
        None => Err(OpenJpegError::HeaderReadFailed),
    }
}

/// For a JP2 decoder whose header declared a palette (PCLR + CMAP) that the
/// decode will apply, the codestream component each output channel is built
/// from (`None` for raw codestreams and JP2 files without an applied palette).
/// Not part of the C API: lets the facade predict the decoded component
/// layout before running the decode.
pub(crate) fn opj_palette_component_map(p_codec: &opj_codec_private) -> Option<Vec<u16>> {
    match &p_codec.codec {
        CodecPayload::Jp2(jp2) => jp2.palette_component_map(),
        _ => None,
    }
}

/// Original C function: `opj_set_decoded_components` (openjpeg/src/lib/openjp2/openjpeg.c:485).
pub fn opj_set_decoded_components(
    p_codec: &mut opj_codec_private,
    comps_indices: &[u32],
    apply_color_transforms: bool,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        l_codec.m_event_reporter.emit(
            event::EventKind::Error,
            "Codec provided to the opj_set_decoded_components function is not a decompressor handler.",
        );
        return Err(OpenJpegError::NotADecompressor);
    }

    if apply_color_transforms {
        l_codec.m_event_reporter.emit(
            event::EventKind::Error,
            "apply_color_transforms = true is not supported.",
        );
        return Err(OpenJpegError::UnsupportedColorTransforms);
    }

    let set = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => j2k
            .as_mut()
            .set_decoded_components(comps_indices, &mut *l_codec.m_event_reporter),
        CodecPayload::Jp2(jp2) => jp2
            .as_mut()
            .set_decoded_components(comps_indices, &mut *l_codec.m_event_reporter),
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    set.then_some(())
        .ok_or(OpenJpegError::DecodedComponentsFailed)
}

/// Original C function: `opj_decode` (openjpeg/src/lib/openjp2/openjpeg.c:514).
pub fn opj_decode(
    p_codec: &mut opj_codec_private,
    p_stream: &mut dyn cio::CodecStream,
    p_image: &mut opj_image,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let decoded = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut()
                .decode(p_stream, p_image, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut()
                .decode(p_stream, p_image, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    if decoded {
        Ok(())
    } else if decoder_memory_limit_hit(l_codec) {
        Err(OpenJpegError::MemoryLimitExceeded)
    } else {
        Err(OpenJpegError::DecodeFailed)
    }
}

/// Bound the decoder's working memory (approximately, in bytes; 0 = no
/// bound). Checked before each tile's structures are built; exceeding it makes
/// the decode fail with [`OpenJpegError::MemoryLimitExceeded`]. Not in C.
pub fn opj_set_decoder_memory_limit(
    p_codec: &mut opj_codec_private,
    bytes: u64,
) -> Result<(), OpenJpegError> {
    if !p_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }
    let j2k = match &mut p_codec.codec {
        CodecPayload::J2k(j2k) => j2k.as_mut(),
        CodecPayload::Jp2(jp2) => jp2.j2k.as_deref_mut().ok_or(OpenJpegError::MissingCodec)?,
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };
    j2k.m_cp.m_specific_param.m_dec.m_max_memory = bytes;
    Ok(())
}

/// JPX requests (before `opj_read_header`): the codestream to decode and
/// local files for Data Reference box entries. Ignored for J2K input.
pub fn opj_set_jpx_options(
    p_codec: &mut opj_codec_private,
    codestream: u32,
    data_refs: &[(u16, std::path::PathBuf)],
    max_bytes: Option<u64>,
) -> Result<(), OpenJpegError> {
    if !p_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }
    if let CodecPayload::Jp2(jp2) = &mut p_codec.codec {
        jp2.jpx.codestream = codestream;
        jp2.jpx.data_refs = data_refs.to_vec();
        jp2.jpx.max_bytes = max_bytes;
    }
    Ok(())
}

/// JPX information read with the header (None for J2K input).
pub fn opj_jpx_state(p_codec: &opj_codec_private) -> Option<&crate::jp2::JpxState> {
    match &p_codec.codec {
        CodecPayload::Jp2(jp2) => Some(&jp2.jpx),
        _ => None,
    }
}

/// Fragment assembly owns a second copy of the encoded bytes until the
/// codec is dropped. A contiguous codestream borrows its input instead.
pub(crate) fn fragment_bytes(codec: &opj_codec_private) -> u64 {
    match &codec.codec {
        CodecPayload::Jp2(jp2) => jp2.fragment_stream.as_ref().map_or(0, |s| s.get_ref().len() as u64),
        _ => 0,
    }
}

pub(crate) fn codestream(codec: &opj_codec_private) -> Option<&j2k::opj_j2k> {
    match &codec.codec {
        CodecPayload::J2k(j2k) => Some(j2k.as_ref()),
        CodecPayload::Jp2(jp2) => jp2.j2k.as_deref(),
        CodecPayload::None => None,
    }
}

pub(crate) fn reduction_depths(codec: &opj_codec_private, reduce: u32) -> (u32, u32) {
    if reduce == 0 {
        return (0, 0);
    }
    codestream(codec)
        .and_then(|j| j.common_depths(reduce))
        .unwrap_or((reduce, reduce))
}

/// Number of tiles declared by the main header (after `opj_read_header`).
pub fn opj_tile_count(p_codec: &opj_codec_private) -> Option<u64> {
    let j2k = codestream(p_codec)?;
    Some(u64::from(j2k.m_cp.tw) * u64::from(j2k.m_cp.th))
}

fn decoder_memory_limit_hit(p_codec: &opj_codec_private) -> bool {
    codestream(p_codec).is_some_and(|j| j.m_cp.m_specific_param.m_dec.m_memory_limit_hit)
}

/// Original C function: `opj_set_decode_area` (openjpeg/src/lib/openjp2/openjpeg.c:535).
pub fn opj_set_decode_area(
    p_codec: &mut opj_codec_private,
    p_image: &mut opj_image,
    p_start_x: i64,
    p_start_y: i64,
    p_end_x: i64,
    p_end_y: i64,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let set = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut().set_decode_area(
                p_image,
                p_start_x,
                p_start_y,
                p_end_x,
                p_end_y,
                &mut *l_codec.m_event_reporter,
            )
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut().set_decode_area(
                p_image,
                p_start_x,
                p_start_y,
                p_end_x,
                p_end_y,
                &mut *l_codec.m_event_reporter,
            )
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    set.then_some(()).ok_or(OpenJpegError::DecodeAreaFailed)
}

/// Original C function: `opj_read_tile_header` (openjpeg/src/lib/openjp2/openjpeg.c:558).
pub fn opj_read_tile_header(
    p_codec: &mut opj_codec_private,
    p_stream: &mut dyn cio::CodecStream,
) -> Result<TileHeader, OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut()
                .read_tile_header(true, p_stream, &mut *l_codec.m_event_reporter)
        }
        .map_err(|()| OpenJpegError::TileHeaderReadFailed),
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut()
                .read_tile_header(p_stream, &mut *l_codec.m_event_reporter)
        }
        .map_err(|()| OpenJpegError::TileHeaderReadFailed),
        CodecPayload::None => Err(OpenJpegError::MissingCodec),
    }
}

/// Original C function: `opj_decode_tile_data` (openjpeg/src/lib/openjp2/openjpeg.c:589).
pub fn opj_decode_tile_data(
    p_codec: &mut opj_codec_private,
    p_tile_index: u32,
    p_data: &mut [u8],
    p_stream: &mut dyn cio::CodecStream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }
    let decoded = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut().decode_tile(
                p_tile_index,
                Some(p_data),
                p_stream,
                &mut *l_codec.m_event_reporter,
            )
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut().decode_tile(
                p_tile_index,
                Some(p_data),
                p_stream,
                &mut *l_codec.m_event_reporter,
            )
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    decoded.then_some(()).ok_or(OpenJpegError::DecodeTileFailed)
}

/// Original C function: `opj_get_decoded_tile` (openjpeg/src/lib/openjp2/openjpeg.c:615).
pub fn opj_get_decoded_tile(
    p_codec: &mut opj_codec_private,
    p_stream: &mut dyn cio::CodecStream,
    p_image: &mut opj_image,
    tile_index: u32,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let decoded = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut().get_tile(
                p_stream,
                p_image,
                &mut *l_codec.m_event_reporter,
                tile_index,
            )
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut().get_tile(
                p_stream,
                p_image,
                &mut *l_codec.m_event_reporter,
                tile_index,
            )
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    decoded.then_some(()).ok_or(OpenJpegError::DecodeTileFailed)
}

/// Original C function: `opj_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/openjpeg.c:639).
pub fn opj_set_decoded_resolution_factor(
    p_codec: &mut opj_codec_private,
    res_factor: u32,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    let set = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => j2k
            .as_mut()
            .set_decoded_resolution_factor(res_factor, &mut *l_codec.m_event_reporter),
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut()
                .set_decoded_resolution_factor(res_factor, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    set.then_some(())
        .ok_or(OpenJpegError::ResolutionFactorFailed)
}

/// Original C function: `opj_set_default_encoder_parameters` (openjpeg/src/lib/openjp2/openjpeg.c:771).
pub fn opj_set_default_encoder_parameters(parameters: &mut opj_cparameters) {
    *parameters = opj_cparameters::default();
    parameters.cp_cinema = OPJ_OFF;
    parameters.rsiz = OPJ_PROFILE_NONE;
    parameters.max_comp_size = 0;
    parameters.numresolution = OPJ_COMP_PARAM_DEFAULT_NUMRESOLUTION;
    parameters.cp_rsiz = OPJ_STD_RSIZ;
    parameters.cblockw_init = OPJ_COMP_PARAM_DEFAULT_CBLOCKW;
    parameters.cblockh_init = OPJ_COMP_PARAM_DEFAULT_CBLOCKH;
    parameters.prog_order = opj_prog_order::Lrcp;
    parameters.roi_compno = -1;
    parameters.subsampling_dx = 1;
    parameters.subsampling_dy = 1;
    parameters.tp_on = 0;
    parameters.decod_format = -1;
    parameters.cod_format = -1;
    parameters.tcp_rates[0] = 0.0;
    parameters.tcp_numlayers = 0;
    parameters.cp_disto_alloc = false;
    parameters.cp_fixed_alloc = false;
    parameters.cp_fixed_quality = false;
    parameters.jpip_on = false;
    parameters.jpwl_epc_on = false;
    parameters.jpwl_hprot_mh = -1;

    let mut i = 0usize;
    while i < JPWL_MAX_NO_TILESPECS {
        parameters.jpwl_hprot_tph_tileno[i] = -1;
        parameters.jpwl_hprot_tph[i] = 0;
        i += 1;
    }

    i = 0;
    while i < JPWL_MAX_NO_PACKSPECS {
        parameters.jpwl_pprot_tileno[i] = -1;
        parameters.jpwl_pprot_packno[i] = -1;
        parameters.jpwl_pprot[i] = 0;
        i += 1;
    }

    parameters.jpwl_sens_size = 0;
    parameters.jpwl_sens_addr = 0;
    parameters.jpwl_sens_range = 0;
    parameters.jpwl_sens_mh = -1;

    i = 0;
    while i < JPWL_MAX_NO_TILESPECS {
        parameters.jpwl_sens_tph_tileno[i] = -1;
        parameters.jpwl_sens_tph[i] = -1;
        i += 1;
    }
}

/// Original C function: `opj_setup_encoder` (openjpeg/src/lib/openjp2/openjpeg.c:832).
pub fn opj_setup_encoder(
    p_codec: &mut opj_codec_private,
    parameters: &mut opj_cparameters,
    p_image: &opj_image,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let encoder_setup_succeeded = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut()
                .setup_encoder(parameters, p_image, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut()
                .setup_encoder(parameters, p_image, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    encoder_setup_succeeded
        .then_some(())
        .ok_or(OpenJpegError::EncoderSetupFailed)
}

/// Original C function: `opj_encoder_set_extra_options` (openjpeg/src/lib/openjp2/openjpeg.c:852).
pub fn opj_encoder_set_extra_options(
    p_codec: &mut opj_codec_private,
    options: &[&str],
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let applied = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut()
                .encoder_set_extra_options(options, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut()
                .encoder_set_extra_options(options, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    applied
        .then_some(())
        .ok_or(OpenJpegError::ExtraOptionsFailed)
}

/// Original C function: `opj_start_compress` (openjpeg/src/lib/openjp2/openjpeg.c:871).
pub fn opj_start_compress(
    p_codec: &mut opj_codec_private,
    p_image: &mut opj_image,
    p_stream: &mut dyn cio::CodecStream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let started = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut()
                .start_compress(p_stream, p_image, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut()
                .start_compress(p_stream, p_image, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    started
        .then_some(())
        .ok_or(OpenJpegError::CompressionFailed)
}

/// Original C function: `opj_encode` (openjpeg/src/lib/openjp2/openjpeg.c:890).
pub fn opj_encode(
    p_info: &mut opj_codec_private,
    p_stream: &mut dyn cio::CodecStream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_info;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let encoded = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut()
                .encode(p_stream, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut()
                .encode(p_stream, &mut *l_codec.m_event_reporter)
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    encoded.then_some(()).ok_or(OpenJpegError::EncodeFailed)
}

/// Original C function: `opj_end_compress` (openjpeg/src/lib/openjp2/openjpeg.c:907).
pub fn opj_end_compress(
    p_codec: &mut opj_codec_private,
    p_stream: &mut dyn cio::CodecStream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let ended = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => j2k
            .as_mut()
            .end_compress(p_stream, &mut *l_codec.m_event_reporter),
        CodecPayload::Jp2(jp2) => jp2
            .as_mut()
            .end_compress(p_stream, &mut *l_codec.m_event_reporter),
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    ended.then_some(()).ok_or(OpenJpegError::CompressionFailed)
}

/// Original C function: `opj_end_decompress` (openjpeg/src/lib/openjp2/openjpeg.c:924).
pub fn opj_end_decompress(
    p_codec: &mut opj_codec_private,
    p_stream: &mut dyn cio::CodecStream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let ended = match &mut l_codec.codec {
        CodecPayload::J2k(_) => j2k::opj_j2k_end_decompress(),
        CodecPayload::Jp2(jp2) => jp2
            .as_mut()
            .end_decompress(p_stream, &mut *l_codec.m_event_reporter),
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    ended
        .then_some(())
        .ok_or(OpenJpegError::DecompressionFailed)
}

/// Original C function: `opj_set_MCT` (openjpeg/src/lib/openjp2/openjpeg.c:944).
pub fn opj_set_mct(
    parameters: &mut opj_cparameters,
    p_encoding_matrix: &[f32],
    p_dc_shift: &[i32],
    p_nb_comp: u32,
) -> Result<(), OpenJpegError> {
    let nb_comp = p_nb_comp as usize;
    let matrix_values = nb_comp
        .checked_mul(nb_comp)
        .ok_or(OpenJpegError::InvalidMctInput)?;
    if p_encoding_matrix.len() < matrix_values || p_dc_shift.len() < nb_comp {
        return Err(OpenJpegError::InvalidMctInput);
    }

    let l_matrix_size = matrix_values
        .checked_mul(size_of::<f32>())
        .ok_or(OpenJpegError::InvalidMctInput)?;
    let l_dc_shift_size = nb_comp
        .checked_mul(size_of::<i32>())
        .ok_or(OpenJpegError::InvalidMctInput)?;
    let l_mct_total_size = l_matrix_size
        .checked_add(l_dc_shift_size)
        .ok_or(OpenJpegError::InvalidMctInput)?;

    if (u32::from(parameters.rsiz) & u32::from(OPJ_PROFILE_PART2)) != 0 {
        parameters.rsiz |= OPJ_EXTENSION_MCT;
    } else {
        parameters.rsiz = OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT;
    }
    parameters.irreversible = true;

    parameters.tcp_mct = 2;
    parameters.mct_data_storage.resize(l_mct_total_size, 0);

    let mut offset = 0usize;
    for value in &p_encoding_matrix[..matrix_values] {
        let bytes = value.to_ne_bytes();
        parameters.mct_data_storage[offset..offset + size_of::<f32>()].copy_from_slice(&bytes);
        offset += size_of::<f32>();
    }
    for value in &p_dc_shift[..nb_comp] {
        let bytes = value.to_ne_bytes();
        parameters.mct_data_storage[offset..offset + size_of::<i32>()].copy_from_slice(&bytes);
        offset += size_of::<i32>();
    }

    Ok(())
}

/// Original C function: `opj_write_tile` (openjpeg/src/lib/openjp2/openjpeg.c:974).
pub fn opj_write_tile(
    p_codec: &mut opj_codec_private,
    p_tile_index: u32,
    p_data: &[u8],
    p_stream: &mut dyn cio::CodecStream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }
    let written = match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k.as_mut().write_tile(
                p_tile_index,
                p_data,
                p_stream,
                &mut *l_codec.m_event_reporter,
            )
        }
        CodecPayload::Jp2(jp2) => {
            jp2.as_mut().write_tile(
                p_tile_index,
                p_data,
                p_stream,
                &mut *l_codec.m_event_reporter,
            )
        }
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    written.then_some(()).ok_or(OpenJpegError::WriteTileFailed)
}

/// Original C function: `opj_dump_codec` (openjpeg/src/lib/openjp2/openjpeg.c:1019).
pub fn opj_dump_codec(
    p_codec: &mut opj_codec_private,
    info_flag: i32,
    output_stream: &mut dyn Write,
) {
    let l_codec = p_codec;

    match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => j2k::j2k_dump(j2k.as_mut(), info_flag, output_stream),
        CodecPayload::Jp2(jp2) => jp2::jp2_dump(jp2.as_mut(), info_flag, output_stream),
        CodecPayload::None => {}
    }
}

/// Original C function: `opj_get_cstr_info` (openjpeg/src/lib/openjp2/openjpeg.c:1035).
pub fn opj_get_cstr_info(p_codec: &mut opj_codec_private) -> Option<Box<opj_codestream_info_v2>> {
    let l_codec = p_codec;

    {
        match &mut l_codec.codec {
            CodecPayload::J2k(j2k) => Some(j2k::j2k_get_cstr_info(j2k.as_mut())),
            CodecPayload::Jp2(jp2) => Some(jp2::jp2_get_cstr_info(jp2.as_mut())),
            CodecPayload::None => None,
        }
    }
}

/// Original C function: `opj_get_cstr_index` (openjpeg/src/lib/openjp2/openjpeg.c:1064).
pub fn opj_get_cstr_index(p_codec: &mut opj_codec_private) -> Option<Box<opj_codestream_index>> {
    let l_codec = p_codec;

    match &mut l_codec.codec {
        CodecPayload::J2k(j2k) => Some(j2k::j2k_get_cstr_index(j2k.as_mut())),
        CodecPayload::Jp2(jp2) => Some(jp2::jp2_get_cstr_index(jp2.as_mut())),
        CodecPayload::None => None,
    }
}
