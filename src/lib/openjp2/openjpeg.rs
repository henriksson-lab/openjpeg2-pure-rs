use super::*;
use core::mem::size_of;
use core::ptr;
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
        unsafe { core::mem::zeroed() }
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
        unsafe { core::mem::zeroed() }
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
pub unsafe fn opj_set_info_handler(
    p_codec: &mut opj_codec_private,
    handler: Option<event::EventHandler>,
) -> bool {
    let l_codec = p_codec;

    l_codec
        .m_event_mgr
        .set_handler(event::EventKind::Info, handler);

    true
}

/// Original C function: `opj_set_warning_handler` (openjpeg/src/lib/openjp2/openjpeg.c:59).
pub unsafe fn opj_set_warning_handler(
    p_codec: &mut opj_codec_private,
    handler: Option<event::EventHandler>,
) -> bool {
    let l_codec = p_codec;

    l_codec
        .m_event_mgr
        .set_handler(event::EventKind::Warning, handler);

    true
}

/// Original C function: `opj_set_error_handler` (openjpeg/src/lib/openjp2/openjpeg.c:74).
pub unsafe fn opj_set_error_handler(
    p_codec: &mut opj_codec_private,
    handler: Option<event::EventHandler>,
) -> bool {
    let l_codec = p_codec;

    l_codec
        .m_event_mgr
        .set_handler(event::EventKind::Error, handler);

    true
}

/// Original C function: `opj_read_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:91).
pub unsafe fn opj_read_from_file() -> usize {
    usize::MAX
}

/// Original C function: `opj_get_data_length_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:99).
pub unsafe fn opj_get_data_length_from_file() -> u64 {
    0
}

/// Original C function: `opj_write_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:111).
pub unsafe fn opj_write_from_file() -> usize {
    0
}

/// Original C function: `opj_skip_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:118).
pub unsafe fn opj_skip_from_file() -> i64 {
    -1
}

/// Original C function: `opj_seek_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:128).
pub unsafe fn opj_seek_from_file() -> bool {
    false
}

/// Original C function: `opj_close_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:138).
pub unsafe fn opj_close_from_file() {}

/// Original C function: `DllMain` (openjpeg/src/lib/openjp2/openjpeg.c:152).
pub unsafe fn dll_main() -> bool {
    true
}

/// Original C function: `opj_set_default_decoder_parameters` (openjpeg/src/lib/openjp2/openjpeg.c:387).
pub unsafe fn opj_set_default_decoder_parameters(parameters: *mut opj_dparameters) {
    if !parameters.is_null() {
        ptr::write_bytes(parameters, 0, 1);
        (*parameters).cp_layer = 0;
        (*parameters).cp_reduce = 0;
        (*parameters).decod_format = -1;
        (*parameters).cod_format = -1;
        (*parameters).flags = 0;
        (*parameters).jpwl_correct = false;
        (*parameters).jpwl_exp_comps = JPWL_EXPECTED_COMPONENTS;
        (*parameters).jpwl_max_tiles = JPWL_MAXIMUM_TILES;
    }
}

/// Original C function: `opj_codec_set_threads` (openjpeg/src/lib/openjp2/openjpeg.c:410).
pub unsafe fn opj_codec_set_threads(p_codec: &mut opj_codec_private, num_threads: i32) -> bool {
    if num_threads >= 0 {
        let l_codec = p_codec;
        match l_codec.codec {
            CodecPayload::J2k(j2k) => return j2k::opj_j2k_set_threads(j2k, num_threads as u32),
            CodecPayload::Jp2(jp2) => return jp2::opj_jp2_set_threads(jp2, num_threads as u32),
            CodecPayload::None => {}
        }
    }
    false
}

