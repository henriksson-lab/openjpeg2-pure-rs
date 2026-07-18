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

#[derive(Clone, Copy, Debug, Default)]
pub enum CodecPayload {
    #[default]
    None,
    J2k(*mut j2k::opj_j2k),
    Jp2(*mut jp2::opj_jp2),
}

#[derive(Debug, Default)]
pub struct opj_codec_private {
    pub codec: CodecPayload,
    pub m_event_mgr: event::opj_event_mgr,
    pub is_decompressor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileHeader {
    pub tile_index: u32,
    pub data_size: u32,
    pub tile_x0: Option<i32>,
    pub tile_y0: Option<i32>,
    pub tile_x1: Option<i32>,
    pub tile_y1: Option<i32>,
    pub nb_comps: Option<u32>,
    pub should_go_on: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_poc {
    /// C type: `u32`
    pub resno0: u32,
    /// C type: `u32`
    pub compno0: u32,
    /// C type: `u32`
    pub layno1: u32,
    /// C type: `u32`
    pub resno1: u32,
    /// C type: `u32`
    pub compno1: u32,
    /// C type: `u32`
    pub layno0: u32,
    /// C type: `u32`
    pub precno0: u32,
    /// C type: `u32`
    pub precno1: u32,
    /// C type: `OPJ_PROG_ORDER`
    pub prg1: opj_prog_order,
    /// C type: `OPJ_PROG_ORDER`
    pub prg: opj_prog_order,
    /// C type: `OPJ_CHAR[]`
    pub progorder: [i8; 5],
    /// C type: `u32`
    pub tile: u32,
    /// C type: `u32`
    pub tx0: u32,
    /// C type: `u32`
    pub tx1: u32,
    /// C type: `u32`
    pub ty0: u32,
    /// C type: `u32`
    pub ty1: u32,
    /// C type: `u32`
    pub lay_s: u32,
    /// C type: `u32`
    pub res_s: u32,
    /// C type: `u32`
    pub comp_s: u32,
    /// C type: `u32`
    pub prc_s: u32,
    /// C type: `u32`
    pub lay_e: u32,
    /// C type: `u32`
    pub res_e: u32,
    /// C type: `u32`
    pub comp_e: u32,
    /// C type: `u32`
    pub prc_e: u32,
    /// C type: `u32`
    pub tx_s: u32,
    /// C type: `u32`
    pub tx_e: u32,
    /// C type: `u32`
    pub ty_s: u32,
    /// C type: `u32`
    pub ty_e: u32,
    /// C type: `u32`
    pub dx: u32,
    /// C type: `u32`
    pub dy: u32,
    /// C type: `u32`
    pub lay_t: u32,
    /// C type: `u32`
    pub res_t: u32,
    /// C type: `u32`
    pub comp_t: u32,
    /// C type: `u32`
    pub prc_t: u32,
    /// C type: `u32`
    pub tx0_t: u32,
    /// C type: `u32`
    pub ty0_t: u32,
}

#[derive(Clone, Debug)]
pub struct opj_cparameters {
    /// C type: `bool`
    pub tile_size_on: bool,
    /// C type: `int`
    pub cp_tx0: i32,
    /// C type: `int`
    pub cp_ty0: i32,
    /// C type: `int`
    pub cp_tdx: i32,
    /// C type: `int`
    pub cp_tdy: i32,
    /// C type: `int`
    pub cp_disto_alloc: bool,
    /// C type: `int`
    pub cp_fixed_alloc: bool,
    /// C type: `int`
    pub cp_fixed_quality: bool,
    /// C type: `int *`
    pub cp_matrice: *mut i32,
    /// C type: `char *`
    pub cp_comment: *mut i8,
    /// C type: `int`
    pub csty: i32,
    /// C type: `OPJ_PROG_ORDER`
    pub prog_order: opj_prog_order,
    /// C type: `opj_poc_t[]`
    pub poc: [opj_poc; 32],
    /// C type: `u32`
    pub numpocs: u32,
    /// C type: `int`
    pub tcp_numlayers: i32,
    /// C type: `float[]`
    pub tcp_rates: [f32; 100],
    /// C type: `float[]`
    pub tcp_distoratio: [f32; 100],
    /// C type: `int`
    pub numresolution: i32,
    /// C type: `int`
    pub cblockw_init: i32,
    /// C type: `int`
    pub cblockh_init: i32,
    /// C type: `int`
    pub mode: i32,
    /// C type: `int`
    pub irreversible: bool,
    /// C type: `int`
    pub roi_compno: i32,
    /// C type: `int`
    pub roi_shift: i32,
    /// C type: `int`
    pub res_spec: i32,
    /// C type: `int[]`
    pub prcw_init: [i32; OPJ_J2K_MAXRLVLS],
    /// C type: `int[]`
    pub prch_init: [i32; OPJ_J2K_MAXRLVLS],
    /// C type: `char[]`
    pub infile: [i8; OPJ_PATH_LEN],
    /// C type: `char[]`
    pub outfile: [i8; OPJ_PATH_LEN],
    /// C type: `int`
    pub index_on: bool,
    /// C type: `char[]`
    pub index: [i8; OPJ_PATH_LEN],
    /// C type: `int`
    pub image_offset_x0: i32,
    /// C type: `int`
    pub image_offset_y0: i32,
    /// C type: `int`
    pub subsampling_dx: i32,
    /// C type: `int`
    pub subsampling_dy: i32,
    /// C type: `int`
    pub decod_format: i32,
    /// C type: `int`
    pub cod_format: i32,
    /// C type: `bool`
    pub jpwl_epc_on: bool,
    /// C type: `int`
    pub jpwl_hprot_mh: i32,
    /// C type: `int[]`
    pub jpwl_hprot_tph_tileno: [i32; JPWL_MAX_NO_TILESPECS],
    /// C type: `int[]`
    pub jpwl_hprot_tph: [i32; JPWL_MAX_NO_TILESPECS],
    /// C type: `int[]`
    pub jpwl_pprot_tileno: [i32; JPWL_MAX_NO_PACKSPECS],
    /// C type: `int[]`
    pub jpwl_pprot_packno: [i32; JPWL_MAX_NO_PACKSPECS],
    /// C type: `int[]`
    pub jpwl_pprot: [i32; JPWL_MAX_NO_PACKSPECS],
    /// C type: `int`
    pub jpwl_sens_size: i32,
    /// C type: `int`
    pub jpwl_sens_addr: i32,
    /// C type: `int`
    pub jpwl_sens_range: i32,
    /// C type: `int`
    pub jpwl_sens_mh: i32,
    /// C type: `int[]`
    pub jpwl_sens_tph_tileno: [i32; JPWL_MAX_NO_TILESPECS],
    /// C type: `int[]`
    pub jpwl_sens_tph: [i32; JPWL_MAX_NO_TILESPECS],
    /// C type: `OPJ_CINEMA_MODE`
    pub cp_cinema: i32,
    /// C type: `int`
    pub max_comp_size: i32,
    /// C type: `OPJ_RSIZ_CAPABILITIES`
    pub cp_rsiz: i32,
    /// C type: `char`
    pub tp_on: i8,
    /// C type: `char`
    pub tp_flag: i8,
    /// C type: `char`
    pub tcp_mct: i8,
    /// C type: `bool`
    pub jpip_on: bool,
    /// C type: `void *`
    pub mct_data: *mut u8,
    pub mct_data_storage: Vec<u8>,
    /// C type: `int`
    pub max_cs_size: i32,
    /// C type: `u16`
    pub rsiz: u16,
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
            cp_matrice: ptr::null_mut(),
            cp_comment: ptr::null_mut(),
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
            mct_data: ptr::null_mut(),
            mct_data_storage: Vec::new(),
            max_cs_size: 0,
            rsiz: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct opj_dparameters {
    /// C type: `u32`
    pub cp_reduce: u32,
    /// C type: `u32`
    pub cp_layer: u32,
    /// C type: `char[]`
    pub infile: [i8; OPJ_PATH_LEN],
    /// C type: `char[]`
    pub outfile: [i8; OPJ_PATH_LEN],
    /// C type: `int`
    pub decod_format: i32,
    /// C type: `int`
    pub cod_format: i32,
    /// C type: `u32`
    pub da_x0: u32,
    /// C type: `u32`
    pub da_x1: u32,
    /// C type: `u32`
    pub da_y0: u32,
    /// C type: `u32`
    pub da_y1: u32,
    /// C type: `bool`
    pub m_verbose: bool,
    /// C type: `u32`
    pub tile_index: u32,
    /// C type: `u32`
    pub nb_tile_to_decode: u32,
    /// C type: `bool`
    pub jpwl_correct: bool,
    /// C type: `int`
    pub jpwl_exp_comps: i32,
    /// C type: `int`
    pub jpwl_max_tiles: i32,
    /// C type: `unsigned int`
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
pub struct opj_image_comp {
    /// C type: `u32`
    pub dx: u32,
    /// C type: `u32`
    pub dy: u32,
    /// C type: `u32`
    pub w: u32,
    /// C type: `u32`
    pub h: u32,
    /// C type: `u32`
    pub x0: u32,
    /// C type: `u32`
    pub y0: u32,
    /// C type: `u32`
    pub prec: u32,
    /// C type: `OPJ_DEPRECATED_STRUCT_MEMBER(u32`
    pub bpp: u32,
    /// C type: `u32`
    pub sgnd: u32,
    /// C type: `u32`
    pub resno_decoded: u32,
    /// C type: `u32`
    pub factor: u32,
    /// C type: `i32 *`
    pub data: *mut i32,
    pub data_storage: Vec<i32>,
    /// C type: `u16`
    pub alpha: u16,
}

#[derive(Clone, Debug, Default)]
pub struct opj_image {
    /// C type: `u32`
    pub x0: u32,
    /// C type: `u32`
    pub y0: u32,
    /// C type: `u32`
    pub x1: u32,
    /// C type: `u32`
    pub y1: u32,
    /// C type: `u32`
    pub numcomps: u32,
    /// C type: `OPJ_COLOR_SPACE`
    pub color_space: opj_color_space,
    /// C type: `opj_image_comp_t *`
    pub comps: *mut opj_image_comp,
    pub comps_storage: Vec<opj_image_comp>,
    /// C type: `u8 *`
    pub icc_profile_buf: *mut u8,
    pub icc_profile_storage: Vec<u8>,
    /// C type: `u32`
    pub icc_profile_len: u32,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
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
pub struct opj_image_comptparm {
    /// C type: `u32`
    pub dx: u32,
    /// C type: `u32`
    pub dy: u32,
    /// C type: `u32`
    pub w: u32,
    /// C type: `u32`
    pub h: u32,
    /// C type: `u32`
    pub x0: u32,
    /// C type: `u32`
    pub y0: u32,
    /// C type: `u32`
    pub prec: u32,
    /// C type: `OPJ_DEPRECATED_STRUCT_MEMBER(u32`
    pub bpp: u32,
    /// C type: `u32`
    pub sgnd: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_packet_info {
    /// C type: `i64`
    pub start_pos: i64,
    /// C type: `i64`
    pub end_ph_pos: i64,
    /// C type: `i64`
    pub end_pos: i64,
    /// C type: `double`
    pub disto: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_marker_info {
    /// C type: `unsigned short int`
    pub type_: u16,
    /// C type: `i64`
    pub pos: i64,
    /// C type: `int`
    pub len: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tp_info {
    /// C type: `int`
    pub tp_start_pos: i32,
    /// C type: `int`
    pub tp_end_header: i32,
    /// C type: `int`
    pub tp_end_pos: i32,
    /// C type: `int`
    pub tp_start_pack: i32,
    /// C type: `int`
    pub tp_numpacks: i32,
}

#[derive(Clone, Debug)]
pub struct opj_tile_info {
    /// C type: `double *`
    pub thresh: *mut f64,
    pub thresh_storage: Vec<f64>,
    /// C type: `int`
    pub tileno: i32,
    /// C type: `int`
    pub start_pos: i32,
    /// C type: `int`
    pub end_header: i32,
    /// C type: `int`
    pub end_pos: i32,
    /// C type: `int[]`
    pub pw: [i32; OPJ_J2K_MAXRLVLS],
    /// C type: `int[]`
    pub ph: [i32; OPJ_J2K_MAXRLVLS],
    /// C type: `int[]`
    pub pdx: [i32; OPJ_J2K_MAXRLVLS],
    /// C type: `int[]`
    pub pdy: [i32; OPJ_J2K_MAXRLVLS],
    /// C type: `opj_packet_info_t *`
    pub packet: *mut opj_packet_info,
    /// C type: `int`
    pub numpix: i32,
    /// C type: `double`
    pub distotile: f64,
    /// C type: `int`
    pub marknum: i32,
    /// C type: `opj_marker_info_t *`
    pub marker: *mut opj_marker_info,
    /// C type: `int`
    pub maxmarknum: i32,
    /// C type: `int`
    pub num_tps: i32,
    /// C type: `opj_tp_info_t *`
    pub tp: *mut opj_tp_info,
}

impl Default for opj_tile_info {
    fn default() -> Self {
        Self {
            thresh: ptr::null_mut(),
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
pub struct opj_codestream_info {
    /// C type: `double`
    pub d_max: f64,
    /// C type: `int`
    pub packno: i32,
    /// C type: `int`
    pub index_write: i32,
    /// C type: `int`
    pub image_w: i32,
    /// C type: `int`
    pub image_h: i32,
    /// C type: `OPJ_PROG_ORDER`
    pub prog: i32,
    /// C type: `int`
    pub tile_x: i32,
    /// C type: `int`
    pub tile_y: i32,
    /// C type: `int`
    pub tile_ox: i32,
    /// C type: `int`
    pub tile_oy: i32,
    /// C type: `int`
    pub tw: i32,
    /// C type: `int`
    pub th: i32,
    /// C type: `int`
    pub numcomps: i32,
    /// C type: `int`
    pub numlayers: i32,
    /// C type: `int *`
    pub numdecompos: *mut i32,
    /// C type: `int`
    pub marknum: i32,
    /// C type: `opj_marker_info_t *`
    pub marker: *mut opj_marker_info,
    /// C type: `int`
    pub maxmarknum: i32,
    /// C type: `int`
    pub main_head_start: i32,
    /// C type: `int`
    pub main_head_end: i32,
    /// C type: `int`
    pub codestream_size: i32,
    /// C type: `opj_tile_info_t *`
    pub tile: *mut opj_tile_info,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_tccp_info {
    /// C type: `u32`
    pub compno: u32,
    /// C type: `u32`
    pub csty: u32,
    /// C type: `u32`
    pub numresolutions: u32,
    /// C type: `u32`
    pub cblkw: u32,
    /// C type: `u32`
    pub cblkh: u32,
    /// C type: `u32`
    pub cblksty: u32,
    /// C type: `u32`
    pub qmfbid: u32,
    /// C type: `u32`
    pub qntsty: u32,
    /// C type: `u32[]`
    pub stepsizes_mant: [u32; OPJ_J2K_MAXBANDS],
    /// C type: `u32[]`
    pub stepsizes_expn: [u32; OPJ_J2K_MAXBANDS],
    /// C type: `u32`
    pub numgbits: u32,
    /// C type: `i32`
    pub roishift: i32,
    /// C type: `u32[]`
    pub prcw: [u32; OPJ_J2K_MAXRLVLS],
    /// C type: `u32[]`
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
pub struct opj_tile_v2_info {
    /// C type: `int`
    pub tileno: i32,
    /// C type: `u32`
    pub csty: u32,
    /// C type: `OPJ_PROG_ORDER`
    pub prg: opj_prog_order,
    /// C type: `u32`
    pub numlayers: u32,
    /// C type: `u32`
    pub mct: u32,
    /// C type: `opj_tccp_info_t *`
    pub tccp_info: *mut opj_tccp_info,
    pub tccp_info_storage: Vec<opj_tccp_info>,
}

#[derive(Clone, Debug, Default)]
pub struct opj_codestream_info_v2 {
    /// C type: `u32`
    pub tx0: u32,
    /// C type: `u32`
    pub ty0: u32,
    /// C type: `u32`
    pub tdx: u32,
    /// C type: `u32`
    pub tdy: u32,
    /// C type: `u32`
    pub tw: u32,
    /// C type: `u32`
    pub th: u32,
    /// C type: `u32`
    pub nbcomps: u32,
    /// C type: `opj_tile_info_v2_t`
    pub m_default_tile_info: opj_tile_v2_info,
    /// C type: `opj_tile_info_v2_t *`
    pub tile_info: *mut opj_tile_v2_info,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tp_index {
    /// C type: `i64`
    pub start_pos: i64,
    /// C type: `i64`
    pub end_header: i64,
    /// C type: `i64`
    pub end_pos: i64,
}

#[derive(Clone, Debug, Default)]
pub struct opj_tile_index {
    /// C type: `u32`
    pub tileno: u32,
    /// C type: `u32`
    pub nb_tps: u32,
    /// C type: `u32`
    pub current_nb_tps: u32,
    /// C type: `u32`
    pub current_tpsno: u32,
    /// C type: `opj_tp_index_t *`
    pub tp_index: *mut opj_tp_index,
    pub tp_index_storage: Vec<opj_tp_index>,
    /// C type: `u32`
    pub marknum: u32,
    /// C type: `opj_marker_info_t *`
    pub marker: *mut opj_marker_info,
    pub marker_storage: Vec<opj_marker_info>,
    /// C type: `u32`
    pub maxmarknum: u32,
    /// C type: `u32`
    pub nb_packet: u32,
    /// C type: `opj_packet_info_t *`
    pub packet_index: *mut opj_packet_info,
}

#[derive(Clone, Debug, Default)]
pub struct opj_codestream_index {
    /// C type: `i64`
    pub main_head_start: i64,
    /// C type: `i64`
    pub main_head_end: i64,
    /// C type: `u64`
    pub codestream_size: u64,
    /// C type: `u32`
    pub marknum: u32,
    /// C type: `opj_marker_info_t *`
    pub marker: *mut opj_marker_info,
    pub marker_storage: Vec<opj_marker_info>,
    /// C type: `u32`
    pub maxmarknum: u32,
    /// C type: `u32`
    pub nb_of_tiles: u32,
    /// C type: `opj_tile_index_t *`
    pub tile_index: *mut opj_tile_index,
    pub tile_index_storage: Vec<opj_tile_index>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_jp2_metadata {
    /// C type: `i32`
    pub not_used: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_jp2_index {
    /// C type: `i32`
    pub not_used: i32,
}

/// Original C function: `opj_set_info_handler` (openjpeg/src/lib/openjp2/openjpeg.c:44).
pub fn opj_set_info_handler(p_codec: &mut opj_codec_private, handler: Option<event::EventHandler>) {
    p_codec
        .m_event_mgr
        .set_handler(event::EventKind::Info, handler);
}

/// Original C function: `opj_set_warning_handler` (openjpeg/src/lib/openjp2/openjpeg.c:59).
pub fn opj_set_warning_handler(
    p_codec: &mut opj_codec_private,
    handler: Option<event::EventHandler>,
) {
    p_codec
        .m_event_mgr
        .set_handler(event::EventKind::Warning, handler);
}

/// Original C function: `opj_set_error_handler` (openjpeg/src/lib/openjp2/openjpeg.c:74).
pub fn opj_set_error_handler(
    p_codec: &mut opj_codec_private,
    handler: Option<event::EventHandler>,
) {
    p_codec
        .m_event_mgr
        .set_handler(event::EventKind::Error, handler);
}

/// Original C function: `opj_read_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:91).
pub fn opj_read_from_file() -> usize {
    usize::MAX
}

/// Original C function: `opj_get_data_length_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:99).
pub fn opj_get_data_length_from_file() -> u64 {
    0
}

/// Original C function: `opj_write_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:111).
pub fn opj_write_from_file() -> usize {
    0
}

/// Original C function: `opj_skip_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:118).
pub fn opj_skip_from_file() -> i64 {
    -1
}

/// Original C function: `opj_seek_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:128).
pub fn opj_seek_from_file() -> Result<(), cio::StreamError> {
    Err(cio::StreamError::MissingCallback)
}

/// Original C function: `opj_close_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:138).
pub fn opj_close_from_file() {}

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
    if num_threads < 0 {
        return Err(OpenJpegError::InvalidThreadCount);
    }

    match p_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            j2k::opj_j2k_set_threads(&mut *j2k, num_threads as u32)
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            jp2::opj_jp2_set_threads(&mut *jp2, num_threads as u32)
        },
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
        l_codec.m_event_mgr.emit_cstr(
            event::EventKind::Error,
            c"Codec provided to the opj_setup_decoder function is not a decompressor handler.\n",
        );
        return Err(OpenJpegError::NotADecompressor);
    }

    match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            j2k::opj_j2k_setup_decoder(j2k, parameters);
            Ok(())
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            jp2::opj_jp2_setup_decoder(jp2, parameters);
            Ok(())
        },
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
        l_codec.m_event_mgr.emit_cstr(
            event::EventKind::Error,
            c"Codec provided to the opj_decoder_set_strict_mode function is not a decompressor handler.\n",
        );
        return Err(OpenJpegError::NotADecompressor);
    }

    match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            j2k::opj_j2k_decoder_set_strict_mode(j2k, strict);
            Ok(())
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            jp2::opj_jp2_decoder_set_strict_mode(jp2, strict);
            Ok(())
        },
        CodecPayload::None => Err(OpenJpegError::MissingCodec),
    }
}

/// Original C function: `opj_read_header` (openjpeg/src/lib/openjp2/openjpeg.c:461).
pub fn opj_read_header(
    p_stream: &mut cio::Stream,
    p_codec: &mut opj_codec_private,
) -> Result<Option<NonNull<opj_image>>, OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        l_codec.m_event_mgr.emit_cstr(
            event::EventKind::Error,
            c"Codec provided to the opj_read_header function is not a decompressor handler.\n",
        );
        return Err(OpenJpegError::NotADecompressor);
    }

    let mut image = ptr::null_mut();
    let read = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; stream and image-output pointer
            // are converted only for the remaining translated J2K boundary.
            j2k::opj_j2k_read_header(
                p_stream as *mut cio::Stream,
                j2k,
                &mut image,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; stream and image-output pointer
            // are converted only for the remaining translated JP2 boundary.
            jp2::opj_jp2_read_header(
                p_stream as *mut cio::Stream,
                jp2,
                &mut image,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    if read {
        Ok(NonNull::new(image))
    } else {
        Err(OpenJpegError::HeaderReadFailed)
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
        l_codec.m_event_mgr.emit_cstr(
            event::EventKind::Error,
            c"Codec provided to the opj_set_decoded_components function is not a decompressor handler.\n",
        );
        return Err(OpenJpegError::NotADecompressor);
    }

    if apply_color_transforms {
        l_codec.m_event_mgr.emit_cstr(
            event::EventKind::Error,
            c"apply_color_transforms = true is not supported.\n",
        );
        return Err(OpenJpegError::UnsupportedColorTransforms);
    }

    let numcomps =
        u32::try_from(comps_indices.len()).map_err(|_| OpenJpegError::DecodedComponentsFailed)?;
    let set = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the component-index slice is
            // converted only for the remaining translated J2K boundary.
            j2k::opj_j2k_set_decoded_components(
                j2k,
                numcomps,
                comps_indices.as_ptr(),
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the component-index slice is
            // converted only for the remaining translated JP2 boundary.
            jp2::opj_jp2_set_decoded_components(
                jp2,
                numcomps,
                comps_indices.as_ptr(),
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    set.then_some(())
        .ok_or(OpenJpegError::DecodedComponentsFailed)
}

/// Original C function: `opj_decode` (openjpeg/src/lib/openjp2/openjpeg.c:514).
pub fn opj_decode(
    p_codec: &mut opj_codec_private,
    p_stream: &mut cio::Stream,
    p_image: &mut opj_image,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let decoded = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; stream/image references are
            // converted only for the remaining translated J2K boundary.
            j2k::opj_j2k_decode(
                j2k,
                p_stream as *mut cio::Stream,
                p_image as *mut opj_image,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; stream/image references are
            // converted only for the remaining translated JP2 boundary.
            jp2::opj_jp2_decode(
                jp2,
                p_stream as *mut cio::Stream,
                p_image as *mut opj_image,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    decoded.then_some(()).ok_or(OpenJpegError::DecodeFailed)
}

/// Original C function: `opj_set_decode_area` (openjpeg/src/lib/openjp2/openjpeg.c:535).
pub fn opj_set_decode_area(
    p_codec: &mut opj_codec_private,
    p_image: &mut opj_image,
    p_start_x: i32,
    p_start_y: i32,
    p_end_x: i32,
    p_end_y: i32,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let set = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the image reference is
            // converted only for the remaining translated J2K boundary.
            j2k::opj_j2k_set_decode_area(
                j2k,
                p_image as *mut opj_image,
                p_start_x,
                p_start_y,
                p_end_x,
                p_end_y,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the image reference is
            // converted only for the remaining translated JP2 boundary.
            jp2::opj_jp2_set_decode_area(
                jp2,
                p_image as *mut opj_image,
                p_start_x,
                p_start_y,
                p_end_x,
                p_end_y,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    set.then_some(()).ok_or(OpenJpegError::DecodeAreaFailed)
}

/// Original C function: `opj_read_tile_header` (openjpeg/src/lib/openjp2/openjpeg.c:558).
pub fn opj_read_tile_header(
    p_codec: &mut opj_codec_private,
    p_stream: &mut cio::Stream,
) -> Result<TileHeader, OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let mut tile_index = 0;
    let mut data_size = 0;
    let mut tile_x0 = 0;
    let mut tile_y0 = 0;
    let mut tile_x1 = 0;
    let mut tile_y1 = 0;
    let mut nb_comps = 0;
    let mut should_go_on = false;

    let read = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; stack output slots and the stream
            // reference are converted only for the remaining translated J2K boundary.
            let mut go_on = 0;
            let result = j2k::opj_j2k_read_tile_header(
                j2k,
                &mut tile_index,
                &mut data_size,
                &mut tile_x0,
                &mut tile_y0,
                &mut tile_x1,
                &mut tile_y1,
                &mut nb_comps,
                &mut go_on,
                p_stream as *mut cio::Stream,
                &mut l_codec.m_event_mgr,
            );
            should_go_on = go_on != 0;
            result
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; stack output slots and the stream
            // reference are converted only for the remaining translated JP2 boundary.
            jp2::opj_jp2_read_tile_header(
                jp2,
                &mut tile_index,
                &mut data_size,
                &mut tile_x0,
                &mut tile_y0,
                &mut tile_x1,
                &mut tile_y1,
                &mut nb_comps,
                &mut should_go_on,
                p_stream as *mut cio::Stream,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    if read {
        Ok(TileHeader {
            tile_index,
            data_size,
            tile_x0: Some(tile_x0),
            tile_y0: Some(tile_y0),
            tile_x1: Some(tile_x1),
            tile_y1: Some(tile_y1),
            nb_comps: Some(nb_comps),
            should_go_on,
        })
    } else {
        Err(OpenJpegError::TileHeaderReadFailed)
    }
}

/// Original C function: `opj_decode_tile_data` (openjpeg/src/lib/openjp2/openjpeg.c:589).
pub fn opj_decode_tile_data(
    p_codec: &mut opj_codec_private,
    p_tile_index: u32,
    p_data: &mut [u8],
    p_stream: &mut cio::Stream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }
    let p_data_size = u32::try_from(p_data.len()).map_err(|_| OpenJpegError::InvalidTileData)?;

    let decoded = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; data/stream references are
            // converted only for the remaining translated J2K boundary.
            j2k::opj_j2k_decode_tile(
                j2k,
                p_tile_index,
                p_data.as_mut_ptr(),
                p_data_size,
                p_stream as *mut cio::Stream,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; data/stream references are
            // converted only for the remaining translated JP2 boundary.
            jp2::opj_jp2_decode_tile(
                jp2,
                p_tile_index,
                p_data.as_mut_ptr(),
                p_data_size,
                p_stream as *mut cio::Stream,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    decoded.then_some(()).ok_or(OpenJpegError::DecodeTileFailed)
}

/// Original C function: `opj_get_decoded_tile` (openjpeg/src/lib/openjp2/openjpeg.c:615).
pub fn opj_get_decoded_tile(
    p_codec: &mut opj_codec_private,
    p_stream: &mut cio::Stream,
    p_image: &mut opj_image,
    tile_index: u32,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let decoded = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; stream/image references are
            // converted only for the remaining translated J2K boundary.
            j2k::opj_j2k_get_tile(
                j2k,
                p_stream as *mut cio::Stream,
                p_image as *mut opj_image,
                &mut l_codec.m_event_mgr,
                tile_index,
            )
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; stream/image references are
            // converted only for the remaining translated JP2 boundary.
            jp2::opj_jp2_get_tile(
                jp2,
                p_stream as *mut cio::Stream,
                p_image as *mut opj_image,
                &mut l_codec.m_event_mgr,
                tile_index,
            )
        },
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

    let set = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            j2k::opj_j2k_set_decoded_resolution_factor(j2k, res_factor, &mut l_codec.m_event_mgr)
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            jp2::opj_jp2_set_decoded_resolution_factor(jp2, res_factor, &mut l_codec.m_event_mgr)
        },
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

    let encoder_setup_succeeded = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            j2k::opj_j2k_setup_encoder(j2k, parameters, p_image, &mut l_codec.m_event_mgr)
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private` until destruction.
            jp2::opj_jp2_setup_encoder(jp2, parameters, p_image, &mut l_codec.m_event_mgr)
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    encoder_setup_succeeded
        .then_some(())
        .ok_or(OpenJpegError::EncoderSetupFailed)
}

/// Original C function: `opj_encoder_set_extra_options` (openjpeg/src/lib/openjp2/openjpeg.c:852).
pub fn opj_encoder_set_extra_options(
    p_codec: &mut opj_codec_private,
    options: Option<NonNull<*const i8>>,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let options = options.map_or(ptr::null(), |options| options.as_ptr());
    let applied = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; `options` is still a
            // transitional null-terminated C string pointer array.
            j2k::opj_j2k_encoder_set_extra_options(j2k, options, &mut l_codec.m_event_mgr)
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; `options` is still a
            // transitional null-terminated C string pointer array.
            jp2::opj_jp2_encoder_set_extra_options(jp2, options, &mut l_codec.m_event_mgr)
        },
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
    p_stream: &mut cio::Stream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let started = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; references are converted to raw
            // pointers only for the remaining translated J2K boundary.
            j2k::opj_j2k_start_compress(
                j2k,
                p_stream as *mut cio::Stream,
                p_image as *mut opj_image,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; references are converted to raw
            // pointers only for the remaining translated JP2 boundary.
            jp2::opj_jp2_start_compress(
                jp2,
                p_stream as *mut cio::Stream,
                p_image as *mut opj_image,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    started
        .then_some(())
        .ok_or(OpenJpegError::CompressionFailed)
}

/// Original C function: `opj_encode` (openjpeg/src/lib/openjp2/openjpeg.c:890).
pub fn opj_encode(
    p_info: &mut opj_codec_private,
    p_stream: &mut cio::Stream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_info;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let encoded = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the stream reference is converted
            // only for the remaining translated J2K boundary.
            j2k::opj_j2k_encode(j2k, p_stream as *mut cio::Stream, &mut l_codec.m_event_mgr)
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the stream reference is converted
            // only for the remaining translated JP2 boundary.
            jp2::opj_jp2_encode(jp2, p_stream as *mut cio::Stream, &mut l_codec.m_event_mgr)
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    encoded.then_some(()).ok_or(OpenJpegError::EncodeFailed)
}

/// Original C function: `opj_end_compress` (openjpeg/src/lib/openjp2/openjpeg.c:907).
pub fn opj_end_compress(
    p_codec: &mut opj_codec_private,
    p_stream: &mut cio::Stream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }

    let ended = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the stream reference is converted
            // only for the remaining translated J2K boundary.
            j2k::opj_j2k_end_compress(j2k, p_stream as *mut cio::Stream, &mut l_codec.m_event_mgr)
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the stream reference is converted
            // only for the remaining translated JP2 boundary.
            jp2::opj_jp2_end_compress(jp2, p_stream as *mut cio::Stream, &mut l_codec.m_event_mgr)
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    ended.then_some(()).ok_or(OpenJpegError::CompressionFailed)
}

/// Original C function: `opj_end_decompress` (openjpeg/src/lib/openjp2/openjpeg.c:924).
pub fn opj_end_decompress(
    p_codec: &mut opj_codec_private,
    p_stream: &mut cio::Stream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return Err(OpenJpegError::NotADecompressor);
    }

    let ended = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the stream reference is converted
            // only for the remaining translated J2K boundary.
            j2k::opj_j2k_end_decompress(j2k, p_stream as *mut cio::Stream, &mut l_codec.m_event_mgr)
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; the stream reference is converted
            // only for the remaining translated JP2 boundary.
            jp2::opj_jp2_end_decompress(jp2, p_stream as *mut cio::Stream, &mut l_codec.m_event_mgr)
        },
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
    parameters.mct_data = parameters.mct_data_storage.as_mut_ptr();

    let matrix_bytes = unsafe {
        // Safety: `p_encoding_matrix` has at least `matrix_values` initialized
        // `f32` entries; this preserves the original byte-for-byte MCT storage
        // layout expected by the remaining encoder setup boundary.
        core::slice::from_raw_parts(p_encoding_matrix.as_ptr() as *const u8, l_matrix_size)
    };
    let dc_shift_bytes = unsafe {
        // Safety: `p_dc_shift` has at least `nb_comp` initialized `i32` entries;
        // this preserves the original byte-for-byte MCT storage layout.
        core::slice::from_raw_parts(p_dc_shift.as_ptr() as *const u8, l_dc_shift_size)
    };
    parameters.mct_data_storage[..l_matrix_size].copy_from_slice(matrix_bytes);
    parameters.mct_data_storage[l_matrix_size..l_mct_total_size].copy_from_slice(dc_shift_bytes);

    Ok(())
}

/// Original C function: `opj_write_tile` (openjpeg/src/lib/openjp2/openjpeg.c:974).
pub fn opj_write_tile(
    p_codec: &mut opj_codec_private,
    p_tile_index: u32,
    p_data: &mut [u8],
    p_stream: &mut cio::Stream,
) -> Result<(), OpenJpegError> {
    let l_codec = p_codec;

    if l_codec.is_decompressor {
        return Err(OpenJpegError::NotACompressor);
    }
    let p_data_size = u32::try_from(p_data.len()).map_err(|_| OpenJpegError::InvalidTileData)?;

    let written = match l_codec.codec {
        CodecPayload::J2k(j2k) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; data/stream references are
            // converted only for the remaining translated J2K boundary.
            j2k::opj_j2k_write_tile(
                j2k,
                p_tile_index,
                p_data.as_mut_ptr(),
                p_data_size,
                p_stream as *mut cio::Stream,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::Jp2(jp2) => unsafe {
            // Safety: codec payloads are created by the OpenJPEG constructors and
            // remain owned by `opj_codec_private`; data/stream references are
            // converted only for the remaining translated JP2 boundary.
            jp2::opj_jp2_write_tile(
                jp2,
                p_tile_index,
                p_data.as_mut_ptr(),
                p_data_size,
                p_stream as *mut cio::Stream,
                &mut l_codec.m_event_mgr,
            )
        },
        CodecPayload::None => return Err(OpenJpegError::MissingCodec),
    };

    written.then_some(()).ok_or(OpenJpegError::WriteTileFailed)
}

/// Original C function: `opj_destroy_codec` (openjpeg/src/lib/openjp2/openjpeg.c:1001).
pub fn opj_destroy_codec(mut p_codec: Box<opj_codec_private>) {
    unsafe {
        // Safety: codec payloads are created by the OpenJPEG constructors and
        // remain uniquely owned by this `Box<opj_codec_private>` until destroy.
        match p_codec.codec {
            CodecPayload::J2k(j2k) => j2k::opj_j2k_destroy(j2k),
            CodecPayload::Jp2(jp2) => jp2::opj_jp2_destroy(jp2),
            CodecPayload::None => {}
        }
    }

    p_codec.codec = CodecPayload::None;
}

/// Original C function: `opj_dump_codec` (openjpeg/src/lib/openjp2/openjpeg.c:1019).
pub fn opj_dump_codec(
    p_codec: &mut opj_codec_private,
    info_flag: i32,
    output_stream: &mut dyn Write,
) {
    let l_codec = p_codec;

    unsafe {
        // Safety: codec payloads are created by the OpenJPEG constructors and
        // remain owned by `opj_codec_private`; `output_stream` is a live Rust
        // writer borrowed for the duration of the dump call.
        match l_codec.codec {
            CodecPayload::J2k(j2k) => j2k::j2k_dump(j2k, info_flag, output_stream),
            CodecPayload::Jp2(jp2) => jp2::jp2_dump(jp2, info_flag, output_stream),
            CodecPayload::None => {}
        }
    }
}

/// Original C function: `opj_get_cstr_info` (openjpeg/src/lib/openjp2/openjpeg.c:1035).
pub fn opj_get_cstr_info(
    p_codec: &mut opj_codec_private,
) -> Option<NonNull<opj_codestream_info_v2>> {
    let l_codec = p_codec;

    let cstr_info = unsafe {
        // Safety: codec payloads are created by the OpenJPEG constructors and
        // remain owned by `opj_codec_private`; the returned codestream-info
        // pointer, when present, is owned by the caller.
        match l_codec.codec {
            CodecPayload::J2k(j2k) => j2k::j2k_get_cstr_info(j2k),
            CodecPayload::Jp2(jp2) => jp2::jp2_get_cstr_info(jp2),
            CodecPayload::None => ptr::null_mut(),
        }
    };

    NonNull::new(cstr_info)
}

/// Original C function: `opj_destroy_cstr_info` (openjpeg/src/lib/openjp2/openjpeg.c:1046).
pub fn opj_destroy_cstr_info(cstr_info: NonNull<opj_codestream_info_v2>) {
    unsafe {
        // Safety: `cstr_info` must be an owning pointer returned by
        // `opj_get_cstr_info`; consuming `NonNull` avoids the old nullable
        // double-pointer clearing API.
        let mut cstr_info = Box::from_raw(cstr_info.as_ptr());
        cstr_info.m_default_tile_info.tccp_info_storage.clear();
        cstr_info.m_default_tile_info.tccp_info = ptr::null_mut();
        if !cstr_info.tile_info.is_null() { /* FIXME not used for the moment */ }
    }
}

/// Original C function: `opj_get_cstr_index` (openjpeg/src/lib/openjp2/openjpeg.c:1064).
pub fn opj_get_cstr_index(
    p_codec: &mut opj_codec_private,
) -> Option<NonNull<opj_codestream_index>> {
    let l_codec = p_codec;

    let cstr_index = unsafe {
        // Safety: codec payloads are created by the OpenJPEG constructors and
        // remain owned by `opj_codec_private`; the returned codestream-index
        // pointer, when present, is owned by the caller.
        match l_codec.codec {
            CodecPayload::J2k(j2k) => j2k::j2k_get_cstr_index(j2k),
            CodecPayload::Jp2(jp2) => jp2::jp2_get_cstr_index(jp2),
            CodecPayload::None => ptr::null_mut(),
        }
    };

    NonNull::new(cstr_index)
}

/// Original C function: `opj_destroy_cstr_index` (openjpeg/src/lib/openjp2/openjpeg.c:1074).
pub fn opj_destroy_cstr_index(p_cstr_index: NonNull<opj_codestream_index>) {
    unsafe {
        // Safety: `p_cstr_index` must be an owning pointer returned by
        // `opj_get_cstr_index`; consuming `NonNull` avoids the old nullable
        // double-pointer clearing API.
        j2k::j2k_destroy_cstr_index(p_cstr_index.as_ptr());
    }
}
