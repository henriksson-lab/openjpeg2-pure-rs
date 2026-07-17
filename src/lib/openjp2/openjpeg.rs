use super::*;
use core::ffi::c_void;
use core::mem::size_of;
use core::ptr;

// Translation scaffold for OpenJPEG core module `openjpeg`.

const OPJ_TRUE: OPJ_BOOL = 1;
const OPJ_FALSE: OPJ_BOOL = 0;
const OPJ_OFF: i32 = 0;
const OPJ_PROFILE_NONE: u16 = 0x0000;
const OPJ_PROFILE_PART2: u16 = 0x8000;
const OPJ_EXTENSION_MCT: u16 = 0x0100;
const OPJ_STD_RSIZ: i32 = 0;
const OPJ_LRCP: i32 = 0;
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

type opj_msg_callback = event::opj_msg_callback;

#[repr(C)]
#[derive(Clone, Copy)]
pub union opj_codec_data {
    pub m_decompression: opj_decompression,
    pub m_compression: opj_compression,
}

impl Default for opj_codec_data {
    fn default() -> Self {
        Self {
            m_decompression: opj_decompression::default(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct opj_decompression {
    pub opj_read_header: Option<
        unsafe fn(
            *mut cio::opj_stream_private,
            *mut c_void,
            *mut *mut opj_image,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
    pub opj_decode: Option<
        unsafe fn(
            *mut c_void,
            *mut cio::opj_stream_private,
            *mut opj_image,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
    pub opj_read_tile_header: Option<
        unsafe fn(
            *mut c_void,
            *mut OPJ_UINT32,
            *mut OPJ_UINT32,
            *mut OPJ_INT32,
            *mut OPJ_INT32,
            *mut OPJ_INT32,
            *mut OPJ_INT32,
            *mut OPJ_UINT32,
            *mut OPJ_BOOL,
            *mut cio::opj_stream_private,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
    pub opj_decode_tile_data: Option<
        unsafe fn(
            *mut c_void,
            OPJ_UINT32,
            *mut OPJ_BYTE,
            OPJ_UINT32,
            *mut cio::opj_stream_private,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
    pub opj_end_decompress: Option<
        unsafe fn(*mut c_void, *mut cio::opj_stream_private, *mut event::opj_event_mgr) -> OPJ_BOOL,
    >,
    pub opj_destroy: Option<unsafe fn(*mut c_void)>,
    pub opj_setup_decoder: Option<unsafe fn(*mut c_void, *mut opj_dparameters)>,
    pub opj_decoder_set_strict_mode: Option<unsafe fn(*mut c_void, OPJ_BOOL)>,
    pub opj_set_decode_area: Option<
        unsafe fn(
            *mut c_void,
            *mut opj_image,
            OPJ_INT32,
            OPJ_INT32,
            OPJ_INT32,
            OPJ_INT32,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
    pub opj_get_decoded_tile: Option<
        unsafe fn(
            *mut c_void,
            *mut cio::opj_stream_private,
            *mut opj_image,
            *mut event::opj_event_mgr,
            OPJ_UINT32,
        ) -> OPJ_BOOL,
    >,
    pub opj_set_decoded_resolution_factor:
        Option<unsafe fn(*mut c_void, OPJ_UINT32, *mut event::opj_event_mgr) -> OPJ_BOOL>,
    pub opj_set_decoded_components: Option<
        unsafe fn(
            *mut c_void,
            OPJ_UINT32,
            *const OPJ_UINT32,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct opj_compression {
    pub opj_start_compress: Option<
        unsafe fn(
            *mut c_void,
            *mut cio::opj_stream_private,
            *mut opj_image,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
    pub opj_encode: Option<
        unsafe fn(*mut c_void, *mut cio::opj_stream_private, *mut event::opj_event_mgr) -> OPJ_BOOL,
    >,
    pub opj_write_tile: Option<
        unsafe fn(
            *mut c_void,
            OPJ_UINT32,
            *mut OPJ_BYTE,
            OPJ_UINT32,
            *mut cio::opj_stream_private,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
    pub opj_end_compress: Option<
        unsafe fn(*mut c_void, *mut cio::opj_stream_private, *mut event::opj_event_mgr) -> OPJ_BOOL,
    >,
    pub opj_destroy: Option<unsafe fn(*mut c_void)>,
    pub opj_setup_encoder: Option<
        unsafe fn(
            *mut c_void,
            *mut opj_cparameters,
            *mut opj_image,
            *mut event::opj_event_mgr,
        ) -> OPJ_BOOL,
    >,
    pub opj_encoder_set_extra_options:
        Option<unsafe fn(*mut c_void, *const *const i8, *mut event::opj_event_mgr) -> OPJ_BOOL>,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct opj_codec_private {
    pub m_codec_data: opj_codec_data,
    pub m_codec: *mut c_void,
    pub m_event_mgr: event::opj_event_mgr,
    pub is_decompressor: OPJ_BOOL,
    pub opj_dump_codec: Option<unsafe fn(*mut c_void, OPJ_INT32, *mut c_void)>,
    pub opj_get_codec_info: Option<unsafe fn(*mut c_void) -> *mut opj_codestream_info_v2>,
    pub opj_get_codec_index: Option<unsafe fn(*mut c_void) -> *mut opj_codestream_index>,
    pub opj_set_threads: Option<unsafe fn(*mut c_void, OPJ_UINT32) -> OPJ_BOOL>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_poc {
    /// C type: `OPJ_UINT32`
    pub resno0: u32,
    /// C type: `OPJ_UINT32`
    pub compno0: u32,
    /// C type: `OPJ_UINT32`
    pub layno1: u32,
    /// C type: `OPJ_UINT32`
    pub resno1: u32,
    /// C type: `OPJ_UINT32`
    pub compno1: u32,
    /// C type: `OPJ_UINT32`
    pub layno0: u32,
    /// C type: `OPJ_UINT32`
    pub precno0: u32,
    /// C type: `OPJ_UINT32`
    pub precno1: u32,
    /// C type: `OPJ_PROG_ORDER`
    pub prg1: OpjStubField,
    /// C type: `OPJ_PROG_ORDER`
    pub prg: OpjStubField,
    /// C type: `OPJ_CHAR[]`
    pub progorder: [i8; 5],
    /// C type: `OPJ_UINT32`
    pub tile: u32,
    /// C type: `OPJ_UINT32_SEMANTICALLY_BUT_INT32`
    pub tx0: OpjStubField,
    /// C type: `OPJ_UINT32_SEMANTICALLY_BUT_INT32`
    pub tx1: OpjStubField,
    /// C type: `OPJ_UINT32_SEMANTICALLY_BUT_INT32`
    pub ty0: OpjStubField,
    /// C type: `OPJ_UINT32_SEMANTICALLY_BUT_INT32`
    pub ty1: OpjStubField,
    /// C type: `OPJ_UINT32`
    pub lay_s: u32,
    /// C type: `OPJ_UINT32`
    pub res_s: u32,
    /// C type: `OPJ_UINT32`
    pub comp_s: u32,
    /// C type: `OPJ_UINT32`
    pub prc_s: u32,
    /// C type: `OPJ_UINT32`
    pub lay_e: u32,
    /// C type: `OPJ_UINT32`
    pub res_e: u32,
    /// C type: `OPJ_UINT32`
    pub comp_e: u32,
    /// C type: `OPJ_UINT32`
    pub prc_e: u32,
    /// C type: `OPJ_UINT32`
    pub tx_s: u32,
    /// C type: `OPJ_UINT32`
    pub tx_e: u32,
    /// C type: `OPJ_UINT32`
    pub ty_s: u32,
    /// C type: `OPJ_UINT32`
    pub ty_e: u32,
    /// C type: `OPJ_UINT32`
    pub dx: u32,
    /// C type: `OPJ_UINT32`
    pub dy: u32,
    /// C type: `OPJ_UINT32`
    pub lay_t: u32,
    /// C type: `OPJ_UINT32`
    pub res_t: u32,
    /// C type: `OPJ_UINT32`
    pub comp_t: u32,
    /// C type: `OPJ_UINT32`
    pub prc_t: u32,
    /// C type: `OPJ_UINT32`
    pub tx0_t: u32,
    /// C type: `OPJ_UINT32`
    pub ty0_t: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_cparameters {
    /// C type: `OPJ_BOOL`
    pub tile_size_on: i32,
    /// C type: `int`
    pub cp_tx0: i32,
    /// C type: `int`
    pub cp_ty0: i32,
    /// C type: `int`
    pub cp_tdx: i32,
    /// C type: `int`
    pub cp_tdy: i32,
    /// C type: `int`
    pub cp_disto_alloc: i32,
    /// C type: `int`
    pub cp_fixed_alloc: i32,
    /// C type: `int`
    pub cp_fixed_quality: i32,
    /// C type: `int *`
    pub cp_matrice: *mut core::ffi::c_void,
    /// C type: `char *`
    pub cp_comment: *mut core::ffi::c_void,
    /// C type: `int`
    pub csty: i32,
    /// C type: `OPJ_PROG_ORDER`
    pub prog_order: i32,
    /// C type: `opj_poc_t[]`
    pub poc: [opj_poc; 32],
    /// C type: `OPJ_UINT32`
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
    pub irreversible: i32,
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
    pub index_on: i32,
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
    /// C type: `OPJ_BOOL`
    pub jpwl_epc_on: i32,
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
    /// C type: `OPJ_BOOL`
    pub jpip_on: i32,
    /// C type: `void *`
    pub mct_data: *mut core::ffi::c_void,
    /// C type: `int`
    pub max_cs_size: i32,
    /// C type: `OPJ_UINT16`
    pub rsiz: u16,
}

impl Default for opj_cparameters {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct opj_dparameters {
    /// C type: `OPJ_UINT32`
    pub cp_reduce: u32,
    /// C type: `OPJ_UINT32`
    pub cp_layer: u32,
    /// C type: `char[]`
    pub infile: [i8; OPJ_PATH_LEN],
    /// C type: `char[]`
    pub outfile: [i8; OPJ_PATH_LEN],
    /// C type: `int`
    pub decod_format: i32,
    /// C type: `int`
    pub cod_format: i32,
    /// C type: `OPJ_UINT32`
    pub da_x0: u32,
    /// C type: `OPJ_UINT32`
    pub da_x1: u32,
    /// C type: `OPJ_UINT32`
    pub da_y0: u32,
    /// C type: `OPJ_UINT32`
    pub da_y1: u32,
    /// C type: `OPJ_BOOL`
    pub m_verbose: i32,
    /// C type: `OPJ_UINT32`
    pub tile_index: u32,
    /// C type: `OPJ_UINT32`
    pub nb_tile_to_decode: u32,
    /// C type: `OPJ_BOOL`
    pub jpwl_correct: i32,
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

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_image_comp {
    /// C type: `OPJ_UINT32`
    pub dx: u32,
    /// C type: `OPJ_UINT32`
    pub dy: u32,
    /// C type: `OPJ_UINT32`
    pub w: u32,
    /// C type: `OPJ_UINT32`
    pub h: u32,
    /// C type: `OPJ_UINT32`
    pub x0: u32,
    /// C type: `OPJ_UINT32`
    pub y0: u32,
    /// C type: `OPJ_UINT32`
    pub prec: u32,
    /// C type: `OPJ_DEPRECATED_STRUCT_MEMBER(OPJ_UINT32`
    pub bpp: u32,
    /// C type: `OPJ_UINT32`
    pub sgnd: u32,
    /// C type: `OPJ_UINT32`
    pub resno_decoded: u32,
    /// C type: `OPJ_UINT32`
    pub factor: u32,
    /// C type: `OPJ_INT32 *`
    pub data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT16`
    pub alpha: u16,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_image {
    /// C type: `OPJ_UINT32`
    pub x0: u32,
    /// C type: `OPJ_UINT32`
    pub y0: u32,
    /// C type: `OPJ_UINT32`
    pub x1: u32,
    /// C type: `OPJ_UINT32`
    pub y1: u32,
    /// C type: `OPJ_UINT32`
    pub numcomps: u32,
    /// C type: `OPJ_COLOR_SPACE`
    pub color_space: OpjStubField,
    /// C type: `opj_image_comp_t *`
    pub comps: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE *`
    pub icc_profile_buf: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub icc_profile_len: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_image_comptparm {
    /// C type: `OPJ_UINT32`
    pub dx: u32,
    /// C type: `OPJ_UINT32`
    pub dy: u32,
    /// C type: `OPJ_UINT32`
    pub w: u32,
    /// C type: `OPJ_UINT32`
    pub h: u32,
    /// C type: `OPJ_UINT32`
    pub x0: u32,
    /// C type: `OPJ_UINT32`
    pub y0: u32,
    /// C type: `OPJ_UINT32`
    pub prec: u32,
    /// C type: `OPJ_DEPRECATED_STRUCT_MEMBER(OPJ_UINT32`
    pub bpp: u32,
    /// C type: `OPJ_UINT32`
    pub sgnd: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_packet_info {
    /// C type: `OPJ_OFF_T`
    pub start_pos: i64,
    /// C type: `OPJ_OFF_T`
    pub end_ph_pos: i64,
    /// C type: `OPJ_OFF_T`
    pub end_pos: i64,
    /// C type: `double`
    pub disto: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_marker_info {
    /// C type: `unsigned short int`
    pub type_: u16,
    /// C type: `OPJ_OFF_T`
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

#[derive(Clone, Copy, Debug)]
pub struct opj_tile_info {
    /// C type: `double *`
    pub thresh: *mut core::ffi::c_void,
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
    pub packet: *mut core::ffi::c_void,
    /// C type: `int`
    pub numpix: i32,
    /// C type: `double`
    pub distotile: f64,
    /// C type: `int`
    pub marknum: i32,
    /// C type: `opj_marker_info_t *`
    pub marker: *mut core::ffi::c_void,
    /// C type: `int`
    pub maxmarknum: i32,
    /// C type: `int`
    pub num_tps: i32,
    /// C type: `opj_tp_info_t *`
    pub tp: *mut core::ffi::c_void,
}

impl Default for opj_tile_info {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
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
    pub numdecompos: *mut core::ffi::c_void,
    /// C type: `int`
    pub marknum: i32,
    /// C type: `opj_marker_info_t *`
    pub marker: *mut core::ffi::c_void,
    /// C type: `int`
    pub maxmarknum: i32,
    /// C type: `int`
    pub main_head_start: i32,
    /// C type: `int`
    pub main_head_end: i32,
    /// C type: `int`
    pub codestream_size: i32,
    /// C type: `opj_tile_info_t *`
    pub tile: *mut core::ffi::c_void,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_tccp_info {
    /// C type: `OPJ_UINT32`
    pub compno: u32,
    /// C type: `OPJ_UINT32`
    pub csty: u32,
    /// C type: `OPJ_UINT32`
    pub numresolutions: u32,
    /// C type: `OPJ_UINT32`
    pub cblkw: u32,
    /// C type: `OPJ_UINT32`
    pub cblkh: u32,
    /// C type: `OPJ_UINT32`
    pub cblksty: u32,
    /// C type: `OPJ_UINT32`
    pub qmfbid: u32,
    /// C type: `OPJ_UINT32`
    pub qntsty: u32,
    /// C type: `OPJ_UINT32[]`
    pub stepsizes_mant: [u32; OPJ_J2K_MAXBANDS],
    /// C type: `OPJ_UINT32[]`
    pub stepsizes_expn: [u32; OPJ_J2K_MAXBANDS],
    /// C type: `OPJ_UINT32`
    pub numgbits: u32,
    /// C type: `OPJ_INT32`
    pub roishift: i32,
    /// C type: `OPJ_UINT32[]`
    pub prcw: [u32; OPJ_J2K_MAXRLVLS],
    /// C type: `OPJ_UINT32[]`
    pub prch: [u32; OPJ_J2K_MAXRLVLS],
}

impl Default for opj_tccp_info {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tile_v2_info {
    /// C type: `int`
    pub tileno: i32,
    /// C type: `OPJ_UINT32`
    pub csty: u32,
    /// C type: `OPJ_PROG_ORDER`
    pub prg: i32,
    /// C type: `OPJ_UINT32`
    pub numlayers: u32,
    /// C type: `OPJ_UINT32`
    pub mct: u32,
    /// C type: `opj_tccp_info_t *`
    pub tccp_info: *mut opj_tccp_info,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_codestream_info_v2 {
    /// C type: `OPJ_UINT32`
    pub tx0: u32,
    /// C type: `OPJ_UINT32`
    pub ty0: u32,
    /// C type: `OPJ_UINT32`
    pub tdx: u32,
    /// C type: `OPJ_UINT32`
    pub tdy: u32,
    /// C type: `OPJ_UINT32`
    pub tw: u32,
    /// C type: `OPJ_UINT32`
    pub th: u32,
    /// C type: `OPJ_UINT32`
    pub nbcomps: u32,
    /// C type: `opj_tile_info_v2_t`
    pub m_default_tile_info: opj_tile_v2_info,
    /// C type: `opj_tile_info_v2_t *`
    pub tile_info: *mut opj_tile_v2_info,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tp_index {
    /// C type: `OPJ_OFF_T`
    pub start_pos: i64,
    /// C type: `OPJ_OFF_T`
    pub end_header: i64,
    /// C type: `OPJ_OFF_T`
    pub end_pos: i64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tile_index {
    /// C type: `OPJ_UINT32`
    pub tileno: u32,
    /// C type: `OPJ_UINT32`
    pub nb_tps: u32,
    /// C type: `OPJ_UINT32`
    pub current_nb_tps: u32,
    /// C type: `OPJ_UINT32`
    pub current_tpsno: u32,
    /// C type: `opj_tp_index_t *`
    pub tp_index: *mut opj_tp_index,
    /// C type: `OPJ_UINT32`
    pub marknum: u32,
    /// C type: `opj_marker_info_t *`
    pub marker: *mut opj_marker_info,
    /// C type: `OPJ_UINT32`
    pub maxmarknum: u32,
    /// C type: `OPJ_UINT32`
    pub nb_packet: u32,
    /// C type: `opj_packet_info_t *`
    pub packet_index: *mut opj_packet_info,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_codestream_index {
    /// C type: `OPJ_OFF_T`
    pub main_head_start: i64,
    /// C type: `OPJ_OFF_T`
    pub main_head_end: i64,
    /// C type: `OPJ_UINT64`
    pub codestream_size: u64,
    /// C type: `OPJ_UINT32`
    pub marknum: u32,
    /// C type: `opj_marker_info_t *`
    pub marker: *mut opj_marker_info,
    /// C type: `OPJ_UINT32`
    pub maxmarknum: u32,
    /// C type: `OPJ_UINT32`
    pub nb_of_tiles: u32,
    /// C type: `opj_tile_index_t *`
    pub tile_index: *mut opj_tile_index,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_jp2_metadata {
    /// C type: `OPJ_INT32`
    pub not_used: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_jp2_index {
    /// C type: `OPJ_INT32`
    pub not_used: i32,
}

/// Original C function: `opj_set_info_handler` (openjpeg/src/lib/openjp2/openjpeg.c:44).
pub unsafe fn opj_set_info_handler(
    p_codec: *mut c_void,
    p_callback: Option<opj_msg_callback>,
    p_user_data: *mut c_void,
) -> i32 {
    let l_codec = p_codec as *mut opj_codec_private;
    if l_codec.is_null() {
        return OPJ_FALSE;
    }

    (*l_codec).m_event_mgr.info_handler = p_callback;
    (*l_codec).m_event_mgr.m_info_data = p_user_data;

    OPJ_TRUE
}

/// Original C function: `opj_set_warning_handler` (openjpeg/src/lib/openjp2/openjpeg.c:59).
pub unsafe fn opj_set_warning_handler(
    p_codec: *mut c_void,
    p_callback: Option<opj_msg_callback>,
    p_user_data: *mut c_void,
) -> i32 {
    let l_codec = p_codec as *mut opj_codec_private;
    if l_codec.is_null() {
        return OPJ_FALSE;
    }

    (*l_codec).m_event_mgr.warning_handler = p_callback;
    (*l_codec).m_event_mgr.m_warning_data = p_user_data;

    OPJ_TRUE
}

/// Original C function: `opj_set_error_handler` (openjpeg/src/lib/openjp2/openjpeg.c:74).
pub unsafe fn opj_set_error_handler(
    p_codec: *mut c_void,
    p_callback: Option<opj_msg_callback>,
    p_user_data: *mut c_void,
) -> i32 {
    let l_codec = p_codec as *mut opj_codec_private;
    if l_codec.is_null() {
        return OPJ_FALSE;
    }

    (*l_codec).m_event_mgr.error_handler = p_callback;
    (*l_codec).m_event_mgr.m_error_data = p_user_data;

    OPJ_TRUE
}

/// Original C function: `opj_read_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:91).
pub unsafe fn opj_read_from_file(
    p_buffer: *mut c_void,
    p_nb_bytes: usize,
    p_user_data: *mut c_void,
) -> usize {
    let _ = p_buffer;
    let _ = p_nb_bytes;
    let _ = p_user_data;
    usize::MAX
}

/// Original C function: `opj_get_data_length_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:99).
pub unsafe fn opj_get_data_length_from_file(p_user_data: *mut c_void) -> u64 {
    let _ = p_user_data;
    0
}

/// Original C function: `opj_write_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:111).
pub unsafe fn opj_write_from_file(
    p_buffer: *mut c_void,
    p_nb_bytes: usize,
    p_user_data: *mut c_void,
) -> usize {
    let _ = p_buffer;
    let _ = p_nb_bytes;
    let _ = p_user_data;
    0
}

/// Original C function: `opj_skip_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:118).
pub unsafe fn opj_skip_from_file(p_nb_bytes: i64, p_user_data: *mut c_void) -> i64 {
    let _ = p_nb_bytes;
    let _ = p_user_data;
    -1
}

/// Original C function: `opj_seek_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:128).
pub unsafe fn opj_seek_from_file(p_nb_bytes: i64, p_user_data: *mut c_void) -> i32 {
    let _ = p_nb_bytes;
    let _ = p_user_data;
    OPJ_FALSE
}

/// Original C function: `opj_close_from_file` (openjpeg/src/lib/openjp2/openjpeg.c:138).
pub unsafe fn opj_close_from_file(p_user_data: *mut c_void) {
    let _ = p_user_data;
}

/// Original C function: `DllMain` (openjpeg/src/lib/openjp2/openjpeg.c:152).
pub unsafe fn dll_main(
    h_module: OpjStubField,
    ul_reason_for_call: OpjStubField,
    lp_reserved: OpjStubField,
) -> i32 {
    let _ = h_module;
    let _ = ul_reason_for_call;
    let _ = lp_reserved;
    OPJ_TRUE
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
        (*parameters).jpwl_correct = OPJ_FALSE;
        (*parameters).jpwl_exp_comps = JPWL_EXPECTED_COMPONENTS;
        (*parameters).jpwl_max_tiles = JPWL_MAXIMUM_TILES;
    }
}

/// Original C function: `opj_codec_set_threads` (openjpeg/src/lib/openjp2/openjpeg.c:410).
pub unsafe fn opj_codec_set_threads(p_codec: *mut c_void, num_threads: i32) -> i32 {
    if !p_codec.is_null() && num_threads >= 0 {
        let l_codec = p_codec as *mut opj_codec_private;
        if let Some(opj_set_threads) = (*l_codec).opj_set_threads {
            return opj_set_threads((*l_codec).m_codec, num_threads as OPJ_UINT32);
        }
    }
    OPJ_FALSE
}

/// Original C function: `opj_setup_decoder` (openjpeg/src/lib/openjp2/openjpeg.c:421).
pub unsafe fn opj_setup_decoder(p_codec: *mut c_void, parameters: *mut opj_dparameters) -> i32 {
    if !p_codec.is_null() && !parameters.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if (*l_codec).is_decompressor == 0 {
            event::opj_event_msg(
                &mut (*l_codec).m_event_mgr,
                event::EVT_ERROR,
                b"Codec provided to the opj_setup_decoder function is not a decompressor handler.\n\0"
                    .as_ptr() as *const i8,
            );
            return OPJ_FALSE;
        }

        if let Some(opj_setup_decoder) = (*l_codec).m_codec_data.m_decompression.opj_setup_decoder {
            opj_setup_decoder((*l_codec).m_codec, parameters);
            return OPJ_TRUE;
        }
    }
    OPJ_FALSE
}

/// Original C function: `opj_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/openjpeg.c:441).
pub unsafe fn opj_decoder_set_strict_mode(p_codec: *mut c_void, strict: i32) -> i32 {
    if !p_codec.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if (*l_codec).is_decompressor == 0 {
            event::opj_event_msg(
                &mut (*l_codec).m_event_mgr,
                event::EVT_ERROR,
                b"Codec provided to the opj_decoder_set_strict_mode function is not a decompressor handler.\n\0"
                    .as_ptr() as *const i8,
            );
            return OPJ_FALSE;
        }

        if let Some(opj_decoder_set_strict_mode) = (*l_codec)
            .m_codec_data
            .m_decompression
            .opj_decoder_set_strict_mode
        {
            opj_decoder_set_strict_mode((*l_codec).m_codec, strict);
            return OPJ_TRUE;
        }
    }
    OPJ_FALSE
}

/// Original C function: `opj_read_header` (openjpeg/src/lib/openjp2/openjpeg.c:461).
pub unsafe fn opj_read_header(
    p_stream: *mut cio::opj_stream_private,
    p_codec: *mut c_void,
    p_image: *mut *mut opj_image,
) -> i32 {
    if !p_codec.is_null() && !p_stream.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            event::opj_event_msg(
                &mut (*l_codec).m_event_mgr,
                event::EVT_ERROR,
                b"Codec provided to the opj_read_header function is not a decompressor handler.\n\0"
                    .as_ptr() as *const i8,
            );
            return OPJ_FALSE;
        }

        if let Some(opj_read_header) = (*l_codec).m_codec_data.m_decompression.opj_read_header {
            return opj_read_header(
                l_stream,
                (*l_codec).m_codec,
                p_image,
                &mut (*l_codec).m_event_mgr,
            );
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_set_decoded_components` (openjpeg/src/lib/openjp2/openjpeg.c:485).
pub unsafe fn opj_set_decoded_components(
    p_codec: *mut c_void,
    numcomps: u32,
    comps_indices: *const u32,
    apply_color_transforms: i32,
) -> i32 {
    if !p_codec.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if (*l_codec).is_decompressor == 0 {
            event::opj_event_msg(
                &mut (*l_codec).m_event_mgr,
                event::EVT_ERROR,
                b"Codec provided to the opj_set_decoded_components function is not a decompressor handler.\n\0"
                    .as_ptr() as *const i8,
            );
            return OPJ_FALSE;
        }

        if apply_color_transforms != 0 {
            event::opj_event_msg(
                &mut (*l_codec).m_event_mgr,
                event::EVT_ERROR,
                b"apply_color_transforms = OPJ_TRUE is not supported.\n\0".as_ptr() as *const i8,
            );
            return OPJ_FALSE;
        }

        if let Some(opj_set_decoded_components) = (*l_codec)
            .m_codec_data
            .m_decompression
            .opj_set_decoded_components
        {
            return opj_set_decoded_components(
                (*l_codec).m_codec,
                numcomps,
                comps_indices,
                &mut (*l_codec).m_event_mgr,
            );
        }
    }
    OPJ_FALSE
}

/// Original C function: `opj_decode` (openjpeg/src/lib/openjp2/openjpeg.c:514).
pub unsafe fn opj_decode(
    p_codec: *mut c_void,
    p_stream: *mut cio::opj_stream_private,
    p_image: *mut opj_image,
) -> i32 {
    if !p_codec.is_null() && !p_stream.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            return OPJ_FALSE;
        }

        if let Some(opj_decode) = (*l_codec).m_codec_data.m_decompression.opj_decode {
            return opj_decode(
                (*l_codec).m_codec,
                l_stream,
                p_image,
                &mut (*l_codec).m_event_mgr,
            );
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_set_decode_area` (openjpeg/src/lib/openjp2/openjpeg.c:535).
pub unsafe fn opj_set_decode_area(
    p_codec: *mut c_void,
    p_image: *mut opj_image,
    p_start_x: i32,
    p_start_y: i32,
    p_end_x: i32,
    p_end_y: i32,
) -> i32 {
    if !p_codec.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if (*l_codec).is_decompressor == 0 {
            return OPJ_FALSE;
        }

        if let Some(opj_set_decode_area) =
            (*l_codec).m_codec_data.m_decompression.opj_set_decode_area
        {
            return opj_set_decode_area(
                (*l_codec).m_codec,
                p_image,
                p_start_x,
                p_start_y,
                p_end_x,
                p_end_y,
                &mut (*l_codec).m_event_mgr,
            );
        }
    }
    OPJ_FALSE
}

/// Original C function: `opj_read_tile_header` (openjpeg/src/lib/openjp2/openjpeg.c:558).
pub unsafe fn opj_read_tile_header(
    p_codec: *mut c_void,
    p_stream: *mut cio::opj_stream_private,
    p_tile_index: *mut u32,
    p_data_size: *mut u32,
    p_tile_x0: *mut i32,
    p_tile_y0: *mut i32,
    p_tile_x1: *mut i32,
    p_tile_y1: *mut i32,
    p_nb_comps: *mut u32,
    p_should_go_on: *mut i32,
) -> i32 {
    if !p_codec.is_null()
        && !p_stream.is_null()
        && !p_data_size.is_null()
        && !p_tile_index.is_null()
    {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            return OPJ_FALSE;
        }

        if let Some(opj_read_tile_header) =
            (*l_codec).m_codec_data.m_decompression.opj_read_tile_header
        {
            return opj_read_tile_header(
                (*l_codec).m_codec,
                p_tile_index,
                p_data_size,
                p_tile_x0,
                p_tile_y0,
                p_tile_x1,
                p_tile_y1,
                p_nb_comps,
                p_should_go_on,
                l_stream,
                &mut (*l_codec).m_event_mgr,
            );
        }
    }
    OPJ_FALSE
}

/// Original C function: `opj_decode_tile_data` (openjpeg/src/lib/openjp2/openjpeg.c:589).
pub unsafe fn opj_decode_tile_data(
    p_codec: *mut c_void,
    p_tile_index: u32,
    p_data: *mut u8,
    p_data_size: u32,
    p_stream: *mut cio::opj_stream_private,
) -> i32 {
    if !p_codec.is_null() && !p_data.is_null() && !p_stream.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            return OPJ_FALSE;
        }

        if let Some(opj_decode_tile_data) =
            (*l_codec).m_codec_data.m_decompression.opj_decode_tile_data
        {
            return opj_decode_tile_data(
                (*l_codec).m_codec,
                p_tile_index,
                p_data,
                p_data_size,
                l_stream,
                &mut (*l_codec).m_event_mgr,
            );
        }
    }
    OPJ_FALSE
}

/// Original C function: `opj_get_decoded_tile` (openjpeg/src/lib/openjp2/openjpeg.c:615).
pub unsafe fn opj_get_decoded_tile(
    p_codec: *mut c_void,
    p_stream: *mut cio::opj_stream_private,
    p_image: *mut opj_image,
    tile_index: u32,
) -> i32 {
    if !p_codec.is_null() && !p_stream.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            return OPJ_FALSE;
        }

        if let Some(opj_get_decoded_tile) =
            (*l_codec).m_codec_data.m_decompression.opj_get_decoded_tile
        {
            return opj_get_decoded_tile(
                (*l_codec).m_codec,
                l_stream,
                p_image,
                &mut (*l_codec).m_event_mgr,
                tile_index,
            );
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/openjpeg.c:639).
pub unsafe fn opj_set_decoded_resolution_factor(p_codec: *mut c_void, res_factor: u32) -> i32 {
    let l_codec = p_codec as *mut opj_codec_private;

    if l_codec.is_null() {
        return OPJ_FALSE;
    }

    if let Some(opj_set_decoded_resolution_factor) = (*l_codec)
        .m_codec_data
        .m_decompression
        .opj_set_decoded_resolution_factor
    {
        return opj_set_decoded_resolution_factor(
            (*l_codec).m_codec,
            res_factor,
            &mut (*l_codec).m_event_mgr,
        );
    }
    OPJ_FALSE
}

/// Original C function: `opj_set_default_encoder_parameters` (openjpeg/src/lib/openjp2/openjpeg.c:771).
pub unsafe fn opj_set_default_encoder_parameters(parameters: *mut opj_cparameters) {
    if !parameters.is_null() {
        ptr::write_bytes(parameters, 0, 1);
        (*parameters).cp_cinema = OPJ_OFF;
        (*parameters).rsiz = OPJ_PROFILE_NONE;
        (*parameters).max_comp_size = 0;
        (*parameters).numresolution = OPJ_COMP_PARAM_DEFAULT_NUMRESOLUTION;
        (*parameters).cp_rsiz = OPJ_STD_RSIZ;
        (*parameters).cblockw_init = OPJ_COMP_PARAM_DEFAULT_CBLOCKW;
        (*parameters).cblockh_init = OPJ_COMP_PARAM_DEFAULT_CBLOCKH;
        (*parameters).prog_order = OPJ_LRCP;
        (*parameters).roi_compno = -1;
        (*parameters).subsampling_dx = 1;
        (*parameters).subsampling_dy = 1;
        (*parameters).tp_on = 0;
        (*parameters).decod_format = -1;
        (*parameters).cod_format = -1;
        (*parameters).tcp_rates[0] = 0.0;
        (*parameters).tcp_numlayers = 0;
        (*parameters).cp_disto_alloc = 0;
        (*parameters).cp_fixed_alloc = 0;
        (*parameters).cp_fixed_quality = 0;
        (*parameters).jpip_on = OPJ_FALSE;
        (*parameters).jpwl_epc_on = OPJ_FALSE;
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
    p_codec: *mut c_void,
    parameters: *mut opj_cparameters,
    p_image: *mut opj_image,
) -> i32 {
    if !p_codec.is_null() && !parameters.is_null() && !p_image.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if (*l_codec).is_decompressor == 0 {
            if let Some(opj_setup_encoder) = (*l_codec).m_codec_data.m_compression.opj_setup_encoder
            {
                return opj_setup_encoder(
                    (*l_codec).m_codec,
                    parameters,
                    p_image,
                    &mut (*l_codec).m_event_mgr,
                );
            }
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_encoder_set_extra_options` (openjpeg/src/lib/openjp2/openjpeg.c:852).
pub unsafe fn opj_encoder_set_extra_options(
    p_codec: *mut c_void,
    options: *const *const i8,
) -> i32 {
    if !p_codec.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if (*l_codec).is_decompressor == 0 {
            if let Some(opj_encoder_set_extra_options) = (*l_codec)
                .m_codec_data
                .m_compression
                .opj_encoder_set_extra_options
            {
                return opj_encoder_set_extra_options(
                    (*l_codec).m_codec,
                    options,
                    &mut (*l_codec).m_event_mgr,
                );
            }
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_start_compress` (openjpeg/src/lib/openjp2/openjpeg.c:871).
pub unsafe fn opj_start_compress(
    p_codec: *mut c_void,
    p_image: *mut opj_image,
    p_stream: *mut cio::opj_stream_private,
) -> i32 {
    if !p_codec.is_null() && !p_stream.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            if let Some(opj_start_compress) =
                (*l_codec).m_codec_data.m_compression.opj_start_compress
            {
                return opj_start_compress(
                    (*l_codec).m_codec,
                    l_stream,
                    p_image,
                    &mut (*l_codec).m_event_mgr,
                );
            }
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_encode` (openjpeg/src/lib/openjp2/openjpeg.c:890).
pub unsafe fn opj_encode(p_info: *mut c_void, p_stream: *mut cio::opj_stream_private) -> i32 {
    if !p_info.is_null() && !p_stream.is_null() {
        let l_codec = p_info as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            if let Some(opj_encode) = (*l_codec).m_codec_data.m_compression.opj_encode {
                return opj_encode((*l_codec).m_codec, l_stream, &mut (*l_codec).m_event_mgr);
            }
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_end_compress` (openjpeg/src/lib/openjp2/openjpeg.c:907).
pub unsafe fn opj_end_compress(
    p_codec: *mut c_void,
    p_stream: *mut cio::opj_stream_private,
) -> i32 {
    if !p_codec.is_null() && !p_stream.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            if let Some(opj_end_compress) = (*l_codec).m_codec_data.m_compression.opj_end_compress {
                return opj_end_compress((*l_codec).m_codec, l_stream, &mut (*l_codec).m_event_mgr);
            }
        }
    }
    OPJ_FALSE
}

/// Original C function: `opj_end_decompress` (openjpeg/src/lib/openjp2/openjpeg.c:924).
pub unsafe fn opj_end_decompress(
    p_codec: *mut c_void,
    p_stream: *mut cio::opj_stream_private,
) -> i32 {
    if !p_codec.is_null() && !p_stream.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor == 0 {
            return OPJ_FALSE;
        }

        if let Some(opj_end_decompress) = (*l_codec).m_codec_data.m_decompression.opj_end_decompress
        {
            return opj_end_decompress((*l_codec).m_codec, l_stream, &mut (*l_codec).m_event_mgr);
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_set_MCT` (openjpeg/src/lib/openjp2/openjpeg.c:944).
pub unsafe fn opj_set_mct(
    parameters: *mut opj_cparameters,
    p_encoding_matrix: *const f32,
    p_dc_shift: *const i32,
    p_nb_comp: u32,
) -> i32 {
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
    (*parameters).irreversible = 1;

    (*parameters).tcp_mct = 2;
    (*parameters).mct_data = opj_malloc::opj_malloc(l_mct_total_size as usize) as *mut c_void;
    if (*parameters).mct_data.is_null() {
        return OPJ_FALSE;
    }

    ptr::copy_nonoverlapping(
        p_encoding_matrix as *const u8,
        (*parameters).mct_data as *mut u8,
        l_matrix_size as usize,
    );
    ptr::copy_nonoverlapping(
        p_dc_shift as *const u8,
        ((*parameters).mct_data as *mut u8).add(l_matrix_size as usize),
        l_dc_shift_size as usize,
    );

    OPJ_TRUE
}

/// Original C function: `opj_write_tile` (openjpeg/src/lib/openjp2/openjpeg.c:974).
pub unsafe fn opj_write_tile(
    p_codec: *mut c_void,
    p_tile_index: u32,
    p_data: *mut u8,
    p_data_size: u32,
    p_stream: *mut cio::opj_stream_private,
) -> i32 {
    if !p_codec.is_null() && !p_stream.is_null() && !p_data.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;
        let l_stream = p_stream;

        if (*l_codec).is_decompressor != 0 {
            return OPJ_FALSE;
        }

        if let Some(opj_write_tile) = (*l_codec).m_codec_data.m_compression.opj_write_tile {
            return opj_write_tile(
                (*l_codec).m_codec,
                p_tile_index,
                p_data,
                p_data_size,
                l_stream,
                &mut (*l_codec).m_event_mgr,
            );
        }
    }

    OPJ_FALSE
}

/// Original C function: `opj_destroy_codec` (openjpeg/src/lib/openjp2/openjpeg.c:1001).
pub unsafe fn opj_destroy_codec(p_codec: *mut c_void) {
    if !p_codec.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if (*l_codec).is_decompressor != 0 {
            if let Some(opj_destroy) = (*l_codec).m_codec_data.m_decompression.opj_destroy {
                opj_destroy((*l_codec).m_codec);
            }
        } else if let Some(opj_destroy) = (*l_codec).m_codec_data.m_compression.opj_destroy {
            opj_destroy((*l_codec).m_codec);
        }

        (*l_codec).m_codec = ptr::null_mut();
        opj_malloc::opj_free(l_codec as OpjStubField);
    }
}

/// Original C function: `opj_dump_codec` (openjpeg/src/lib/openjp2/openjpeg.c:1019).
pub unsafe fn opj_dump_codec(p_codec: *mut c_void, info_flag: i32, output_stream: *mut c_void) {
    if !p_codec.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if let Some(opj_dump_codec) = (*l_codec).opj_dump_codec {
            opj_dump_codec((*l_codec).m_codec, info_flag, output_stream);
        }
        return;
    }
}

/// Original C function: `opj_get_cstr_info` (openjpeg/src/lib/openjp2/openjpeg.c:1035).
pub unsafe fn opj_get_cstr_info(p_codec: *mut c_void) -> *mut opj_codestream_info_v2 {
    if !p_codec.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if let Some(opj_get_codec_info) = (*l_codec).opj_get_codec_info {
            return opj_get_codec_info((*l_codec).m_codec);
        }
    }

    ptr::null_mut()
}

/// Original C function: `opj_destroy_cstr_info` (openjpeg/src/lib/openjp2/openjpeg.c:1046).
pub unsafe fn opj_destroy_cstr_info(cstr_info: *mut *mut opj_codestream_info_v2) {
    if !cstr_info.is_null() {
        if !(*cstr_info).is_null() && !(*(*cstr_info)).m_default_tile_info.tccp_info.is_null() {
            opj_malloc::opj_free((*(*cstr_info)).m_default_tile_info.tccp_info as OpjStubField);
        }

        if !(*cstr_info).is_null() && !(*(*cstr_info)).tile_info.is_null() {
            /* FIXME not used for the moment */
        }

        opj_malloc::opj_free(*cstr_info as OpjStubField);
        *cstr_info = ptr::null_mut();
    }
}

/// Original C function: `opj_get_cstr_index` (openjpeg/src/lib/openjp2/openjpeg.c:1064).
pub unsafe fn opj_get_cstr_index(p_codec: *mut c_void) -> *mut opj_codestream_index {
    if !p_codec.is_null() {
        let l_codec = p_codec as *mut opj_codec_private;

        if let Some(opj_get_codec_index) = (*l_codec).opj_get_codec_index {
            return opj_get_codec_index((*l_codec).m_codec);
        }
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

/// Original C function: `opj_image_data_alloc` (openjpeg/src/lib/openjp2/openjpeg.c:1133).
pub unsafe fn opj_image_data_alloc(size: usize) -> *mut c_void {
    opj_malloc::opj_aligned_malloc(size) as *mut c_void
}

/// Original C function: `opj_image_data_free` (openjpeg/src/lib/openjp2/openjpeg.c:1140).
pub unsafe fn opj_image_data_free(ptr: *mut c_void) {
    opj_malloc::opj_aligned_free(ptr as OpjStubField);
}