/// Original C function: `opj_setup_decoder` (openjpeg/src/lib/openjp2/openjpeg.c:421).
pub unsafe fn opj_setup_decoder(
    p_codec: &mut opj_codec_private,
    parameters: *mut opj_dparameters,
) -> bool {
    if !parameters.is_null() {
        let l_codec = p_codec;

        if !l_codec.is_decompressor {
            l_codec.m_event_mgr.emit_cstr(
                event::EventKind::Error,
                b"Codec provided to the opj_setup_decoder function is not a decompressor handler.\n\0"
                    .as_ptr() as *const i8,
            );
            return false;
        }

        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                j2k::opj_j2k_setup_decoder(j2k, parameters);
                return true;
            }
            CodecPayload::Jp2(jp2) => {
                jp2::opj_jp2_setup_decoder(jp2, parameters);
                return true;
            }
            CodecPayload::None => {}
        }
    }
    false
}

/// Original C function: `opj_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/openjpeg.c:441).
pub unsafe fn opj_decoder_set_strict_mode(p_codec: &mut opj_codec_private, strict: bool) -> bool {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        l_codec.m_event_mgr.emit_cstr(
            event::EventKind::Error,
            b"Codec provided to the opj_decoder_set_strict_mode function is not a decompressor handler.\n\0"
                .as_ptr() as *const i8,
        );
        return false;
    }

    match l_codec.codec {
        CodecPayload::J2k(j2k) => {
            j2k::opj_j2k_decoder_set_strict_mode(j2k, strict);
            return true;
        }
        CodecPayload::Jp2(jp2) => {
            jp2::opj_jp2_decoder_set_strict_mode(jp2, strict);
            return true;
        }
        CodecPayload::None => {}
    }
    false
}

/// Original C function: `opj_read_header` (openjpeg/src/lib/openjp2/openjpeg.c:461).
pub unsafe fn opj_read_header(
    p_stream: *mut cio::Stream,
    p_codec: &mut opj_codec_private,
    p_image: *mut *mut opj_image,
) -> bool {
    if !p_stream.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            l_codec.m_event_mgr.emit_cstr(
                event::EventKind::Error,
                b"Codec provided to the opj_read_header function is not a decompressor handler.\n\0"
                    .as_ptr() as *const i8,
            );
            return false;
        }

        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                return j2k::opj_j2k_read_header(l_stream, j2k, p_image, &mut l_codec.m_event_mgr);
            }
            CodecPayload::Jp2(jp2) => {
                return jp2::opj_jp2_read_header(l_stream, jp2, p_image, &mut l_codec.m_event_mgr);
            }
            CodecPayload::None => {}
        }
    }

    false
}

/// Original C function: `opj_set_decoded_components` (openjpeg/src/lib/openjp2/openjpeg.c:485).
pub unsafe fn opj_set_decoded_components(
    p_codec: &mut opj_codec_private,
    numcomps: u32,
    comps_indices: *const u32,
    apply_color_transforms: bool,
) -> bool {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        l_codec.m_event_mgr.emit_cstr(
            event::EventKind::Error,
            b"Codec provided to the opj_set_decoded_components function is not a decompressor handler.\n\0"
                .as_ptr() as *const i8,
        );
        return false;
    }

    if apply_color_transforms {
        l_codec.m_event_mgr.emit_cstr(
            event::EventKind::Error,
            b"apply_color_transforms = true is not supported.\n\0".as_ptr() as *const i8,
        );
        return false;
    }

    match l_codec.codec {
        CodecPayload::J2k(j2k) => {
            return j2k::opj_j2k_set_decoded_components(
                j2k,
                numcomps,
                comps_indices,
                &mut l_codec.m_event_mgr,
            );
        }
        CodecPayload::Jp2(jp2) => {
            return jp2::opj_jp2_set_decoded_components(
                jp2,
                numcomps,
                comps_indices,
                &mut l_codec.m_event_mgr,
            );
        }
        CodecPayload::None => {}
    }
    false
}

/// Original C function: `opj_decode` (openjpeg/src/lib/openjp2/openjpeg.c:514).
pub unsafe fn opj_decode(
    p_codec: &mut opj_codec_private,
    p_stream: *mut cio::Stream,
    p_image: *mut opj_image,
) -> bool {
    if !p_stream.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            return false;
        }

        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                return j2k::opj_j2k_decode(j2k, l_stream, p_image, &mut l_codec.m_event_mgr);
            }
            CodecPayload::Jp2(jp2) => {
                return jp2::opj_jp2_decode(jp2, l_stream, p_image, &mut l_codec.m_event_mgr);
            }
            CodecPayload::None => {}
        }
    }

    false
}

/// Original C function: `opj_set_decode_area` (openjpeg/src/lib/openjp2/openjpeg.c:535).
pub unsafe fn opj_set_decode_area(
    p_codec: &mut opj_codec_private,
    p_image: *mut opj_image,
    p_start_x: i32,
    p_start_y: i32,
    p_end_x: i32,
    p_end_y: i32,
) -> bool {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        return false;
    }

    match l_codec.codec {
        CodecPayload::J2k(j2k) => {
            return j2k::opj_j2k_set_decode_area(
                j2k,
                p_image,
                p_start_x,
                p_start_y,
                p_end_x,
                p_end_y,
                &mut l_codec.m_event_mgr,
            );
        }
        CodecPayload::Jp2(jp2) => {
            return jp2::opj_jp2_set_decode_area(
                jp2,
                p_image,
                p_start_x,
                p_start_y,
                p_end_x,
                p_end_y,
                &mut l_codec.m_event_mgr,
            );
        }
        CodecPayload::None => {}
    }
    false
}

/// Original C function: `opj_read_tile_header` (openjpeg/src/lib/openjp2/openjpeg.c:558).
pub unsafe fn opj_read_tile_header(
    p_codec: &mut opj_codec_private,
    p_stream: *mut cio::Stream,
    p_tile_index: *mut u32,
    p_data_size: *mut u32,
    p_tile_x0: *mut i32,
    p_tile_y0: *mut i32,
    p_tile_x1: *mut i32,
    p_tile_y1: *mut i32,
    p_nb_comps: *mut u32,
    p_should_go_on: *mut bool,
) -> bool {
    if !p_stream.is_null() && !p_data_size.is_null() && !p_tile_index.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            return false;
        }

        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                let mut go_on = 0;
                let result = j2k::opj_j2k_read_tile_header(
                    j2k,
                    p_tile_index,
                    p_data_size,
                    p_tile_x0,
                    p_tile_y0,
                    p_tile_x1,
                    p_tile_y1,
                    p_nb_comps,
                    &mut go_on,
                    l_stream,
                    &mut l_codec.m_event_mgr,
                );
                if !p_should_go_on.is_null() {
                    *p_should_go_on = go_on != 0;
                }
                return result;
            }
            CodecPayload::Jp2(jp2) => {
                return jp2::opj_jp2_read_tile_header(
                    jp2,
                    p_tile_index,
                    p_data_size,
                    p_tile_x0,
                    p_tile_y0,
                    p_tile_x1,
                    p_tile_y1,
                    p_nb_comps,
                    p_should_go_on,
                    l_stream,
                    &mut l_codec.m_event_mgr,
                );
            }
            CodecPayload::None => {}
        }
    }
    false
}

/// Original C function: `opj_decode_tile_data` (openjpeg/src/lib/openjp2/openjpeg.c:589).
pub unsafe fn opj_decode_tile_data(
    p_codec: &mut opj_codec_private,
    p_tile_index: u32,
    p_data: *mut u8,
    p_data_size: u32,
    p_stream: *mut cio::Stream,
) -> bool {
    if !p_data.is_null() && !p_stream.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            return false;
        }

        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                return j2k::opj_j2k_decode_tile(
                    j2k,
                    p_tile_index,
                    p_data,
                    p_data_size,
                    l_stream,
                    &mut l_codec.m_event_mgr,
                );
            }
            CodecPayload::Jp2(jp2) => {
                return jp2::opj_jp2_decode_tile(
                    jp2,
                    p_tile_index,
                    p_data,
                    p_data_size,
                    l_stream,
                    &mut l_codec.m_event_mgr,
                );
            }
            CodecPayload::None => {}
        }
    }
    false
}

/// Original C function: `opj_get_decoded_tile` (openjpeg/src/lib/openjp2/openjpeg.c:615).
pub unsafe fn opj_get_decoded_tile(
    p_codec: &mut opj_codec_private,
    p_stream: *mut cio::Stream,
    p_image: *mut opj_image,
    tile_index: u32,
) -> bool {
    if !p_stream.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            return false;
        }

        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                return j2k::opj_j2k_get_tile(
                    j2k,
                    l_stream,
                    p_image,
                    &mut l_codec.m_event_mgr,
                    tile_index,
                );
            }
            CodecPayload::Jp2(jp2) => {
                return jp2::opj_jp2_get_tile(
                    jp2,
                    l_stream,
                    p_image,
                    &mut l_codec.m_event_mgr,
                    tile_index,
                );
            }
            CodecPayload::None => {}
        }
    }

    false
}

/// Original C function: `opj_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/openjpeg.c:639).
pub unsafe fn opj_set_decoded_resolution_factor(
    p_codec: &mut opj_codec_private,
    res_factor: u32,
) -> bool {
    let l_codec = p_codec;

    match l_codec.codec {
        CodecPayload::J2k(j2k) => {
            return j2k::opj_j2k_set_decoded_resolution_factor(
                j2k,
                res_factor,
                &mut l_codec.m_event_mgr,
            );
        }
        CodecPayload::Jp2(jp2) => {
            return jp2::opj_jp2_set_decoded_resolution_factor(
                jp2,
                res_factor,
                &mut l_codec.m_event_mgr,
            );
        }
        CodecPayload::None => {}
    }
    false
}

/// Original C function: `opj_set_default_encoder_parameters` (openjpeg/src/lib/openjp2/openjpeg.c:771).
pub unsafe fn opj_set_default_encoder_parameters(parameters: *mut opj_cparameters) {
    if !parameters.is_null() {
        *parameters = opj_cparameters::default();
        (*parameters).cp_cinema = OPJ_OFF;
        (*parameters).rsiz = OPJ_PROFILE_NONE;
        (*parameters).max_comp_size = 0;
        (*parameters).numresolution = OPJ_COMP_PARAM_DEFAULT_NUMRESOLUTION;
        (*parameters).cp_rsiz = OPJ_STD_RSIZ;
        (*parameters).cblockw_init = OPJ_COMP_PARAM_DEFAULT_CBLOCKW;
        (*parameters).cblockh_init = OPJ_COMP_PARAM_DEFAULT_CBLOCKH;
        (*parameters).prog_order = opj_prog_order::Lrcp;
        (*parameters).roi_compno = -1;
        (*parameters).subsampling_dx = 1;
        (*parameters).subsampling_dy = 1;
        (*parameters).tp_on = 0;
        (*parameters).decod_format = -1;
        (*parameters).cod_format = -1;
        (*parameters).tcp_rates[0] = 0.0;
        (*parameters).tcp_numlayers = 0;
        (*parameters).cp_disto_alloc = false;
        (*parameters).cp_fixed_alloc = false;
        (*parameters).cp_fixed_quality = false;
        (*parameters).jpip_on = false;
        (*parameters).jpwl_epc_on = false;
        (*parameters).jpwl_hprot_mh = -1;

        let mut i = 0usize;
        while i < JPWL_MAX_NO_TILESPECS {
            (*parameters).jpwl_hprot_tph_tileno[i] = -1;
            (*parameters).jpwl_hprot_tph[i] = 0;
            i += 1;
        }

        i = 0;
        while i < JPWL_MAX_NO_PACKSPECS {
            (*parameters).jpwl_pprot_tileno[i] = -1;
            (*parameters).jpwl_pprot_packno[i] = -1;
            (*parameters).jpwl_pprot[i] = 0;
            i += 1;
        }

        (*parameters).jpwl_sens_size = 0;
        (*parameters).jpwl_sens_addr = 0;
        (*parameters).jpwl_sens_range = 0;
        (*parameters).jpwl_sens_mh = -1;

        i = 0;
        while i < JPWL_MAX_NO_TILESPECS {
            (*parameters).jpwl_sens_tph_tileno[i] = -1;
            (*parameters).jpwl_sens_tph[i] = -1;
            i += 1;
        }
    }
}

/// Original C function: `opj_setup_encoder` (openjpeg/src/lib/openjp2/openjpeg.c:832).
pub unsafe fn opj_setup_encoder(
    p_codec: &mut opj_codec_private,
    parameters: *mut opj_cparameters,
    p_image: *mut opj_image,
) -> bool {
    if !parameters.is_null() && !p_image.is_null() {
        let l_codec = p_codec;

        if !l_codec.is_decompressor {
            match l_codec.codec {
                CodecPayload::J2k(j2k) => {
                    return j2k::opj_j2k_setup_encoder(
                        j2k,
                        parameters,
                        p_image,
                        &mut l_codec.m_event_mgr,
                    );
                }
                CodecPayload::Jp2(jp2) => {
                    return jp2::opj_jp2_setup_encoder(
                        jp2,
                        parameters,
                        p_image,
                        &mut l_codec.m_event_mgr,
                    );
                }
                CodecPayload::None => {}
            }
        }
    }

    false
}

/// Original C function: `opj_encoder_set_extra_options` (openjpeg/src/lib/openjp2/openjpeg.c:852).
pub unsafe fn opj_encoder_set_extra_options(
    p_codec: &mut opj_codec_private,
    options: *const *const i8,
) -> bool {
    let l_codec = p_codec;

    if !l_codec.is_decompressor {
        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                return j2k::opj_j2k_encoder_set_extra_options(
                    j2k,
                    options,
                    &mut l_codec.m_event_mgr,
                );
            }
            CodecPayload::Jp2(jp2) => {
                return jp2::opj_jp2_encoder_set_extra_options(
                    jp2,
                    options,
                    &mut l_codec.m_event_mgr,
                );
            }
            CodecPayload::None => {}
        }
    }

    false
}

/// Original C function: `opj_start_compress` (openjpeg/src/lib/openjp2/openjpeg.c:871).
pub unsafe fn opj_start_compress(
    p_codec: &mut opj_codec_private,
    p_image: *mut opj_image,
    p_stream: *mut cio::Stream,
) -> bool {
    if !p_stream.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            match l_codec.codec {
                CodecPayload::J2k(j2k) => {
                    return j2k::opj_j2k_start_compress(
                        j2k,
                        l_stream,
                        p_image,
                        &mut l_codec.m_event_mgr,
                    );
                }
                CodecPayload::Jp2(jp2) => {
                    return jp2::opj_jp2_start_compress(
                        jp2,
                        l_stream,
                        p_image,
                        &mut l_codec.m_event_mgr,
                    );
                }
                CodecPayload::None => {}
            }
        }
    }

    false
}

/// Original C function: `opj_encode` (openjpeg/src/lib/openjp2/openjpeg.c:890).
pub unsafe fn opj_encode(p_info: &mut opj_codec_private, p_stream: *mut cio::Stream) -> bool {
    if !p_stream.is_null() {
        let l_codec = p_info;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            match l_codec.codec {
                CodecPayload::J2k(j2k) => {
                    return j2k::opj_j2k_encode(j2k, l_stream, &mut l_codec.m_event_mgr);
                }
                CodecPayload::Jp2(jp2) => {
                    return jp2::opj_jp2_encode(jp2, l_stream, &mut l_codec.m_event_mgr);
                }
                CodecPayload::None => {}
            }
        }
    }

    false
}

/// Original C function: `opj_end_compress` (openjpeg/src/lib/openjp2/openjpeg.c:907).
pub unsafe fn opj_end_compress(
    p_codec: &mut opj_codec_private,
    p_stream: *mut cio::Stream,
) -> bool {
    if !p_stream.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            match l_codec.codec {
                CodecPayload::J2k(j2k) => {
                    return j2k::opj_j2k_end_compress(j2k, l_stream, &mut l_codec.m_event_mgr);
                }
                CodecPayload::Jp2(jp2) => {
                    return jp2::opj_jp2_end_compress(jp2, l_stream, &mut l_codec.m_event_mgr);
                }
                CodecPayload::None => {}
            }
        }
    }
    false
}

/// Original C function: `opj_end_decompress` (openjpeg/src/lib/openjp2/openjpeg.c:924).
pub unsafe fn opj_end_decompress(
    p_codec: &mut opj_codec_private,
    p_stream: *mut cio::Stream,
) -> bool {
    if !p_stream.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if !l_codec.is_decompressor {
            return false;
        }

        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                return j2k::opj_j2k_end_decompress(j2k, l_stream, &mut l_codec.m_event_mgr);
            }
            CodecPayload::Jp2(jp2) => {
                return jp2::opj_jp2_end_decompress(jp2, l_stream, &mut l_codec.m_event_mgr);
            }
            CodecPayload::None => {}
        }
    }

    false
}

/// Original C function: `opj_set_MCT` (openjpeg/src/lib/openjp2/openjpeg.c:944).
pub unsafe fn opj_set_mct(
    parameters: *mut opj_cparameters,
    p_encoding_matrix: *const f32,
    p_dc_shift: *const i32,
    p_nb_comp: u32,
) -> bool {
    let l_matrix_size = p_nb_comp
        .wrapping_mul(p_nb_comp)
        .wrapping_mul(size_of::<f32>() as u32);
    let l_dc_shift_size = p_nb_comp.wrapping_mul(size_of::<i32>() as u32);
    let l_mct_total_size = l_matrix_size.wrapping_add(l_dc_shift_size);

    if (u32::from((*parameters).rsiz) & u32::from(OPJ_PROFILE_PART2)) != 0 {
        (*parameters).rsiz |= OPJ_EXTENSION_MCT;
    } else {
        (*parameters).rsiz = OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT;
    }
    (*parameters).irreversible = true;

    (*parameters).tcp_mct = 2;
    (*parameters)
        .mct_data_storage
        .resize(l_mct_total_size as usize, 0);
    (*parameters).mct_data = (*parameters).mct_data_storage.as_mut_ptr();

    ptr::copy_nonoverlapping(
        p_encoding_matrix as *const u8,
        (*parameters).mct_data,
        l_matrix_size as usize,
    );
    ptr::copy_nonoverlapping(
        p_dc_shift as *const u8,
        ((*parameters).mct_data).add(l_matrix_size as usize),
        l_dc_shift_size as usize,
    );

    true
}

/// Original C function: `opj_write_tile` (openjpeg/src/lib/openjp2/openjpeg.c:974).
pub unsafe fn opj_write_tile(
    p_codec: &mut opj_codec_private,
    p_tile_index: u32,
    p_data: *mut u8,
    p_data_size: u32,
    p_stream: *mut cio::Stream,
) -> bool {
    if !p_stream.is_null() && !p_data.is_null() {
        let l_codec = p_codec;
        let l_stream = p_stream;

        if l_codec.is_decompressor {
            return false;
        }

        match l_codec.codec {
            CodecPayload::J2k(j2k) => {
                return j2k::opj_j2k_write_tile(
                    j2k,
                    p_tile_index,
                    p_data,
                    p_data_size,
                    l_stream,
                    &mut l_codec.m_event_mgr,
                );
            }
            CodecPayload::Jp2(jp2) => {
                return jp2::opj_jp2_write_tile(
                    jp2,
                    p_tile_index,
                    p_data,
                    p_data_size,
                    l_stream,
                    &mut l_codec.m_event_mgr,
                );
            }
            CodecPayload::None => {}
        }
    }

    false
}

/// Original C function: `opj_destroy_codec` (openjpeg/src/lib/openjp2/openjpeg.c:1001).
pub unsafe fn opj_destroy_codec(mut p_codec: Box<opj_codec_private>) {
    match p_codec.codec {
        CodecPayload::J2k(j2k) => j2k::opj_j2k_destroy(j2k),
        CodecPayload::Jp2(jp2) => jp2::opj_jp2_destroy(jp2),
        CodecPayload::None => {}
    }

    p_codec.codec = CodecPayload::None;
}

/// Original C function: `opj_dump_codec` (openjpeg/src/lib/openjp2/openjpeg.c:1019).
pub unsafe fn opj_dump_codec(
    p_codec: &mut opj_codec_private,
    info_flag: i32,
    output_stream: &mut dyn Write,
) {
    let l_codec = p_codec;

    match l_codec.codec {
        CodecPayload::J2k(j2k) => j2k::j2k_dump(j2k, info_flag, output_stream),
        CodecPayload::Jp2(jp2) => jp2::jp2_dump(jp2, info_flag, output_stream),
        CodecPayload::None => {}
    }
}

/// Original C function: `opj_get_cstr_info` (openjpeg/src/lib/openjp2/openjpeg.c:1035).
pub unsafe fn opj_get_cstr_info(p_codec: &mut opj_codec_private) -> *mut opj_codestream_info_v2 {
    let l_codec = p_codec;

    match l_codec.codec {
        CodecPayload::J2k(j2k) => return j2k::j2k_get_cstr_info(j2k),
        CodecPayload::Jp2(jp2) => return jp2::jp2_get_cstr_info(jp2),
        CodecPayload::None => {}
    }

    ptr::null_mut()
}

/// Original C function: `opj_destroy_cstr_info` (openjpeg/src/lib/openjp2/openjpeg.c:1046).
pub unsafe fn opj_destroy_cstr_info(cstr_info: *mut *mut opj_codestream_info_v2) {
    if !cstr_info.is_null() {
        if !(*cstr_info).is_null() {
            (*(*cstr_info))
                .m_default_tile_info
                .tccp_info_storage
                .clear();
            (*(*cstr_info)).m_default_tile_info.tccp_info = ptr::null_mut();
        }

        if !(*cstr_info).is_null() && !(*(*cstr_info)).tile_info.is_null() {
            /* FIXME not used for the moment */
        }

        drop(Box::from_raw(*cstr_info));
        *cstr_info = ptr::null_mut();
    }
}

/// Original C function: `opj_get_cstr_index` (openjpeg/src/lib/openjp2/openjpeg.c:1064).
pub unsafe fn opj_get_cstr_index(p_codec: &mut opj_codec_private) -> *mut opj_codestream_index {
    let l_codec = p_codec;

    match l_codec.codec {
        CodecPayload::J2k(j2k) => return j2k::j2k_get_cstr_index(j2k),
        CodecPayload::Jp2(jp2) => return jp2::jp2_get_cstr_index(jp2),
        CodecPayload::None => {}
    }

    ptr::null_mut()
}

/// Original C function: `opj_destroy_cstr_index` (openjpeg/src/lib/openjp2/openjpeg.c:1074).
pub unsafe fn opj_destroy_cstr_index(p_cstr_index: *mut *mut opj_codestream_index) {
    if !p_cstr_index.is_null() && !(*p_cstr_index).is_null() {
        j2k::j2k_destroy_cstr_index(*p_cstr_index);
        *p_cstr_index = ptr::null_mut();
    }
}
