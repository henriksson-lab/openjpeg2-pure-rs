use super::*;

// Translation scaffold for OpenJPEG core module `j2k`.

unsafe extern "C" {
    fn fprintf(stream: *mut core::ffi::c_void, format: *const i8, ...) -> i32;
    fn getenv(name: *const i8) -> *mut i8;
    static mut stdout: *mut core::ffi::c_void;
}

const J2K_MS_SOC: u32 = 0xff4f;
const J2K_MS_SIZ: u32 = 0xff51;
const J2K_MS_COD: u32 = 0xff52;
const J2K_MS_COC: u32 = 0xff53;
const J2K_MS_TLM: u32 = 0xff55;
const J2K_MS_PLM: u32 = 0xff57;
const J2K_MS_PLT: u32 = 0xff58;
const J2K_MS_CPF: u32 = 0xff59;
const J2K_MS_RGN: u32 = 0xff5e;
const J2K_MS_POC: u32 = 0xff5f;
const J2K_MS_PPM: u32 = 0xff60;
const J2K_MS_PPT: u32 = 0xff61;
const J2K_MS_CRG: u32 = 0xff63;
const J2K_MS_QCD: u32 = 0xff5c;
const J2K_MS_QCC: u32 = 0xff5d;
const J2K_MS_COM: u32 = 0xff64;
const J2K_MS_MCT: u32 = 0xff74;
const J2K_MS_MCC: u32 = 0xff75;
const J2K_MS_MCO: u32 = 0xff77;
const J2K_MS_CBD: u32 = 0xff78;
const J2K_MS_CAP: u32 = 0xff50;
const J2K_MS_UNK: u32 = 0;
const J2K_MS_SOT: u32 = 0xff90;
const J2K_MS_SOP: u32 = 0xff91;
const J2K_MS_SOD: u32 = 0xff93;
const J2K_MS_EOC: u32 = 0xffd9;
const J2K_STATE_MHSOC: u32 = 0x0001;
const J2K_STATE_MHSIZ: u32 = 0x0002;
const J2K_STATE_MH: u32 = 0x0004;
const J2K_STATE_TPHSOT: u32 = 0x0008;
const J2K_STATE_TPH: u32 = 0x0010;
const J2K_STATE_NEOC: u32 = 0x0040;
const J2K_STATE_DATA: u32 = 0x0080;
const J2K_STATE_EOC: u32 = 0x0100;
const J2K_DEC_STATE_ERR: u32 = 0x8000;
const J2K_CP_CSTY_PRT: u32 = 0x01;
const J2K_CP_CSTY_SOP: u32 = 0x02;
const J2K_CP_CSTY_EPH: u32 = 0x04;
const J2K_CCP_CSTY_PRT: u32 = 0x01;
const J2K_CCP_CBLKSTY_HTMIXED: u32 = 0x80;
const J2K_CCP_QNTSTY_NOQNT: u32 = 0;
const J2K_CCP_QNTSTY_SIQNT: u32 = 1;
const OPJ_PROG_UNKNOWN: OpjStubField = usize::MAX;
const OPJ_LRCP: i32 = 0;
const OPJ_CPRL: OpjStubField = 4;
const OPJ_J2K_MAXRLVLS: u32 = 33;
const OPJ_J2K_MAXBANDS: u32 = 97;
const OPJ_J2K_DEFAULT_HEADER_SIZE: usize = 1000;
const J2K_MAX_POCS: u32 = 32;
const OPJ_COMP_PARAM_DEFAULT_CBLOCKW: i32 = 64;
const OPJ_COMP_PARAM_DEFAULT_CBLOCKH: i32 = 64;
const OPJ_COMP_PARAM_DEFAULT_NUMRESOLUTION: i32 = 6;
const OPJ_PROFILE_NONE: u16 = 0x0000;
const OPJ_PROFILE_CINEMA_2K: u16 = 0x0003;
const OPJ_PROFILE_CINEMA_4K: u16 = 0x0004;
const OPJ_PROFILE_CINEMA_S2K: u16 = 0x0005;
const OPJ_PROFILE_CINEMA_S4K: u16 = 0x0006;
const OPJ_PROFILE_CINEMA_LTS: u16 = 0x0007;
const OPJ_PROFILE_BC_SINGLE: u16 = 0x0100;
const OPJ_PROFILE_BC_MULTI_R: u16 = 0x0300;
const OPJ_CINEMA_24_CS: i32 = 1_302_083;
const OPJ_CINEMA_48_CS: i32 = 651_041;
const OPJ_CINEMA_24_COMP: i32 = 1_041_666;
const OPJ_CINEMA_48_COMP: i32 = 520_833;
const OPJ_COMMON_CBLK_DATA_EXTRA: u32 = 2;
const OPJ_J2K_MCT_DEFAULT_NB_RECORDS: u32 = 10;
const OPJ_J2K_MCC_DEFAULT_NB_RECORDS: u32 = 10;
const OPJ_PROFILE_PART2: u16 = 0x8000;
const OPJ_EXTENSION_NONE: u16 = 0x0000;
const OPJ_EXTENSION_MCT: u16 = 0x0100;
const OPJ_CINEMA2K: i32 = 3;
const OPJ_CINEMA4K: i32 = 4;
const OPJ_CINEMA2K_24: i32 = 1;
const OPJ_CINEMA2K_48: i32 = 2;
const OPJ_CINEMA4K_24: i32 = 3;
const OPJ_MCT: i32 = 0x8100;
const OPJ_STD_RSIZ: i32 = 0;
const RATE_DISTORTION_RATIO: OpjStubField = 0;
const FIXED_DISTORTION_RATIO: OpjStubField = 1;
const FIXED_LAYER: OpjStubField = 2;
const J2K_TCD_MATRIX_MAX_LAYER_COUNT: i32 = 10;
const J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT: i32 = 10;
const J2K_CCP_QNTSTY_SEQNT: u32 = 2;
const MCT_TYPE_FLOAT: OpjStubField = 2;
const MCT_TYPE_DECORRELATION: OpjStubField = 1;
const MCT_TYPE_OFFSET: OpjStubField = 2;
const OPJ_PROFILE_IMF_2K: u16 = 0x0400;
const OPJ_PROFILE_IMF_4K: u16 = 0x0500;
const OPJ_PROFILE_IMF_8K: u16 = 0x0600;
const OPJ_PROFILE_IMF_2K_R: u16 = 0x0700;
const OPJ_PROFILE_IMF_4K_R: u16 = 0x0800;
const OPJ_PROFILE_IMF_8K_R: u16 = 0x0900;
const OPJ_IMF_MAINLEVEL_MAX: u16 = 11;
const TAB_MAX_SUBLEVEL_FROM_MAINLEVEL: [u16; 12] = [15, 1, 1, 1, 2, 3, 4, 5, 6, 7, 8, 9];
const OPJ_IMG_INFO: i32 = 1;
const OPJ_J2K_MH_INFO: i32 = 2;
const OPJ_J2K_TH_INFO: i32 = 4;
const OPJ_J2K_TCH_INFO: i32 = 8;
const OPJ_J2K_MH_IND: i32 = 16;
const OPJ_J2K_TH_IND: i32 = 32;
const OPJ_JP2_INFO: i32 = 128;
const OPJ_JP2_IND: i32 = 256;

#[derive(Clone, Copy, Debug, Default)]
pub struct j2k_prog_order {
    /// C type: `OPJ_PROG_ORDER`
    pub enum_prog: OpjStubField,
    /// C type: `char[]`
    pub str_prog: OpjStubField,
}

#[derive(Clone, Copy, Debug)]
pub struct OpjFnPtr(pub *const ());

unsafe impl Sync for OpjFnPtr {}

impl Default for OpjFnPtr {
    fn default() -> Self {
        OpjFnPtr(core::ptr::null())
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_dec_memory_marker_handler {
    /// C type: `OPJ_UINT32`
    pub id: u32,
    /// C type: `OPJ_UINT32`
    pub states: u32,
    /// C type: `OPJ_BOOL(*)(opj_j2k_t *, OPJ_BYTE *, OPJ_UINT32, opj_event_mgr_t *)`
    pub handler: OpjFnPtr,
}

static J2K_MEMORY_MARKER_HANDLER_TAB: [opj_dec_memory_marker_handler; 23] = [
    opj_dec_memory_marker_handler {
        id: J2K_MS_SOT,
        states: J2K_STATE_MH | J2K_STATE_TPHSOT,
        handler: OpjFnPtr(opj_j2k_read_sot as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_COD,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_cod as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_COC,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_coc as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_RGN,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_rgn as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_QCD,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_qcd as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_QCC,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_qcc as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_POC,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_poc as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_SIZ,
        states: J2K_STATE_MHSIZ,
        handler: OpjFnPtr(opj_j2k_read_siz as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_TLM,
        states: J2K_STATE_MH,
        handler: OpjFnPtr(opj_j2k_read_tlm as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_PLM,
        states: J2K_STATE_MH,
        handler: OpjFnPtr(opj_j2k_read_plm as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_PLT,
        states: J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_plt as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_PPM,
        states: J2K_STATE_MH,
        handler: OpjFnPtr(opj_j2k_read_ppm as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_PPT,
        states: J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_ppt as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_SOP,
        states: 0,
        handler: OpjFnPtr(core::ptr::null()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_CRG,
        states: J2K_STATE_MH,
        handler: OpjFnPtr(opj_j2k_read_crg as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_COM,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_com as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_MCT,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_mct as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_CBD,
        states: J2K_STATE_MH,
        handler: OpjFnPtr(opj_j2k_read_cbd as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_CAP,
        states: J2K_STATE_MH,
        handler: OpjFnPtr(opj_j2k_read_cap as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_CPF,
        states: J2K_STATE_MH,
        handler: OpjFnPtr(opj_j2k_read_cpf as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_MCC,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_mcc as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_MCO,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(opj_j2k_read_mco as *const ()),
    },
    opj_dec_memory_marker_handler {
        id: J2K_MS_UNK,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: OpjFnPtr(core::ptr::null()),
    },
];

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_stepsize {
    /// C type: `OPJ_INT32`
    pub expn: i32,
    /// C type: `OPJ_INT32`
    pub mant: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tccp {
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
    /// C type: `opj_stepsize_t[]`
    pub stepsizes: OpjStubField,
    /// C type: `OPJ_UINT32`
    pub numgbits: u32,
    /// C type: `OPJ_INT32`
    pub roishift: i32,
    /// C type: `OPJ_UINT32[]`
    pub prcw: OpjStubField,
    /// C type: `OPJ_UINT32[]`
    pub prch: OpjStubField,
    /// C type: `OPJ_INT32`
    pub m_dc_level_shift: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_mct_data {
    /// C type: `J2K_MCT_ELEMENT_TYPE`
    pub m_element_type: OpjStubField,
    /// C type: `J2K_MCT_ARRAY_TYPE`
    pub m_array_type: OpjStubField,
    /// C type: `OPJ_UINT32`
    pub m_index: u32,
    /// C type: `OPJ_BYTE *`
    pub m_data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_data_size: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_simple_mcc_decorrelation_data {
    /// C type: `OPJ_UINT32`
    pub m_index: u32,
    /// C type: `OPJ_UINT32`
    pub m_nb_comps: u32,
    /// C type: `opj_mct_data_t *`
    pub m_decorrelation_array: *mut core::ffi::c_void,
    /// C type: `opj_mct_data_t *`
    pub m_offset_array: *mut core::ffi::c_void,
    /// C type: `OPJ_BITFIELD`
    pub m_is_irreversible: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_ppx_struct {
    /// C type: `OPJ_BYTE *`
    pub m_data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_data_size: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct opj_tcp {
    /// C type: `OPJ_UINT32`
    pub csty: u32,
    /// C type: `OPJ_PROG_ORDER`
    pub prg: OpjStubField,
    /// C type: `OPJ_UINT32`
    pub numlayers: u32,
    /// C type: `OPJ_UINT32`
    pub num_layers_to_decode: u32,
    /// C type: `OPJ_UINT32`
    pub mct: u32,
    /// C type: `OPJ_FLOAT32[]`
    pub rates: [f32; 100],
    /// C type: `OPJ_UINT32`
    pub numpocs: u32,
    /// C type: `opj_poc_t[]`
    pub pocs: [openjpeg::opj_poc; J2K_MAX_POCS as usize],
    /// C type: `OPJ_UINT32`
    pub ppt_markers_count: u32,
    /// C type: `opj_ppx *`
    pub ppt_markers: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE *`
    pub ppt_data: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE *`
    pub ppt_buffer: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub ppt_data_size: u32,
    /// C type: `OPJ_UINT32`
    pub ppt_len: u32,
    /// C type: `OPJ_FLOAT32[]`
    pub distoratio: [f32; 100],
    /// C type: `opj_tccp_t *`
    pub tccps: *mut core::ffi::c_void,
    /// C type: `OPJ_INT32`
    pub m_current_tile_part_number: i32,
    /// C type: `OPJ_UINT32`
    pub m_nb_tile_parts: u32,
    /// C type: `OPJ_BYTE *`
    pub m_data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_data_size: u32,
    /// C type: `OPJ_FLOAT64 *`
    pub mct_norms: *mut core::ffi::c_void,
    /// C type: `OPJ_FLOAT32 *`
    pub m_mct_decoding_matrix: *mut core::ffi::c_void,
    /// C type: `OPJ_FLOAT32 *`
    pub m_mct_coding_matrix: *mut core::ffi::c_void,
    /// C type: `opj_mct_data_t *`
    pub m_mct_records: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_nb_mct_records: u32,
    /// C type: `OPJ_UINT32`
    pub m_nb_max_mct_records: u32,
    /// C type: `opj_simple_mcc_decorrelation_data_t *`
    pub m_mcc_records: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_nb_mcc_records: u32,
    /// C type: `OPJ_UINT32`
    pub m_nb_max_mcc_records: u32,
    /// C type: `OPJ_BITFIELD`
    pub cod: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub ppt: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub poc: OpjStubField,
}

impl Default for opj_tcp {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_encoding_param {
    /// C type: `OPJ_UINT32`
    pub m_max_comp_size: u32,
    /// C type: `OPJ_INT32`
    pub m_tp_pos: i32,
    /// C type: `OPJ_INT32 *`
    pub m_matrice: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE`
    pub m_tp_flag: u8,
    /// C type: `J2K_QUALITY_LAYER_ALLOCATION_STRATEGY`
    pub m_quality_layer_alloc_strategy: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub m_tp_on: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_decoding_param {
    /// C type: `OPJ_UINT32`
    pub m_reduce: u32,
    /// C type: `OPJ_UINT32`
    pub m_layer: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_cp_specific_param {
    /// C type: `opj_decoding_param_t m_dec`
    pub m_dec: opj_decoding_param,
    /// C type: `opj_encoding_param_t m_enc`
    pub m_enc: opj_encoding_param,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_cp {
    /// C type: `OPJ_UINT16`
    pub rsiz: u16,
    /// C type: `OPJ_UINT32`
    pub tx0: u32,
    /// C type: `OPJ_UINT32`
    pub ty0: u32,
    /// C type: `OPJ_UINT32`
    pub tdx: u32,
    /// C type: `OPJ_UINT32`
    pub tdy: u32,
    /// C type: `OPJ_CHAR *`
    pub comment: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub tw: u32,
    /// C type: `OPJ_UINT32`
    pub th: u32,
    /// C type: `OPJ_UINT32`
    pub ppm_markers_count: u32,
    /// C type: `opj_ppx *`
    pub ppm_markers: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE *`
    pub ppm_data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub ppm_len: u32,
    /// C type: `OPJ_UINT32`
    pub ppm_data_read: u32,
    /// C type: `OPJ_BYTE *`
    pub ppm_data_current: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE *`
    pub ppm_buffer: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE *`
    pub ppm_data_first: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub ppm_data_size: u32,
    /// C type: `OPJ_INT32`
    pub ppm_store: i32,
    /// C type: `OPJ_INT32`
    pub ppm_previous: i32,
    /// C type: `opj_tcp_t *`
    pub tcps: *mut core::ffi::c_void,
    /// C type: `union { opj_decoding_param_t m_dec; opj_encoding_param_t m_enc; }`
    pub m_specific_param: opj_cp_specific_param,
    /// C type: `OPJ_BOOL`
    pub strict: i32,
    /// C type: `OPJ_BITFIELD`
    pub ppm: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub m_is_decoder: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub allow_different_bit_depth_sign: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_j2k_tlm_tile_part_info {
    /// C type: `OPJ_UINT16`
    pub m_tile_index: u16,
    /// C type: `OPJ_UINT32`
    pub m_length: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_j2k_tlm_info {
    /// C type: `OPJ_UINT32`
    pub m_entries_count: u32,
    /// C type: `opj_j2k_tlm_tile_part_info_t *`
    pub m_tile_part_infos: *mut core::ffi::c_void,
    /// C type: `OPJ_BOOL`
    pub m_is_invalid: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_j2k_dec {
    /// C type: `OPJ_UINT32`
    pub m_state: u32,
    /// C type: `opj_tcp_t *`
    pub m_default_tcp: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE *`
    pub m_header_data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_header_data_size: u32,
    /// C type: `OPJ_UINT32`
    pub m_sot_length: u32,
    /// C type: `OPJ_UINT32`
    pub m_start_tile_x: u32,
    /// C type: `OPJ_UINT32`
    pub m_start_tile_y: u32,
    /// C type: `OPJ_UINT32`
    pub m_end_tile_x: u32,
    /// C type: `OPJ_UINT32`
    pub m_end_tile_y: u32,
    /// C type: `OPJ_INT32`
    pub m_tile_ind_to_dec: i32,
    /// C type: `OPJ_OFF_T`
    pub m_last_sot_read_pos: i64,
    /// C type: `OPJ_BOOL`
    pub m_last_tile_part: i32,
    /// C type: `OPJ_UINT32`
    pub m_numcomps_to_decode: u32,
    /// C type: `OPJ_UINT32 *`
    pub m_comps_indices_to_decode: *mut core::ffi::c_void,
    /// C type: `opj_j2k_tlm_info_t`
    pub m_tlm: opj_j2k_tlm_info,
    /// C type: `OPJ_UINT32`
    pub m_idx_intersecting_tile_parts: u32,
    /// C type: `OPJ_UINT32`
    pub m_num_intersecting_tile_parts: u32,
    /// C type: `OPJ_OFF_T *`
    pub m_intersecting_tile_parts_offset: *mut core::ffi::c_void,
    /// C type: `OPJ_BITFIELD`
    pub m_can_decode: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub m_discard_tiles: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub m_skip_data: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub m_nb_tile_parts_correction_checked: OpjStubField,
    /// C type: `OPJ_BITFIELD`
    pub m_nb_tile_parts_correction: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_j2k_enc {
    /// C type: `OPJ_UINT32`
    pub m_current_poc_tile_part_number: u32,
    /// C type: `OPJ_UINT32`
    pub m_current_tile_part_number: u32,
    /// C type: `OPJ_BOOL`
    pub m_tlm: i32,
    /// C type: `OPJ_BOOL`
    pub m_ttlmi_is_byte: i32,
    /// C type: `OPJ_OFF_T`
    pub m_tlm_start: i64,
    /// C type: `OPJ_BYTE *`
    pub m_tlm_sot_offsets_buffer: *mut core::ffi::c_void,
    /// C type: `OPJ_BYTE *`
    pub m_tlm_sot_offsets_current: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_total_tile_parts: u32,
    /// C type: `OPJ_BYTE *`
    pub m_encoded_tile_data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_encoded_tile_size: u32,
    /// C type: `OPJ_BYTE *`
    pub m_header_tile_data: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_header_tile_data_size: u32,
    /// C type: `OPJ_BOOL`
    pub m_plt: i32,
    /// C type: `OPJ_UINT32`
    pub m_reserved_bytes_for_plt: u32,
    /// C type: `OPJ_UINT32`
    pub m_nb_comps: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_j2k_specific_param {
    /// C type: `opj_j2k_dec_t m_decoder`
    pub m_decoder: opj_j2k_dec,
    /// C type: `opj_j2k_enc_t m_encoder`
    pub m_encoder: opj_j2k_enc,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_j2k {
    /// C type: `OPJ_BOOL`
    pub m_is_decoder: i32,
    /// C type: `union { opj_j2k_dec_t m_decoder; opj_j2k_enc_t m_encoder; }`
    pub m_specific_param: opj_j2k_specific_param,
    /// C type: `opj_image_t *`
    pub m_private_image: *mut core::ffi::c_void,
    /// C type: `opj_image_t *`
    pub m_output_image: *mut core::ffi::c_void,
    /// C type: `opj_cp_t`
    pub m_cp: opj_cp,
    /// C type: `opj_procedure_list_t *`
    pub m_procedure_list: *mut core::ffi::c_void,
    /// C type: `opj_procedure_list_t *`
    pub m_validation_list: *mut core::ffi::c_void,
    /// C type: `opj_codestream_index_t *`
    pub cstr_index: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub m_current_tile_number: u32,
    /// C type: `struct opj_tcd *`
    pub m_tcd: *mut core::ffi::c_void,
    /// C type: `opj_thread_pool_t *`
    pub m_tp: *mut core::ffi::c_void,
    /// C type: `OPJ_UINT32`
    pub ihdr_w: u32,
    /// C type: `OPJ_UINT32`
    pub ihdr_h: u32,
    /// C type: `unsigned int`
    pub dump_state: u32,
}

/// Original C function: `opj_j2k_update_tlm` (openjpeg/src/lib/openjp2/j2k.c:911).
pub unsafe fn opj_j2k_update_tlm(p_j2k: *mut opj_j2k, p_tile_part_size: u32) {
    if (*p_j2k).m_specific_param.m_encoder.m_ttlmi_is_byte != 0 {
        cio::opj_write_bytes_be(
            (*p_j2k)
                .m_specific_param
                .m_encoder
                .m_tlm_sot_offsets_current as *mut u8,
            (*p_j2k).m_current_tile_number,
            1,
        );
        (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_current = ((*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_current as *mut u8)
            .add(1) as *mut core::ffi::c_void;
    } else {
        cio::opj_write_bytes_be(
            (*p_j2k)
                .m_specific_param
                .m_encoder
                .m_tlm_sot_offsets_current as *mut u8,
            (*p_j2k).m_current_tile_number,
            2,
        );
        (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_current = ((*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_current as *mut u8)
            .add(2) as *mut core::ffi::c_void;
    }

    cio::opj_write_bytes_be(
        (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_current as *mut u8,
        p_tile_part_size,
        4,
    );
    (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_tlm_sot_offsets_current = ((*p_j2k)
        .m_specific_param
        .m_encoder
        .m_tlm_sot_offsets_current as *mut u8)
        .add(4) as *mut core::ffi::c_void;
}

/// Original C function: `opj_j2k_read_int16_to_float` (openjpeg/src/lib/openjp2/j2k.c:1447).
pub unsafe fn opj_j2k_read_int16_to_float(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_src_data = p_src_data as *const u8;
    let mut l_dest_data = p_dest_data as *mut f32;
    for _ in 0..p_nb_elem {
        let mut l_temp = 0u32;
        cio::opj_read_bytes_be(l_src_data, &mut l_temp, 2);
        l_src_data = l_src_data.add(core::mem::size_of::<i16>());
        *l_dest_data = l_temp as f32;
        l_dest_data = l_dest_data.add(1);
    }
}

/// Original C function: `opj_j2k_read_int32_to_float` (openjpeg/src/lib/openjp2/j2k.c:1464).
pub unsafe fn opj_j2k_read_int32_to_float(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_src_data = p_src_data as *const u8;
    let mut l_dest_data = p_dest_data as *mut f32;
    for _ in 0..p_nb_elem {
        let mut l_temp = 0u32;
        cio::opj_read_bytes_be(l_src_data, &mut l_temp, 4);
        l_src_data = l_src_data.add(core::mem::size_of::<i32>());
        *l_dest_data = l_temp as f32;
        l_dest_data = l_dest_data.add(1);
    }
}

/// Original C function: `opj_j2k_read_float32_to_float` (openjpeg/src/lib/openjp2/j2k.c:1481).
pub unsafe fn opj_j2k_read_float32_to_float(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_src_data = p_src_data as *const u8;
    let mut l_dest_data = p_dest_data as *mut f32;
    for _ in 0..p_nb_elem {
        let mut l_temp = 0.0f32;
        cio::opj_read_float_be(l_src_data, &mut l_temp);
        l_src_data = l_src_data.add(core::mem::size_of::<f32>());
        *l_dest_data = l_temp;
        l_dest_data = l_dest_data.add(1);
    }
}

/// Original C function: `opj_j2k_read_float64_to_float` (openjpeg/src/lib/openjp2/j2k.c:1498).
pub unsafe fn opj_j2k_read_float64_to_float(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_src_data = p_src_data as *const u8;
    let mut l_dest_data = p_dest_data as *mut f32;
    for _ in 0..p_nb_elem {
        let mut l_temp = 0.0f64;
        cio::opj_read_double_be(l_src_data, &mut l_temp);
        l_src_data = l_src_data.add(core::mem::size_of::<f64>());
        *l_dest_data = l_temp as f32;
        l_dest_data = l_dest_data.add(1);
    }
}

/// Original C function: `opj_j2k_read_int16_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1515).
pub unsafe fn opj_j2k_read_int16_to_int32(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_src_data = p_src_data as *const u8;
    let mut l_dest_data = p_dest_data as *mut i32;
    for _ in 0..p_nb_elem {
        let mut l_temp = 0u32;
        cio::opj_read_bytes_be(l_src_data, &mut l_temp, 2);
        l_src_data = l_src_data.add(core::mem::size_of::<i16>());
        *l_dest_data = l_temp as i32;
        l_dest_data = l_dest_data.add(1);
    }
}

/// Original C function: `opj_j2k_read_int32_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1532).
pub unsafe fn opj_j2k_read_int32_to_int32(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_src_data = p_src_data as *const u8;
    let mut l_dest_data = p_dest_data as *mut i32;
    for _ in 0..p_nb_elem {
        let mut l_temp = 0u32;
        cio::opj_read_bytes_be(l_src_data, &mut l_temp, 4);
        l_src_data = l_src_data.add(core::mem::size_of::<i32>());
        *l_dest_data = l_temp as i32;
        l_dest_data = l_dest_data.add(1);
    }
}

/// Original C function: `opj_j2k_read_float32_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1549).
pub unsafe fn opj_j2k_read_float32_to_int32(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_src_data = p_src_data as *const u8;
    let mut l_dest_data = p_dest_data as *mut i32;
    for _ in 0..p_nb_elem {
        let mut l_temp = 0.0f32;
        cio::opj_read_float_be(l_src_data, &mut l_temp);
        l_src_data = l_src_data.add(core::mem::size_of::<f32>());
        *l_dest_data = l_temp as i32;
        l_dest_data = l_dest_data.add(1);
    }
}

/// Original C function: `opj_j2k_read_float64_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1566).
pub unsafe fn opj_j2k_read_float64_to_int32(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_src_data = p_src_data as *const u8;
    let mut l_dest_data = p_dest_data as *mut i32;
    for _ in 0..p_nb_elem {
        let mut l_temp = 0.0f64;
        cio::opj_read_double_be(l_src_data, &mut l_temp);
        l_src_data = l_src_data.add(core::mem::size_of::<f64>());
        *l_dest_data = l_temp as i32;
        l_dest_data = l_dest_data.add(1);
    }
}

/// Original C function: `opj_j2k_write_float_to_int16` (openjpeg/src/lib/openjp2/j2k.c:1583).
pub unsafe fn opj_j2k_write_float_to_int16(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_dest_data = p_dest_data as *mut u8;
    let mut l_src_data = p_src_data as *const f32;
    for _ in 0..p_nb_elem {
        let l_temp = *l_src_data as u32;
        l_src_data = l_src_data.add(1);
        cio::opj_write_bytes_be(l_dest_data, l_temp, core::mem::size_of::<i16>() as u32);
        l_dest_data = l_dest_data.add(core::mem::size_of::<i16>());
    }
}

/// Original C function: `opj_j2k_write_float_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1600).
pub unsafe fn opj_j2k_write_float_to_int32(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_dest_data = p_dest_data as *mut u8;
    let mut l_src_data = p_src_data as *const f32;
    for _ in 0..p_nb_elem {
        let l_temp = *l_src_data as u32;
        l_src_data = l_src_data.add(1);
        cio::opj_write_bytes_be(l_dest_data, l_temp, core::mem::size_of::<i32>() as u32);
        l_dest_data = l_dest_data.add(core::mem::size_of::<i32>());
    }
}

/// Original C function: `opj_j2k_write_float_to_float` (openjpeg/src/lib/openjp2/j2k.c:1617).
pub unsafe fn opj_j2k_write_float_to_float(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_dest_data = p_dest_data as *mut u8;
    let mut l_src_data = p_src_data as *const f32;
    for _ in 0..p_nb_elem {
        let l_temp = *l_src_data;
        l_src_data = l_src_data.add(1);
        cio::opj_write_float_be(l_dest_data, l_temp);
        l_dest_data = l_dest_data.add(core::mem::size_of::<f32>());
    }
}

/// Original C function: `opj_j2k_write_float_to_float64` (openjpeg/src/lib/openjp2/j2k.c:1634).
pub unsafe fn opj_j2k_write_float_to_float64(
    p_src_data: *const core::ffi::c_void,
    p_dest_data: *mut core::ffi::c_void,
    p_nb_elem: u32,
) {
    let mut l_dest_data = p_dest_data as *mut u8;
    let mut l_src_data = p_src_data as *const f32;
    for _ in 0..p_nb_elem {
        let l_temp = *l_src_data as f64;
        l_src_data = l_src_data.add(1);
        cio::opj_write_double_be(l_dest_data, l_temp);
        l_dest_data = l_dest_data.add(core::mem::size_of::<f64>());
    }
}

/// Original C function: `opj_j2k_convert_progression_order` (openjpeg/src/lib/openjp2/j2k.c:1651).
pub unsafe fn opj_j2k_convert_progression_order(prg_order: OpjStubField) -> *const i8 {
    match prg_order as i32 {
        4 => c"CPRL".as_ptr(),
        0 => c"LRCP".as_ptr(),
        2 => c"PCRL".as_ptr(),
        1 => c"RLCP".as_ptr(),
        3 => c"RPCL".as_ptr(),
        _ => c"".as_ptr(),
    }
}

/// Original C function: `opj_j2k_check_poc_val` (openjpeg/src/lib/openjp2/j2k.c:1662).
pub unsafe fn opj_j2k_check_poc_val(
    p_pocs: *const openjpeg::opj_poc,
    tileno: u32,
    p_nb_pocs: u32,
    p_nb_resolutions: u32,
    p_num_comps: u32,
    p_num_layers: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(p_nb_pocs > 0);

    let step_c = 1u32;
    let step_r = p_num_comps * step_c;
    let step_l = p_nb_resolutions * step_r;
    let packet_array_size = (step_l as usize).saturating_mul(p_num_layers as usize);
    let packet_array =
        opj_malloc::opj_calloc(packet_array_size, core::mem::size_of::<u32>()) as *mut u32;

    if packet_array.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory for checking the poc values.\n".as_ptr(),
        );
        return 0;
    }

    for i in 0..p_nb_pocs {
        let poc = p_pocs.add(i as usize);
        if tileno + 1 == (*poc).tile {
            let mut index = step_r * (*poc).resno0;
            let res_end = opj_intmath::opj_uint_min((*poc).resno1, p_nb_resolutions);
            let comp_end = opj_intmath::opj_uint_min((*poc).compno1, p_num_comps);
            let lay_end = opj_intmath::opj_uint_min((*poc).layno1, p_num_layers);

            for _resno in (*poc).resno0..res_end {
                let mut res_index = index + (*poc).compno0 * step_c;
                for _compno in (*poc).compno0..comp_end {
                    let layno0 = 0u32;
                    let mut comp_index = res_index + layno0 * step_l;
                    for _layno in layno0..lay_end {
                        *packet_array.add(comp_index as usize) = 1;
                        comp_index += step_l;
                    }
                    res_index += step_c;
                }
                index += step_r;
            }
        }
    }

    let mut index = 0u32;
    let mut loss = 0;
    for _layno in 0..p_num_layers {
        for _resno in 0..p_nb_resolutions {
            for _compno in 0..p_num_comps {
                loss |= (*packet_array.add(index as usize) != 1) as i32;
                index += step_c;
            }
        }
    }

    if loss != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Missing packets possible loss of data\n".as_ptr(),
        );
    }

    opj_malloc::opj_free(packet_array as OpjStubField);
    (loss == 0) as i32
}

/// Original C function: `opj_j2k_get_num_tp` (openjpeg/src/lib/openjp2/j2k.c:1749).
pub unsafe fn opj_j2k_get_num_tp(cp: OpjStubField, pino: u32, tileno: u32) -> u32 {
    let cp = cp as *mut opj_cp;
    let mut tpnum = 1u32;
    let tcp = ((*cp).tcps as *mut opj_tcp).add(tileno as usize);
    let l_current_poc = (*tcp).pocs.as_mut_ptr().add(pino as usize);
    let prog = opj_j2k_convert_progression_order((*tcp).prg);

    if (*cp).m_specific_param.m_enc.m_tp_on == 1 {
        let mut i = 0usize;
        while i < 4 {
            let prog_ch = *prog.add(i) as u8;
            match prog_ch {
                b'C' => tpnum = tpnum.wrapping_mul((*l_current_poc).comp_e),
                b'R' => tpnum = tpnum.wrapping_mul((*l_current_poc).res_e),
                b'P' => tpnum = tpnum.wrapping_mul((*l_current_poc).prc_e),
                b'L' => tpnum = tpnum.wrapping_mul((*l_current_poc).lay_e),
                _ => {}
            }
            if (*cp).m_specific_param.m_enc.m_tp_flag == prog_ch {
                (*cp).m_specific_param.m_enc.m_tp_pos = i as i32;
                break;
            }
            i += 1;
        }
    } else {
        tpnum = 1;
    }

    tpnum
}

/// Original C function: `opj_j2k_calculate_tp` (openjpeg/src/lib/openjp2/j2k.c:1806).
pub unsafe fn opj_j2k_calculate_tp(
    p_j2k: OpjStubField,
    cp: OpjStubField,
    p_nb_tiles: *mut u32,
    image: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let _ = p_j2k as *mut opj_j2k;
    let cp = cp as *mut opj_cp;
    let image = image as *mut openjpeg::opj_image;
    let _ = p_manager as *mut event::opj_event_mgr;
    let l_nb_tiles = (*cp).tw * (*cp).th;
    let mut tcp = (*cp).tcps as *mut opj_tcp;

    *p_nb_tiles = 0;

    let mut tileno = 0;
    while tileno < l_nb_tiles {
        let mut cur_totnum_tp = 0u32;

        pi::opj_pi_update_encoding_parameters(image, cp, tileno);

        let mut pino = 0;
        while pino <= (*tcp).numpocs {
            let tp_num = opj_j2k_get_num_tp(cp as OpjStubField, pino, tileno);
            *p_nb_tiles = (*p_nb_tiles).wrapping_add(tp_num);
            cur_totnum_tp = cur_totnum_tp.wrapping_add(tp_num);
            pino += 1;
        }
        (*tcp).m_nb_tile_parts = cur_totnum_tp;

        tcp = tcp.add(1);
        tileno += 1;
    }

    1
}

/// Original C function: `opj_j2k_write_soc` (openjpeg/src/lib/openjp2/j2k.c:1887).
pub unsafe fn opj_j2k_write_soc(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_start_stream = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;

    cio::opj_write_bytes_be(l_start_stream, J2K_MS_SOC, 2);

    if cio::opj_stream_write_data(p_stream, l_start_stream, 2, p_manager) != 2 {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_soc` (openjpeg/src/lib/openjp2/j2k.c:1927).
pub unsafe fn opj_j2k_read_soc(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_data = [0u8; 2];
    let mut l_marker = 0u32;
    let cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;

    if cio::opj_stream_read_data(p_stream, l_data.as_mut_ptr(), 2, p_manager) != 2 {
        return 0;
    }

    cio::opj_read_bytes_be(l_data.as_ptr(), &mut l_marker, 2);
    if l_marker != J2K_MS_SOC {
        return 0;
    }

    (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_MHSIZ;
    (*cstr_index).main_head_start = cio::opj_stream_tell(p_stream) - 2;

    event::opj_event_msg(
        p_manager,
        event::EVT_INFO,
        c"Start to read j2k main header.\n".as_ptr(),
    );

    if opj_j2k_add_mhmarker(cstr_index, J2K_MS_SOC, (*cstr_index).main_head_start, 2) == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to add mh marker\n".as_ptr(),
        );
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_siz` (openjpeg/src/lib/openjp2/j2k.c:1968).
pub unsafe fn opj_j2k_write_siz(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    let l_size_len = 40u32 + 3u32.wrapping_mul((*l_image).numcomps);
    let mut l_img_comp = (*l_image).comps as *mut openjpeg::opj_image_comp;

    if l_size_len > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_size_len as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory for the SIZ marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_size_len;
    }

    let mut l_current_ptr = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;

    cio::opj_write_bytes_be(l_current_ptr, J2K_MS_SIZ, 2);
    l_current_ptr = l_current_ptr.add(2);
    cio::opj_write_bytes_be(l_current_ptr, l_size_len - 2, 2);
    l_current_ptr = l_current_ptr.add(2);
    cio::opj_write_bytes_be(l_current_ptr, (*cp).rsiz as u32, 2);
    l_current_ptr = l_current_ptr.add(2);
    cio::opj_write_bytes_be(l_current_ptr, (*l_image).x1, 4);
    l_current_ptr = l_current_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ptr, (*l_image).y1, 4);
    l_current_ptr = l_current_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ptr, (*l_image).x0, 4);
    l_current_ptr = l_current_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ptr, (*l_image).y0, 4);
    l_current_ptr = l_current_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ptr, (*cp).tdx, 4);
    l_current_ptr = l_current_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ptr, (*cp).tdy, 4);
    l_current_ptr = l_current_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ptr, (*cp).tx0, 4);
    l_current_ptr = l_current_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ptr, (*cp).ty0, 4);
    l_current_ptr = l_current_ptr.add(4);
    cio::opj_write_bytes_be(l_current_ptr, (*l_image).numcomps, 2);
    l_current_ptr = l_current_ptr.add(2);

    let mut i = 0;
    while i < (*l_image).numcomps {
        cio::opj_write_bytes_be(
            l_current_ptr,
            (*l_img_comp).prec - 1 + ((*l_img_comp).sgnd << 7),
            1,
        );
        l_current_ptr = l_current_ptr.add(1);
        cio::opj_write_bytes_be(l_current_ptr, (*l_img_comp).dx, 1);
        l_current_ptr = l_current_ptr.add(1);
        cio::opj_write_bytes_be(l_current_ptr, (*l_img_comp).dy, 1);
        l_current_ptr = l_current_ptr.add(1);
        l_img_comp = l_img_comp.add(1);
        i += 1;
    }

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_size_len as usize,
        p_manager,
    ) != l_size_len as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_siz` (openjpeg/src/lib/openjp2/j2k.c:2074).
pub unsafe fn opj_j2k_read_siz(
    p_j2k: OpjStubField,
    p_header_data: OpjStubField,
    p_header_size: u32,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let mut p_header_data = p_header_data as *mut u8;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_cp = &mut (*p_j2k).m_cp;
    let mut l_tmp = 0u32;

    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());
    debug_assert!(!p_header_data.is_null());

    if p_header_size < 36 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error with SIZ marker size\n".as_ptr(),
        );
        return 0;
    }

    let l_remaining_size = p_header_size - 36;
    let l_nb_comp = l_remaining_size / 3;
    let l_nb_comp_remain = l_remaining_size % 3;
    if l_nb_comp_remain != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error with SIZ marker size\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 2);
    p_header_data = p_header_data.add(2);
    l_cp.rsiz = l_tmp as u16;
    cio::opj_read_bytes_be(p_header_data, &mut (*l_image).x1, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut (*l_image).y1, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut (*l_image).x0, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut (*l_image).y0, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut l_cp.tdx, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut l_cp.tdy, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut l_cp.tx0, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut l_cp.ty0, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 2);
    p_header_data = p_header_data.add(2);

    if l_tmp < 16385 {
        (*l_image).numcomps = l_tmp;
    } else {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error with SIZ marker: number of component is illegal\n".as_ptr(),
        );
        return 0;
    }

    if (*l_image).numcomps != l_nb_comp {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error with SIZ marker: number of component is not compatible with the remaining number of parameters\n".as_ptr(),
        );
        return 0;
    }

    if (*l_image).x0 >= (*l_image).x1 || (*l_image).y0 >= (*l_image).y1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error with SIZ marker: negative or zero image size\n".as_ptr(),
        );
        return 0;
    }

    if l_cp.tdx == 0 || l_cp.tdy == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error with SIZ marker: invalid tile size\n".as_ptr(),
        );
        return 0;
    }

    let l_tx1 = opj_intmath::opj_uint_adds(l_cp.tx0, l_cp.tdx);
    let l_ty1 = opj_intmath::opj_uint_adds(l_cp.ty0, l_cp.tdy);
    if l_cp.tx0 > (*l_image).x0
        || l_cp.ty0 > (*l_image).y0
        || l_tx1 <= (*l_image).x0
        || l_ty1 <= (*l_image).y0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error with SIZ marker: illegal tile offset\n".as_ptr(),
        );
        return 0;
    }

    if (*p_j2k).dump_state == 0 {
        let siz_w = (*l_image).x1 - (*l_image).x0;
        let siz_h = (*l_image).y1 - (*l_image).y0;
        if (*p_j2k).ihdr_w > 0
            && (*p_j2k).ihdr_h > 0
            && ((*p_j2k).ihdr_w != siz_w || (*p_j2k).ihdr_h != siz_h)
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error with SIZ marker: IHDR dimensions do not match SIZ dimensions\n".as_ptr(),
            );
            return 0;
        }
    }

    (*l_image).comps = opj_malloc::opj_calloc(
        (*l_image).numcomps as usize,
        core::mem::size_of::<openjpeg::opj_image_comp>(),
    ) as *mut core::ffi::c_void;
    if (*l_image).comps.is_null() {
        (*l_image).numcomps = 0;
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to take in charge SIZ marker\n".as_ptr(),
        );
        return 0;
    }

    let mut l_img_comp = (*l_image).comps as *mut openjpeg::opj_image_comp;
    let mut l_prec0 = 0u32;
    let mut l_sgnd0 = 0u32;
    let mut i = 0u32;
    while i < (*l_image).numcomps {
        let mut tmp = 0u32;
        cio::opj_read_bytes_be(p_header_data, &mut tmp, 1);
        p_header_data = p_header_data.add(1);
        (*l_img_comp).prec = (tmp & 0x7f) + 1;
        (*l_img_comp).sgnd = tmp >> 7;

        if (*p_j2k).dump_state == 0 {
            if i == 0 {
                l_prec0 = (*l_img_comp).prec;
                l_sgnd0 = (*l_img_comp).sgnd;
            } else if l_cp.allow_different_bit_depth_sign == 0
                && ((*l_img_comp).prec != l_prec0 || (*l_img_comp).sgnd != l_sgnd0)
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"Despite JP2 BPC!=255, precision and/or sgnd values differ between components\n".as_ptr(),
                );
            }
        }

        cio::opj_read_bytes_be(p_header_data, &mut tmp, 1);
        p_header_data = p_header_data.add(1);
        (*l_img_comp).dx = tmp;
        cio::opj_read_bytes_be(p_header_data, &mut tmp, 1);
        p_header_data = p_header_data.add(1);
        (*l_img_comp).dy = tmp;

        if (*l_img_comp).dx < 1
            || (*l_img_comp).dx > 255
            || (*l_img_comp).dy < 1
            || (*l_img_comp).dy > 255
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid component dx/dy values in SIZ marker\n".as_ptr(),
            );
            return 0;
        }

        if (*l_img_comp).prec > 31 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid component precision in SIZ marker\n".as_ptr(),
            );
            return 0;
        }

        (*l_img_comp).resno_decoded = 0;
        (*l_img_comp).factor = l_cp.m_specific_param.m_dec.m_reduce;
        l_img_comp = l_img_comp.add(1);
        i += 1;
    }

    if l_cp.tdx == 0 || l_cp.tdy == 0 {
        return 0;
    }

    l_cp.tw = opj_intmath::opj_uint_ceildiv((*l_image).x1 - l_cp.tx0, l_cp.tdx);
    l_cp.th = opj_intmath::opj_uint_ceildiv((*l_image).y1 - l_cp.ty0, l_cp.tdy);

    if l_cp.tw == 0 || l_cp.th == 0 || l_cp.tw > 65535 / l_cp.th {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid number of tiles\n".as_ptr(),
        );
        return 0;
    }
    let l_nb_tiles = l_cp.tw.wrapping_mul(l_cp.th);

    if (*p_j2k).m_specific_param.m_decoder.m_discard_tiles != 0 {
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_x =
            ((*p_j2k).m_specific_param.m_decoder.m_start_tile_x - l_cp.tx0) / l_cp.tdx;
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_y =
            ((*p_j2k).m_specific_param.m_decoder.m_start_tile_y - l_cp.ty0) / l_cp.tdy;
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_x = opj_intmath::opj_uint_ceildiv(
            (*p_j2k).m_specific_param.m_decoder.m_end_tile_x - l_cp.tx0,
            l_cp.tdx,
        );
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_y = opj_intmath::opj_uint_ceildiv(
            (*p_j2k).m_specific_param.m_decoder.m_end_tile_y - l_cp.ty0,
            l_cp.tdy,
        );
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_x = 0;
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_y = 0;
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_x = l_cp.tw;
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_y = l_cp.th;
    }

    l_cp.tcps = opj_malloc::opj_calloc(l_nb_tiles as usize, core::mem::size_of::<opj_tcp>())
        as *mut core::ffi::c_void;
    if l_cp.tcps.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to take in charge SIZ marker\n".as_ptr(),
        );
        return 0;
    }

    let l_default_tcp = (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp;
    (*l_default_tcp).tccps = opj_malloc::opj_calloc(
        (*l_image).numcomps as usize,
        core::mem::size_of::<opj_tccp>(),
    ) as *mut core::ffi::c_void;
    if (*l_default_tcp).tccps.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to take in charge SIZ marker\n".as_ptr(),
        );
        return 0;
    }

    (*l_default_tcp).m_mct_records = opj_malloc::opj_calloc(
        OPJ_J2K_MCT_DEFAULT_NB_RECORDS as usize,
        core::mem::size_of::<opj_mct_data>(),
    ) as *mut core::ffi::c_void;
    if (*l_default_tcp).m_mct_records.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to take in charge SIZ marker\n".as_ptr(),
        );
        return 0;
    }
    (*l_default_tcp).m_nb_max_mct_records = OPJ_J2K_MCT_DEFAULT_NB_RECORDS;

    (*l_default_tcp).m_mcc_records = opj_malloc::opj_calloc(
        OPJ_J2K_MCC_DEFAULT_NB_RECORDS as usize,
        core::mem::size_of::<opj_simple_mcc_decorrelation_data>(),
    ) as *mut core::ffi::c_void;
    if (*l_default_tcp).m_mcc_records.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to take in charge SIZ marker\n".as_ptr(),
        );
        return 0;
    }
    (*l_default_tcp).m_nb_max_mcc_records = OPJ_J2K_MCC_DEFAULT_NB_RECORDS;

    i = 0;
    while i < (*l_image).numcomps {
        let comp = ((*l_image).comps as *mut openjpeg::opj_image_comp).add(i as usize);
        if (*comp).sgnd == 0 {
            (*((*l_default_tcp).tccps as *mut opj_tccp).add(i as usize)).m_dc_level_shift =
                1i32 << ((*comp).prec - 1);
        }
        i += 1;
    }

    let mut l_current_tile_param = l_cp.tcps as *mut opj_tcp;
    i = 0;
    while i < l_nb_tiles {
        (*l_current_tile_param).tccps = opj_malloc::opj_calloc(
            (*l_image).numcomps as usize,
            core::mem::size_of::<opj_tccp>(),
        ) as *mut core::ffi::c_void;
        if (*l_current_tile_param).tccps.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to take in charge SIZ marker\n".as_ptr(),
            );
            return 0;
        }

        l_current_tile_param = l_current_tile_param.add(1);
        i += 1;
    }

    if opj_j2k_allocate_tile_element_cstr_index(p_j2k as OpjStubField) == 0 {
        return 0;
    }

    (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_MH;
    image::opj_image_comp_header_update(l_image, l_cp as *const opj_cp);

    1
}

/// Original C function: `opj_j2k_write_com` (openjpeg/src/lib/openjp2/j2k.c:2498).
pub unsafe fn opj_j2k_write_com(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_comment = (*p_j2k).m_cp.comment as *const i8;
    let l_comment_size = std::ffi::CStr::from_ptr(l_comment).to_bytes().len() as u32;
    let l_total_com_size = l_comment_size + 6;

    if l_total_com_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_total_com_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write the COM marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_total_com_size;
    }

    let mut l_current_ptr = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;

    cio::opj_write_bytes_be(l_current_ptr, J2K_MS_COM, 2);
    l_current_ptr = l_current_ptr.add(2);
    cio::opj_write_bytes_be(l_current_ptr, l_total_com_size - 2, 2);
    l_current_ptr = l_current_ptr.add(2);
    cio::opj_write_bytes_be(l_current_ptr, 1, 2);
    l_current_ptr = l_current_ptr.add(2);

    core::ptr::copy_nonoverlapping(
        l_comment as *const u8,
        l_current_ptr,
        l_comment_size as usize,
    );

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_total_com_size as usize,
        p_manager,
    ) != l_total_com_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_com` (openjpeg/src/lib/openjp2/j2k.c:2563).
pub unsafe fn opj_j2k_read_com(
    p_j2k: OpjStubField,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: OpjStubField,
) -> i32 {
    let _ = p_j2k as *mut opj_j2k;
    let _ = p_header_data;
    let _ = p_header_size;
    let _ = p_manager as *mut event::opj_event_mgr;
    1
}

/// Original C function: `opj_j2k_write_cod` (openjpeg/src/lib/openjp2/j2k.c:2582).
pub unsafe fn opj_j2k_write_cod(
    p_j2k: OpjStubField,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    let l_code_size = 9 + opj_j2k_get_sp_cod_sp_coc_size(
        p_j2k as OpjStubField,
        (*p_j2k).m_current_tile_number,
        0,
    );
    let mut l_remaining_size = l_code_size;

    if l_code_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_code_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write COD marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_code_size;
    }

    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;
    cio::opj_write_bytes_be(l_current_data, J2K_MS_COD, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_code_size - 2, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, (*l_tcp).csty, 1);
    l_current_data = l_current_data.add(1);
    cio::opj_write_bytes_be(l_current_data, (*l_tcp).prg as u32, 1);
    l_current_data = l_current_data.add(1);
    cio::opj_write_bytes_be(l_current_data, (*l_tcp).numlayers, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, (*l_tcp).mct, 1);
    l_current_data = l_current_data.add(1);

    l_remaining_size -= 9;
    if opj_j2k_write_sp_cod_sp_coc(
        p_j2k as OpjStubField,
        (*p_j2k).m_current_tile_number,
        0,
        l_current_data,
        &mut l_remaining_size,
        p_manager,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error writing COD marker\n".as_ptr(),
        );
        return 0;
    }

    if l_remaining_size != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error writing COD marker\n".as_ptr(),
        );
        return 0;
    }

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_code_size as usize,
        p_manager,
    ) != l_code_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_cod` (openjpeg/src/lib/openjp2/j2k.c:2665).
pub unsafe fn opj_j2k_read_cod(
    p_j2k: OpjStubField,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    let l_image = (*p_j2k_ptr).m_private_image as *mut openjpeg::opj_image;
    let l_cp = &mut (*p_j2k_ptr).m_cp;
    let l_tcp = if (*p_j2k_ptr).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        (l_cp.tcps as *mut opj_tcp).add((*p_j2k_ptr).m_current_tile_number as usize)
    } else {
        (*p_j2k_ptr).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };
    let mut p_header_data = p_header_data;
    let mut p_header_size = p_header_size;
    let mut l_tmp = 0u32;

    (*l_tcp).cod = 1;

    if p_header_size < 5 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading COD marker\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(p_header_data, &mut (*l_tcp).csty, 1);
    p_header_data = p_header_data.add(1);
    if ((*l_tcp).csty & !(J2K_CP_CSTY_PRT | J2K_CP_CSTY_SOP | J2K_CP_CSTY_EPH)) != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Unknown Scod value in COD marker\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 1);
    p_header_data = p_header_data.add(1);
    (*l_tcp).prg = l_tmp as OpjStubField;
    if (*l_tcp).prg > OPJ_CPRL {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Unknown progression order in COD marker\n".as_ptr(),
        );
        (*l_tcp).prg = OPJ_PROG_UNKNOWN;
    }

    cio::opj_read_bytes_be(p_header_data, &mut (*l_tcp).numlayers, 2);
    p_header_data = p_header_data.add(2);
    if (*l_tcp).numlayers < 1 || (*l_tcp).numlayers > 65535 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid number of layers in COD marker\n".as_ptr(),
        );
        return 0;
    }

    if l_cp.m_specific_param.m_dec.m_layer != 0 {
        (*l_tcp).num_layers_to_decode = l_cp.m_specific_param.m_dec.m_layer;
    } else {
        (*l_tcp).num_layers_to_decode = (*l_tcp).numlayers;
    }

    cio::opj_read_bytes_be(p_header_data, &mut (*l_tcp).mct, 1);
    p_header_data = p_header_data.add(1);
    if (*l_tcp).mct > 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid multiple component transformation\n".as_ptr(),
        );
        return 0;
    }

    p_header_size -= 5;
    let l_tccps = (*l_tcp).tccps as *mut opj_tccp;
    for i in 0..(*l_image).numcomps {
        (*l_tccps.add(i as usize)).csty = (*l_tcp).csty & J2K_CCP_CSTY_PRT;
    }

    if opj_j2k_read_sp_cod_sp_coc(p_j2k, 0, p_header_data, &mut p_header_size, p_manager) == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading COD marker\n".as_ptr(),
        );
        return 0;
    }

    if p_header_size != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading COD marker\n".as_ptr(),
        );
        return 0;
    }

    opj_j2k_copy_tile_component_parameters(p_j2k);
    1
}

/// Original C function: `opj_j2k_write_coc` (openjpeg/src/lib/openjp2/j2k.c:2792).
pub unsafe fn opj_j2k_write_coc(
    p_j2k: OpjStubField,
    p_comp_no: u32,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    let l_image = (*p_j2k_ptr).m_private_image as *mut openjpeg::opj_image;
    let l_comp_room = if (*l_image).numcomps <= 256 { 1 } else { 2 };
    let l_coc_size = 5
        + l_comp_room
        + opj_j2k_get_sp_cod_sp_coc_size(p_j2k, (*p_j2k_ptr).m_current_tile_number, p_comp_no);
    let mut l_remaining_size = l_coc_size;

    if l_coc_size
        > (*p_j2k_ptr)
            .m_specific_param
            .m_encoder
            .m_header_tile_data_size
    {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_coc_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k_ptr)
                .m_specific_param
                .m_encoder
                .m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write COC marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k_ptr)
            .m_specific_param
            .m_encoder
            .m_header_tile_data_size = l_coc_size;
    }

    opj_j2k_write_coc_in_memory(
        p_j2k,
        p_comp_no,
        (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data as *mut u8,
        &mut l_remaining_size,
        p_manager,
    );

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_coc_size as usize,
        p_manager,
    ) != l_coc_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_compare_coc` (openjpeg/src/lib/openjp2/j2k.c:2843).
pub unsafe fn opj_j2k_compare_coc(
    p_j2k: OpjStubField,
    p_first_comp_no: u32,
    p_second_comp_no: u32,
) -> i32 {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k_ptr).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add((*p_j2k_ptr).m_current_tile_number as usize);
    let l_tccps = (*l_tcp).tccps as *mut opj_tccp;

    if (*l_tccps.add(p_first_comp_no as usize)).csty
        != (*l_tccps.add(p_second_comp_no as usize)).csty
    {
        return 0;
    }

    opj_j2k_compare_sp_cod_sp_coc(
        p_j2k,
        (*p_j2k_ptr).m_current_tile_number,
        p_first_comp_no,
        p_second_comp_no,
    )
}

/// Original C function: `opj_j2k_write_coc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:2864).
pub unsafe fn opj_j2k_write_coc_in_memory(
    p_j2k: OpjStubField,
    p_comp_no: u32,
    p_data: *mut u8,
    p_data_written: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k_ptr).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add((*p_j2k_ptr).m_current_tile_number as usize);
    let l_image = (*p_j2k_ptr).m_private_image as *mut openjpeg::opj_image;
    let l_comp_room = if (*l_image).numcomps <= 256 { 1 } else { 2 };
    let l_coc_size = 5
        + l_comp_room
        + opj_j2k_get_sp_cod_sp_coc_size(p_j2k, (*p_j2k_ptr).m_current_tile_number, p_comp_no);
    let mut l_remaining_size = l_coc_size;
    let mut l_current_data = p_data;
    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(p_comp_no as usize);

    cio::opj_write_bytes_be(l_current_data, J2K_MS_COC, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_coc_size - 2, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, p_comp_no, l_comp_room);
    l_current_data = l_current_data.add(l_comp_room as usize);
    cio::opj_write_bytes_be(l_current_data, (*l_tccp).csty, 1);
    l_current_data = l_current_data.add(1);

    l_remaining_size -= 5 + l_comp_room;
    opj_j2k_write_sp_cod_sp_coc(
        p_j2k,
        (*p_j2k_ptr).m_current_tile_number,
        0,
        l_current_data,
        &mut l_remaining_size,
        p_manager,
    );
    *p_data_written = l_coc_size;
}

/// Original C function: `opj_j2k_get_max_coc_size` (openjpeg/src/lib/openjp2/j2k.c:2914).
pub unsafe fn opj_j2k_get_max_coc_size(p_j2k: OpjStubField) -> u32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_nb_tiles = (*p_j2k).m_cp.tw * (*p_j2k).m_cp.th;
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_nb_comp = (*l_image).numcomps;
    let mut l_max = 0u32;

    for i in 0..l_nb_tiles {
        for j in 0..l_nb_comp {
            l_max = opj_intmath::opj_uint_max(
                l_max,
                opj_j2k_get_sp_cod_sp_coc_size(p_j2k as OpjStubField, i, j),
            );
        }
    }

    6 + l_max
}

/// Original C function: `opj_j2k_read_coc` (openjpeg/src/lib/openjp2/j2k.c:2942).
pub unsafe fn opj_j2k_read_coc(
    p_j2k: OpjStubField,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k_ptr).m_cp;
    let l_tcp = if (*p_j2k_ptr).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        (l_cp.tcps as *mut opj_tcp).add((*p_j2k_ptr).m_current_tile_number as usize)
    } else {
        (*p_j2k_ptr).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };
    let l_image = (*p_j2k_ptr).m_private_image as *mut openjpeg::opj_image;
    let l_comp_room = if (*l_image).numcomps <= 256 { 1 } else { 2 };
    let mut p_header_data = p_header_data;
    let mut p_header_size = p_header_size;
    let mut l_comp_no = 0u32;

    if p_header_size < l_comp_room + 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading COC marker\n".as_ptr(),
        );
        return 0;
    }
    p_header_size -= l_comp_room + 1;

    cio::opj_read_bytes_be(p_header_data, &mut l_comp_no, l_comp_room);
    p_header_data = p_header_data.add(l_comp_room as usize);
    if l_comp_no >= (*l_image).numcomps {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading COC marker (bad number of components)\n".as_ptr(),
        );
        return 0;
    }

    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(l_comp_no as usize);
    cio::opj_read_bytes_be(p_header_data, &mut (*l_tccp).csty, 1);
    p_header_data = p_header_data.add(1);

    if opj_j2k_read_sp_cod_sp_coc(
        p_j2k,
        l_comp_no,
        p_header_data,
        &mut p_header_size,
        p_manager,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading COC marker\n".as_ptr(),
        );
        return 0;
    }

    if p_header_size != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading COC marker\n".as_ptr(),
        );
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_qcd` (openjpeg/src/lib/openjp2/j2k.c:3001).
pub unsafe fn opj_j2k_write_qcd(
    p_j2k: OpjStubField,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_qcd_size =
        4 + opj_j2k_get_s_qcd_s_qcc_size(p_j2k as OpjStubField, (*p_j2k).m_current_tile_number, 0);
    let mut l_remaining_size = l_qcd_size;

    if l_qcd_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_qcd_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write QCD marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_qcd_size;
    }

    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;
    cio::opj_write_bytes_be(l_current_data, J2K_MS_QCD, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_qcd_size - 2, 2);
    l_current_data = l_current_data.add(2);
    l_remaining_size -= 4;

    if opj_j2k_write_s_qcd_s_qcc(
        p_j2k as OpjStubField,
        (*p_j2k).m_current_tile_number,
        0,
        l_current_data,
        &mut l_remaining_size,
        p_manager,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error writing QCD marker\n".as_ptr(),
        );
        return 0;
    }

    if l_remaining_size != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error writing QCD marker\n".as_ptr(),
        );
        return 0;
    }

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_qcd_size as usize,
        p_manager,
    ) != l_qcd_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_qcd` (openjpeg/src/lib/openjp2/j2k.c:3069).
pub unsafe fn opj_j2k_read_qcd(
    p_j2k: OpjStubField,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let mut p_header_size = p_header_size;
    if opj_j2k_read_s_qcd_s_qcc(p_j2k, 0, p_header_data, &mut p_header_size, p_manager) == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading QCD marker\n".as_ptr(),
        );
        return 0;
    }

    if p_header_size != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading QCD marker\n".as_ptr(),
        );
        return 0;
    }

    opj_j2k_copy_tile_quantization_parameters(p_j2k);
    1
}

/// Original C function: `opj_j2k_write_qcc` (openjpeg/src/lib/openjp2/j2k.c:3097).
pub unsafe fn opj_j2k_write_qcc(
    p_j2k: OpjStubField,
    p_comp_no: u32,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    let l_image = (*p_j2k_ptr).m_private_image as *mut openjpeg::opj_image;
    let l_qcc_size = 5
        + opj_j2k_get_s_qcd_s_qcc_size(p_j2k, (*p_j2k_ptr).m_current_tile_number, p_comp_no)
        + if (*l_image).numcomps <= 256 { 0 } else { 1 };
    let mut l_remaining_size = l_qcc_size;

    if l_qcc_size
        > (*p_j2k_ptr)
            .m_specific_param
            .m_encoder
            .m_header_tile_data_size
    {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_qcc_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k_ptr)
                .m_specific_param
                .m_encoder
                .m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write QCC marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k_ptr)
            .m_specific_param
            .m_encoder
            .m_header_tile_data_size = l_qcc_size;
    }

    opj_j2k_write_qcc_in_memory(
        p_j2k,
        p_comp_no,
        (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data as *mut u8,
        &mut l_remaining_size,
        p_manager,
    );

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k_ptr).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_qcc_size as usize,
        p_manager,
    ) != l_qcc_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_compare_qcc` (openjpeg/src/lib/openjp2/j2k.c:3142).
pub unsafe fn opj_j2k_compare_qcc(
    p_j2k: OpjStubField,
    p_first_comp_no: u32,
    p_second_comp_no: u32,
) -> i32 {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    opj_j2k_compare_s_qcd_s_qcc(
        p_j2k,
        (*p_j2k_ptr).m_current_tile_number,
        p_first_comp_no,
        p_second_comp_no,
    )
}

/// Original C function: `opj_j2k_write_qcc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:3149).
pub unsafe fn opj_j2k_write_qcc_in_memory(
    p_j2k: OpjStubField,
    p_comp_no: u32,
    p_data: *mut u8,
    p_data_written: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    let l_image = (*p_j2k_ptr).m_private_image as *mut openjpeg::opj_image;
    let mut l_qcc_size =
        6 + opj_j2k_get_s_qcd_s_qcc_size(p_j2k, (*p_j2k_ptr).m_current_tile_number, p_comp_no);
    let mut l_remaining_size = l_qcc_size;
    let mut l_current_data = p_data;

    cio::opj_write_bytes_be(l_current_data, J2K_MS_QCC, 2);
    l_current_data = l_current_data.add(2);

    if (*l_image).numcomps <= 256 {
        l_qcc_size -= 1;
        cio::opj_write_bytes_be(l_current_data, l_qcc_size - 2, 2);
        l_current_data = l_current_data.add(2);
        cio::opj_write_bytes_be(l_current_data, p_comp_no, 1);
        l_current_data = l_current_data.add(1);
        l_remaining_size -= 6;
    } else {
        cio::opj_write_bytes_be(l_current_data, l_qcc_size - 2, 2);
        l_current_data = l_current_data.add(2);
        cio::opj_write_bytes_be(l_current_data, p_comp_no, 2);
        l_current_data = l_current_data.add(2);
        l_remaining_size -= 6;
    }

    opj_j2k_write_s_qcd_s_qcc(
        p_j2k,
        (*p_j2k_ptr).m_current_tile_number,
        p_comp_no,
        l_current_data,
        &mut l_remaining_size,
        p_manager,
    );

    *p_data_written = l_qcc_size;
}

/// Original C function: `opj_j2k_get_max_qcc_size` (openjpeg/src/lib/openjp2/j2k.c:3199).
pub unsafe fn opj_j2k_get_max_qcc_size(p_j2k: OpjStubField) -> u32 {
    opj_j2k_get_max_coc_size(p_j2k)
}

/// Original C function: `opj_j2k_read_qcc` (openjpeg/src/lib/openjp2/j2k.c:3211).
pub unsafe fn opj_j2k_read_qcc(
    p_j2k: OpjStubField,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k_ptr = p_j2k as *mut opj_j2k;
    let l_image = (*p_j2k_ptr).m_private_image as *mut openjpeg::opj_image;
    let l_num_comp = (*l_image).numcomps;
    let mut p_header_data = p_header_data;
    let mut p_header_size = p_header_size;
    let mut l_comp_no = 0u32;

    if l_num_comp <= 256 {
        if p_header_size < 1 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error reading QCC marker\n".as_ptr(),
            );
            return 0;
        }
        cio::opj_read_bytes_be(p_header_data, &mut l_comp_no, 1);
        p_header_data = p_header_data.add(1);
        p_header_size -= 1;
    } else {
        if p_header_size < 2 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error reading QCC marker\n".as_ptr(),
            );
            return 0;
        }
        cio::opj_read_bytes_be(p_header_data, &mut l_comp_no, 2);
        p_header_data = p_header_data.add(2);
        p_header_size -= 2;
    }

    if l_comp_no >= (*l_image).numcomps {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid component number regarding the number of components\n".as_ptr(),
        );
        return 0;
    }

    if opj_j2k_read_s_qcd_s_qcc(
        p_j2k,
        l_comp_no,
        p_header_data,
        &mut p_header_size,
        p_manager,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading QCC marker\n".as_ptr(),
        );
        return 0;
    }

    if p_header_size != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading QCC marker\n".as_ptr(),
        );
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_poc` (openjpeg/src/lib/openjp2/j2k.c:3291).
pub unsafe fn opj_j2k_write_poc(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    let l_nb_comp = (*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).numcomps;
    let l_nb_poc = 1u32.wrapping_add((*l_tcp).numpocs);
    let l_poc_room = if l_nb_comp <= 256 { 1 } else { 2 };
    let l_poc_size = 4u32
        .wrapping_add((5u32.wrapping_add(2u32.wrapping_mul(l_poc_room))).wrapping_mul(l_nb_poc));
    let mut l_written_size = 0u32;

    if l_poc_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_poc_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write POC marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_poc_size;
    }

    opj_j2k_write_poc_in_memory(
        p_j2k,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8,
        &mut l_written_size,
        p_manager,
    );

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_poc_size as usize,
        p_manager,
    ) != l_poc_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_poc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:3346).
pub unsafe fn opj_j2k_write_poc_in_memory(
    p_j2k: *mut opj_j2k,
    p_data: *mut u8,
    p_data_written: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) {
    let _ = p_manager;
    let l_tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    let l_tccp = (*l_tcp).tccps as *mut opj_tccp;
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_nb_comp = (*l_image).numcomps;
    let l_nb_poc = 1u32.wrapping_add((*l_tcp).numpocs);
    let l_poc_room = if l_nb_comp <= 256 { 1 } else { 2 };
    let l_poc_size = 4u32
        .wrapping_add((5u32.wrapping_add(2u32.wrapping_mul(l_poc_room))).wrapping_mul(l_nb_poc));

    let mut l_current_data = p_data;
    cio::opj_write_bytes_be(l_current_data, J2K_MS_POC, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_poc_size.wrapping_sub(2), 2);
    l_current_data = l_current_data.add(2);

    let mut l_current_poc = (*l_tcp).pocs.as_mut_ptr();
    for _ in 0..l_nb_poc {
        cio::opj_write_bytes_be(l_current_data, (*l_current_poc).resno0, 1);
        l_current_data = l_current_data.add(1);
        cio::opj_write_bytes_be(l_current_data, (*l_current_poc).compno0, l_poc_room);
        l_current_data = l_current_data.add(l_poc_room as usize);
        cio::opj_write_bytes_be(l_current_data, (*l_current_poc).layno1, 2);
        l_current_data = l_current_data.add(2);
        cio::opj_write_bytes_be(l_current_data, (*l_current_poc).resno1, 1);
        l_current_data = l_current_data.add(1);
        cio::opj_write_bytes_be(l_current_data, (*l_current_poc).compno1, l_poc_room);
        l_current_data = l_current_data.add(l_poc_room as usize);
        cio::opj_write_bytes_be(l_current_data, (*l_current_poc).prg as u32, 1);
        l_current_data = l_current_data.add(1);

        (*l_current_poc).layno1 =
            opj_intmath::opj_int_min((*l_current_poc).layno1 as i32, (*l_tcp).numlayers as i32)
                as u32;
        (*l_current_poc).resno1 = opj_intmath::opj_int_min(
            (*l_current_poc).resno1 as i32,
            (*l_tccp).numresolutions as i32,
        ) as u32;
        (*l_current_poc).compno1 =
            opj_intmath::opj_int_min((*l_current_poc).compno1 as i32, l_nb_comp as i32) as u32;

        l_current_poc = l_current_poc.add(1);
    }

    *p_data_written = l_poc_size;
}

/// Original C function: `opj_j2k_get_max_poc_size` (openjpeg/src/lib/openjp2/j2k.c:3433).
pub unsafe fn opj_j2k_get_max_poc_size(p_j2k: *mut opj_j2k) -> u32 {
    let mut l_tcp = (*p_j2k).m_cp.tcps as *mut opj_tcp;
    let l_nb_tiles = (*p_j2k).m_cp.th.wrapping_mul((*p_j2k).m_cp.tw);
    let mut l_max_poc = 0u32;

    for _ in 0..l_nb_tiles {
        l_max_poc = opj_intmath::opj_uint_max(l_max_poc, (*l_tcp).numpocs);
        l_tcp = l_tcp.add(1);
    }

    l_max_poc = l_max_poc.wrapping_add(1);
    4u32.wrapping_add(9u32.wrapping_mul(l_max_poc))
}

/// Original C function: `opj_j2k_get_max_toc_size` (openjpeg/src/lib/openjp2/j2k.c:3453).
pub unsafe fn opj_j2k_get_max_toc_size(p_j2k: *mut opj_j2k) -> u32 {
    let mut l_tcp = (*p_j2k).m_cp.tcps as *mut opj_tcp;
    let l_nb_tiles = (*p_j2k).m_cp.tw.wrapping_mul((*p_j2k).m_cp.th);
    let mut l_max = 0u32;

    for _ in 0..l_nb_tiles {
        l_max = opj_intmath::opj_uint_max(l_max, (*l_tcp).m_nb_tile_parts);
        l_tcp = l_tcp.add(1);
    }

    12u32.wrapping_mul(l_max)
}

/// Original C function: `opj_j2k_get_specific_header_sizes` (openjpeg/src/lib/openjp2/j2k.c:3472).
pub unsafe fn opj_j2k_get_specific_header_sizes(p_j2k: *mut opj_j2k) -> u32 {
    let mut l_nb_bytes = 0u32;
    let l_nb_comps = (*((*p_j2k).m_private_image as *mut openjpeg::opj_image))
        .numcomps
        .wrapping_sub(1);

    l_nb_bytes = l_nb_bytes.wrapping_add(opj_j2k_get_max_toc_size(p_j2k));

    if !(u32::from((*p_j2k).m_cp.rsiz) >= u32::from(OPJ_PROFILE_CINEMA_2K)
        && u32::from((*p_j2k).m_cp.rsiz) <= u32::from(OPJ_PROFILE_CINEMA_S4K))
    {
        let l_coc_bytes = opj_j2k_get_max_coc_size(p_j2k as OpjStubField);
        l_nb_bytes = l_nb_bytes.wrapping_add(l_nb_comps.wrapping_mul(l_coc_bytes));

        let l_qcc_bytes = opj_j2k_get_max_qcc_size(p_j2k as OpjStubField);
        l_nb_bytes = l_nb_bytes.wrapping_add(l_nb_comps.wrapping_mul(l_qcc_bytes));
    }

    l_nb_bytes = l_nb_bytes.wrapping_add(opj_j2k_get_max_poc_size(p_j2k));

    if (*p_j2k).m_specific_param.m_encoder.m_plt != 0 {
        let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
        let mut l_max_packet_count = 0u32;
        for i in 0..((*l_cp).th.wrapping_mul((*l_cp).tw)) {
            l_max_packet_count = opj_intmath::opj_uint_max(
                l_max_packet_count,
                pi::opj_get_encoding_packet_count(
                    (*p_j2k).m_private_image as OpjStubField,
                    l_cp as OpjStubField,
                    i,
                ),
            );
        }
        (*p_j2k).m_specific_param.m_encoder.m_reserved_bytes_for_plt =
            6u32.wrapping_mul(opj_intmath::opj_uint_ceildiv(l_max_packet_count, 16382));
        l_nb_bytes = l_nb_bytes.wrapping_add(5u32.wrapping_mul(l_max_packet_count));
        (*p_j2k).m_specific_param.m_encoder.m_reserved_bytes_for_plt = (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_reserved_bytes_for_plt
            .wrapping_add(l_nb_bytes);
        (*p_j2k).m_specific_param.m_encoder.m_reserved_bytes_for_plt = (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_reserved_bytes_for_plt
            .wrapping_add(1);
        l_nb_bytes =
            l_nb_bytes.wrapping_add((*p_j2k).m_specific_param.m_encoder.m_reserved_bytes_for_plt);
    }

    l_nb_bytes
}

/// Original C function: `opj_j2k_read_poc` (openjpeg/src/lib/openjp2/j2k.c:3526).
pub unsafe fn opj_j2k_read_poc(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_nb_comp = (*l_image).numcomps;
    let l_comp_room = if l_nb_comp <= 256 { 1 } else { 2 };
    let l_chunk_size = 5u32.wrapping_add(2u32.wrapping_mul(l_comp_room));
    let mut l_current_poc_nb = p_header_size / l_chunk_size;
    let l_current_poc_remaining = p_header_size % l_chunk_size;

    if l_current_poc_nb == 0 || l_current_poc_remaining != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading POC marker\n".as_ptr(),
        );
        return 0;
    }

    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        ((*l_cp).tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };
    let l_old_poc_nb = if (*l_tcp).poc != 0 {
        (*l_tcp).numpocs.wrapping_add(1)
    } else {
        0
    };
    l_current_poc_nb = l_current_poc_nb.wrapping_add(l_old_poc_nb);

    if l_current_poc_nb >= J2K_MAX_POCS {
        event::opj_event_msg(p_manager, event::EVT_ERROR, c"Too many POCs\n".as_ptr());
        return 0;
    }

    (*l_tcp).poc = 1;

    let mut l_current_poc = (*l_tcp).pocs.as_mut_ptr().add(l_old_poc_nb as usize);
    let mut l_tmp = 0u32;
    for _ in l_old_poc_nb..l_current_poc_nb {
        cio::opj_read_bytes_be(p_header_data, &mut (*l_current_poc).resno0, 1);
        p_header_data = p_header_data.add(1);
        cio::opj_read_bytes_be(p_header_data, &mut (*l_current_poc).compno0, l_comp_room);
        p_header_data = p_header_data.add(l_comp_room as usize);
        cio::opj_read_bytes_be(p_header_data, &mut (*l_current_poc).layno1, 2);
        (*l_current_poc).layno1 =
            opj_intmath::opj_uint_min((*l_current_poc).layno1, (*l_tcp).numlayers);
        p_header_data = p_header_data.add(2);
        cio::opj_read_bytes_be(p_header_data, &mut (*l_current_poc).resno1, 1);
        p_header_data = p_header_data.add(1);
        cio::opj_read_bytes_be(p_header_data, &mut (*l_current_poc).compno1, l_comp_room);
        p_header_data = p_header_data.add(l_comp_room as usize);
        cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 1);
        p_header_data = p_header_data.add(1);
        (*l_current_poc).prg = l_tmp as OpjStubField;
        (*l_current_poc).compno1 = opj_intmath::opj_uint_min((*l_current_poc).compno1, l_nb_comp);
        l_current_poc = l_current_poc.add(1);
    }

    (*l_tcp).numpocs = l_current_poc_nb.wrapping_sub(1);
    1
}

/// Original C function: `opj_j2k_read_crg` (openjpeg/src/lib/openjp2/j2k.c:3617).
pub unsafe fn opj_j2k_read_crg(
    p_j2k: *mut opj_j2k,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_header_data;
    let l_nb_comp = (*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).numcomps;

    if p_header_size != l_nb_comp.wrapping_mul(4) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading CRG marker\n".as_ptr(),
        );
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_tlm` (openjpeg/src/lib/openjp2/j2k.c:3659).
pub unsafe fn opj_j2k_read_tlm(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    mut p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_tlm = &mut (*p_j2k).m_specific_param.m_decoder.m_tlm as *mut opj_j2k_tlm_info;

    if p_header_size < 2 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading TLM marker.\n".as_ptr(),
        );
        return 0;
    }
    p_header_size = p_header_size.wrapping_sub(2);

    if (*l_tlm).m_is_invalid != 0 {
        return 1;
    }

    let mut l_ztlm = 0u32;
    let mut l_stlm = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_ztlm, 1);
    p_header_data = p_header_data.add(1);
    cio::opj_read_bytes_be(p_header_data, &mut l_stlm, 1);
    p_header_data = p_header_data.add(1);

    let l_st = (l_stlm >> 4) & 0x3;
    if l_st == 3 {
        (*l_tlm).m_is_invalid = 1;
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"opj_j2k_read_tlm(): ST = 3 is invalid.\n".as_ptr(),
        );
        return 1;
    }
    let l_sp = (l_stlm >> 6) & 0x1;

    let l_ptlm_size = l_sp.wrapping_add(1).wrapping_mul(2);
    let l_entry_size = l_ptlm_size.wrapping_add(l_st);

    if p_header_size % l_entry_size != 0 {
        (*l_tlm).m_is_invalid = 1;
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"opj_j2k_read_tlm(): TLM marker not of expected size.\n".as_ptr(),
        );
        return 1;
    }

    let l_num_tileparts = p_header_size / l_entry_size;
    if l_num_tileparts == 0 {
        return 1;
    }

    if (*l_tlm).m_entries_count > u32::MAX.wrapping_sub(l_num_tileparts)
        || (*l_tlm).m_entries_count.wrapping_add(l_num_tileparts)
            > (u32::MAX as usize / core::mem::size_of::<opj_j2k_tlm_tile_part_info>()) as u32
    {
        (*l_tlm).m_is_invalid = 1;
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"opj_j2k_read_tlm(): too many TLM markers.\n".as_ptr(),
        );
        return 1;
    }

    let l_tile_part_infos = opj_malloc::opj_realloc(
        (*l_tlm).m_tile_part_infos as OpjStubField,
        ((*l_tlm).m_entries_count.wrapping_add(l_num_tileparts) as usize)
            .wrapping_mul(core::mem::size_of::<opj_j2k_tlm_tile_part_info>()),
    ) as *mut opj_j2k_tlm_tile_part_info;
    if l_tile_part_infos.is_null() {
        (*l_tlm).m_is_invalid = 1;
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"opj_j2k_read_tlm(): cannot allocate m_tile_part_infos.\n".as_ptr(),
        );
        return 1;
    }

    (*l_tlm).m_tile_part_infos = l_tile_part_infos as *mut core::ffi::c_void;

    for _ in 0..l_num_tileparts {
        let mut l_tile_index;
        let mut l_length = 0u32;

        if l_st == 0 {
            l_tile_index = (*l_tlm).m_entries_count;
        } else {
            l_tile_index = 0;
            cio::opj_read_bytes_be(p_header_data, &mut l_tile_index, l_st);
            p_header_data = p_header_data.add(l_st as usize);
        }

        if l_tile_index >= (*p_j2k).m_cp.tw.wrapping_mul((*p_j2k).m_cp.th) {
            (*l_tlm).m_is_invalid = 1;
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"opj_j2k_read_tlm(): invalid tile number\n".as_ptr(),
            );
            return 1;
        }

        cio::opj_read_bytes_be(p_header_data, &mut l_length, l_ptlm_size);
        p_header_data = p_header_data.add(l_ptlm_size as usize);

        (*l_tile_part_infos.add((*l_tlm).m_entries_count as usize)).m_tile_index =
            l_tile_index as u16;
        (*l_tile_part_infos.add((*l_tlm).m_entries_count as usize)).m_length = l_length;
        (*l_tlm).m_entries_count = (*l_tlm).m_entries_count.wrapping_add(1);
    }

    1
}

/// Original C function: `opj_j2k_read_plm` (openjpeg/src/lib/openjp2/j2k.c:3784).
pub unsafe fn opj_j2k_read_plm(
    p_j2k: *mut opj_j2k,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_j2k;
    let _ = p_header_data;

    if p_header_size < 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading PLM marker\n".as_ptr(),
        );
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_plt` (openjpeg/src/lib/openjp2/j2k.c:3857).
pub unsafe fn opj_j2k_read_plt(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    mut p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_j2k;
    let mut l_zplt = 0u32;
    let mut l_tmp = 0u32;
    let mut l_packet_len = 0u32;

    if p_header_size < 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading PLT marker\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(p_header_data, &mut l_zplt, 1);
    p_header_data = p_header_data.add(1);
    p_header_size = p_header_size.wrapping_sub(1);

    for _ in 0..p_header_size {
        cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 1);
        p_header_data = p_header_data.add(1);
        l_packet_len |= l_tmp & 0x7f;
        if (l_tmp & 0x80) != 0 {
            l_packet_len <<= 7;
        } else {
            l_packet_len = 0;
        }
    }

    if l_packet_len != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading PLT marker\n".as_ptr(),
        );
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_ppm` (openjpeg/src/lib/openjp2/j2k.c:3911).
pub unsafe fn opj_j2k_read_ppm(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    mut p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let mut l_z_ppm = 0u32;

    if p_header_size < 2 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading PPM marker\n".as_ptr(),
        );
        return 0;
    }

    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    (*l_cp).ppm = 1;

    cio::opj_read_bytes_be(p_header_data, &mut l_z_ppm, 1);
    p_header_data = p_header_data.add(1);
    p_header_size = p_header_size.wrapping_sub(1);

    if (*l_cp).ppm_markers.is_null() {
        let l_new_count = l_z_ppm.wrapping_add(1);
        (*l_cp).ppm_markers =
            opj_malloc::opj_calloc(l_new_count as usize, core::mem::size_of::<opj_ppx_struct>())
                as *mut core::ffi::c_void;
        if (*l_cp).ppm_markers.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to read PPM marker\n".as_ptr(),
            );
            return 0;
        }
        (*l_cp).ppm_markers_count = l_new_count;
    } else if (*l_cp).ppm_markers_count <= l_z_ppm {
        let l_new_count = l_z_ppm.wrapping_add(1);
        let new_ppm_markers = opj_malloc::opj_realloc(
            (*l_cp).ppm_markers as OpjStubField,
            (l_new_count as usize).wrapping_mul(core::mem::size_of::<opj_ppx_struct>()),
        ) as *mut opj_ppx_struct;
        if new_ppm_markers.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to read PPM marker\n".as_ptr(),
            );
            return 0;
        }
        core::ptr::write_bytes(
            new_ppm_markers.add((*l_cp).ppm_markers_count as usize),
            0,
            l_new_count.wrapping_sub((*l_cp).ppm_markers_count) as usize,
        );
        (*l_cp).ppm_markers = new_ppm_markers as *mut core::ffi::c_void;
        (*l_cp).ppm_markers_count = l_new_count;
    }

    let l_ppm_markers = (*l_cp).ppm_markers as *mut opj_ppx_struct;
    let l_current_ppm_marker = l_ppm_markers.add(l_z_ppm as usize);
    if !(*l_current_ppm_marker).m_data.is_null() {
        event::opj_event_msg(p_manager, event::EVT_ERROR, c"Zppm already read\n".as_ptr());
        return 0;
    }

    (*l_current_ppm_marker).m_data =
        opj_malloc::opj_malloc(p_header_size as usize) as *mut core::ffi::c_void;
    if (*l_current_ppm_marker).m_data.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to read PPM marker\n".as_ptr(),
        );
        return 0;
    }
    (*l_current_ppm_marker).m_data_size = p_header_size;
    core::ptr::copy_nonoverlapping(
        p_header_data,
        (*l_current_ppm_marker).m_data as *mut u8,
        p_header_size as usize,
    );

    1
}

/// Original C function: `opj_j2k_merge_ppm` (openjpeg/src/lib/openjp2/j2k.c:3989).
pub unsafe fn opj_j2k_merge_ppm(p_cp: *mut opj_cp, p_manager: *mut event::opj_event_mgr) -> i32 {
    if (*p_cp).ppm == 0 {
        return 1;
    }

    let mut l_ppm_data_size = 0u32;
    let mut l_n_ppm_remaining = 0u32;
    let l_ppm_markers = (*p_cp).ppm_markers as *mut opj_ppx_struct;
    for i in 0..(*p_cp).ppm_markers_count {
        let l_marker = l_ppm_markers.add(i as usize);
        if !(*l_marker).m_data.is_null() {
            let mut l_n_ppm = 0u32;
            let mut l_data_size = (*l_marker).m_data_size;
            let mut l_data = (*l_marker).m_data as *const u8;

            if l_n_ppm_remaining >= l_data_size {
                l_n_ppm_remaining = l_n_ppm_remaining.wrapping_sub(l_data_size);
                l_data_size = 0;
            } else {
                l_data = l_data.add(l_n_ppm_remaining as usize);
                l_data_size = l_data_size.wrapping_sub(l_n_ppm_remaining);
                l_n_ppm_remaining = 0;
            }

            if l_data_size > 0 {
                loop {
                    if l_data_size < 4 {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"Not enough bytes to read Nppm\n".as_ptr(),
                        );
                        return 0;
                    }
                    cio::opj_read_bytes_be(l_data, &mut l_n_ppm, 4);
                    l_data = l_data.add(4);
                    l_data_size = l_data_size.wrapping_sub(4);

                    if l_ppm_data_size > u32::MAX.wrapping_sub(l_n_ppm) {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"Too large value for Nppm\n".as_ptr(),
                        );
                        return 0;
                    }
                    l_ppm_data_size = l_ppm_data_size.wrapping_add(l_n_ppm);
                    if l_data_size >= l_n_ppm {
                        l_data_size = l_data_size.wrapping_sub(l_n_ppm);
                        l_data = l_data.add(l_n_ppm as usize);
                    } else {
                        l_n_ppm_remaining = l_n_ppm.wrapping_sub(l_data_size);
                        l_data_size = 0;
                    }

                    if l_data_size == 0 {
                        break;
                    }
                }
            }
        }
    }

    if l_n_ppm_remaining != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Corrupted PPM markers\n".as_ptr(),
        );
        return 0;
    }

    (*p_cp).ppm_buffer = opj_malloc::opj_malloc(l_ppm_data_size as usize) as *mut core::ffi::c_void;
    if (*p_cp).ppm_buffer.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to read PPM marker\n".as_ptr(),
        );
        return 0;
    }
    (*p_cp).ppm_len = l_ppm_data_size;
    l_ppm_data_size = 0;
    l_n_ppm_remaining = 0;

    for i in 0..(*p_cp).ppm_markers_count {
        let l_marker = l_ppm_markers.add(i as usize);
        if !(*l_marker).m_data.is_null() {
            let mut l_n_ppm = 0u32;
            let mut l_data_size = (*l_marker).m_data_size;
            let mut l_data = (*l_marker).m_data as *const u8;

            if l_n_ppm_remaining >= l_data_size {
                core::ptr::copy_nonoverlapping(
                    l_data,
                    ((*p_cp).ppm_buffer as *mut u8).add(l_ppm_data_size as usize),
                    l_data_size as usize,
                );
                l_ppm_data_size = l_ppm_data_size.wrapping_add(l_data_size);
                l_n_ppm_remaining = l_n_ppm_remaining.wrapping_sub(l_data_size);
                l_data_size = 0;
            } else {
                core::ptr::copy_nonoverlapping(
                    l_data,
                    ((*p_cp).ppm_buffer as *mut u8).add(l_ppm_data_size as usize),
                    l_n_ppm_remaining as usize,
                );
                l_ppm_data_size = l_ppm_data_size.wrapping_add(l_n_ppm_remaining);
                l_data = l_data.add(l_n_ppm_remaining as usize);
                l_data_size = l_data_size.wrapping_sub(l_n_ppm_remaining);
                l_n_ppm_remaining = 0;
            }

            if l_data_size > 0 {
                loop {
                    if l_data_size < 4 {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"Not enough bytes to read Nppm\n".as_ptr(),
                        );
                        return 0;
                    }
                    cio::opj_read_bytes_be(l_data, &mut l_n_ppm, 4);
                    l_data = l_data.add(4);
                    l_data_size = l_data_size.wrapping_sub(4);

                    if l_data_size >= l_n_ppm {
                        core::ptr::copy_nonoverlapping(
                            l_data,
                            ((*p_cp).ppm_buffer as *mut u8).add(l_ppm_data_size as usize),
                            l_n_ppm as usize,
                        );
                        l_ppm_data_size = l_ppm_data_size.wrapping_add(l_n_ppm);
                        l_data_size = l_data_size.wrapping_sub(l_n_ppm);
                        l_data = l_data.add(l_n_ppm as usize);
                    } else {
                        core::ptr::copy_nonoverlapping(
                            l_data,
                            ((*p_cp).ppm_buffer as *mut u8).add(l_ppm_data_size as usize),
                            l_data_size as usize,
                        );
                        l_ppm_data_size = l_ppm_data_size.wrapping_add(l_data_size);
                        l_n_ppm_remaining = l_n_ppm.wrapping_sub(l_data_size);
                        l_data_size = 0;
                    }

                    if l_data_size == 0 {
                        break;
                    }
                }
            }

            opj_malloc::opj_free((*l_marker).m_data as OpjStubField);
            (*l_marker).m_data = core::ptr::null_mut();
            (*l_marker).m_data_size = 0;
        }
    }

    (*p_cp).ppm_data = (*p_cp).ppm_buffer;
    (*p_cp).ppm_data_size = (*p_cp).ppm_len;
    (*p_cp).ppm_markers_count = 0;
    opj_malloc::opj_free((*p_cp).ppm_markers as OpjStubField);
    (*p_cp).ppm_markers = core::ptr::null_mut();

    1
}

/// Original C function: `opj_j2k_read_ppt` (openjpeg/src/lib/openjp2/j2k.c:4132).
pub unsafe fn opj_j2k_read_ppt(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    mut p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let mut l_z_ppt = 0u32;

    if p_header_size < 2 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading PPT marker\n".as_ptr(),
        );
        return 0;
    }

    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    if (*l_cp).ppm != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading PPT marker: packet header have been previously found in the main header (PPM marker).\n".as_ptr(),
        );
        return 0;
    }

    let l_tcp = ((*l_cp).tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    (*l_tcp).ppt = 1;

    cio::opj_read_bytes_be(p_header_data, &mut l_z_ppt, 1);
    p_header_data = p_header_data.add(1);
    p_header_size = p_header_size.wrapping_sub(1);

    if (*l_tcp).ppt_markers.is_null() {
        let l_new_count = l_z_ppt.wrapping_add(1);
        (*l_tcp).ppt_markers =
            opj_malloc::opj_calloc(l_new_count as usize, core::mem::size_of::<opj_ppx_struct>())
                as *mut core::ffi::c_void;
        if (*l_tcp).ppt_markers.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to read PPT marker\n".as_ptr(),
            );
            return 0;
        }
        (*l_tcp).ppt_markers_count = l_new_count;
    } else if (*l_tcp).ppt_markers_count <= l_z_ppt {
        let l_new_count = l_z_ppt.wrapping_add(1);
        let new_ppt_markers = opj_malloc::opj_realloc(
            (*l_tcp).ppt_markers as OpjStubField,
            (l_new_count as usize).wrapping_mul(core::mem::size_of::<opj_ppx_struct>()),
        ) as *mut opj_ppx_struct;
        if new_ppt_markers.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to read PPT marker\n".as_ptr(),
            );
            return 0;
        }
        core::ptr::write_bytes(
            new_ppt_markers.add((*l_tcp).ppt_markers_count as usize),
            0,
            l_new_count.wrapping_sub((*l_tcp).ppt_markers_count) as usize,
        );
        (*l_tcp).ppt_markers = new_ppt_markers as *mut core::ffi::c_void;
        (*l_tcp).ppt_markers_count = l_new_count;
    }

    let l_ppt_markers = (*l_tcp).ppt_markers as *mut opj_ppx_struct;
    let l_current_ppt_marker = l_ppt_markers.add(l_z_ppt as usize);
    if !(*l_current_ppt_marker).m_data.is_null() {
        event::opj_event_msg(p_manager, event::EVT_ERROR, c"Zppt already read\n".as_ptr());
        return 0;
    }

    (*l_current_ppt_marker).m_data =
        opj_malloc::opj_malloc(p_header_size as usize) as *mut core::ffi::c_void;
    if (*l_current_ppt_marker).m_data.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to read PPT marker\n".as_ptr(),
        );
        return 0;
    }
    (*l_current_ppt_marker).m_data_size = p_header_size;
    core::ptr::copy_nonoverlapping(
        p_header_data,
        (*l_current_ppt_marker).m_data as *mut u8,
        p_header_size as usize,
    );

    1
}

/// Original C function: `opj_j2k_merge_ppt` (openjpeg/src/lib/openjp2/j2k.c:4217).
pub unsafe fn opj_j2k_merge_ppt(p_tcp: *mut opj_tcp, p_manager: *mut event::opj_event_mgr) -> i32 {
    if !(*p_tcp).ppt_buffer.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"opj_j2k_merge_ppt() has already been called\n".as_ptr(),
        );
        return 0;
    }

    if (*p_tcp).ppt == 0 {
        return 1;
    }

    let l_ppt_markers = (*p_tcp).ppt_markers as *mut opj_ppx_struct;
    let mut l_ppt_data_size = 0u32;
    for i in 0..(*p_tcp).ppt_markers_count {
        l_ppt_data_size =
            l_ppt_data_size.wrapping_add((*l_ppt_markers.add(i as usize)).m_data_size);
    }

    (*p_tcp).ppt_buffer =
        opj_malloc::opj_malloc(l_ppt_data_size as usize) as *mut core::ffi::c_void;
    if (*p_tcp).ppt_buffer.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to read PPT marker\n".as_ptr(),
        );
        return 0;
    }
    (*p_tcp).ppt_len = l_ppt_data_size;
    l_ppt_data_size = 0;

    for i in 0..(*p_tcp).ppt_markers_count {
        let l_marker = l_ppt_markers.add(i as usize);
        if !(*l_marker).m_data.is_null() {
            core::ptr::copy_nonoverlapping(
                (*l_marker).m_data as *const u8,
                ((*p_tcp).ppt_buffer as *mut u8).add(l_ppt_data_size as usize),
                (*l_marker).m_data_size as usize,
            );
            l_ppt_data_size = l_ppt_data_size.wrapping_add((*l_marker).m_data_size);

            opj_malloc::opj_free((*l_marker).m_data as OpjStubField);
            (*l_marker).m_data = core::ptr::null_mut();
            (*l_marker).m_data_size = 0;
        }
    }

    (*p_tcp).ppt_markers_count = 0;
    opj_malloc::opj_free((*p_tcp).ppt_markers as OpjStubField);
    (*p_tcp).ppt_markers = core::ptr::null_mut();

    (*p_tcp).ppt_data = (*p_tcp).ppt_buffer;
    (*p_tcp).ppt_data_size = (*p_tcp).ppt_len;
    1
}

/// Original C function: `opj_j2k_write_tlm` (openjpeg/src/lib/openjp2/j2k.c:4270).
pub unsafe fn opj_j2k_write_tlm(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let size_per_tile_part;

    if (*p_j2k).m_specific_param.m_encoder.m_total_tile_parts > 10921 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"A maximum of 10921 tile-parts are supported currently when writing TLM marker\n"
                .as_ptr(),
        );
        return 0;
    }

    if (*p_j2k).m_specific_param.m_encoder.m_total_tile_parts <= 255 {
        size_per_tile_part = 5u32;
        (*p_j2k).m_specific_param.m_encoder.m_ttlmi_is_byte = 1;
    } else {
        size_per_tile_part = 6u32;
        (*p_j2k).m_specific_param.m_encoder.m_ttlmi_is_byte = 0;
    }

    let l_tlm_size = 2u32.wrapping_add(4).wrapping_add(
        size_per_tile_part.wrapping_mul((*p_j2k).m_specific_param.m_encoder.m_total_tile_parts),
    );

    if l_tlm_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_tlm_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write TLM marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_tlm_size;
    }

    core::ptr::write_bytes(
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8,
        0,
        l_tlm_size as usize,
    );

    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;
    (*p_j2k).m_specific_param.m_encoder.m_tlm_start = cio::opj_stream_tell(p_stream);

    cio::opj_write_bytes_be(l_current_data, J2K_MS_TLM, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_tlm_size.wrapping_sub(2), 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, 0, 1);
    l_current_data = l_current_data.add(1);
    cio::opj_write_bytes_be(
        l_current_data,
        if size_per_tile_part == 5 { 0x50 } else { 0x60 },
        1,
    );

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_tlm_size as usize,
        p_manager,
    ) != l_tlm_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_sot` (openjpeg/src/lib/openjp2/j2k.c:4355).
pub unsafe fn opj_j2k_write_sot(
    p_j2k: *mut opj_j2k,
    mut p_data: *mut u8,
    total_data_size: u32,
    p_data_written: *mut u32,
    p_stream: *const cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_stream;

    if total_data_size < 12 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough bytes in output buffer to write SOT marker\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_write_bytes_be(p_data, J2K_MS_SOT, 2);
    p_data = p_data.add(2);
    cio::opj_write_bytes_be(p_data, 10, 2);
    p_data = p_data.add(2);
    cio::opj_write_bytes_be(p_data, (*p_j2k).m_current_tile_number, 2);
    p_data = p_data.add(2);

    p_data = p_data.add(4);

    cio::opj_write_bytes_be(
        p_data,
        (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_current_tile_part_number,
        1,
    );
    p_data = p_data.add(1);

    let tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    cio::opj_write_bytes_be(p_data, (*tcp).m_nb_tile_parts, 1);

    *p_data_written = 12;
    1
}

/// Original C function: `opj_j2k_get_sot_values` (openjpeg/src/lib/openjp2/j2k.c:4415).
pub unsafe fn opj_j2k_get_sot_values(
    mut p_header_data: *mut u8,
    p_header_size: u32,
    p_tile_no: *mut u32,
    p_tot_len: *mut u32,
    p_current_part: *mut u32,
    p_num_parts: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    if p_header_size != 8 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading SOT marker\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(p_header_data, &mut *p_tile_no, 2);
    p_header_data = p_header_data.add(2);
    cio::opj_read_bytes_be(p_header_data, &mut *p_tot_len, 4);
    p_header_data = p_header_data.add(4);
    cio::opj_read_bytes_be(p_header_data, &mut *p_current_part, 1);
    p_header_data = p_header_data.add(1);
    cio::opj_read_bytes_be(p_header_data, &mut *p_num_parts, 1);
    1
}

/// Original C function: `opj_j2k_read_sot` (openjpeg/src/lib/openjp2/j2k.c:4444).
pub unsafe fn opj_j2k_read_sot(
    p_j2k: OpjStubField,
    p_header_data: OpjStubField,
    p_header_size: u32,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_header_data = p_header_data as *mut u8;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_tot_len = 0u32;
    let mut l_num_parts = 0u32;
    let mut l_current_part = 0u32;

    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if opj_j2k_get_sot_values(
        p_header_data,
        p_header_size,
        &mut (*p_j2k).m_current_tile_number,
        &mut l_tot_len,
        &mut l_current_part,
        &mut l_num_parts,
        p_manager,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading SOT marker\n".as_ptr(),
        );
        return 0;
    }

    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    if (*p_j2k).m_current_tile_number >= (*l_cp).tw.wrapping_mul((*l_cp).th) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid tile number\n".as_ptr(),
        );
        return 0;
    }

    let l_tcp = ((*l_cp).tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    let l_tile_x = (*p_j2k).m_current_tile_number % (*l_cp).tw;
    let l_tile_y = (*p_j2k).m_current_tile_number / (*l_cp).tw;

    if (*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec < 0
        || (*p_j2k).m_current_tile_number
            == (*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec as u32
    {
        if (*l_tcp).m_current_tile_part_number + 1 != l_current_part as i32 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid tile part index for tile number\n".as_ptr(),
            );
            return 0;
        }
    }

    (*l_tcp).m_current_tile_part_number = l_current_part as i32;

    if l_tot_len != 0 && l_tot_len < 14 {
        if l_tot_len == 12 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"Empty SOT marker detected: Psot=12.\n".as_ptr(),
            );
        } else {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Psot value is not correct regards to the JPEG2000 norm.\n".as_ptr(),
            );
            return 0;
        }
    }

    if l_tot_len == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_INFO,
            c"Psot value of the current tile-part is equal to zero, we assuming it is the last tile-part of the codestream.\n".as_ptr(),
        );
        (*p_j2k).m_specific_param.m_decoder.m_last_tile_part = 1;
    }

    if (*l_tcp).m_nb_tile_parts != 0 && l_current_part >= (*l_tcp).m_nb_tile_parts {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"In SOT marker, TPSot is not valid regards to the previous number of tile-part, giving up\n".as_ptr(),
        );
        (*p_j2k).m_specific_param.m_decoder.m_last_tile_part = 1;
        return 0;
    }

    if l_num_parts != 0 {
        l_num_parts = l_num_parts.wrapping_add(
            (*p_j2k)
                .m_specific_param
                .m_decoder
                .m_nb_tile_parts_correction as u32,
        );
        if (*l_tcp).m_nb_tile_parts != 0 && l_current_part >= (*l_tcp).m_nb_tile_parts {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"In SOT marker, TPSot is not valid regards to the current number of tile-part, giving up\n".as_ptr(),
            );
            (*p_j2k).m_specific_param.m_decoder.m_last_tile_part = 1;
            return 0;
        }
        if l_current_part >= l_num_parts {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"In SOT marker, TPSot is not valid regards to the current number of tile-part (header), giving up\n".as_ptr(),
            );
            (*p_j2k).m_specific_param.m_decoder.m_last_tile_part = 1;
            return 0;
        }
        (*l_tcp).m_nb_tile_parts = l_num_parts;
    }

    if (*l_tcp).m_nb_tile_parts != 0 && (*l_tcp).m_nb_tile_parts == l_current_part + 1 {
        (*p_j2k).m_specific_param.m_decoder.m_can_decode = 1;
    }

    if (*p_j2k).m_specific_param.m_decoder.m_last_tile_part == 0 {
        (*p_j2k).m_specific_param.m_decoder.m_sot_length = l_tot_len.wrapping_sub(12);
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_sot_length = 0;
    }

    (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_TPH;

    if (*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec == -1 {
        (*p_j2k).m_specific_param.m_decoder.m_skip_data = (l_tile_x
            < (*p_j2k).m_specific_param.m_decoder.m_start_tile_x
            || l_tile_x >= (*p_j2k).m_specific_param.m_decoder.m_end_tile_x
            || l_tile_y < (*p_j2k).m_specific_param.m_decoder.m_start_tile_y
            || l_tile_y >= (*p_j2k).m_specific_param.m_decoder.m_end_tile_y)
            as OpjStubField;
    } else {
        debug_assert!((*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec >= 0);
        (*p_j2k).m_specific_param.m_decoder.m_skip_data = ((*p_j2k).m_current_tile_number
            != (*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec as u32)
            as OpjStubField;
    }

    let cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;
    debug_assert!(!(*cstr_index).tile_index.is_null());
    let tile_index = (*cstr_index)
        .tile_index
        .add((*p_j2k).m_current_tile_number as usize);
    (*tile_index).tileno = (*p_j2k).m_current_tile_number;
    (*tile_index).current_tpsno = l_current_part;

    if (*p_j2k).m_specific_param.m_decoder.m_tlm.m_is_invalid == 0
        && l_num_parts > (*tile_index).nb_tps
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"SOT marker for tile declares more tile-parts than found in TLM marker.".as_ptr(),
        );
        (*p_j2k).m_specific_param.m_decoder.m_tlm.m_is_invalid = 1;
    }

    if (*p_j2k).m_specific_param.m_decoder.m_tlm.m_is_invalid == 0 {
    } else if l_num_parts != 0 {
        (*tile_index).nb_tps = l_num_parts;
        (*tile_index).current_nb_tps = l_num_parts;

        if (*tile_index).tp_index.is_null() {
            (*tile_index).tp_index = opj_malloc::opj_calloc(
                l_num_parts as usize,
                core::mem::size_of::<openjpeg::opj_tp_index>(),
            ) as *mut openjpeg::opj_tp_index;
            if (*tile_index).tp_index.is_null() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to read SOT marker. Tile index allocation failed\n"
                        .as_ptr(),
                );
                return 0;
            }
        } else {
            let new_tp_index = opj_malloc::opj_realloc(
                (*tile_index).tp_index as OpjStubField,
                l_num_parts as usize * core::mem::size_of::<openjpeg::opj_tp_index>(),
            ) as *mut openjpeg::opj_tp_index;
            if new_tp_index.is_null() {
                opj_malloc::opj_free((*tile_index).tp_index as OpjStubField);
                (*tile_index).tp_index = core::ptr::null_mut();
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to read SOT marker. Tile index allocation failed\n"
                        .as_ptr(),
                );
                return 0;
            }
            (*tile_index).tp_index = new_tp_index;
        }
    } else {
        if (*tile_index).tp_index.is_null() {
            (*tile_index).current_nb_tps = 10;
            (*tile_index).tp_index = opj_malloc::opj_calloc(
                (*tile_index).current_nb_tps as usize,
                core::mem::size_of::<openjpeg::opj_tp_index>(),
            ) as *mut openjpeg::opj_tp_index;
            if (*tile_index).tp_index.is_null() {
                (*tile_index).current_nb_tps = 0;
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to read SOT marker. Tile index allocation failed\n"
                        .as_ptr(),
                );
                return 0;
            }
        }

        if l_current_part >= (*tile_index).current_nb_tps {
            (*tile_index).current_nb_tps = l_current_part + 1;
            let new_tp_index = opj_malloc::opj_realloc(
                (*tile_index).tp_index as OpjStubField,
                (*tile_index).current_nb_tps as usize
                    * core::mem::size_of::<openjpeg::opj_tp_index>(),
            ) as *mut openjpeg::opj_tp_index;
            if new_tp_index.is_null() {
                opj_malloc::opj_free((*tile_index).tp_index as OpjStubField);
                (*tile_index).tp_index = core::ptr::null_mut();
                (*tile_index).current_nb_tps = 0;
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to read SOT marker. Tile index allocation failed\n"
                        .as_ptr(),
                );
                return 0;
            }
            (*tile_index).tp_index = new_tp_index;
        }
    }

    1
}

/// Original C function: `opj_j2k_write_plt_in_memory` (openjpeg/src/lib/openjp2/j2k.c:4751).
pub unsafe fn opj_j2k_write_plt_in_memory(
    p_j2k: *mut opj_j2k,
    marker_info: *mut tcd::opj_tcd_marker_info,
    mut p_data: *mut u8,
    p_data_written: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_j2k;
    let mut zplt: u8 = 0;
    let p_data_start = p_data;
    let mut p_data_lplt = p_data.add(2);

    cio::opj_write_bytes_be(p_data, J2K_MS_PLT, 2);
    p_data = p_data.add(2);
    p_data = p_data.add(2);

    cio::opj_write_bytes_be(p_data, zplt as u32, 1);
    p_data = p_data.add(1);

    let mut lplt: u16 = 3;
    for i in 0..(*marker_info).packet_count {
        let mut var_bytes = [0u8; 5];
        let mut var_bytes_size: u8 = 0;
        let mut packet_size = *(*marker_info).p_packet_size.add(i as usize);

        var_bytes[var_bytes_size as usize] = (packet_size & 0x7f) as u8;
        var_bytes_size = var_bytes_size.wrapping_add(1);
        packet_size >>= 7;
        while packet_size > 0 {
            var_bytes[var_bytes_size as usize] = ((packet_size & 0x7f) | 0x80) as u8;
            var_bytes_size = var_bytes_size.wrapping_add(1);
            packet_size >>= 7;
        }

        if (lplt as u32).wrapping_add(var_bytes_size as u32) > 65535 {
            if zplt == 255 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"More than 255 PLT markers would be needed for current tile-part !\n".as_ptr(),
                );
                return 0;
            }

            cio::opj_write_bytes_be(p_data_lplt, lplt as u32, 2);
            cio::opj_write_bytes_be(p_data, J2K_MS_PLT, 2);
            p_data = p_data.add(2);

            p_data_lplt = p_data;
            p_data = p_data.add(2);

            zplt = zplt.wrapping_add(1);
            cio::opj_write_bytes_be(p_data, zplt as u32, 1);
            p_data = p_data.add(1);

            lplt = 3;
        }

        lplt = (lplt as u32).wrapping_add(var_bytes_size as u32) as u16;
        while var_bytes_size > 0 {
            var_bytes_size = var_bytes_size.wrapping_sub(1);
            cio::opj_write_bytes_be(p_data, var_bytes[var_bytes_size as usize] as u32, 1);
            p_data = p_data.add(1);
        }
    }

    *p_data_written = p_data.offset_from(p_data_start) as u32;
    cio::opj_write_bytes_be(p_data_lplt, lplt as u32, 2);
    1
}

/// Original C function: `opj_j2k_write_sod` (openjpeg/src/lib/openjp2/j2k.c:4835).
pub unsafe fn opj_j2k_write_sod(
    p_j2k: OpjStubField,
    p_tile_coder: OpjStubField,
    p_data: *mut u8,
    p_data_written: *mut u32,
    total_data_size: u32,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_tile_coder = p_tile_coder as *mut tcd::opj_tcd;
    let p_stream = p_stream as *const cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let _ = p_stream;
    let l_cstr_info: *mut openjpeg::opj_codestream_info = core::ptr::null_mut();
    let mut marker_info: *mut tcd::opj_tcd_marker_info = core::ptr::null_mut();

    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());
    debug_assert!(!p_stream.is_null());

    if total_data_size < 4 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough bytes in output buffer to write SOD marker\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_write_bytes_be(p_data, J2K_MS_SOD, 2);

    let mut l_remaining_data = total_data_size - 4;

    (*p_tile_coder).tp_num = (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_current_poc_tile_part_number;
    (*p_tile_coder).cur_tp_num = (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_current_tile_part_number;

    if (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_current_tile_part_number
        == 0
    {
        (*(*(*p_tile_coder).tcd_image).tiles).packno = 0;
    }

    *p_data_written = 0;

    if (*p_j2k).m_specific_param.m_encoder.m_plt != 0 {
        marker_info = tcd::opj_tcd_marker_info_create((*p_j2k).m_specific_param.m_encoder.m_plt)
            as *mut tcd::opj_tcd_marker_info;
        if marker_info.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Cannot encode tile: opj_tcd_marker_info_create() failed\n".as_ptr(),
            );
            return 0;
        }
    }

    if l_remaining_data < (*p_j2k).m_specific_param.m_encoder.m_reserved_bytes_for_plt {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough bytes in output buffer to write SOD marker\n".as_ptr(),
        );
        tcd::opj_tcd_marker_info_destroy(marker_info as OpjStubField);
        return 0;
    }
    l_remaining_data =
        l_remaining_data.wrapping_sub((*p_j2k).m_specific_param.m_encoder.m_reserved_bytes_for_plt);

    if tcd::opj_tcd_encode_tile(
        p_tile_coder as OpjStubField,
        (*p_j2k).m_current_tile_number,
        p_data.add(2),
        p_data_written,
        l_remaining_data,
        l_cstr_info as OpjStubField,
        marker_info as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Cannot encode tile\n".as_ptr(),
        );
        tcd::opj_tcd_marker_info_destroy(marker_info as OpjStubField);
        return 0;
    }

    *p_data_written = (*p_data_written).wrapping_add(2);

    if (*p_j2k).m_specific_param.m_encoder.m_plt != 0 {
        let mut l_data_written_plt = 0u32;
        let p_plt_buffer = opj_malloc::opj_malloc(
            (*p_j2k).m_specific_param.m_encoder.m_reserved_bytes_for_plt as usize,
        ) as *mut u8;
        if p_plt_buffer.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Cannot allocate memory\n".as_ptr(),
            );
            tcd::opj_tcd_marker_info_destroy(marker_info as OpjStubField);
            return 0;
        }
        if opj_j2k_write_plt_in_memory(
            p_j2k,
            marker_info,
            p_plt_buffer,
            &mut l_data_written_plt,
            p_manager,
        ) == 0
        {
            tcd::opj_tcd_marker_info_destroy(marker_info as OpjStubField);
            opj_malloc::opj_free(p_plt_buffer as OpjStubField);
            return 0;
        }

        debug_assert!(
            l_data_written_plt <= (*p_j2k).m_specific_param.m_encoder.m_reserved_bytes_for_plt
        );

        core::ptr::copy(
            p_data,
            p_data.add(l_data_written_plt as usize),
            *p_data_written as usize,
        );
        core::ptr::copy_nonoverlapping(p_plt_buffer, p_data, l_data_written_plt as usize);
        opj_malloc::opj_free(p_plt_buffer as OpjStubField);
        *p_data_written = (*p_data_written).wrapping_add(l_data_written_plt);
    }

    tcd::opj_tcd_marker_info_destroy(marker_info as OpjStubField);

    1
}

/// Original C function: `opj_j2k_read_sod` (openjpeg/src/lib/openjp2/j2k.c:4978).
pub unsafe fn opj_j2k_read_sod(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_sot_length_pb_detected = 0;

    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());
    debug_assert!(!p_stream.is_null());

    let l_tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);

    if (*p_j2k).m_specific_param.m_decoder.m_last_tile_part != 0 {
        (*p_j2k).m_specific_param.m_decoder.m_sot_length =
            (cio::opj_stream_get_number_byte_left(p_stream) - 2) as u32;
    } else if (*p_j2k).m_specific_param.m_decoder.m_sot_length >= 2 {
        (*p_j2k).m_specific_param.m_decoder.m_sot_length = (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_sot_length
            .wrapping_sub(2);
    }

    let l_current_data = &mut (*l_tcp).m_data as *mut *mut core::ffi::c_void as *mut *mut u8;
    let l_tile_len = &mut (*l_tcp).m_data_size as *mut u32;

    if (*p_j2k).m_specific_param.m_decoder.m_sot_length != 0 {
        if (*p_j2k).m_specific_param.m_decoder.m_sot_length as i64
            > cio::opj_stream_get_number_byte_left(p_stream)
        {
            if (*p_j2k).m_cp.strict != 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Tile part length size inconsistent with stream length\n".as_ptr(),
                );
                return 0;
            } else {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"Tile part length size inconsistent with stream length\n".as_ptr(),
                );
            }
        }

        if (*p_j2k).m_specific_param.m_decoder.m_sot_length
            > u32::MAX.wrapping_sub(OPJ_COMMON_CBLK_DATA_EXTRA)
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"m_sot_length > UINT_MAX - OPJ_COMMON_CBLK_DATA_EXTRA".as_ptr(),
            );
            return 0;
        }

        if (*l_current_data).is_null() {
            *l_current_data = opj_malloc::opj_malloc(
                (*p_j2k)
                    .m_specific_param
                    .m_decoder
                    .m_sot_length
                    .wrapping_add(OPJ_COMMON_CBLK_DATA_EXTRA) as usize,
            ) as *mut u8;
        } else {
            if *l_tile_len
                > u32::MAX
                    .wrapping_sub(OPJ_COMMON_CBLK_DATA_EXTRA)
                    .wrapping_sub((*p_j2k).m_specific_param.m_decoder.m_sot_length)
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"*l_tile_len > UINT_MAX - OPJ_COMMON_CBLK_DATA_EXTRA - m_sot_length".as_ptr(),
                );
                return 0;
            }

            let l_new_current_data = opj_malloc::opj_realloc(
                *l_current_data as OpjStubField,
                (*l_tile_len)
                    .wrapping_add((*p_j2k).m_specific_param.m_decoder.m_sot_length)
                    .wrapping_add(OPJ_COMMON_CBLK_DATA_EXTRA) as usize,
            ) as *mut u8;
            if l_new_current_data.is_null() {
                opj_malloc::opj_free(*l_current_data as OpjStubField);
            }
            *l_current_data = l_new_current_data;
        }

        if (*l_current_data).is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to decode tile\n".as_ptr(),
            );
            return 0;
        }
    } else {
        l_sot_length_pb_detected = 1;
    }

    let l_cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;
    let l_current_pos = cio::opj_stream_tell(p_stream) - 2;
    let l_tile_index = (*l_cstr_index)
        .tile_index
        .add((*p_j2k).m_current_tile_number as usize);
    let l_current_tile_part = (*l_tile_index).current_tpsno;
    if !(*l_tile_index).tp_index.is_null() && l_current_tile_part < (*l_tile_index).nb_tps {
        let l_tp_index = (*l_tile_index).tp_index.add(l_current_tile_part as usize);
        (*l_tp_index).end_header = l_current_pos;
        (*l_tp_index).end_pos =
            l_current_pos + (*p_j2k).m_specific_param.m_decoder.m_sot_length as i64 + 2;
    }

    if opj_j2k_add_tlmarker(
        (*p_j2k).m_current_tile_number,
        l_cstr_index,
        J2K_MS_SOD,
        l_current_pos,
        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_sot_length
            .wrapping_add(2),
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to add tl marker\n".as_ptr(),
        );
        return 0;
    }

    let l_current_read_size = if l_sot_length_pb_detected == 0 {
        cio::opj_stream_read_data(
            p_stream,
            (*l_current_data).add(*l_tile_len as usize),
            (*p_j2k).m_specific_param.m_decoder.m_sot_length as usize,
            p_manager,
        )
    } else {
        0
    };

    if l_current_read_size != (*p_j2k).m_specific_param.m_decoder.m_sot_length as usize {
        if l_current_read_size == usize::MAX {
            event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
            return 0;
        }
        (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
    }

    *l_tile_len = (*l_tile_len).wrapping_add(l_current_read_size as u32);
    1
}

/// Original C function: `opj_j2k_write_rgn` (openjpeg/src/lib/openjp2/j2k.c:5133).
pub unsafe fn opj_j2k_write_rgn(
    p_j2k: *mut opj_j2k,
    p_tile_no: u32,
    p_comp_no: u32,
    nb_comps: u32,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    let l_tcp = ((*l_cp).tcps as *mut opj_tcp).add(p_tile_no as usize);
    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(p_comp_no as usize);
    let l_comp_room = if nb_comps <= 256 { 1 } else { 2 };
    let l_rgn_size = 6u32.wrapping_add(l_comp_room);

    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;

    cio::opj_write_bytes_be(l_current_data, J2K_MS_RGN, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_rgn_size.wrapping_sub(2), 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, p_comp_no, l_comp_room);
    l_current_data = l_current_data.add(l_comp_room as usize);
    cio::opj_write_bytes_be(l_current_data, 0, 1);
    l_current_data = l_current_data.add(1);
    cio::opj_write_bytes_be(l_current_data, (*l_tccp).roishift as u32, 1);

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_rgn_size as usize,
        p_manager,
    ) != l_rgn_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_eoc` (openjpeg/src/lib/openjp2/j2k.c:5196).
pub unsafe fn opj_j2k_write_eoc(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    cio::opj_write_bytes_be(
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8,
        J2K_MS_EOC,
        2,
    );

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        2,
        p_manager,
    ) != 2
    {
        return 0;
    }

    if cio::opj_stream_flush(p_stream, p_manager) == 0 {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_rgn` (openjpeg/src/lib/openjp2/j2k.c:5237).
pub unsafe fn opj_j2k_read_rgn(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_nb_comp = (*l_image).numcomps;
    let l_comp_room = if l_nb_comp <= 256 { 1 } else { 2 };

    if p_header_size != 2u32.wrapping_add(l_comp_room) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading RGN marker\n".as_ptr(),
        );
        return 0;
    }

    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        ((*l_cp).tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };

    let mut l_comp_no = 0u32;
    let mut l_roi_sty = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_comp_no, l_comp_room);
    p_header_data = p_header_data.add(l_comp_room as usize);
    cio::opj_read_bytes_be(p_header_data, &mut l_roi_sty, 1);
    p_header_data = p_header_data.add(1);

    if l_comp_no >= l_nb_comp {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"bad component number in RGN\n".as_ptr(),
        );
        return 0;
    }

    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(l_comp_no as usize);
    let mut l_roishift = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_roishift, 1);
    (*l_tccp).roishift = l_roishift as i32;

    1
}

/// Original C function: `opj_j2k_get_tp_stride` (openjpeg/src/lib/openjp2/j2k.c:5311).
pub unsafe fn opj_j2k_get_tp_stride(p_tcp: *mut opj_tcp) -> f32 {
    ((*p_tcp).m_nb_tile_parts.wrapping_sub(1) * 14) as f32
}

/// Original C function: `opj_j2k_get_default_stride` (openjpeg/src/lib/openjp2/j2k.c:5316).
pub unsafe fn opj_j2k_get_default_stride(p_tcp: *mut opj_tcp) -> f32 {
    let _ = p_tcp;
    0.0
}

/// Original C function: `opj_j2k_update_rates` (openjpeg/src/lib/openjp2/j2k.c:5322).
pub unsafe fn opj_j2k_update_rates(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());
    debug_assert!(!p_stream.is_null());

    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let mut l_tcp = (*l_cp).tcps as *mut opj_tcp;
    let l_first_comp = (*l_image).comps as *mut openjpeg::opj_image_comp;

    let l_bits_empty = 8u32
        .wrapping_mul((*l_first_comp).dx)
        .wrapping_mul((*l_first_comp).dy);
    let l_size_pixel = (*l_image).numcomps.wrapping_mul((*l_first_comp).prec);
    let l_sot_remove =
        cio::opj_stream_tell(p_stream) as f32 / ((*l_cp).th.wrapping_mul((*l_cp).tw)) as f32;

    let l_tp_stride_func: unsafe fn(*mut opj_tcp) -> f32 =
        if (*l_cp).m_specific_param.m_enc.m_tp_on != 0 {
            opj_j2k_get_tp_stride
        } else {
            opj_j2k_get_default_stride
        };

    let mut i = 0;
    while i < (*l_cp).th {
        let mut j = 0;
        while j < (*l_cp).tw {
            let l_offset = l_tp_stride_func(l_tcp) / (*l_tcp).numlayers as f32;

            let l_x0 = opj_intmath::opj_int_max(
                (*l_cp).tx0.wrapping_add(j.wrapping_mul((*l_cp).tdx)) as i32,
                (*l_image).x0 as i32,
            );
            let l_y0 = opj_intmath::opj_int_max(
                (*l_cp).ty0.wrapping_add(i.wrapping_mul((*l_cp).tdy)) as i32,
                (*l_image).y0 as i32,
            );
            let l_x1 = opj_intmath::opj_int_min(
                (*l_cp)
                    .tx0
                    .wrapping_add(j.wrapping_add(1).wrapping_mul((*l_cp).tdx))
                    as i32,
                (*l_image).x1 as i32,
            );
            let l_y1 = opj_intmath::opj_int_min(
                (*l_cp)
                    .ty0
                    .wrapping_add(i.wrapping_add(1).wrapping_mul((*l_cp).tdy))
                    as i32,
                (*l_image).y1 as i32,
            );

            let mut k = 0;
            while k < (*l_tcp).numlayers {
                let l_rate = &mut (*l_tcp).rates[k as usize] as *mut f32;
                if *l_rate > 0.0 {
                    *l_rate = ((l_size_pixel as f64
                        * (l_x1 - l_x0) as u32 as f64
                        * (l_y1 - l_y0) as u32 as f64)
                        / (*l_rate as f64 * l_bits_empty as f64))
                        as f32
                        - l_offset;
                }
                k += 1;
            }

            l_tcp = l_tcp.add(1);
            j += 1;
        }
        i += 1;
    }

    l_tcp = (*l_cp).tcps as *mut opj_tcp;
    i = 0;
    while i < (*l_cp).th {
        let mut j = 0;
        while j < (*l_cp).tw {
            let mut k = 0;
            if (*l_tcp).rates[0] > 0.0 {
                (*l_tcp).rates[0] -= l_sot_remove;
                if (*l_tcp).rates[0] < 30.0 {
                    (*l_tcp).rates[0] = 30.0;
                }
            }

            let l_last_res = (*l_tcp).numlayers - 1;
            k += 1;
            while k < l_last_res {
                if (*l_tcp).rates[k as usize] > 0.0 {
                    (*l_tcp).rates[k as usize] -= l_sot_remove;
                    if (*l_tcp).rates[k as usize] < (*l_tcp).rates[(k - 1) as usize] + 10.0 {
                        (*l_tcp).rates[k as usize] = (*l_tcp).rates[(k - 1) as usize] + 20.0;
                    }
                }
                k += 1;
            }

            if (*l_tcp).rates[k as usize] > 0.0 {
                (*l_tcp).rates[k as usize] -= l_sot_remove + 2.0;
                if (*l_tcp).rates[k as usize] < (*l_tcp).rates[(k - 1) as usize] + 10.0 {
                    (*l_tcp).rates[k as usize] = (*l_tcp).rates[(k - 1) as usize] + 20.0;
                }
            }

            l_tcp = l_tcp.add(1);
            j += 1;
        }
        i += 1;
    }

    let mut l_img_comp = (*l_image).comps as *mut openjpeg::opj_image_comp;
    let mut l_tile_size = 0u64;
    i = 0;
    while i < (*l_image).numcomps {
        l_tile_size = l_tile_size.wrapping_add(
            opj_intmath::opj_uint_ceildiv((*l_cp).tdx, (*l_img_comp).dx) as u64
                * opj_intmath::opj_uint_ceildiv((*l_cp).tdy, (*l_img_comp).dy) as u64
                * (*l_img_comp).prec as u64,
        );
        l_img_comp = l_img_comp.add(1);
        i += 1;
    }

    l_tile_size = (l_tile_size as f64 * 1.4 / 8.0) as u64;
    l_tile_size = l_tile_size.wrapping_add(500);
    l_tile_size = l_tile_size.wrapping_add(opj_j2k_get_specific_header_sizes(p_j2k) as u64);

    if l_tile_size > u32::MAX as u64 {
        l_tile_size = u32::MAX as u64;
    }

    (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_size = l_tile_size as u32;
    (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_data =
        opj_malloc::opj_malloc((*p_j2k).m_specific_param.m_encoder.m_encoded_tile_size as usize)
            as *mut core::ffi::c_void;
    if (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_encoded_tile_data
        .is_null()
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to allocate m_encoded_tile_data.\n".as_ptr(),
        );
        return 0;
    }

    if (*p_j2k).m_specific_param.m_encoder.m_tlm != 0 {
        (*p_j2k).m_specific_param.m_encoder.m_tlm_sot_offsets_buffer = opj_malloc::opj_malloc(
            6usize.wrapping_mul((*p_j2k).m_specific_param.m_encoder.m_total_tile_parts as usize),
        )
            as *mut core::ffi::c_void;
        if (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_buffer
            .is_null()
        {
            return 0;
        }

        (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_current =
            (*p_j2k).m_specific_param.m_encoder.m_tlm_sot_offsets_buffer;
    }

    1
}

/// Original C function: `opj_j2k_read_eoc` (openjpeg/src/lib/openjp2/j2k.c:5498).
pub unsafe fn opj_j2k_read_eoc(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_j2k;
    let _ = p_stream;
    let _ = p_manager;
    1
}

/// Original C function: `opj_j2k_get_end_header` (openjpeg/src/lib/openjp2/j2k.c:5549).
pub unsafe fn opj_j2k_get_end_header(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_manager;
    let l_cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;
    if !l_cstr_index.is_null() {
        (*l_cstr_index).main_head_end = cio::opj_stream_tell(p_stream);
    }
    1
}

/// Original C function: `opj_j2k_write_mct_data_group` (openjpeg/src/lib/openjp2/j2k.c:5565).
pub unsafe fn opj_j2k_write_mct_data_group(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    if opj_j2k_write_cbd(p_j2k, p_stream, p_manager) == 0 {
        return 0;
    }

    let l_tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    let mut l_mct_record = (*l_tcp).m_mct_records as *mut opj_mct_data;
    for _ in 0..(*l_tcp).m_nb_mct_records {
        if opj_j2k_write_mct_record(p_j2k, l_mct_record, p_stream, p_manager) == 0 {
            return 0;
        }
        l_mct_record = l_mct_record.add(1);
    }

    let mut l_mcc_record = (*l_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data;
    for _ in 0..(*l_tcp).m_nb_mcc_records {
        if opj_j2k_write_mcc_record(p_j2k, l_mcc_record, p_stream, p_manager) == 0 {
            return 0;
        }
        l_mcc_record = l_mcc_record.add(1);
    }

    if opj_j2k_write_mco(p_j2k, p_stream, p_manager) == 0 {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_all_coc` (openjpeg/src/lib/openjp2/j2k.c:5613).
pub unsafe fn opj_j2k_write_all_coc(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    for compno in 1..(*l_image).numcomps {
        if opj_j2k_compare_coc(p_j2k as OpjStubField, 0, compno) == 0
            && opj_j2k_write_coc(p_j2k as OpjStubField, compno, p_stream, p_manager) == 0
        {
            return 0;
        }
    }
    1
}

/// Original C function: `opj_j2k_write_all_qcc` (openjpeg/src/lib/openjp2/j2k.c:5637).
pub unsafe fn opj_j2k_write_all_qcc(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    for compno in 1..(*l_image).numcomps {
        if opj_j2k_compare_qcc(p_j2k as OpjStubField, 0, compno) == 0
            && opj_j2k_write_qcc(p_j2k as OpjStubField, compno, p_stream, p_manager) == 0
        {
            return 0;
        }
    }
    1
}

/// Original C function: `opj_j2k_write_regions` (openjpeg/src/lib/openjp2/j2k.c:5660).
pub unsafe fn opj_j2k_write_regions(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let mut l_tccp = (*((*p_j2k).m_cp.tcps as *mut opj_tcp)).tccps as *mut opj_tccp;
    for compno in 0..(*l_image).numcomps {
        if (*l_tccp).roishift != 0
            && opj_j2k_write_rgn(p_j2k, 0, compno, (*l_image).numcomps, p_stream, p_manager) == 0
        {
            return 0;
        }
        l_tccp = l_tccp.add(1);
    }
    1
}

/// Original C function: `opj_j2k_write_epc` (openjpeg/src/lib/openjp2/j2k.c:5689).
pub unsafe fn opj_j2k_write_epc(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_manager;
    let l_cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;
    if !l_cstr_index.is_null() {
        (*l_cstr_index).codestream_size = cio::opj_stream_tell(p_stream) as u64;
        (*l_cstr_index).codestream_size = (*l_cstr_index)
            .codestream_size
            .wrapping_sub((*l_cstr_index).main_head_start as u64);
    }
    1
}

/// Original C function: `opj_j2k_read_unk` (openjpeg/src/lib/openjp2/j2k.c:5729).
pub unsafe fn opj_j2k_read_unk(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    output_marker: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let mut l_unknown_marker = 0u32;
    let mut l_size_unk = 2u32;

    event::opj_event_msg(p_manager, event::EVT_WARNING, c"Unknown marker\n".as_ptr());

    let mut l_marker_handler: *const opj_dec_memory_marker_handler;
    loop {
        if cio::opj_stream_read_data(
            p_stream,
            (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
            2,
            p_manager,
        ) != 2
        {
            event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
            return 0;
        }

        cio::opj_read_bytes_be(
            (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
            &mut l_unknown_marker,
            2,
        );

        if l_unknown_marker >= 0xff00 {
            l_marker_handler = opj_j2k_get_marker_handler(l_unknown_marker);

            if ((*p_j2k).m_specific_param.m_decoder.m_state & (*l_marker_handler).states) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Marker is not compliant with its position\n".as_ptr(),
                );
                return 0;
            } else if (*l_marker_handler).id != J2K_MS_UNK {
                if (*l_marker_handler).id != J2K_MS_SOT {
                    let res = opj_j2k_add_mhmarker(
                        (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index,
                        J2K_MS_UNK,
                        (cio::opj_stream_tell(p_stream) as u32).wrapping_sub(l_size_unk) as i64,
                        l_size_unk,
                    );
                    if res == 0 {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"Not enough memory to add mh marker\n".as_ptr(),
                        );
                        return 0;
                    }
                }
                break;
            } else {
                l_size_unk = l_size_unk.wrapping_add(2);
            }
        }
    }

    *output_marker = (*l_marker_handler).id;
    1
}

/// Original C function: `opj_j2k_write_mct_record` (openjpeg/src/lib/openjp2/j2k.c:5792).
pub unsafe fn opj_j2k_write_mct_record(
    p_j2k: *mut opj_j2k,
    p_mct_record: *mut opj_mct_data,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_mct_size = 10u32.wrapping_add((*p_mct_record).m_data_size);

    if l_mct_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_mct_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write MCT marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_mct_size;
    }

    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;
    cio::opj_write_bytes_be(l_current_data, J2K_MS_MCT, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_mct_size.wrapping_sub(2), 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, 0, 2);
    l_current_data = l_current_data.add(2);

    let l_tmp = ((*p_mct_record).m_index & 0xff)
        | (((*p_mct_record).m_array_type as u32) << 8)
        | (((*p_mct_record).m_element_type as u32) << 10);
    cio::opj_write_bytes_be(l_current_data, l_tmp, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, 0, 2);
    l_current_data = l_current_data.add(2);

    core::ptr::copy_nonoverlapping(
        (*p_mct_record).m_data as *const u8,
        l_current_data,
        (*p_mct_record).m_data_size as usize,
    );

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_mct_size as usize,
        p_manager,
    ) != l_mct_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_mct` (openjpeg/src/lib/openjp2/j2k.c:5866).
pub unsafe fn opj_j2k_read_mct(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    mut p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };

    if p_header_size < 2 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading MCT marker\n".as_ptr(),
        );
        return 0;
    }

    let mut l_tmp = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 2);
    p_header_data = p_header_data.add(2);
    if l_tmp != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Cannot take in charge mct data within multiple MCT records\n".as_ptr(),
        );
        return 1;
    }

    if p_header_size <= 6 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading MCT marker\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 2);
    p_header_data = p_header_data.add(2);

    let l_indix = l_tmp & 0xff;
    let mut l_mct_data = (*l_tcp).m_mct_records as *mut opj_mct_data;
    let mut i = 0u32;
    while i < (*l_tcp).m_nb_mct_records {
        if (*l_mct_data).m_index == l_indix {
            break;
        }
        l_mct_data = l_mct_data.add(1);
        i = i.wrapping_add(1);
    }

    if i == (*l_tcp).m_nb_mct_records {
        if (*l_tcp).m_nb_mct_records == (*l_tcp).m_nb_max_mct_records {
            let old_mct_records = (*l_tcp).m_mct_records as *mut opj_mct_data;
            (*l_tcp).m_nb_max_mct_records = (*l_tcp).m_nb_max_mct_records.wrapping_add(10);
            let new_mct_records = opj_malloc::opj_realloc(
                (*l_tcp).m_mct_records as OpjStubField,
                ((*l_tcp).m_nb_max_mct_records as usize)
                    .wrapping_mul(core::mem::size_of::<opj_mct_data>()),
            ) as *mut opj_mct_data;
            if new_mct_records.is_null() {
                opj_malloc::opj_free((*l_tcp).m_mct_records as OpjStubField);
                (*l_tcp).m_mct_records = core::ptr::null_mut();
                (*l_tcp).m_nb_max_mct_records = 0;
                (*l_tcp).m_nb_mct_records = 0;
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to read MCT marker\n".as_ptr(),
                );
                return 0;
            }

            if new_mct_records != old_mct_records {
                let mut j = 0u32;
                let mut l_mcc_record =
                    (*l_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data;
                while j < (*l_tcp).m_nb_mcc_records {
                    if !(*l_mcc_record).m_decorrelation_array.is_null() {
                        let offset = ((*l_mcc_record).m_decorrelation_array as *mut opj_mct_data)
                            .offset_from(old_mct_records);
                        (*l_mcc_record).m_decorrelation_array =
                            new_mct_records.offset(offset) as *mut core::ffi::c_void;
                    }
                    if !(*l_mcc_record).m_offset_array.is_null() {
                        let offset = ((*l_mcc_record).m_offset_array as *mut opj_mct_data)
                            .offset_from(old_mct_records);
                        (*l_mcc_record).m_offset_array =
                            new_mct_records.offset(offset) as *mut core::ffi::c_void;
                    }
                    l_mcc_record = l_mcc_record.add(1);
                    j = j.wrapping_add(1);
                }
            }

            (*l_tcp).m_mct_records = new_mct_records as *mut core::ffi::c_void;
            l_mct_data = new_mct_records.add((*l_tcp).m_nb_mct_records as usize);
            core::ptr::write_bytes(
                l_mct_data,
                0,
                ((*l_tcp).m_nb_max_mct_records - (*l_tcp).m_nb_mct_records) as usize,
            );
        }

        l_mct_data =
            ((*l_tcp).m_mct_records as *mut opj_mct_data).add((*l_tcp).m_nb_mct_records as usize);
        (*l_tcp).m_nb_mct_records = (*l_tcp).m_nb_mct_records.wrapping_add(1);
    }

    if !(*l_mct_data).m_data.is_null() {
        opj_malloc::opj_free((*l_mct_data).m_data as OpjStubField);
        (*l_mct_data).m_data = core::ptr::null_mut();
        (*l_mct_data).m_data_size = 0;
    }

    (*l_mct_data).m_index = l_indix;
    (*l_mct_data).m_array_type = ((l_tmp >> 8) & 3) as OpjStubField;
    (*l_mct_data).m_element_type = ((l_tmp >> 10) & 3) as OpjStubField;

    cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 2);
    p_header_data = p_header_data.add(2);
    if l_tmp != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Cannot take in charge multiple MCT markers\n".as_ptr(),
        );
        return 1;
    }

    p_header_size = p_header_size.wrapping_sub(6);

    (*l_mct_data).m_data = opj_malloc::opj_malloc(p_header_size as usize) as *mut core::ffi::c_void;
    if (*l_mct_data).m_data.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading MCT marker\n".as_ptr(),
        );
        return 0;
    }
    core::ptr::copy_nonoverlapping(
        p_header_data,
        (*l_mct_data).m_data as *mut u8,
        p_header_size as usize,
    );

    (*l_mct_data).m_data_size = p_header_size;

    1
}

/// Original C function: `opj_j2k_write_mcc_record` (openjpeg/src/lib/openjp2/j2k.c:5999).
pub unsafe fn opj_j2k_write_mcc_record(
    p_j2k: *mut opj_j2k,
    p_mcc_record: *mut opj_simple_mcc_decorrelation_data,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let (l_nb_bytes_for_comp, l_mask) = if (*p_mcc_record).m_nb_comps > 255 {
        (2u32, 0x8000u32)
    } else {
        (1u32, 0u32)
    };

    let l_mcc_size = (*p_mcc_record)
        .m_nb_comps
        .wrapping_mul(2)
        .wrapping_mul(l_nb_bytes_for_comp)
        .wrapping_add(19);
    if l_mcc_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_mcc_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write MCC marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_mcc_size;
    }

    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;
    cio::opj_write_bytes_be(l_current_data, J2K_MS_MCC, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_mcc_size.wrapping_sub(2), 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, 0, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, (*p_mcc_record).m_index, 1);
    l_current_data = l_current_data.add(1);
    cio::opj_write_bytes_be(l_current_data, 0, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, 1, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, 0x1, 1);
    l_current_data = l_current_data.add(1);
    cio::opj_write_bytes_be(l_current_data, (*p_mcc_record).m_nb_comps | l_mask, 2);
    l_current_data = l_current_data.add(2);

    for i in 0..(*p_mcc_record).m_nb_comps {
        cio::opj_write_bytes_be(l_current_data, i, l_nb_bytes_for_comp);
        l_current_data = l_current_data.add(l_nb_bytes_for_comp as usize);
    }

    cio::opj_write_bytes_be(l_current_data, (*p_mcc_record).m_nb_comps | l_mask, 2);
    l_current_data = l_current_data.add(2);

    for i in 0..(*p_mcc_record).m_nb_comps {
        cio::opj_write_bytes_be(l_current_data, i, l_nb_bytes_for_comp);
        l_current_data = l_current_data.add(l_nb_bytes_for_comp as usize);
    }

    let mut l_tmcc = (((*p_mcc_record).m_is_irreversible == 0) as u32 & 1) << 16;
    if !(*p_mcc_record).m_decorrelation_array.is_null() {
        l_tmcc |= (*((*p_mcc_record).m_decorrelation_array as *mut opj_mct_data)).m_index;
    }
    if !(*p_mcc_record).m_offset_array.is_null() {
        l_tmcc |= (*((*p_mcc_record).m_offset_array as *mut opj_mct_data)).m_index << 8;
    }

    cio::opj_write_bytes_be(l_current_data, l_tmcc, 3);

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_mcc_size as usize,
        p_manager,
    ) != l_mcc_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_mcc` (openjpeg/src/lib/openjp2/j2k.c:6114).
pub unsafe fn opj_j2k_read_mcc(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    mut p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };

    if p_header_size < 2 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading MCC marker\n".as_ptr(),
        );
        return 0;
    }

    let mut l_tmp = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 2);
    p_header_data = p_header_data.add(2);
    if l_tmp != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Cannot take in charge multiple data spanning\n".as_ptr(),
        );
        return 1;
    }

    if p_header_size < 7 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading MCC marker\n".as_ptr(),
        );
        return 0;
    }

    let mut l_indix = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_indix, 1);
    p_header_data = p_header_data.add(1);

    let mut l_mcc_record = (*l_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data;
    let mut i = 0u32;
    while i < (*l_tcp).m_nb_mcc_records {
        if (*l_mcc_record).m_index == l_indix {
            break;
        }
        l_mcc_record = l_mcc_record.add(1);
        i = i.wrapping_add(1);
    }

    let mut l_new_mcc = 0;
    if i == (*l_tcp).m_nb_mcc_records {
        if (*l_tcp).m_nb_mcc_records == (*l_tcp).m_nb_max_mcc_records {
            (*l_tcp).m_nb_max_mcc_records = (*l_tcp).m_nb_max_mcc_records.wrapping_add(10);
            let new_mcc_records = opj_malloc::opj_realloc(
                (*l_tcp).m_mcc_records as OpjStubField,
                ((*l_tcp).m_nb_max_mcc_records as usize)
                    .wrapping_mul(core::mem::size_of::<opj_simple_mcc_decorrelation_data>()),
            ) as *mut opj_simple_mcc_decorrelation_data;
            if new_mcc_records.is_null() {
                opj_malloc::opj_free((*l_tcp).m_mcc_records as OpjStubField);
                (*l_tcp).m_mcc_records = core::ptr::null_mut();
                (*l_tcp).m_nb_max_mcc_records = 0;
                (*l_tcp).m_nb_mcc_records = 0;
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to read MCC marker\n".as_ptr(),
                );
                return 0;
            }
            (*l_tcp).m_mcc_records = new_mcc_records as *mut core::ffi::c_void;
            l_mcc_record = new_mcc_records.add((*l_tcp).m_nb_mcc_records as usize);
            core::ptr::write_bytes(
                l_mcc_record,
                0,
                ((*l_tcp).m_nb_max_mcc_records - (*l_tcp).m_nb_mcc_records) as usize,
            );
        }
        l_mcc_record = ((*l_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data)
            .add((*l_tcp).m_nb_mcc_records as usize);
        l_new_mcc = 1;
    }
    (*l_mcc_record).m_index = l_indix;

    cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 2);
    p_header_data = p_header_data.add(2);
    if l_tmp != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Cannot take in charge multiple data spanning\n".as_ptr(),
        );
        return 1;
    }

    let mut l_nb_collections = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_nb_collections, 2);
    p_header_data = p_header_data.add(2);

    if l_nb_collections > 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Cannot take in charge multiple collections\n".as_ptr(),
        );
        return 1;
    }

    p_header_size = p_header_size.wrapping_sub(7);

    i = 0;
    while i < l_nb_collections {
        if p_header_size < 3 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error reading MCC marker\n".as_ptr(),
            );
            return 0;
        }

        cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 1);
        p_header_data = p_header_data.add(1);

        if l_tmp != 1 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"Cannot take in charge collections other than array decorrelation\n".as_ptr(),
            );
            return 1;
        }

        let mut l_nb_comps = 0u32;
        cio::opj_read_bytes_be(p_header_data, &mut l_nb_comps, 2);
        p_header_data = p_header_data.add(2);
        p_header_size = p_header_size.wrapping_sub(3);

        let mut l_nb_bytes_by_comp = 1u32.wrapping_add(l_nb_comps >> 15);
        (*l_mcc_record).m_nb_comps = l_nb_comps & 0x7fff;

        if p_header_size
            < l_nb_bytes_by_comp
                .wrapping_mul((*l_mcc_record).m_nb_comps)
                .wrapping_add(2)
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error reading MCC marker\n".as_ptr(),
            );
            return 0;
        }

        p_header_size = p_header_size.wrapping_sub(
            l_nb_bytes_by_comp
                .wrapping_mul((*l_mcc_record).m_nb_comps)
                .wrapping_add(2),
        );

        let mut j = 0u32;
        while j < (*l_mcc_record).m_nb_comps {
            cio::opj_read_bytes_be(p_header_data, &mut l_tmp, l_nb_bytes_by_comp);
            p_header_data = p_header_data.add(l_nb_bytes_by_comp as usize);
            if l_tmp != j {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"Cannot take in charge collections with indix shuffle\n".as_ptr(),
                );
                return 1;
            }
            j = j.wrapping_add(1);
        }

        cio::opj_read_bytes_be(p_header_data, &mut l_nb_comps, 2);
        p_header_data = p_header_data.add(2);

        l_nb_bytes_by_comp = 1u32.wrapping_add(l_nb_comps >> 15);
        l_nb_comps &= 0x7fff;

        if l_nb_comps != (*l_mcc_record).m_nb_comps {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"Cannot take in charge collections without same number of indixes\n".as_ptr(),
            );
            return 1;
        }

        if p_header_size
            < l_nb_bytes_by_comp
                .wrapping_mul((*l_mcc_record).m_nb_comps)
                .wrapping_add(3)
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error reading MCC marker\n".as_ptr(),
            );
            return 0;
        }

        p_header_size = p_header_size.wrapping_sub(
            l_nb_bytes_by_comp
                .wrapping_mul((*l_mcc_record).m_nb_comps)
                .wrapping_add(3),
        );

        j = 0;
        while j < (*l_mcc_record).m_nb_comps {
            cio::opj_read_bytes_be(p_header_data, &mut l_tmp, l_nb_bytes_by_comp);
            p_header_data = p_header_data.add(l_nb_bytes_by_comp as usize);
            if l_tmp != j {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"Cannot take in charge collections with indix shuffle\n".as_ptr(),
                );
                return 1;
            }
            j = j.wrapping_add(1);
        }

        cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 3);
        p_header_data = p_header_data.add(3);

        (*l_mcc_record).m_is_irreversible = (((l_tmp >> 16) & 1) == 0) as OpjStubField;
        (*l_mcc_record).m_decorrelation_array = core::ptr::null_mut();
        (*l_mcc_record).m_offset_array = core::ptr::null_mut();

        l_indix = l_tmp & 0xff;
        if l_indix != 0 {
            let mut l_mct_data = (*l_tcp).m_mct_records as *mut opj_mct_data;
            j = 0;
            while j < (*l_tcp).m_nb_mct_records {
                if (*l_mct_data).m_index == l_indix {
                    (*l_mcc_record).m_decorrelation_array = l_mct_data as *mut core::ffi::c_void;
                    break;
                }
                l_mct_data = l_mct_data.add(1);
                j = j.wrapping_add(1);
            }

            if (*l_mcc_record).m_decorrelation_array.is_null() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Error reading MCC marker\n".as_ptr(),
                );
                return 0;
            }
        }

        l_indix = (l_tmp >> 8) & 0xff;
        if l_indix != 0 {
            let mut l_mct_data = (*l_tcp).m_mct_records as *mut opj_mct_data;
            j = 0;
            while j < (*l_tcp).m_nb_mct_records {
                if (*l_mct_data).m_index == l_indix {
                    (*l_mcc_record).m_offset_array = l_mct_data as *mut core::ffi::c_void;
                    break;
                }
                l_mct_data = l_mct_data.add(1);
                j = j.wrapping_add(1);
            }

            if (*l_mcc_record).m_offset_array.is_null() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Error reading MCC marker\n".as_ptr(),
                );
                return 0;
            }
        }

        i = i.wrapping_add(1);
    }

    if p_header_size != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading MCC marker\n".as_ptr(),
        );
        return 0;
    }

    if l_new_mcc != 0 {
        (*l_tcp).m_nb_mcc_records = (*l_tcp).m_nb_mcc_records.wrapping_add(1);
    }

    1
}

/// Original C function: `opj_j2k_write_mco` (openjpeg/src/lib/openjp2/j2k.c:6347).
pub unsafe fn opj_j2k_write_mco(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    let l_mco_size = 5u32.wrapping_add((*l_tcp).m_nb_mcc_records);

    if l_mco_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_mco_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write MCO marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_mco_size;
    }

    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;
    cio::opj_write_bytes_be(l_current_data, J2K_MS_MCO, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_mco_size.wrapping_sub(2), 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, (*l_tcp).m_nb_mcc_records, 1);
    l_current_data = l_current_data.add(1);

    let mut l_mcc_record = (*l_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data;
    for _ in 0..(*l_tcp).m_nb_mcc_records {
        cio::opj_write_bytes_be(l_current_data, (*l_mcc_record).m_index, 1);
        l_current_data = l_current_data.add(1);
        l_mcc_record = l_mcc_record.add(1);
    }

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_mco_size as usize,
        p_manager,
    ) != l_mco_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_mco` (openjpeg/src/lib/openjp2/j2k.c:6418).
pub unsafe fn opj_j2k_read_mco(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };

    if p_header_size < 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading MCO marker\n".as_ptr(),
        );
        return 0;
    }

    let mut l_nb_stages = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_nb_stages, 1);
    p_header_data = p_header_data.add(1);

    if l_nb_stages > 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Cannot take in charge multiple transformation stages.\n".as_ptr(),
        );
        return 1;
    }

    if p_header_size != l_nb_stages.wrapping_add(1) {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Error reading MCO marker\n".as_ptr(),
        );
        return 0;
    }

    let mut l_tccp = (*l_tcp).tccps as *mut opj_tccp;
    for _ in 0..(*l_image).numcomps {
        (*l_tccp).m_dc_level_shift = 0;
        l_tccp = l_tccp.add(1);
    }

    if !(*l_tcp).m_mct_decoding_matrix.is_null() {
        opj_malloc::opj_free((*l_tcp).m_mct_decoding_matrix as OpjStubField);
        (*l_tcp).m_mct_decoding_matrix = core::ptr::null_mut();
    }

    for _ in 0..l_nb_stages {
        let mut l_tmp = 0u32;
        cio::opj_read_bytes_be(p_header_data, &mut l_tmp, 1);
        p_header_data = p_header_data.add(1);

        if opj_j2k_add_mct(
            l_tcp,
            (*p_j2k).m_private_image as *mut openjpeg::opj_image,
            l_tmp,
        ) == 0
        {
            return 0;
        }
    }

    1
}

/// Original C function: `opj_j2k_add_mct` (openjpeg/src/lib/openjp2/j2k.c:6484).
pub unsafe fn opj_j2k_add_mct(
    p_tcp: *mut opj_tcp,
    p_image: *mut openjpeg::opj_image,
    p_index: u32,
) -> i32 {
    let mut i = 0u32;
    let l_mcc_record = (*p_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data;

    while i < (*p_tcp).m_nb_mcc_records {
        if (*l_mcc_record).m_index == p_index {
            break;
        }
        i = i.wrapping_add(1);
    }

    if i == (*p_tcp).m_nb_mcc_records {
        return 1;
    }

    if (*l_mcc_record).m_nb_comps != (*p_image).numcomps {
        return 1;
    }

    let l_deco_array = (*l_mcc_record).m_decorrelation_array as *mut opj_mct_data;
    if !l_deco_array.is_null() {
        let l_element_type = (*l_deco_array).m_element_type as usize;
        let l_element_size = match l_element_type {
            0 => 2u32,
            1 => 4u32,
            2 => 4u32,
            3 => 8u32,
            _ => return 0,
        };
        let l_data_size = l_element_size
            .wrapping_mul((*p_image).numcomps)
            .wrapping_mul((*p_image).numcomps);
        if (*l_deco_array).m_data_size != l_data_size {
            return 0;
        }

        let l_nb_elem = (*p_image).numcomps.wrapping_mul((*p_image).numcomps);
        let l_mct_size = l_nb_elem.wrapping_mul(core::mem::size_of::<f32>() as u32);
        (*p_tcp).m_mct_decoding_matrix =
            opj_malloc::opj_malloc(l_mct_size as usize) as *mut core::ffi::c_void;
        if (*p_tcp).m_mct_decoding_matrix.is_null() {
            return 0;
        }

        match l_element_type {
            0 => opj_j2k_read_int16_to_float(
                (*l_deco_array).m_data,
                (*p_tcp).m_mct_decoding_matrix,
                l_nb_elem,
            ),
            1 => opj_j2k_read_int32_to_float(
                (*l_deco_array).m_data,
                (*p_tcp).m_mct_decoding_matrix,
                l_nb_elem,
            ),
            2 => opj_j2k_read_float32_to_float(
                (*l_deco_array).m_data,
                (*p_tcp).m_mct_decoding_matrix,
                l_nb_elem,
            ),
            3 => opj_j2k_read_float64_to_float(
                (*l_deco_array).m_data,
                (*p_tcp).m_mct_decoding_matrix,
                l_nb_elem,
            ),
            _ => return 0,
        }
    }

    let l_offset_array = (*l_mcc_record).m_offset_array as *mut opj_mct_data;
    if !l_offset_array.is_null() {
        let l_element_type = (*l_offset_array).m_element_type as usize;
        let l_element_size = match l_element_type {
            0 => 2u32,
            1 => 4u32,
            2 => 4u32,
            3 => 8u32,
            _ => return 0,
        };
        let l_data_size = l_element_size.wrapping_mul((*p_image).numcomps);
        if (*l_offset_array).m_data_size != l_data_size {
            return 0;
        }

        let l_nb_elem = (*p_image).numcomps;
        let l_offset_size = l_nb_elem.wrapping_mul(core::mem::size_of::<u32>() as u32);
        let l_offset_data = opj_malloc::opj_malloc(l_offset_size as usize) as *mut u32;
        if l_offset_data.is_null() {
            return 0;
        }

        match l_element_type {
            0 => opj_j2k_read_int16_to_int32(
                (*l_offset_array).m_data,
                l_offset_data as *mut core::ffi::c_void,
                l_nb_elem,
            ),
            1 => opj_j2k_read_int32_to_int32(
                (*l_offset_array).m_data,
                l_offset_data as *mut core::ffi::c_void,
                l_nb_elem,
            ),
            2 => opj_j2k_read_float32_to_int32(
                (*l_offset_array).m_data,
                l_offset_data as *mut core::ffi::c_void,
                l_nb_elem,
            ),
            3 => opj_j2k_read_float64_to_int32(
                (*l_offset_array).m_data,
                l_offset_data as *mut core::ffi::c_void,
                l_nb_elem,
            ),
            _ => {
                opj_malloc::opj_free(l_offset_data as OpjStubField);
                return 0;
            }
        }

        let mut l_tccp = (*p_tcp).tccps as *mut opj_tccp;
        let mut l_current_offset_data = l_offset_data;
        for _ in 0..(*p_image).numcomps {
            (*l_tccp).m_dc_level_shift = *l_current_offset_data as i32;
            l_current_offset_data = l_current_offset_data.add(1);
            l_tccp = l_tccp.add(1);
        }

        opj_malloc::opj_free(l_offset_data as OpjStubField);
    }

    1
}

/// Original C function: `opj_j2k_write_cbd` (openjpeg/src/lib/openjp2/j2k.c:6571).
pub unsafe fn opj_j2k_write_cbd(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_cbd_size = 6u32.wrapping_add((*l_image).numcomps);

    if l_cbd_size > (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size {
        let new_header_tile_data = opj_malloc::opj_realloc(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            l_cbd_size as usize,
        ) as *mut core::ffi::c_void;
        if new_header_tile_data.is_null() {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to write CBD marker\n".as_ptr(),
            );
            return 0;
        }
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = new_header_tile_data;
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = l_cbd_size;
    }

    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *mut u8;
    cio::opj_write_bytes_be(l_current_data, J2K_MS_CBD, 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, l_cbd_size.wrapping_sub(2), 2);
    l_current_data = l_current_data.add(2);
    cio::opj_write_bytes_be(l_current_data, (*l_image).numcomps, 2);
    l_current_data = l_current_data.add(2);

    let mut l_comp = (*l_image).comps as *mut openjpeg::opj_image_comp;
    for _ in 0..(*l_image).numcomps {
        cio::opj_write_bytes_be(
            l_current_data,
            ((*l_comp).sgnd << 7) | ((*l_comp).prec.wrapping_sub(1)),
            1,
        );
        l_current_data = l_current_data.add(1);
        l_comp = l_comp.add(1);
    }

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as *const u8,
        l_cbd_size as usize,
        p_manager,
    ) != l_cbd_size as usize
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_cbd` (openjpeg/src/lib/openjp2/j2k.c:6640).
pub unsafe fn opj_j2k_read_cbd(
    p_j2k: *mut opj_j2k,
    mut p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_num_comp = (*l_image).numcomps;

    if p_header_size != l_num_comp.wrapping_add(2) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Crror reading CBD marker\n".as_ptr(),
        );
        return 0;
    }

    let mut l_nb_comp = 0u32;
    cio::opj_read_bytes_be(p_header_data, &mut l_nb_comp, 2);
    p_header_data = p_header_data.add(2);

    if l_nb_comp != l_num_comp {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Crror reading CBD marker\n".as_ptr(),
        );
        return 0;
    }

    let mut l_comp = (*l_image).comps as *mut openjpeg::opj_image_comp;
    for i in 0..l_num_comp {
        let mut l_comp_def = 0u32;
        cio::opj_read_bytes_be(p_header_data, &mut l_comp_def, 1);
        p_header_data = p_header_data.add(1);

        (*l_comp).sgnd = (l_comp_def >> 7) & 1;
        (*l_comp).prec = (l_comp_def & 0x7f).wrapping_add(1);

        if (*l_comp).prec > 31 {
            let _ = i;
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid values for component precision in CBD marker\n".as_ptr(),
            );
            return 0;
        }
        l_comp = l_comp.add(1);
    }

    1
}

/// Original C function: `opj_j2k_read_cap` (openjpeg/src/lib/openjp2/j2k.c:6701).
pub unsafe fn opj_j2k_read_cap(
    p_j2k: *mut opj_j2k,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_header_data.is_null());
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_j2k;
    let _ = p_header_data;
    let _ = p_header_size;
    let _ = p_manager;
    1
}

/// Original C function: `opj_j2k_read_cpf` (openjpeg/src/lib/openjp2/j2k.c:6727).
pub unsafe fn opj_j2k_read_cpf(
    p_j2k: *mut opj_j2k,
    p_header_data: *mut u8,
    p_header_size: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_header_data.is_null());
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_j2k;
    let _ = p_header_data;
    let _ = p_header_size;
    let _ = p_manager;
    1
}

/// Original C function: `opj_j2k_setup_decoder` (openjpeg/src/lib/openjp2/j2k.c:6750).
pub unsafe fn opj_j2k_setup_decoder(j2k: *mut opj_j2k, parameters: *mut openjpeg::opj_dparameters) {
    if !j2k.is_null() && !parameters.is_null() {
        (*j2k).m_cp.m_specific_param.m_dec.m_layer = (*parameters).cp_layer;
        (*j2k).m_cp.m_specific_param.m_dec.m_reduce = (*parameters).cp_reduce;
        (*j2k).dump_state = (*parameters).flags & 0x0002;
    }
}

/// Original C function: `opj_j2k_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/j2k.c:6765).
pub unsafe fn opj_j2k_decoder_set_strict_mode(j2k: *mut opj_j2k, strict: i32) {
    if !j2k.is_null() {
        (*j2k).m_cp.strict = strict;
        if strict != 0 {
            (*j2k)
                .m_specific_param
                .m_decoder
                .m_nb_tile_parts_correction_checked = 1;
        }
    }
}

/// Original C function: `opj_j2k_set_threads` (openjpeg/src/lib/openjp2/j2k.c:6775).
pub unsafe fn opj_j2k_set_threads(j2k: *mut opj_j2k, num_threads: u32) -> i32 {
    if !j2k.is_null() && (*j2k).m_tcd.is_null() {
        thread::opj_thread_pool_destroy((*j2k).m_tp as OpjStubField);
        (*j2k).m_tp = core::ptr::null_mut();
        if num_threads <= i32::MAX as u32 {
            (*j2k).m_tp =
                thread::opj_thread_pool_create(num_threads as i32) as *mut core::ffi::c_void;
        }
        if (*j2k).m_tp.is_null() {
            (*j2k).m_tp = thread::opj_thread_pool_create(0) as *mut core::ffi::c_void;
            return 0;
        }
        return 1;
    }
    0
}

/// Original C function: `opj_j2k_get_default_thread_count` (openjpeg/src/lib/openjp2/j2k.c:6794).
pub unsafe fn opj_j2k_get_default_thread_count() -> i32 {
    let Ok(num_threads_str) = std::env::var("OPJ_NUM_THREADS") else {
        return 0;
    };
    let mut num_cpus = std::thread::available_parallelism()
        .map(|n| n.get() as i32)
        .unwrap_or(0);
    if num_threads_str == "ALL_CPUS" {
        return num_cpus;
    }
    if num_cpus == 0 {
        num_cpus = 32;
    }
    let mut num_threads = num_threads_str.parse::<i32>().unwrap_or(0);
    if num_threads < 0 {
        num_threads = 0;
    } else if num_threads > 2 * num_cpus {
        num_threads = 2 * num_cpus;
    }
    num_threads
}

/// Original C function: `opj_j2k_create_compress` (openjpeg/src/lib/openjp2/j2k.c:6823).
pub unsafe fn opj_j2k_create_compress() -> *mut opj_j2k {
    let l_j2k = opj_malloc::opj_calloc(1, core::mem::size_of::<opj_j2k>()) as *mut opj_j2k;
    if l_j2k.is_null() {
        return core::ptr::null_mut();
    }

    (*l_j2k).m_is_decoder = 0;
    (*l_j2k).m_cp.m_is_decoder = 0;

    (*l_j2k).m_specific_param.m_encoder.m_header_tile_data =
        opj_malloc::opj_malloc(OPJ_J2K_DEFAULT_HEADER_SIZE) as *mut core::ffi::c_void;
    if (*l_j2k)
        .m_specific_param
        .m_encoder
        .m_header_tile_data
        .is_null()
    {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    (*l_j2k).m_specific_param.m_encoder.m_header_tile_data_size =
        OPJ_J2K_DEFAULT_HEADER_SIZE as u32;

    (*l_j2k).m_validation_list =
        function_list::opj_procedure_list_create() as *mut core::ffi::c_void;
    if (*l_j2k).m_validation_list.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    (*l_j2k).m_procedure_list =
        function_list::opj_procedure_list_create() as *mut core::ffi::c_void;
    if (*l_j2k).m_procedure_list.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    (*l_j2k).m_tp = thread::opj_thread_pool_create(opj_j2k_get_default_thread_count())
        as *mut core::ffi::c_void;
    if (*l_j2k).m_tp.is_null() {
        (*l_j2k).m_tp = thread::opj_thread_pool_create(0) as *mut core::ffi::c_void;
    }
    if (*l_j2k).m_tp.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    l_j2k
}

/// Original C function: `opj_j2k_initialise_4K_poc` (openjpeg/src/lib/openjp2/j2k.c:6870).
pub unsafe fn opj_j2k_initialise_4_k_poc(poc: *mut openjpeg::opj_poc, numres: i32) -> i32 {
    (*poc.add(0)).tile = 1;
    (*poc.add(0)).resno0 = 0;
    (*poc.add(0)).compno0 = 0;
    (*poc.add(0)).layno1 = 1;
    (*poc.add(0)).resno1 = (numres - 1) as u32;
    (*poc.add(0)).compno1 = 3;
    (*poc.add(0)).prg1 = 4;

    (*poc.add(1)).tile = 1;
    (*poc.add(1)).resno0 = (numres - 1) as u32;
    (*poc.add(1)).compno0 = 0;
    (*poc.add(1)).layno1 = 1;
    (*poc.add(1)).resno1 = numres as u32;
    (*poc.add(1)).compno1 = 3;
    (*poc.add(1)).prg1 = 4;

    2
}

/// Original C function: `opj_j2k_set_cinema_parameters` (openjpeg/src/lib/openjp2/j2k.c:6889).
pub unsafe fn opj_j2k_set_cinema_parameters(
    parameters: *mut openjpeg::opj_cparameters,
    image: *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
) {
    (*parameters).tile_size_on = 0;
    (*parameters).cp_tdx = 1;
    (*parameters).cp_tdy = 1;

    (*parameters).tp_flag = b'C' as i8;
    (*parameters).tp_on = 1;

    (*parameters).cp_tx0 = 0;
    (*parameters).cp_ty0 = 0;
    (*parameters).image_offset_x0 = 0;
    (*parameters).image_offset_y0 = 0;

    (*parameters).cblockw_init = 32;
    (*parameters).cblockh_init = 32;

    (*parameters).mode = 0;
    (*parameters).roi_compno = -1;
    (*parameters).subsampling_dx = 1;
    (*parameters).subsampling_dy = 1;
    (*parameters).irreversible = 1;

    if (*parameters).tcp_numlayers > 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"JPEG 2000 cinema profile requires one quality layer.\n".as_ptr(),
        );
        (*parameters).tcp_rates[0] =
            (*parameters).tcp_rates[((*parameters).tcp_numlayers - 1) as usize];
        (*parameters).tcp_numlayers = 1;
    }

    match (*parameters).rsiz {
        OPJ_PROFILE_CINEMA_2K => {
            if (*parameters).numresolution > 6 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"JPEG 2000 cinema 2K profile requires <= 5 decomposition levels.\n".as_ptr(),
                );
                (*parameters).numresolution = 6;
            }
        }
        OPJ_PROFILE_CINEMA_4K => {
            if (*parameters).numresolution < 2 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"JPEG 2000 cinema 4K profile requires at least one decomposition level.\n"
                        .as_ptr(),
                );
                (*parameters).numresolution = 1;
            } else if (*parameters).numresolution > 7 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"JPEG 2000 cinema 4K profile requires <= 6 decomposition levels.\n".as_ptr(),
                );
                (*parameters).numresolution = 7;
            }
        }
        _ => {}
    }

    (*parameters).csty |= J2K_CP_CSTY_PRT as i32;
    if (*parameters).numresolution == 1 {
        (*parameters).res_spec = 1;
        (*parameters).prcw_init[0] = 128;
        (*parameters).prch_init[0] = 128;
    } else {
        (*parameters).res_spec = (*parameters).numresolution - 1;
        let mut i = 0;
        while i < (*parameters).res_spec {
            (*parameters).prcw_init[i as usize] = 256;
            (*parameters).prch_init[i as usize] = 256;
            i += 1;
        }
    }

    (*parameters).prog_order = OPJ_CPRL as i32;

    if (*parameters).rsiz == OPJ_PROFILE_CINEMA_4K {
        (*parameters).numpocs =
            opj_j2k_initialise_4_k_poc((*parameters).poc.as_mut_ptr(), (*parameters).numresolution)
                as u32;
    } else {
        (*parameters).numpocs = 0;
    }

    (*parameters).cp_disto_alloc = 1;
    if (*parameters).max_cs_size <= 0 {
        (*parameters).max_cs_size = OPJ_CINEMA_24_CS;
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"JPEG 2000 cinema profile codestream size limit will be used.\n".as_ptr(),
        );
    } else if (*parameters).max_cs_size > OPJ_CINEMA_24_CS {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"JPEG 2000 cinema profile codestream size exceeds the limit.\n".as_ptr(),
        );
        (*parameters).max_cs_size = OPJ_CINEMA_24_CS;
    }

    if (*parameters).max_comp_size <= 0 {
        (*parameters).max_comp_size = OPJ_CINEMA_24_COMP;
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"JPEG 2000 cinema profile component size limit will be used.\n".as_ptr(),
        );
    } else if (*parameters).max_comp_size > OPJ_CINEMA_24_COMP {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"JPEG 2000 cinema profile component size exceeds the limit.\n".as_ptr(),
        );
        (*parameters).max_comp_size = OPJ_CINEMA_24_COMP;
    }

    let comps = (*image).comps as *mut openjpeg::opj_image_comp;
    (*parameters).tcp_rates[0] =
        ((*image).numcomps as f32 * (*comps).w as f32 * (*comps).h as f32 * (*comps).prec as f32)
            / (((*parameters).max_cs_size as u32).wrapping_mul(8) as f32
                * (*comps).dx as f32
                * (*comps).dy as f32);
}

/// Original C function: `opj_j2k_is_cinema_compliant` (openjpeg/src/lib/openjp2/j2k.c:7037).
pub unsafe fn opj_j2k_is_cinema_compliant(
    image: *mut openjpeg::opj_image,
    rsiz: u16,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    if (*image).numcomps != 3 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"JPEG 2000 cinema profile requires 3 components.\n".as_ptr(),
        );
        return 0;
    }

    let comps = (*image).comps as *mut openjpeg::opj_image_comp;
    let mut i = 0;
    while i < (*image).numcomps {
        let comp = comps.add(i as usize);
        if ((*comp).prec != 12) | ((*comp).sgnd != 0) {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"JPEG 2000 cinema profile requires 12-bit unsigned components.\n".as_ptr(),
            );
            return 0;
        }
        i += 1;
    }

    match rsiz {
        OPJ_PROFILE_CINEMA_2K => {
            if ((*comps).w > 2048) | ((*comps).h > 1080) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"JPEG 2000 cinema 2K profile requires width <= 2048 and height <= 1080.\n"
                        .as_ptr(),
                );
                return 0;
            }
        }
        OPJ_PROFILE_CINEMA_4K => {
            if ((*comps).w > 4096) | ((*comps).h > 2160) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"JPEG 2000 cinema 4K profile requires width <= 4096 and height <= 2160.\n"
                        .as_ptr(),
                );
                return 0;
            }
        }
        _ => {}
    }

    1
}

/// Original C function: `opj_j2k_get_imf_max_NL` (openjpeg/src/lib/openjp2/j2k.c:7100).
pub unsafe fn opj_j2k_get_imf_max_nl(
    parameters: *mut openjpeg::opj_cparameters,
    image: *mut openjpeg::opj_image,
) -> i32 {
    let rsiz = (*parameters).rsiz;
    let profile = rsiz & 0xff00;
    let xtsiz = if (*parameters).tile_size_on != 0 {
        (*parameters).cp_tdx as u32
    } else {
        (*image).x1
    };

    match profile {
        OPJ_PROFILE_IMF_2K => 5,
        OPJ_PROFILE_IMF_4K => 6,
        OPJ_PROFILE_IMF_8K => 7,
        OPJ_PROFILE_IMF_2K_R => {
            if xtsiz >= 2048 {
                5
            } else if xtsiz >= 1024 {
                4
            } else {
                -1
            }
        }
        OPJ_PROFILE_IMF_4K_R => {
            if xtsiz >= 4096 {
                6
            } else if xtsiz >= 2048 {
                5
            } else if xtsiz >= 1024 {
                4
            } else {
                -1
            }
        }
        OPJ_PROFILE_IMF_8K_R => {
            if xtsiz >= 8192 {
                7
            } else if xtsiz >= 4096 {
                6
            } else if xtsiz >= 2048 {
                5
            } else if xtsiz >= 1024 {
                4
            } else {
                -1
            }
        }
        _ => -1,
    }
}

/// Original C function: `opj_j2k_set_imf_parameters` (openjpeg/src/lib/openjp2/j2k.c:7151).
pub unsafe fn opj_j2k_set_imf_parameters(
    parameters: *mut openjpeg::opj_cparameters,
    image: *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
) {
    let rsiz = (*parameters).rsiz;
    let profile = rsiz & 0xff00;

    let _ = p_manager;

    if (*parameters).cblockw_init == OPJ_COMP_PARAM_DEFAULT_CBLOCKW
        && (*parameters).cblockh_init == OPJ_COMP_PARAM_DEFAULT_CBLOCKH
    {
        (*parameters).cblockw_init = 32;
        (*parameters).cblockh_init = 32;
    }

    (*parameters).tp_flag = b'C' as i8;
    (*parameters).tp_on = 1;

    if (*parameters).prog_order == OPJ_LRCP {
        (*parameters).prog_order = OPJ_CPRL as i32;
    }

    if profile == OPJ_PROFILE_IMF_2K
        || profile == OPJ_PROFILE_IMF_4K
        || profile == OPJ_PROFILE_IMF_8K
    {
        (*parameters).irreversible = 1;
    }

    if (*parameters).numresolution == OPJ_COMP_PARAM_DEFAULT_NUMRESOLUTION
        && (*image).x0 == 0
        && (*image).y0 == 0
    {
        let max_nl = opj_j2k_get_imf_max_nl(parameters, image);
        if max_nl >= 0 && (*parameters).numresolution > max_nl {
            (*parameters).numresolution = max_nl + 1;
        }

        if (*parameters).tile_size_on == 0 {
            while (*parameters).numresolution > 0 {
                if (*image).x1 < (1_u32 << ((*parameters).numresolution as u32 - 1)) {
                    (*parameters).numresolution -= 1;
                    continue;
                }
                if (*image).y1 < (1_u32 << ((*parameters).numresolution as u32 - 1)) {
                    (*parameters).numresolution -= 1;
                    continue;
                }
                break;
            }
        }
    }

    if (*parameters).csty == 0 {
        (*parameters).csty |= J2K_CP_CSTY_PRT as i32;
        if (*parameters).numresolution == 1 {
            (*parameters).res_spec = 1;
            (*parameters).prcw_init[0] = 128;
            (*parameters).prch_init[0] = 128;
        } else {
            let mut i = 0;
            (*parameters).res_spec = (*parameters).numresolution - 1;
            while i < (*parameters).res_spec {
                (*parameters).prcw_init[i as usize] = 256;
                (*parameters).prch_init[i as usize] = 256;
                i += 1;
            }
        }
    }
}

/// Original C function: `opj_j2k_is_imf_compliant` (openjpeg/src/lib/openjp2/j2k.c:7240).
pub unsafe fn opj_j2k_is_imf_compliant(
    parameters: *mut openjpeg::opj_cparameters,
    image: *mut openjpeg::opj_image,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let rsiz = (*parameters).rsiz;
    let profile = rsiz & 0xff00;
    let mainlevel = rsiz & 0x000f;
    let sublevel = (rsiz >> 4) & 0x000f;
    let nl = (*parameters).numresolution - 1;
    let xtsiz = if (*parameters).tile_size_on != 0 {
        (*parameters).cp_tdx as u32
    } else {
        (*image).x1
    };
    let mut ret = 1;

    if mainlevel > OPJ_IMF_MAINLEVEL_MAX {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profile requires mainlevel <= 11.\n".as_ptr(),
        );
        ret = 0;
    } else {
        debug_assert!(
            core::mem::size_of_val(&TAB_MAX_SUBLEVEL_FROM_MAINLEVEL)
                == (OPJ_IMF_MAINLEVEL_MAX as usize + 1) * core::mem::size_of::<u16>()
        );
        if sublevel > TAB_MAX_SUBLEVEL_FROM_MAINLEVEL[mainlevel as usize] {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF profile sublevel is not compliant with mainlevel.\n".as_ptr(),
            );
            ret = 0;
        }
    }

    if (*image).numcomps > 3 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profiles require at most 3 components.\n".as_ptr(),
        );
        ret = 0;
    }

    if (*image).x0 != 0 || (*image).y0 != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profiles require image origin to be at 0,0.\n".as_ptr(),
        );
        ret = 0;
    }

    if (*parameters).cp_tx0 != 0 || (*parameters).cp_ty0 != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profiles require tile origin to be at 0,0.\n".as_ptr(),
        );
        ret = 0;
    }

    if (*parameters).tile_size_on != 0 {
        if profile == OPJ_PROFILE_IMF_2K
            || profile == OPJ_PROFILE_IMF_4K
            || profile == OPJ_PROFILE_IMF_8K
        {
            if ((*parameters).cp_tdx as u32) < (*image).x1
                || ((*parameters).cp_tdy as u32) < (*image).y1
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 2K/4K/8K single tile profiles require tile size >= image size.\n"
                        .as_ptr(),
                );
                ret = 0;
            }
        } else if ((*parameters).cp_tdx as u32 >= (*image).x1
            && (*parameters).cp_tdy as u32 >= (*image).y1)
            || ((*parameters).cp_tdx == 1024 && (*parameters).cp_tdy == 1024)
            || ((*parameters).cp_tdx == 2048
                && (*parameters).cp_tdy == 2048
                && (profile == OPJ_PROFILE_IMF_4K_R || profile == OPJ_PROFILE_IMF_8K_R))
            || ((*parameters).cp_tdx == 4096
                && (*parameters).cp_tdy == 4096
                && profile == OPJ_PROFILE_IMF_8K_R)
        {
        } else {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF reversible profile tile size is not conformant.\n".as_ptr(),
            );
            ret = 0;
        }
    }

    let comps = (*image).comps as *mut openjpeg::opj_image_comp;
    let mut i = 0;
    while i < (*image).numcomps {
        let comp = comps.add(i as usize);
        if !((*comp).prec >= 8 && (*comp).prec <= 16) || (*comp).sgnd != 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF profiles require 8-16 bit unsigned components.\n".as_ptr(),
            );
            ret = 0;
        }
        i += 1;
    }

    i = 0;
    while i < (*image).numcomps {
        let comp = comps.add(i as usize);
        if i == 0 && (*comp).dx != 1 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF profiles require XRSiz1 == 1.\n".as_ptr(),
            );
            ret = 0;
        }
        if i == 1 && (*comp).dx != 1 && (*comp).dx != 2 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF profiles require XRSiz2 == 1 or 2.\n".as_ptr(),
            );
            ret = 0;
        }
        if i > 1 && (*comp).dx != (*comps.add((i - 1) as usize)).dx {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF profiles require XRSiz values after component 2 to match XRSiz2.\n".as_ptr(),
            );
            ret = 0;
        }
        if (*comp).dy != 1 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF profiles require YRsiz == 1.\n".as_ptr(),
            );
            ret = 0;
        }
        i += 1;
    }

    match profile {
        OPJ_PROFILE_IMF_2K | OPJ_PROFILE_IMF_2K_R => {
            if (*comps).w > 2048 || (*comps).h > 1556 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 2K/2K_R profile requires width <= 2048 and height <= 1556.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        OPJ_PROFILE_IMF_4K | OPJ_PROFILE_IMF_4K_R => {
            if (*comps).w > 4096 || (*comps).h > 3112 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 4K/4K_R profile requires width <= 4096 and height <= 3112.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        OPJ_PROFILE_IMF_8K | OPJ_PROFILE_IMF_8K_R => {
            if (*comps).w > 8192 || (*comps).h > 6224 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 8K/8K_R profile requires width <= 8192 and height <= 6224.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        _ => {
            debug_assert!(false);
            return 0;
        }
    }

    if (*parameters).roi_compno != -1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profile forbids RGN / region of interest marker.\n".as_ptr(),
        );
        ret = 0;
    }

    if (*parameters).cblockw_init != 32 || (*parameters).cblockh_init != 32 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profile requires code block size 32x32.\n".as_ptr(),
        );
        ret = 0;
    }

    if (*parameters).prog_order != OPJ_CPRL as i32 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profile requires CPRL progression order.\n".as_ptr(),
        );
        ret = 0;
    }

    if (*parameters).numpocs != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profile forbids POC markers.\n".as_ptr(),
        );
        ret = 0;
    }

    if (*parameters).mode != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profile forbids mode switch in code block style.\n".as_ptr(),
        );
        ret = 0;
    }

    if profile == OPJ_PROFILE_IMF_2K
        || profile == OPJ_PROFILE_IMF_4K
        || profile == OPJ_PROFILE_IMF_8K
    {
        if (*parameters).irreversible != 1 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF 2K/4K/8K profiles require 9-7 irreversible transform.\n".as_ptr(),
            );
            ret = 0;
        }
    } else if (*parameters).irreversible != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF reversible profiles require 5-3 reversible transform.\n".as_ptr(),
        );
        ret = 0;
    }

    if (*parameters).tcp_numlayers != 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"IMF profiles require one quality layer.\n".as_ptr(),
        );
        ret = 0;
    }

    match profile {
        OPJ_PROFILE_IMF_2K => {
            if !(nl >= 1 && nl <= 5) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 2K profile requires 1 <= NL <= 5.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        OPJ_PROFILE_IMF_4K => {
            if !(nl >= 1 && nl <= 6) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 4K profile requires 1 <= NL <= 6.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        OPJ_PROFILE_IMF_8K => {
            if !(nl >= 1 && nl <= 7) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 8K profile requires 1 <= NL <= 7.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        OPJ_PROFILE_IMF_2K_R => {
            if xtsiz >= 2048 {
                if !(nl >= 1 && nl <= 5) {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_WARNING,
                        c"IMF 2K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.\n".as_ptr(),
                    );
                    ret = 0;
                }
            } else if xtsiz >= 1024 && !(nl >= 1 && nl <= 4) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 2K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        OPJ_PROFILE_IMF_4K_R => {
            if xtsiz >= 4096 {
                if !(nl >= 1 && nl <= 6) {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_WARNING,
                        c"IMF 4K_R profile requires 1 <= NL <= 6 for XTsiz >= 4096.\n".as_ptr(),
                    );
                    ret = 0;
                }
            } else if xtsiz >= 2048 {
                if !(nl >= 1 && nl <= 5) {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_WARNING,
                        c"IMF 4K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.\n".as_ptr(),
                    );
                    ret = 0;
                }
            } else if xtsiz >= 1024 && !(nl >= 1 && nl <= 4) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 4K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        OPJ_PROFILE_IMF_8K_R => {
            if xtsiz >= 8192 {
                if !(nl >= 1 && nl <= 7) {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_WARNING,
                        c"IMF 8K_R profile requires 1 <= NL <= 7 for XTsiz >= 8192.\n".as_ptr(),
                    );
                    ret = 0;
                }
            } else if xtsiz >= 4096 {
                if !(nl >= 1 && nl <= 6) {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_WARNING,
                        c"IMF 8K_R profile requires 1 <= NL <= 6 for XTsiz >= 4096.\n".as_ptr(),
                    );
                    ret = 0;
                }
            } else if xtsiz >= 2048 {
                if !(nl >= 1 && nl <= 5) {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_WARNING,
                        c"IMF 8K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.\n".as_ptr(),
                    );
                    ret = 0;
                }
            } else if xtsiz >= 1024 && !(nl >= 1 && nl <= 4) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF 8K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.\n".as_ptr(),
                );
                ret = 0;
            }
        }
        _ => {}
    }

    if (*parameters).numresolution == 1 {
        if (*parameters).res_spec != 1
            || (*parameters).prcw_init[0] != 128
            || (*parameters).prch_init[0] != 128
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"IMF profiles require PPx = PPy = 7 for NLLL band, else 8.\n".as_ptr(),
            );
            ret = 0;
        }
    } else {
        let mut prec_i = 0;
        while prec_i < (*parameters).res_spec {
            if (*parameters).prcw_init[prec_i as usize] != 256
                || (*parameters).prch_init[prec_i as usize] != 256
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"IMF profiles require PPx = PPy = 7 for NLLL band, else 8.\n".as_ptr(),
                );
                ret = 0;
            }
            prec_i += 1;
        }
    }

    ret
}

/// Original C function: `opj_j2k_setup_encoder` (openjpeg/src/lib/openjp2/j2k.c:7681).
pub unsafe fn opj_j2k_setup_encoder(
    p_j2k: OpjStubField,
    parameters: OpjStubField,
    image: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let parameters = parameters as *mut openjpeg::opj_cparameters;
    let image = image as *mut openjpeg::opj_image;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    if p_j2k.is_null() || parameters.is_null() || image.is_null() {
        return 0;
    }

    if (*parameters).numresolution <= 0 || (*parameters).numresolution > OPJ_J2K_MAXRLVLS as i32 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid number of resolutions\n".as_ptr(),
        );
        return 0;
    }
    if (*parameters).cblockw_init < 4 || (*parameters).cblockw_init > 1024 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid value for cblockw_init\n".as_ptr(),
        );
        return 0;
    }
    if (*parameters).cblockh_init < 4 || (*parameters).cblockh_init > 1024 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid value for cblockh_init\n".as_ptr(),
        );
        return 0;
    }
    if (*parameters).cblockw_init * (*parameters).cblockh_init > 4096 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid value for cblockw_init * cblockh_init\n".as_ptr(),
        );
        return 0;
    }

    let cblkw = opj_intmath::opj_int_floorlog2((*parameters).cblockw_init) as u32;
    let cblkh = opj_intmath::opj_int_floorlog2((*parameters).cblockh_init) as u32;
    if (*parameters).cblockw_init != (1 << cblkw) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid value for cblockw_init\n".as_ptr(),
        );
        return 0;
    }
    if (*parameters).cblockh_init != (1 << cblkh) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid value for cblockh_init\n".as_ptr(),
        );
        return 0;
    }

    if (*parameters).cp_fixed_alloc != 0 {
        if (*parameters).cp_matrice.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"cp_fixed_alloc set, but cp_matrice missing\n".as_ptr(),
            );
            return 0;
        }
        if (*parameters).tcp_numlayers > J2K_TCD_MATRIX_MAX_LAYER_COUNT {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"tcp_numlayers is too large for fixed allocation\n".as_ptr(),
            );
            return 0;
        }
        if (*parameters).numresolution > J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"numresolution is too large for fixed allocation\n".as_ptr(),
            );
            return 0;
        }
    }

    (*p_j2k).m_specific_param.m_encoder.m_nb_comps = (*image).numcomps;
    let cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    (*cp).tw = 1;
    (*cp).th = 1;

    if (*parameters).rsiz == OPJ_PROFILE_NONE {
        let mut deprecated_used = 0;
        match (*parameters).cp_cinema {
            OPJ_CINEMA2K_24 => {
                (*parameters).rsiz = OPJ_PROFILE_CINEMA_2K;
                (*parameters).max_cs_size = OPJ_CINEMA_24_CS;
                (*parameters).max_comp_size = OPJ_CINEMA_24_COMP;
                deprecated_used = 1;
            }
            OPJ_CINEMA2K_48 => {
                (*parameters).rsiz = OPJ_PROFILE_CINEMA_2K;
                (*parameters).max_cs_size = OPJ_CINEMA_48_CS;
                (*parameters).max_comp_size = OPJ_CINEMA_48_COMP;
                deprecated_used = 1;
            }
            OPJ_CINEMA4K_24 => {
                (*parameters).rsiz = OPJ_PROFILE_CINEMA_4K;
                (*parameters).max_cs_size = OPJ_CINEMA_24_CS;
                (*parameters).max_comp_size = OPJ_CINEMA_24_COMP;
                deprecated_used = 1;
            }
            _ => {}
        }
        match (*parameters).cp_rsiz {
            OPJ_CINEMA2K => {
                (*parameters).rsiz = OPJ_PROFILE_CINEMA_2K;
                deprecated_used = 1;
            }
            OPJ_CINEMA4K => {
                (*parameters).rsiz = OPJ_PROFILE_CINEMA_4K;
                deprecated_used = 1;
            }
            OPJ_MCT => {
                (*parameters).rsiz = OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT;
                deprecated_used = 1;
            }
            OPJ_STD_RSIZ => {}
            _ => {}
        }
        if deprecated_used != 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"Deprecated fields cp_cinema or cp_rsiz are used\n".as_ptr(),
            );
        }
    }

    if (*parameters).tcp_numlayers == 0 {
        (*parameters).tcp_numlayers = 1;
        (*parameters).cp_disto_alloc = 1;
        (*parameters).tcp_rates[0] = 0.0;
    }

    if (*parameters).cp_disto_alloc != 0 {
        let mut i = 1u32;
        while i < (*parameters).tcp_numlayers as u32 {
            let mut rate_i_corr = (*parameters).tcp_rates[i as usize];
            let mut rate_i_m_1_corr = (*parameters).tcp_rates[i as usize - 1];
            if rate_i_corr <= 1.0 {
                rate_i_corr = 1.0;
            }
            if rate_i_m_1_corr <= 1.0 {
                rate_i_m_1_corr = 1.0;
            }
            if rate_i_corr >= rate_i_m_1_corr {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"tcp_rates should be strictly decreasing\n".as_ptr(),
                );
            }
            i += 1;
        }
    } else if (*parameters).cp_fixed_quality != 0 {
        let mut i = 1u32;
        while i < (*parameters).tcp_numlayers as u32 {
            if (*parameters).tcp_distoratio[i as usize]
                < (*parameters).tcp_distoratio[i as usize - 1]
                && !(i == (*parameters).tcp_numlayers as u32 - 1
                    && (*parameters).tcp_distoratio[i as usize] == 0.0)
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"tcp_distoratio should be strictly increasing\n".as_ptr(),
                );
            }
            i += 1;
        }
    }

    let image_comps = (*image).comps as *mut openjpeg::opj_image_comp;
    if (*parameters).max_cs_size <= 0 {
        if (*parameters).tcp_rates[((*parameters).tcp_numlayers - 1) as usize] > 0.0 {
            let temp_size = ((*image).numcomps as f64
                * (*image_comps).w as f64
                * (*image_comps).h as f64
                * (*image_comps).prec as f64)
                / ((*parameters).tcp_rates[((*parameters).tcp_numlayers - 1) as usize] as f64
                    * 8.0
                    * (*image_comps).dx as f64
                    * (*image_comps).dy as f64);
            if temp_size > i32::MAX as f64 {
                (*parameters).max_cs_size = i32::MAX;
            } else {
                (*parameters).max_cs_size = temp_size.floor() as i32;
            }
        } else {
            (*parameters).max_cs_size = 0;
        }
    } else {
        let is_imf = (*parameters).rsiz >= OPJ_PROFILE_IMF_2K
            && (*parameters).rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b);
        if is_imf
            && (*parameters).max_cs_size > 0
            && (*parameters).tcp_numlayers == 1
            && (*parameters).tcp_rates[0] == 0.0
        {
            (*parameters).tcp_rates[0] = ((*image).numcomps as f32
                * (*image_comps).w as f32
                * (*image_comps).h as f32
                * (*image_comps).prec as f32)
                / (((*parameters).max_cs_size as u32) as f32
                    * 8.0
                    * (*image_comps).dx as f32
                    * (*image_comps).dy as f32);
        }

        let temp_rate = ((*image).numcomps as f64
            * (*image_comps).w as f64
            * (*image_comps).h as f64
            * (*image_comps).prec as f64)
            / ((*parameters).max_cs_size as f64
                * 8.0
                * (*image_comps).dx as f64
                * (*image_comps).dy as f64);
        let mut cap = 0;
        let mut i = 0u32;
        while i < (*parameters).tcp_numlayers as u32 {
            if (*parameters).tcp_rates[i as usize] < temp_rate as f32 {
                (*parameters).tcp_rates[i as usize] = temp_rate as f32;
                cap = 1;
            }
            i += 1;
        }
        if cap != 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"The desired maximum codestream size has limited at least one quality layer\n"
                    .as_ptr(),
            );
        }
    }

    if ((*parameters).rsiz >= OPJ_PROFILE_CINEMA_2K && (*parameters).rsiz <= OPJ_PROFILE_CINEMA_S4K)
        || ((*parameters).rsiz >= OPJ_PROFILE_IMF_2K
            && (*parameters).rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b))
    {
        (*p_j2k).m_specific_param.m_encoder.m_tlm = 1;
    }

    if (*parameters).rsiz >= OPJ_PROFILE_CINEMA_2K && (*parameters).rsiz <= OPJ_PROFILE_CINEMA_S4K {
        if (*parameters).rsiz == OPJ_PROFILE_CINEMA_S2K
            || (*parameters).rsiz == OPJ_PROFILE_CINEMA_S4K
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"JPEG 2000 Scalable Digital Cinema profiles not yet supported\n".as_ptr(),
            );
            (*parameters).rsiz = OPJ_PROFILE_NONE;
        } else {
            opj_j2k_set_cinema_parameters(parameters, image, p_manager);
            if opj_j2k_is_cinema_compliant(image, (*parameters).rsiz, p_manager) == 0 {
                (*parameters).rsiz = OPJ_PROFILE_NONE;
            }
        }
    } else if (*parameters).rsiz == OPJ_PROFILE_CINEMA_LTS {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"JPEG 2000 Long Term Storage profile not yet supported\n".as_ptr(),
        );
        (*parameters).rsiz = OPJ_PROFILE_NONE;
    } else if (*parameters).rsiz >= OPJ_PROFILE_BC_SINGLE
        && (*parameters).rsiz <= (OPJ_PROFILE_BC_MULTI_R | 0x000b)
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"JPEG 2000 Broadcast profiles not yet supported\n".as_ptr(),
        );
        (*parameters).rsiz = OPJ_PROFILE_NONE;
    } else if (*parameters).rsiz >= OPJ_PROFILE_IMF_2K
        && (*parameters).rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b)
    {
        opj_j2k_set_imf_parameters(parameters, image, p_manager);
        if opj_j2k_is_imf_compliant(parameters, image, p_manager) == 0 {
            (*parameters).rsiz = OPJ_PROFILE_NONE;
        }
    } else if ((*parameters).rsiz & OPJ_PROFILE_PART2) != 0 {
        if (*parameters).rsiz == (OPJ_PROFILE_PART2 | OPJ_EXTENSION_NONE) {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"JPEG 2000 Part-2 profile defined but no Part-2 extension enabled\n".as_ptr(),
            );
            (*parameters).rsiz = OPJ_PROFILE_NONE;
        } else if (*parameters).rsiz != (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT) {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"Unsupported Part-2 extension enabled\n".as_ptr(),
            );
            (*parameters).rsiz = OPJ_PROFILE_NONE;
        }
    }

    (*cp).m_specific_param.m_enc.m_max_comp_size = (*parameters).max_comp_size as u32;
    (*cp).rsiz = (*parameters).rsiz;
    if (*parameters).cp_fixed_alloc != 0 {
        (*cp).m_specific_param.m_enc.m_quality_layer_alloc_strategy = FIXED_LAYER;
    } else if (*parameters).cp_fixed_quality != 0 {
        (*cp).m_specific_param.m_enc.m_quality_layer_alloc_strategy = FIXED_DISTORTION_RATIO;
    } else {
        (*cp).m_specific_param.m_enc.m_quality_layer_alloc_strategy = RATE_DISTORTION_RATIO;
    }

    if (*parameters).cp_fixed_alloc != 0 {
        let array_size = (*parameters).tcp_numlayers as usize
            * (*parameters).numresolution as usize
            * 3
            * core::mem::size_of::<i32>();
        (*cp).m_specific_param.m_enc.m_matrice =
            opj_malloc::opj_malloc(array_size) as *mut core::ffi::c_void;
        if (*cp).m_specific_param.m_enc.m_matrice.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to allocate copy of user encoding parameters matrix\n".as_ptr(),
            );
            return 0;
        }
        core::ptr::copy_nonoverlapping(
            (*parameters).cp_matrice as *const u8,
            (*cp).m_specific_param.m_enc.m_matrice as *mut u8,
            array_size,
        );
    }

    (*cp).tdx = (*parameters).cp_tdx as u32;
    (*cp).tdy = (*parameters).cp_tdy as u32;
    (*cp).tx0 = (*parameters).cp_tx0 as u32;
    (*cp).ty0 = (*parameters).cp_ty0 as u32;

    if !(*parameters).cp_comment.is_null() {
        let comment = (*parameters).cp_comment as *const i8;
        let len = std::ffi::CStr::from_ptr(comment).to_bytes_with_nul().len();
        (*cp).comment = opj_malloc::opj_malloc(len) as *mut core::ffi::c_void;
        if (*cp).comment.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to allocate copy of comment string\n".as_ptr(),
            );
            return 0;
        }
        core::ptr::copy_nonoverlapping(comment as *const u8, (*cp).comment as *mut u8, len);
    } else {
        let comment = c"Created by OpenJPEG version 2.5.4";
        let bytes = comment.to_bytes_with_nul();
        (*cp).comment = opj_malloc::opj_malloc(bytes.len()) as *mut core::ffi::c_void;
        if (*cp).comment.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to allocate comment string\n".as_ptr(),
            );
            return 0;
        }
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), (*cp).comment as *mut u8, bytes.len());
    }

    if (*parameters).tile_size_on != 0 {
        if (*cp).tdx == 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid tile width\n".as_ptr(),
            );
            return 0;
        }
        if (*cp).tdy == 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid tile height\n".as_ptr(),
            );
            return 0;
        }
        (*cp).tw = opj_intmath::opj_uint_ceildiv((*image).x1 - (*cp).tx0, (*cp).tdx);
        (*cp).th = opj_intmath::opj_uint_ceildiv((*image).y1 - (*cp).ty0, (*cp).tdy);
        if (*cp).tw > 65535 / (*cp).th {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid number of tiles\n".as_ptr(),
            );
            return 0;
        }
    } else {
        (*cp).tdx = (*image).x1 - (*cp).tx0;
        (*cp).tdy = (*image).y1 - (*cp).ty0;
    }

    if (*parameters).tp_on != 0 {
        (*cp).m_specific_param.m_enc.m_tp_flag = (*parameters).tp_flag as u8;
        (*cp).m_specific_param.m_enc.m_tp_on = 1;
    }

    (*cp).tcps = opj_malloc::opj_calloc(
        (*cp).tw.wrapping_mul((*cp).th) as usize,
        core::mem::size_of::<opj_tcp>(),
    ) as *mut core::ffi::c_void;
    if (*cp).tcps.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to allocate tile coding parameters\n".as_ptr(),
        );
        return 0;
    }

    let mut tileno = 0u32;
    while tileno < (*cp).tw.wrapping_mul((*cp).th) {
        let tcp = ((*cp).tcps as *mut opj_tcp).add(tileno as usize);
        let fixed_distoratio = ((*cp).m_specific_param.m_enc.m_quality_layer_alloc_strategy
            == FIXED_DISTORTION_RATIO) as i32;
        (*tcp).numlayers = (*parameters).tcp_numlayers as u32;

        let is_profile_cinema_or_imf = (((*cp).rsiz >= OPJ_PROFILE_CINEMA_2K
            && (*cp).rsiz <= OPJ_PROFILE_CINEMA_S4K)
            || ((*cp).rsiz >= OPJ_PROFILE_IMF_2K && (*cp).rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b)))
            as i32;

        let mut j = 0u32;
        while j < (*tcp).numlayers {
            if is_profile_cinema_or_imf != 0 {
                if fixed_distoratio != 0 {
                    (*tcp).distoratio[j as usize] = (*parameters).tcp_distoratio[j as usize];
                }
                (*tcp).rates[j as usize] = (*parameters).tcp_rates[j as usize];
            } else {
                if fixed_distoratio != 0 {
                    (*tcp).distoratio[j as usize] = (*parameters).tcp_distoratio[j as usize];
                } else {
                    (*tcp).rates[j as usize] = (*parameters).tcp_rates[j as usize];
                }
            }
            if fixed_distoratio == 0 && (*tcp).rates[j as usize] <= 1.0 {
                (*tcp).rates[j as usize] = 0.0;
            }
            j += 1;
        }

        (*tcp).csty = (*parameters).csty as u32;
        (*tcp).prg = (*parameters).prog_order as OpjStubField;
        (*tcp).mct = (*parameters).tcp_mct as u32;
        let mut numpocs_tile = 0u32;
        (*tcp).poc = 0;

        if (*parameters).numpocs != 0 {
            let mut i = 0u32;
            while i < (*parameters).numpocs {
                if tileno + 1 == (*parameters).poc[i as usize].tile {
                    let tcp_poc = (*tcp).pocs.as_mut_ptr().add(numpocs_tile as usize);
                    if (*parameters).poc[numpocs_tile as usize].compno0 >= (*image).numcomps {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"Invalid compno0 for POC\n".as_ptr(),
                        );
                        return 0;
                    }
                    (*tcp_poc).resno0 = (*parameters).poc[numpocs_tile as usize].resno0;
                    (*tcp_poc).compno0 = (*parameters).poc[numpocs_tile as usize].compno0;
                    (*tcp_poc).layno1 = (*parameters).poc[numpocs_tile as usize].layno1;
                    (*tcp_poc).resno1 = (*parameters).poc[numpocs_tile as usize].resno1;
                    (*tcp_poc).compno1 = opj_intmath::opj_uint_min(
                        (*parameters).poc[numpocs_tile as usize].compno1,
                        (*image).numcomps,
                    );
                    (*tcp_poc).prg1 = (*parameters).poc[numpocs_tile as usize].prg1;
                    (*tcp_poc).tile = (*parameters).poc[numpocs_tile as usize].tile;
                    numpocs_tile += 1;
                }
                i += 1;
            }
            if numpocs_tile != 0 {
                opj_j2k_check_poc_val(
                    (*parameters).poc.as_ptr(),
                    tileno,
                    (*parameters).numpocs,
                    (*parameters).numresolution as u32,
                    (*image).numcomps,
                    (*parameters).tcp_numlayers as u32,
                    p_manager,
                );
                (*tcp).poc = 1;
                (*tcp).numpocs = numpocs_tile - 1;
            }
        } else {
            (*tcp).numpocs = 0;
        }

        (*tcp).tccps =
            opj_malloc::opj_calloc((*image).numcomps as usize, core::mem::size_of::<opj_tccp>())
                as *mut core::ffi::c_void;
        if (*tcp).tccps.is_null() {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to allocate tile component coding parameters\n".as_ptr(),
            );
            return 0;
        }

        let mut i = 0u32;
        while i < (*image).numcomps {
            let tccp = ((*tcp).tccps as *mut opj_tccp).add(i as usize);
            (*tccp).stepsizes = opj_malloc::opj_calloc(
                OPJ_J2K_MAXBANDS as usize,
                core::mem::size_of::<opj_stepsize>(),
            ) as OpjStubField;
            (*tccp).prcw =
                opj_malloc::opj_calloc(OPJ_J2K_MAXRLVLS as usize, core::mem::size_of::<u32>())
                    as OpjStubField;
            (*tccp).prch =
                opj_malloc::opj_calloc(OPJ_J2K_MAXRLVLS as usize, core::mem::size_of::<u32>())
                    as OpjStubField;
            if (*tccp).stepsizes == 0 || (*tccp).prcw == 0 || (*tccp).prch == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to allocate tile component coding parameters\n".as_ptr(),
                );
                return 0;
            }
            i += 1;
        }

        if !(*parameters).mct_data.is_null() {
            let l_mct_size = (*image)
                .numcomps
                .wrapping_mul((*image).numcomps)
                .wrapping_mul(core::mem::size_of::<f32>() as u32);
            let l_tmp_buf = opj_malloc::opj_malloc(l_mct_size as usize) as *mut f32;
            let l_dc_shift =
                ((*parameters).mct_data as *mut u8).add(l_mct_size as usize) as *mut i32;
            if l_tmp_buf.is_null() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to allocate temp buffer\n".as_ptr(),
                );
                return 0;
            }
            (*tcp).mct = 2;
            (*tcp).m_mct_coding_matrix =
                opj_malloc::opj_malloc(l_mct_size as usize) as *mut core::ffi::c_void;
            if (*tcp).m_mct_coding_matrix.is_null() {
                opj_malloc::opj_free(l_tmp_buf as OpjStubField);
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to allocate encoder MCT coding matrix\n".as_ptr(),
                );
                return 0;
            }
            core::ptr::copy_nonoverlapping(
                (*parameters).mct_data as *const u8,
                (*tcp).m_mct_coding_matrix as *mut u8,
                l_mct_size as usize,
            );
            core::ptr::copy_nonoverlapping(
                (*parameters).mct_data as *const u8,
                l_tmp_buf as *mut u8,
                l_mct_size as usize,
            );

            (*tcp).m_mct_decoding_matrix =
                opj_malloc::opj_malloc(l_mct_size as usize) as *mut core::ffi::c_void;
            if (*tcp).m_mct_decoding_matrix.is_null() {
                opj_malloc::opj_free(l_tmp_buf as OpjStubField);
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to allocate encoder MCT decoding matrix\n".as_ptr(),
                );
                return 0;
            }
            if invert::opj_matrix_inversion_f(
                l_tmp_buf,
                (*tcp).m_mct_decoding_matrix as *mut f32,
                (*image).numcomps,
            ) == 0
            {
                opj_malloc::opj_free(l_tmp_buf as OpjStubField);
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Failed to inverse encoder MCT decoding matrix\n".as_ptr(),
                );
                return 0;
            }

            (*tcp).mct_norms =
                opj_malloc::opj_malloc((*image).numcomps as usize * core::mem::size_of::<f64>())
                    as *mut core::ffi::c_void;
            if (*tcp).mct_norms.is_null() {
                opj_malloc::opj_free(l_tmp_buf as OpjStubField);
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to allocate encoder MCT norms\n".as_ptr(),
                );
                return 0;
            }
            mct::opj_calculate_norms(
                (*tcp).mct_norms as *mut f64,
                (*image).numcomps,
                (*tcp).m_mct_decoding_matrix as *mut f32,
            );
            opj_malloc::opj_free(l_tmp_buf as OpjStubField);

            i = 0;
            while i < (*image).numcomps {
                let tccp = ((*tcp).tccps as *mut opj_tccp).add(i as usize);
                (*tccp).m_dc_level_shift = *l_dc_shift.add(i as usize);
                i += 1;
            }

            if opj_j2k_setup_mct_encoding(tcp as OpjStubField, image as OpjStubField) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Failed to setup j2k mct encoding\n".as_ptr(),
                );
                return 0;
            }
        } else {
            if (*tcp).mct == 1 && (*image).numcomps >= 3 {
                let c0 = image_comps;
                let c1 = image_comps.add(1);
                let c2 = image_comps.add(2);
                if (*c0).dx != (*c1).dx
                    || (*c0).dx != (*c2).dx
                    || (*c0).dy != (*c1).dy
                    || (*c0).dy != (*c2).dy
                {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_WARNING,
                        c"Cannot perform MCT on components with different sizes. Disabling MCT.\n"
                            .as_ptr(),
                    );
                    (*tcp).mct = 0;
                }
            }
            i = 0;
            while i < (*image).numcomps {
                let tccp = ((*tcp).tccps as *mut opj_tccp).add(i as usize);
                let comp = image_comps.add(i as usize);
                if (*comp).sgnd == 0 {
                    (*tccp).m_dc_level_shift = 1 << ((*comp).prec - 1);
                }
                i += 1;
            }
        }

        i = 0;
        while i < (*image).numcomps {
            let tccp = ((*tcp).tccps as *mut opj_tccp).add(i as usize);
            (*tccp).csty = ((*parameters).csty as u32) & 0x01;
            (*tccp).numresolutions = (*parameters).numresolution as u32;
            (*tccp).cblkw = opj_intmath::opj_int_floorlog2((*parameters).cblockw_init) as u32;
            (*tccp).cblkh = opj_intmath::opj_int_floorlog2((*parameters).cblockh_init) as u32;
            (*tccp).cblksty = (*parameters).mode as u32;
            (*tccp).qmfbid = if (*parameters).irreversible != 0 {
                0
            } else {
                1
            };
            (*tccp).qntsty = if (*parameters).irreversible != 0 {
                J2K_CCP_QNTSTY_SEQNT
            } else {
                J2K_CCP_QNTSTY_NOQNT
            };
            (*tccp).numgbits = if ((*parameters).rsiz >= OPJ_PROFILE_CINEMA_2K
                && (*parameters).rsiz <= OPJ_PROFILE_CINEMA_S4K)
                && (*parameters).rsiz == OPJ_PROFILE_CINEMA_2K
            {
                1
            } else {
                2
            };
            if i as i32 == (*parameters).roi_compno {
                (*tccp).roishift = (*parameters).roi_shift;
            } else {
                (*tccp).roishift = 0;
            }

            let l_prcw = (*tccp).prcw as *mut u32;
            let l_prch = (*tccp).prch as *mut u32;
            if ((*parameters).csty as u32 & J2K_CCP_CSTY_PRT) != 0 {
                let mut p = 0i32;
                let mut it_res = (*tccp).numresolutions as i32 - 1;
                while it_res >= 0 {
                    if p < (*parameters).res_spec {
                        if (*parameters).prcw_init[p as usize] < 1 {
                            *l_prcw.add(it_res as usize) = 1;
                        } else {
                            *l_prcw.add(it_res as usize) =
                                opj_intmath::opj_int_floorlog2((*parameters).prcw_init[p as usize])
                                    as u32;
                        }
                        if (*parameters).prch_init[p as usize] < 1 {
                            *l_prch.add(it_res as usize) = 1;
                        } else {
                            *l_prch.add(it_res as usize) =
                                opj_intmath::opj_int_floorlog2((*parameters).prch_init[p as usize])
                                    as u32;
                        }
                    } else {
                        let res_spec = (*parameters).res_spec;
                        debug_assert!(res_spec > 0);
                        let size_prcw = (*parameters).prcw_init[(res_spec - 1) as usize]
                            >> (p - (res_spec - 1));
                        let size_prch = (*parameters).prch_init[(res_spec - 1) as usize]
                            >> (p - (res_spec - 1));
                        if size_prcw < 1 {
                            *l_prcw.add(it_res as usize) = 1;
                        } else {
                            *l_prcw.add(it_res as usize) =
                                opj_intmath::opj_int_floorlog2(size_prcw) as u32;
                        }
                        if size_prch < 1 {
                            *l_prch.add(it_res as usize) = 1;
                        } else {
                            *l_prch.add(it_res as usize) =
                                opj_intmath::opj_int_floorlog2(size_prch) as u32;
                        }
                    }
                    p += 1;
                    it_res -= 1;
                }
            } else {
                j = 0;
                while j < (*tccp).numresolutions {
                    *l_prcw.add(j as usize) = 15;
                    *l_prch.add(j as usize) = 15;
                    j += 1;
                }
            }

            dwt::opj_dwt_calc_explicit_stepsizes(tccp, (*image_comps.add(i as usize)).prec);
            i += 1;
        }

        tileno += 1;
    }

    if !(*parameters).mct_data.is_null() {
        opj_malloc::opj_free((*parameters).mct_data as OpjStubField);
        (*parameters).mct_data = core::ptr::null_mut();
    }

    1
}

/// Original C function: `opj_j2k_add_mhmarker` (openjpeg/src/lib/openjp2/j2k.c:8394).
pub unsafe fn opj_j2k_add_mhmarker(
    cstr_index: *mut openjpeg::opj_codestream_index,
    type_: u32,
    pos: i64,
    len: u32,
) -> i32 {
    debug_assert!(!cstr_index.is_null());

    if ((*cstr_index).marknum + 1) > (*cstr_index).maxmarknum {
        (*cstr_index).maxmarknum = 100 + (*cstr_index).maxmarknum;
        let new_marker = opj_malloc::opj_realloc(
            (*cstr_index).marker as OpjStubField,
            (*cstr_index).maxmarknum as usize * core::mem::size_of::<openjpeg::opj_marker_info>(),
        ) as *mut openjpeg::opj_marker_info;
        if new_marker.is_null() {
            opj_malloc::opj_free((*cstr_index).marker as OpjStubField);
            (*cstr_index).marker = core::ptr::null_mut();
            (*cstr_index).maxmarknum = 0;
            (*cstr_index).marknum = 0;
            return 0;
        }
        (*cstr_index).marker = new_marker;
    }

    let marker = (*cstr_index).marker.add((*cstr_index).marknum as usize);
    (*marker).type_ = type_ as u16;
    (*marker).pos = pos;
    (*marker).len = len as i32;
    (*cstr_index).marknum += 1;
    1
}

/// Original C function: `opj_j2k_add_tlmarker` (openjpeg/src/lib/openjp2/j2k.c:8425).
pub unsafe fn opj_j2k_add_tlmarker(
    tileno: u32,
    cstr_index: *mut openjpeg::opj_codestream_index,
    type_: u32,
    pos: i64,
    len: u32,
) -> i32 {
    debug_assert!(!cstr_index.is_null());
    debug_assert!(!(*cstr_index).tile_index.is_null());

    let tile_index = (*cstr_index).tile_index.add(tileno as usize);
    if ((*tile_index).marknum + 1) > (*tile_index).maxmarknum {
        (*tile_index).maxmarknum = 100 + (*tile_index).maxmarknum;
        let new_marker = opj_malloc::opj_realloc(
            (*tile_index).marker as OpjStubField,
            (*tile_index).maxmarknum as usize * core::mem::size_of::<openjpeg::opj_marker_info>(),
        ) as *mut openjpeg::opj_marker_info;
        if new_marker.is_null() {
            opj_malloc::opj_free((*tile_index).marker as OpjStubField);
            (*tile_index).marker = core::ptr::null_mut();
            (*tile_index).maxmarknum = 0;
            (*tile_index).marknum = 0;
            return 0;
        }
        (*tile_index).marker = new_marker;
    }

    let marker = (*tile_index).marker.add((*tile_index).marknum as usize);
    (*marker).type_ = type_ as u16;
    (*marker).pos = pos;
    (*marker).len = len as i32;
    (*tile_index).marknum += 1;
    1
}

/// Original C function: `opj_j2k_end_decompress` (openjpeg/src/lib/openjp2/j2k.c:8479).
pub unsafe fn opj_j2k_end_decompress(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let _ = p_j2k;
    let _ = p_stream;
    let _ = p_manager;
    1
}

/// Original C function: `opj_j2k_read_header` (openjpeg/src/lib/openjp2/j2k.c:8490).
pub unsafe fn opj_j2k_read_header(
    p_stream: OpjStubField,
    p_j2k: OpjStubField,
    p_image: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_image = p_image as *mut *mut openjpeg::opj_image;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());

    (*p_j2k).m_private_image = image::opj_image_create0() as *mut core::ffi::c_void;
    if (*p_j2k).m_private_image.is_null() {
        return 0;
    }

    if opj_j2k_setup_decoding_validation(p_j2k, p_manager) == 0 {
        image::opj_image_destroy((*p_j2k).m_private_image as *mut openjpeg::opj_image);
        (*p_j2k).m_private_image = core::ptr::null_mut();
        return 0;
    }

    if opj_j2k_exec(
        p_j2k as OpjStubField,
        (*p_j2k).m_validation_list as OpjStubField,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        image::opj_image_destroy((*p_j2k).m_private_image as *mut openjpeg::opj_image);
        (*p_j2k).m_private_image = core::ptr::null_mut();
        return 0;
    }

    if opj_j2k_setup_header_reading(p_j2k, p_manager) == 0 {
        image::opj_image_destroy((*p_j2k).m_private_image as *mut openjpeg::opj_image);
        (*p_j2k).m_private_image = core::ptr::null_mut();
        return 0;
    }

    if opj_j2k_exec(
        p_j2k as OpjStubField,
        (*p_j2k).m_procedure_list as OpjStubField,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        image::opj_image_destroy((*p_j2k).m_private_image as *mut openjpeg::opj_image);
        (*p_j2k).m_private_image = core::ptr::null_mut();
        return 0;
    }

    *p_image = image::opj_image_create0();
    if (*p_image).is_null() {
        return 0;
    }

    image::opj_copy_image_header(
        (*p_j2k).m_private_image as *mut openjpeg::opj_image,
        *p_image,
    );

    1
}

/// Original C function: `opj_j2k_setup_header_reading` (openjpeg/src/lib/openjp2/j2k.c:8545).
pub unsafe fn opj_j2k_setup_header_reading(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_read_header_procedure as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_copy_default_tcp_and_create_tcd as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_setup_decoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8566).
pub unsafe fn opj_j2k_setup_decoding_validation(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_validation_list as OpjStubField,
        opj_j2k_build_decoder as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_validation_list as OpjStubField,
        opj_j2k_decoding_validation as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_mct_validation` (openjpeg/src/lib/openjp2/j2k.c:8586).
pub unsafe fn opj_j2k_mct_validation(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_stream;
    let _ = p_manager;

    let mut l_is_valid = 1;

    if ((*p_j2k).m_cp.rsiz & 0x8200) == 0x8200 {
        let l_nb_tiles = (*p_j2k).m_cp.th.wrapping_mul((*p_j2k).m_cp.tw);
        let mut l_tcp = (*p_j2k).m_cp.tcps as *mut opj_tcp;

        for _ in 0..l_nb_tiles {
            if (*l_tcp).mct == 2 {
                let mut l_tccp = (*l_tcp).tccps as *mut opj_tccp;
                l_is_valid &= (!(*l_tcp).m_mct_coding_matrix.is_null()) as i32;

                for _ in 0..(*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).numcomps {
                    l_is_valid &= (((*l_tccp).qmfbid & 1) == 0) as i32;
                    l_tccp = l_tccp.add(1);
                }
            }
            l_tcp = l_tcp.add(1);
        }
    }

    l_is_valid
}

/// Original C function: `opj_j2k_setup_mct_encoding` (openjpeg/src/lib/openjp2/j2k.c:8622).
pub unsafe fn opj_j2k_setup_mct_encoding(p_tcp: OpjStubField, p_image: OpjStubField) -> i32 {
    let p_tcp = p_tcp as *mut opj_tcp;
    let p_image = p_image as *mut openjpeg::opj_image;
    let mut l_indix = 1u32;
    let mut l_mct_deco_data: *mut opj_mct_data = core::ptr::null_mut();
    let mut l_mct_offset_data: *mut opj_mct_data;
    let mut l_mcc_data: *mut opj_simple_mcc_decorrelation_data;

    debug_assert!(!p_tcp.is_null());

    if (*p_tcp).mct != 2 {
        return 1;
    }

    if !(*p_tcp).m_mct_decoding_matrix.is_null() {
        if (*p_tcp).m_nb_mct_records == (*p_tcp).m_nb_max_mct_records {
            (*p_tcp).m_nb_max_mct_records = (*p_tcp)
                .m_nb_max_mct_records
                .wrapping_add(OPJ_J2K_MCT_DEFAULT_NB_RECORDS);

            let new_mct_records = opj_malloc::opj_realloc(
                (*p_tcp).m_mct_records as OpjStubField,
                (*p_tcp).m_nb_max_mct_records as usize * core::mem::size_of::<opj_mct_data>(),
            ) as *mut opj_mct_data;
            if new_mct_records.is_null() {
                opj_malloc::opj_free((*p_tcp).m_mct_records as OpjStubField);
                (*p_tcp).m_mct_records = core::ptr::null_mut();
                (*p_tcp).m_nb_max_mct_records = 0;
                (*p_tcp).m_nb_mct_records = 0;
                return 0;
            }
            (*p_tcp).m_mct_records = new_mct_records as *mut core::ffi::c_void;
            l_mct_deco_data = new_mct_records.add((*p_tcp).m_nb_mct_records as usize);
            core::ptr::write_bytes(
                l_mct_deco_data,
                0,
                ((*p_tcp).m_nb_max_mct_records - (*p_tcp).m_nb_mct_records) as usize,
            );
        }

        l_mct_deco_data =
            ((*p_tcp).m_mct_records as *mut opj_mct_data).add((*p_tcp).m_nb_mct_records as usize);

        if !(*l_mct_deco_data).m_data.is_null() {
            opj_malloc::opj_free((*l_mct_deco_data).m_data as OpjStubField);
            (*l_mct_deco_data).m_data = core::ptr::null_mut();
        }

        (*l_mct_deco_data).m_index = l_indix;
        l_indix = l_indix.wrapping_add(1);
        (*l_mct_deco_data).m_array_type = MCT_TYPE_DECORRELATION;
        (*l_mct_deco_data).m_element_type = MCT_TYPE_FLOAT;
        let l_nb_elem = (*p_image).numcomps.wrapping_mul((*p_image).numcomps);
        let l_mct_size = l_nb_elem.wrapping_mul(core::mem::size_of::<f32>() as u32);
        (*l_mct_deco_data).m_data =
            opj_malloc::opj_malloc(l_mct_size as usize) as *mut core::ffi::c_void;
        if (*l_mct_deco_data).m_data.is_null() {
            return 0;
        }

        opj_j2k_write_float_to_float(
            (*p_tcp).m_mct_decoding_matrix,
            (*l_mct_deco_data).m_data,
            l_nb_elem,
        );
        (*l_mct_deco_data).m_data_size = l_mct_size;
        (*p_tcp).m_nb_mct_records = (*p_tcp).m_nb_mct_records.wrapping_add(1);
    }

    if (*p_tcp).m_nb_mct_records == (*p_tcp).m_nb_max_mct_records {
        (*p_tcp).m_nb_max_mct_records = (*p_tcp)
            .m_nb_max_mct_records
            .wrapping_add(OPJ_J2K_MCT_DEFAULT_NB_RECORDS);
        let new_mct_records = opj_malloc::opj_realloc(
            (*p_tcp).m_mct_records as OpjStubField,
            (*p_tcp).m_nb_max_mct_records as usize * core::mem::size_of::<opj_mct_data>(),
        ) as *mut opj_mct_data;
        if new_mct_records.is_null() {
            opj_malloc::opj_free((*p_tcp).m_mct_records as OpjStubField);
            (*p_tcp).m_mct_records = core::ptr::null_mut();
            (*p_tcp).m_nb_max_mct_records = 0;
            (*p_tcp).m_nb_mct_records = 0;
            return 0;
        }
        (*p_tcp).m_mct_records = new_mct_records as *mut core::ffi::c_void;
        l_mct_offset_data = new_mct_records.add((*p_tcp).m_nb_mct_records as usize);
        core::ptr::write_bytes(
            l_mct_offset_data,
            0,
            ((*p_tcp).m_nb_max_mct_records - (*p_tcp).m_nb_mct_records) as usize,
        );

        if !l_mct_deco_data.is_null() {
            l_mct_deco_data = l_mct_offset_data.sub(1);
        }
    }

    l_mct_offset_data =
        ((*p_tcp).m_mct_records as *mut opj_mct_data).add((*p_tcp).m_nb_mct_records as usize);

    if !(*l_mct_offset_data).m_data.is_null() {
        opj_malloc::opj_free((*l_mct_offset_data).m_data as OpjStubField);
        (*l_mct_offset_data).m_data = core::ptr::null_mut();
    }

    (*l_mct_offset_data).m_index = l_indix;
    l_indix = l_indix.wrapping_add(1);
    (*l_mct_offset_data).m_array_type = MCT_TYPE_OFFSET;
    (*l_mct_offset_data).m_element_type = MCT_TYPE_FLOAT;
    let l_nb_elem = (*p_image).numcomps;
    let l_mct_size = l_nb_elem.wrapping_mul(core::mem::size_of::<f32>() as u32);
    (*l_mct_offset_data).m_data =
        opj_malloc::opj_malloc(l_mct_size as usize) as *mut core::ffi::c_void;
    if (*l_mct_offset_data).m_data.is_null() {
        return 0;
    }

    let l_data =
        opj_malloc::opj_malloc(l_nb_elem as usize * core::mem::size_of::<f32>()) as *mut f32;
    if l_data.is_null() {
        opj_malloc::opj_free((*l_mct_offset_data).m_data as OpjStubField);
        (*l_mct_offset_data).m_data = core::ptr::null_mut();
        return 0;
    }

    let mut l_tccp = (*p_tcp).tccps as *mut opj_tccp;
    let mut l_current_data = l_data;
    let mut i = 0;
    while i < l_nb_elem {
        *l_current_data = (*l_tccp).m_dc_level_shift as f32;
        l_current_data = l_current_data.add(1);
        l_tccp = l_tccp.add(1);
        i += 1;
    }

    opj_j2k_write_float_to_float(
        l_data as *const core::ffi::c_void,
        (*l_mct_offset_data).m_data,
        l_nb_elem,
    );
    opj_malloc::opj_free(l_data as OpjStubField);
    (*l_mct_offset_data).m_data_size = l_mct_size;
    (*p_tcp).m_nb_mct_records = (*p_tcp).m_nb_mct_records.wrapping_add(1);

    if (*p_tcp).m_nb_mcc_records == (*p_tcp).m_nb_max_mcc_records {
        (*p_tcp).m_nb_max_mcc_records = (*p_tcp)
            .m_nb_max_mcc_records
            .wrapping_add(OPJ_J2K_MCT_DEFAULT_NB_RECORDS);
        let new_mcc_records = opj_malloc::opj_realloc(
            (*p_tcp).m_mcc_records as OpjStubField,
            (*p_tcp).m_nb_max_mcc_records as usize
                * core::mem::size_of::<opj_simple_mcc_decorrelation_data>(),
        ) as *mut opj_simple_mcc_decorrelation_data;
        if new_mcc_records.is_null() {
            opj_malloc::opj_free((*p_tcp).m_mcc_records as OpjStubField);
            (*p_tcp).m_mcc_records = core::ptr::null_mut();
            (*p_tcp).m_nb_max_mcc_records = 0;
            (*p_tcp).m_nb_mcc_records = 0;
            return 0;
        }
        (*p_tcp).m_mcc_records = new_mcc_records as *mut core::ffi::c_void;
        l_mcc_data = new_mcc_records.add((*p_tcp).m_nb_mcc_records as usize);
        core::ptr::write_bytes(
            l_mcc_data,
            0,
            ((*p_tcp).m_nb_max_mcc_records - (*p_tcp).m_nb_mcc_records) as usize,
        );
    }

    l_mcc_data = ((*p_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data)
        .add((*p_tcp).m_nb_mcc_records as usize);
    (*l_mcc_data).m_decorrelation_array = l_mct_deco_data as *mut core::ffi::c_void;
    (*l_mcc_data).m_is_irreversible = 1;
    (*l_mcc_data).m_nb_comps = (*p_image).numcomps;
    (*l_mcc_data).m_index = l_indix;
    (*l_mcc_data).m_offset_array = l_mct_offset_data as *mut core::ffi::c_void;
    (*p_tcp).m_nb_mcc_records = (*p_tcp).m_nb_mcc_records.wrapping_add(1);

    1
}

/// Original C function: `opj_j2k_build_decoder` (openjpeg/src/lib/openjp2/j2k.c:8785).
pub unsafe fn opj_j2k_build_decoder(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_j2k;
    let _ = p_stream;
    let _ = p_manager;
    1
}

/// Original C function: `opj_j2k_build_encoder` (openjpeg/src/lib/openjp2/j2k.c:8797).
pub unsafe fn opj_j2k_build_encoder(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let _ = p_j2k;
    let _ = p_stream;
    let _ = p_manager;
    1
}

/// Original C function: `opj_j2k_encoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8809).
pub unsafe fn opj_j2k_encoding_validation(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_stream;

    let mut l_is_valid = 1;

    l_is_valid &= ((*p_j2k).m_specific_param.m_decoder.m_state == 0) as i32;
    l_is_valid &= (!(*p_j2k).m_procedure_list.is_null()) as i32;
    l_is_valid &= (!(*p_j2k).m_validation_list.is_null()) as i32;

    let l_tccp = (*((*p_j2k).m_cp.tcps as *mut opj_tcp)).tccps as *mut opj_tccp;
    if (*l_tccp).numresolutions == 0 || (*l_tccp).numresolutions > 32 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Number of resolutions is too high in comparison to the size of tiles\n".as_ptr(),
        );
        return 0;
    }

    if (*p_j2k).m_cp.tdx < (1u32 << ((*l_tccp).numresolutions - 1)) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Number of resolutions is too high in comparison to the size of tiles\n".as_ptr(),
        );
        return 0;
    }

    if (*p_j2k).m_cp.tdy < (1u32 << ((*l_tccp).numresolutions - 1)) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Number of resolutions is too high in comparison to the size of tiles\n".as_ptr(),
        );
        return 0;
    }

    l_is_valid
}

/// Original C function: `opj_j2k_decoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8860).
pub unsafe fn opj_j2k_decoding_validation(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_stream;
    let _ = p_manager;

    let mut l_is_valid = 1;
    l_is_valid &= ((*p_j2k).m_specific_param.m_decoder.m_state == 0) as i32;
    l_is_valid &= (!(*p_j2k).m_procedure_list.is_null()) as i32;
    l_is_valid &= (!(*p_j2k).m_validation_list.is_null()) as i32;
    l_is_valid
}

/// Original C function: `opj_j2k_build_tp_index_from_tlm` (openjpeg/src/lib/openjp2/j2k.c:8894).
pub unsafe fn opj_j2k_build_tp_index_from_tlm(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) {
    let cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;
    debug_assert!((*cstr_index).main_head_end > 0);
    debug_assert!((*cstr_index).nb_of_tiles > 0);
    debug_assert!(!(*cstr_index).tile_index.is_null());

    let l_tlm = &mut (*p_j2k).m_specific_param.m_decoder.m_tlm as *mut opj_j2k_tlm_info;
    let l_tile_part_infos = (*l_tlm).m_tile_part_infos as *mut opj_j2k_tlm_tile_part_info;

    if (*l_tlm).m_entries_count == 0 {
        (*l_tlm).m_is_invalid = 1;
        return;
    }

    if (*l_tlm).m_is_invalid != 0 {
        return;
    }

    let mut i = 0;
    while i < (*l_tlm).m_entries_count {
        let l_tile_index_no = (*l_tile_part_infos.add(i as usize)).m_tile_index as u32;
        debug_assert!(l_tile_index_no < (*cstr_index).nb_of_tiles);
        let l_tile_index = (*cstr_index).tile_index.add(l_tile_index_no as usize);
        (*l_tile_index).tileno = l_tile_index_no;
        (*l_tile_index).current_nb_tps = (*l_tile_index).current_nb_tps.wrapping_add(1);
        i += 1;
    }

    i = 0;
    while i < (*cstr_index).nb_of_tiles {
        if (*(*cstr_index).tile_index.add(i as usize)).current_nb_tps == 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"opj_j2k_build_tp_index_from_tlm(): tile has no registered tile-part in TLM marker segments.\n"
                    .as_ptr(),
            );
            (*l_tlm).m_is_invalid = 1;
            let mut j = 0;
            while j < (*l_tlm).m_entries_count {
                let l_tile_index_no = (*l_tile_part_infos.add(j as usize)).m_tile_index as u32;
                let l_tile_index = (*cstr_index).tile_index.add(l_tile_index_no as usize);
                (*l_tile_index).current_nb_tps = 0;
                opj_malloc::opj_free((*l_tile_index).tp_index as OpjStubField);
                (*l_tile_index).tp_index = core::ptr::null_mut();
                j += 1;
            }
            return;
        }
        i += 1;
    }

    let mut l_cur_offset = (*cstr_index).main_head_end;
    i = 0;
    while i < (*l_tlm).m_entries_count {
        let l_tile_index_no = (*l_tile_part_infos.add(i as usize)).m_tile_index as u32;
        let l_tile_index = (*cstr_index).tile_index.add(l_tile_index_no as usize);
        if (*l_tile_index).tp_index.is_null() {
            (*l_tile_index).tp_index = opj_malloc::opj_calloc(
                (*l_tile_index).current_nb_tps as usize,
                core::mem::size_of::<openjpeg::opj_tp_index>(),
            ) as *mut openjpeg::opj_tp_index;
            if (*l_tile_index).tp_index.is_null() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"opj_j2k_build_tp_index_from_tlm(): tile index allocation failed\n".as_ptr(),
                );
                (*l_tlm).m_is_invalid = 1;
                let mut j = 0;
                while j < (*l_tlm).m_entries_count {
                    let l_tile_index_no = (*l_tile_part_infos.add(j as usize)).m_tile_index as u32;
                    let l_tile_index = (*cstr_index).tile_index.add(l_tile_index_no as usize);
                    (*l_tile_index).current_nb_tps = 0;
                    opj_malloc::opj_free((*l_tile_index).tp_index as OpjStubField);
                    (*l_tile_index).tp_index = core::ptr::null_mut();
                    j += 1;
                }
                return;
            }
        }

        debug_assert!((*l_tile_index).nb_tps < (*l_tile_index).current_nb_tps);
        let tp_index = (*l_tile_index)
            .tp_index
            .add((*l_tile_index).nb_tps as usize);
        (*tp_index).start_pos = l_cur_offset;
        (*tp_index).end_pos = l_cur_offset + (*l_tile_part_infos.add(i as usize)).m_length as i64;
        (*l_tile_index).nb_tps = (*l_tile_index).nb_tps.wrapping_add(1);

        l_cur_offset += (*l_tile_part_infos.add(i as usize)).m_length as i64;
        i += 1;
    }
}

/// Original C function: `opj_j2k_read_header_procedure` (openjpeg/src/lib/openjp2/j2k.c:8974).
pub unsafe fn opj_j2k_read_header_procedure(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_current_marker = 0u32;
    let mut l_marker_size = 0u32;
    let mut l_marker_handler: *const opj_dec_memory_marker_handler = core::ptr::null();
    let mut l_has_siz = 0;
    let mut l_has_cod = 0;
    let mut l_has_qcd = 0;

    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_MHSOC;

    if opj_j2k_read_soc(
        p_j2k as OpjStubField,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Expected a SOC marker \n".as_ptr(),
        );
        return 0;
    }

    if cio::opj_stream_read_data(
        p_stream,
        (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
        2,
        p_manager,
    ) != 2
    {
        event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
        return 0;
    }

    cio::opj_read_bytes_be(
        (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
        &mut l_current_marker,
        2,
    );

    while l_current_marker != J2K_MS_SOT {
        if l_current_marker < 0xff00 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"A marker ID was expected (0xff--) instead of %.8x\n".as_ptr(),
            );
            return 0;
        }

        l_marker_handler = opj_j2k_get_marker_handler(l_current_marker);

        if (*l_marker_handler).id == J2K_MS_UNK {
            if opj_j2k_read_unk(p_j2k, p_stream, &mut l_current_marker, p_manager) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Unknown marker has been detected and generated error.\n".as_ptr(),
                );
                return 0;
            }

            if l_current_marker == J2K_MS_SOT {
                break;
            } else {
                l_marker_handler = opj_j2k_get_marker_handler(l_current_marker);
            }
        }

        if (*l_marker_handler).id == J2K_MS_SIZ {
            l_has_siz = 1;
        }
        if (*l_marker_handler).id == J2K_MS_COD {
            l_has_cod = 1;
        }
        if (*l_marker_handler).id == J2K_MS_QCD {
            l_has_qcd = 1;
        }

        if ((*p_j2k).m_specific_param.m_decoder.m_state & (*l_marker_handler).states) == 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Marker is not compliant with its position\n".as_ptr(),
            );
            return 0;
        }

        if cio::opj_stream_read_data(
            p_stream,
            (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
            2,
            p_manager,
        ) != 2
        {
            event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
            return 0;
        }

        cio::opj_read_bytes_be(
            (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
            &mut l_marker_size,
            2,
        );
        if l_marker_size < 2 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid marker size\n".as_ptr(),
            );
            return 0;
        }
        l_marker_size -= 2;

        if l_marker_size > (*p_j2k).m_specific_param.m_decoder.m_header_data_size {
            let new_header_data = opj_malloc::opj_realloc(
                (*p_j2k).m_specific_param.m_decoder.m_header_data as OpjStubField,
                l_marker_size as usize,
            ) as *mut u8;
            if new_header_data.is_null() {
                opj_malloc::opj_free(
                    (*p_j2k).m_specific_param.m_decoder.m_header_data as OpjStubField,
                );
                (*p_j2k).m_specific_param.m_decoder.m_header_data = core::ptr::null_mut();
                (*p_j2k).m_specific_param.m_decoder.m_header_data_size = 0;
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to read header\n".as_ptr(),
                );
                return 0;
            }
            (*p_j2k).m_specific_param.m_decoder.m_header_data =
                new_header_data as *mut core::ffi::c_void;
            (*p_j2k).m_specific_param.m_decoder.m_header_data_size = l_marker_size;
        }

        if cio::opj_stream_read_data(
            p_stream,
            (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
            l_marker_size as usize,
            p_manager,
        ) != l_marker_size as usize
        {
            event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
            return 0;
        }

        let handler: unsafe fn(OpjStubField, OpjStubField, u32, OpjStubField) -> i32 =
            core::mem::transmute((*l_marker_handler).handler.0);
        if handler(
            p_j2k as OpjStubField,
            (*p_j2k).m_specific_param.m_decoder.m_header_data as OpjStubField,
            l_marker_size,
            p_manager as OpjStubField,
        ) == 0
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Marker handler function failed to read the marker segment\n".as_ptr(),
            );
            return 0;
        }

        if opj_j2k_add_mhmarker(
            (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index,
            (*l_marker_handler).id,
            cio::opj_stream_tell(p_stream) - l_marker_size as i64 - 4,
            l_marker_size + 4,
        ) == 0
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Not enough memory to add mh marker\n".as_ptr(),
            );
            return 0;
        }

        if cio::opj_stream_read_data(
            p_stream,
            (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
            2,
            p_manager,
        ) != 2
        {
            event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
            return 0;
        }

        cio::opj_read_bytes_be(
            (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
            &mut l_current_marker,
            2,
        );
    }

    if l_has_siz == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"required SIZ marker not found in main header\n".as_ptr(),
        );
        return 0;
    }
    if l_has_cod == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"required COD marker not found in main header\n".as_ptr(),
        );
        return 0;
    }
    if l_has_qcd == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"required QCD marker not found in main header\n".as_ptr(),
        );
        return 0;
    }

    if opj_j2k_merge_ppm(&mut (*p_j2k).m_cp, p_manager) == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Failed to merge PPM data\n".as_ptr(),
        );
        return 0;
    }

    event::opj_event_msg(
        p_manager,
        event::EVT_INFO,
        c"Main header has been correctly decoded.\n".as_ptr(),
    );

    (*((*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index)).main_head_end =
        cio::opj_stream_tell(p_stream) - 2;

    opj_j2k_build_tp_index_from_tlm(p_j2k, p_manager);

    (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;

    1
}

/// Original C function: `opj_j2k_exec` (openjpeg/src/lib/openjp2/j2k.c:9162).
pub unsafe fn opj_j2k_exec(
    p_j2k: OpjStubField,
    p_procedure_list: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    assert!(p_procedure_list != 0);
    assert!(p_j2k != 0);
    assert!(p_stream != 0);
    assert!(p_manager != 0);

    let l_nb_proc = function_list::opj_procedure_list_get_nb_procedures(p_procedure_list);
    let mut l_procedure = function_list::opj_procedure_list_get_first_procedure(p_procedure_list)
        as *mut OpjStubField;
    let mut l_result = 1;
    let mut i = 0u32;

    while i < l_nb_proc {
        if l_result != 0 {
            let procedure: unsafe fn(OpjStubField, OpjStubField, OpjStubField) -> i32 =
                core::mem::transmute(*l_procedure);
            l_result = (procedure(p_j2k, p_stream, p_manager) != 0) as i32;
        }
        l_procedure = l_procedure.add(1);
        i += 1;
    }

    function_list::opj_procedure_list_clear(p_procedure_list);
    l_result
}

/// Original C function: `opj_j2k_copy_default_tcp_and_create_tcd` (openjpeg/src/lib/openjp2/j2k.c:9193).
pub unsafe fn opj_j2k_copy_default_tcp_and_create_tcd(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_stream;

    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let l_nb_tiles = (*p_j2k).m_cp.th.wrapping_mul((*p_j2k).m_cp.tw);
    let mut l_tcp = (*p_j2k).m_cp.tcps as *mut opj_tcp;
    let l_tccp_size = (*l_image).numcomps as usize * core::mem::size_of::<opj_tccp>();
    let l_default_tcp = (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp;
    let l_mct_size = (*l_image)
        .numcomps
        .wrapping_mul((*l_image).numcomps)
        .wrapping_mul(core::mem::size_of::<f32>() as u32);

    let mut i = 0;
    while i < l_nb_tiles {
        let l_current_tccp = (*l_tcp).tccps;
        core::ptr::copy_nonoverlapping(l_default_tcp, l_tcp, 1);

        (*l_tcp).cod = 0;
        (*l_tcp).ppt = 0;
        (*l_tcp).ppt_data = core::ptr::null_mut();
        (*l_tcp).m_current_tile_part_number = -1;
        (*l_tcp).m_mct_decoding_matrix = core::ptr::null_mut();
        (*l_tcp).m_nb_max_mct_records = 0;
        (*l_tcp).m_mct_records = core::ptr::null_mut();
        (*l_tcp).m_nb_max_mcc_records = 0;
        (*l_tcp).m_mcc_records = core::ptr::null_mut();
        (*l_tcp).tccps = l_current_tccp;

        if !(*l_default_tcp).m_mct_decoding_matrix.is_null() {
            (*l_tcp).m_mct_decoding_matrix =
                opj_malloc::opj_malloc(l_mct_size as usize) as *mut core::ffi::c_void;
            if (*l_tcp).m_mct_decoding_matrix.is_null() {
                return 0;
            }
            core::ptr::copy_nonoverlapping(
                (*l_default_tcp).m_mct_decoding_matrix as *const u8,
                (*l_tcp).m_mct_decoding_matrix as *mut u8,
                l_mct_size as usize,
            );
        }

        let l_mct_records_size = (*l_default_tcp)
            .m_nb_max_mct_records
            .wrapping_mul(core::mem::size_of::<opj_mct_data>() as u32);
        (*l_tcp).m_mct_records =
            opj_malloc::opj_malloc(l_mct_records_size as usize) as *mut core::ffi::c_void;
        if (*l_tcp).m_mct_records.is_null() {
            return 0;
        }
        core::ptr::copy_nonoverlapping(
            (*l_default_tcp).m_mct_records as *const opj_mct_data,
            (*l_tcp).m_mct_records as *mut opj_mct_data,
            (*l_default_tcp).m_nb_max_mct_records as usize,
        );

        let mut l_src_mct_rec = (*l_default_tcp).m_mct_records as *mut opj_mct_data;
        let mut l_dest_mct_rec = (*l_tcp).m_mct_records as *mut opj_mct_data;
        let mut j = 0;
        while j < (*l_default_tcp).m_nb_mct_records {
            if !(*l_src_mct_rec).m_data.is_null() {
                (*l_dest_mct_rec).m_data =
                    opj_malloc::opj_malloc((*l_src_mct_rec).m_data_size as usize)
                        as *mut core::ffi::c_void;
                if (*l_dest_mct_rec).m_data.is_null() {
                    return 0;
                }
                core::ptr::copy_nonoverlapping(
                    (*l_src_mct_rec).m_data as *const u8,
                    (*l_dest_mct_rec).m_data as *mut u8,
                    (*l_src_mct_rec).m_data_size as usize,
                );
            }

            l_src_mct_rec = l_src_mct_rec.add(1);
            l_dest_mct_rec = l_dest_mct_rec.add(1);
            (*l_tcp).m_nb_max_mct_records = (*l_tcp).m_nb_max_mct_records.wrapping_add(1);
            j += 1;
        }

        let l_mcc_records_size = (*l_default_tcp)
            .m_nb_max_mcc_records
            .wrapping_mul(core::mem::size_of::<opj_simple_mcc_decorrelation_data>() as u32);
        (*l_tcp).m_mcc_records =
            opj_malloc::opj_malloc(l_mcc_records_size as usize) as *mut core::ffi::c_void;
        if (*l_tcp).m_mcc_records.is_null() {
            return 0;
        }
        core::ptr::copy_nonoverlapping(
            (*l_default_tcp).m_mcc_records as *const opj_simple_mcc_decorrelation_data,
            (*l_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data,
            (*l_default_tcp).m_nb_max_mcc_records as usize,
        );
        (*l_tcp).m_nb_max_mcc_records = (*l_default_tcp).m_nb_max_mcc_records;

        let mut l_src_mcc_rec =
            (*l_default_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data;
        let mut l_dest_mcc_rec = (*l_tcp).m_mcc_records as *mut opj_simple_mcc_decorrelation_data;
        j = 0;
        while j < (*l_default_tcp).m_nb_max_mcc_records {
            if !(*l_src_mcc_rec).m_decorrelation_array.is_null() {
                let l_offset = ((*l_src_mcc_rec).m_decorrelation_array as *mut opj_mct_data)
                    .offset_from((*l_default_tcp).m_mct_records as *mut opj_mct_data)
                    as usize;
                (*l_dest_mcc_rec).m_decorrelation_array =
                    ((*l_tcp).m_mct_records as *mut opj_mct_data).add(l_offset)
                        as *mut core::ffi::c_void;
            }

            if !(*l_src_mcc_rec).m_offset_array.is_null() {
                let l_offset = ((*l_src_mcc_rec).m_offset_array as *mut opj_mct_data)
                    .offset_from((*l_default_tcp).m_mct_records as *mut opj_mct_data)
                    as usize;
                (*l_dest_mcc_rec).m_offset_array = ((*l_tcp).m_mct_records as *mut opj_mct_data)
                    .add(l_offset)
                    as *mut core::ffi::c_void;
            }

            l_src_mcc_rec = l_src_mcc_rec.add(1);
            l_dest_mcc_rec = l_dest_mcc_rec.add(1);
            j += 1;
        }

        core::ptr::copy_nonoverlapping(
            (*l_default_tcp).tccps as *const u8,
            l_current_tccp as *mut u8,
            l_tccp_size,
        );

        l_tcp = l_tcp.add(1);
        i += 1;
    }

    (*p_j2k).m_tcd = tcd::opj_tcd_create(1) as *mut core::ffi::c_void;
    if (*p_j2k).m_tcd.is_null() {
        return 0;
    }

    if tcd::opj_tcd_init(
        (*p_j2k).m_tcd as OpjStubField,
        l_image as OpjStubField,
        &mut (*p_j2k).m_cp as *mut opj_cp as OpjStubField,
        (*p_j2k).m_tp as OpjStubField,
    ) == 0
    {
        tcd::opj_tcd_destroy((*p_j2k).m_tcd as OpjStubField);
        (*p_j2k).m_tcd = core::ptr::null_mut();
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Cannot decode tile, memory error\n".as_ptr(),
        );
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_get_marker_handler` (openjpeg/src/lib/openjp2/j2k.c:9343).
pub unsafe fn opj_j2k_get_marker_handler(p_id: u32) -> *const opj_dec_memory_marker_handler {
    let mut e = J2K_MEMORY_MARKER_HANDLER_TAB.as_ptr();
    while (*e).id != 0 {
        if (*e).id == p_id {
            break;
        }
        e = e.add(1);
    }
    e
}

/// Original C function: `opj_j2k_destroy` (openjpeg/src/lib/openjp2/j2k.c:9355).
pub unsafe fn opj_j2k_destroy(p_j2k: *mut opj_j2k) {
    if p_j2k.is_null() {
        return;
    }

    if (*p_j2k).m_is_decoder != 0 {
        if !(*p_j2k).m_specific_param.m_decoder.m_default_tcp.is_null() {
            opj_j2k_tcp_destroy((*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp);
            opj_malloc::opj_free((*p_j2k).m_specific_param.m_decoder.m_default_tcp as OpjStubField);
            (*p_j2k).m_specific_param.m_decoder.m_default_tcp = core::ptr::null_mut();
        }

        if !(*p_j2k).m_specific_param.m_decoder.m_header_data.is_null() {
            opj_malloc::opj_free((*p_j2k).m_specific_param.m_decoder.m_header_data as OpjStubField);
            (*p_j2k).m_specific_param.m_decoder.m_header_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_decoder.m_header_data_size = 0;
        }

        opj_malloc::opj_free(
            (*p_j2k)
                .m_specific_param
                .m_decoder
                .m_comps_indices_to_decode as OpjStubField,
        );
        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_comps_indices_to_decode = core::ptr::null_mut();
        (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode = 0;

        opj_malloc::opj_free(
            (*p_j2k).m_specific_param.m_decoder.m_tlm.m_tile_part_infos as OpjStubField,
        );
        (*p_j2k).m_specific_param.m_decoder.m_tlm.m_tile_part_infos = core::ptr::null_mut();

        opj_malloc::opj_free(
            (*p_j2k)
                .m_specific_param
                .m_decoder
                .m_intersecting_tile_parts_offset as OpjStubField,
        );
        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_intersecting_tile_parts_offset = core::ptr::null_mut();
    } else {
        if !(*p_j2k)
            .m_specific_param
            .m_encoder
            .m_encoded_tile_data
            .is_null()
        {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_data = core::ptr::null_mut();
        }

        if !(*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_buffer
            .is_null()
        {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_tlm_sot_offsets_buffer as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_tlm_sot_offsets_buffer = core::ptr::null_mut();
            (*p_j2k)
                .m_specific_param
                .m_encoder
                .m_tlm_sot_offsets_current = core::ptr::null_mut();
        }

        if !(*p_j2k)
            .m_specific_param
            .m_encoder
            .m_header_tile_data
            .is_null()
        {
            opj_malloc::opj_free(
                (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
            );
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;
        }
    }

    tcd::opj_tcd_destroy((*p_j2k).m_tcd as OpjStubField);

    opj_j2k_cp_destroy(&mut (*p_j2k).m_cp);
    core::ptr::write_bytes(&mut (*p_j2k).m_cp, 0, 1);

    function_list::opj_procedure_list_destroy((*p_j2k).m_procedure_list as OpjStubField);
    (*p_j2k).m_procedure_list = core::ptr::null_mut();

    function_list::opj_procedure_list_destroy((*p_j2k).m_validation_list as OpjStubField);
    (*p_j2k).m_procedure_list = core::ptr::null_mut();

    j2k_destroy_cstr_index((*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index);
    (*p_j2k).cstr_index = core::ptr::null_mut();

    image::opj_image_destroy((*p_j2k).m_private_image as *mut openjpeg::opj_image);
    (*p_j2k).m_private_image = core::ptr::null_mut();

    image::opj_image_destroy((*p_j2k).m_output_image as *mut openjpeg::opj_image);
    (*p_j2k).m_output_image = core::ptr::null_mut();

    thread::opj_thread_pool_destroy((*p_j2k).m_tp as OpjStubField);
    (*p_j2k).m_tp = core::ptr::null_mut();

    opj_malloc::opj_free(p_j2k as OpjStubField);
}

/// Original C function: `j2k_destroy_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:9431).
pub unsafe fn j2k_destroy_cstr_index(p_cstr_ind: *mut openjpeg::opj_codestream_index) {
    if !p_cstr_ind.is_null() {
        if !(*p_cstr_ind).marker.is_null() {
            opj_malloc::opj_free((*p_cstr_ind).marker as OpjStubField);
            (*p_cstr_ind).marker = core::ptr::null_mut();
        }

        if !(*p_cstr_ind).tile_index.is_null() {
            for it_tile in 0..(*p_cstr_ind).nb_of_tiles {
                let tile_index = (*p_cstr_ind).tile_index.add(it_tile as usize);
                if !(*tile_index).packet_index.is_null() {
                    opj_malloc::opj_free((*tile_index).packet_index as OpjStubField);
                    (*tile_index).packet_index = core::ptr::null_mut();
                }
                if !(*tile_index).tp_index.is_null() {
                    opj_malloc::opj_free((*tile_index).tp_index as OpjStubField);
                    (*tile_index).tp_index = core::ptr::null_mut();
                }
                if !(*tile_index).marker.is_null() {
                    opj_malloc::opj_free((*tile_index).marker as OpjStubField);
                    (*tile_index).marker = core::ptr::null_mut();
                }
            }
            opj_malloc::opj_free((*p_cstr_ind).tile_index as OpjStubField);
            (*p_cstr_ind).tile_index = core::ptr::null_mut();
        }

        opj_malloc::opj_free(p_cstr_ind as OpjStubField);
    }
}

/// Original C function: `opj_j2k_tcp_destroy` (openjpeg/src/lib/openjp2/j2k.c:9470).
pub unsafe fn opj_j2k_tcp_destroy(p_tcp: *mut opj_tcp) {
    if p_tcp.is_null() {
        return;
    }

    if !(*p_tcp).ppt_markers.is_null() {
        let ppt_markers = (*p_tcp).ppt_markers as *mut opj_ppx_struct;
        for i in 0..(*p_tcp).ppt_markers_count {
            let marker = ppt_markers.add(i as usize);
            if !(*marker).m_data.is_null() {
                opj_malloc::opj_free((*marker).m_data as OpjStubField);
            }
        }
        (*p_tcp).ppt_markers_count = 0;
        opj_malloc::opj_free((*p_tcp).ppt_markers as OpjStubField);
        (*p_tcp).ppt_markers = core::ptr::null_mut();
    }

    if !(*p_tcp).ppt_buffer.is_null() {
        opj_malloc::opj_free((*p_tcp).ppt_buffer as OpjStubField);
        (*p_tcp).ppt_buffer = core::ptr::null_mut();
    }

    if !(*p_tcp).tccps.is_null() {
        opj_malloc::opj_free((*p_tcp).tccps as OpjStubField);
        (*p_tcp).tccps = core::ptr::null_mut();
    }

    if !(*p_tcp).m_mct_coding_matrix.is_null() {
        opj_malloc::opj_free((*p_tcp).m_mct_coding_matrix as OpjStubField);
        (*p_tcp).m_mct_coding_matrix = core::ptr::null_mut();
    }

    if !(*p_tcp).m_mct_decoding_matrix.is_null() {
        opj_malloc::opj_free((*p_tcp).m_mct_decoding_matrix as OpjStubField);
        (*p_tcp).m_mct_decoding_matrix = core::ptr::null_mut();
    }

    if !(*p_tcp).m_mcc_records.is_null() {
        opj_malloc::opj_free((*p_tcp).m_mcc_records as OpjStubField);
        (*p_tcp).m_mcc_records = core::ptr::null_mut();
        (*p_tcp).m_nb_max_mcc_records = 0;
        (*p_tcp).m_nb_mcc_records = 0;
    }

    if !(*p_tcp).m_mct_records.is_null() {
        let mut l_mct_data = (*p_tcp).m_mct_records as *mut opj_mct_data;
        for _ in 0..(*p_tcp).m_nb_mct_records {
            if !(*l_mct_data).m_data.is_null() {
                opj_malloc::opj_free((*l_mct_data).m_data as OpjStubField);
                (*l_mct_data).m_data = core::ptr::null_mut();
            }
            l_mct_data = l_mct_data.add(1);
        }

        opj_malloc::opj_free((*p_tcp).m_mct_records as OpjStubField);
        (*p_tcp).m_mct_records = core::ptr::null_mut();
    }

    if !(*p_tcp).mct_norms.is_null() {
        opj_malloc::opj_free((*p_tcp).mct_norms as OpjStubField);
        (*p_tcp).mct_norms = core::ptr::null_mut();
    }

    opj_j2k_tcp_data_destroy(p_tcp);
}

/// Original C function: `opj_j2k_tcp_data_destroy` (openjpeg/src/lib/openjp2/j2k.c:9541).
pub unsafe fn opj_j2k_tcp_data_destroy(p_tcp: *mut opj_tcp) {
    if !(*p_tcp).m_data.is_null() {
        opj_malloc::opj_free((*p_tcp).m_data as OpjStubField);
        (*p_tcp).m_data = core::ptr::null_mut();
        (*p_tcp).m_data_size = 0;
    }
}

/// Original C function: `opj_j2k_cp_destroy` (openjpeg/src/lib/openjp2/j2k.c:9550).
pub unsafe fn opj_j2k_cp_destroy(p_cp: *mut opj_cp) {
    if p_cp.is_null() {
        return;
    }

    if !(*p_cp).tcps.is_null() {
        let mut l_current_tile = (*p_cp).tcps as *mut opj_tcp;
        let l_nb_tiles = (*p_cp).th.wrapping_mul((*p_cp).tw);
        for _ in 0..l_nb_tiles {
            opj_j2k_tcp_destroy(l_current_tile);
            l_current_tile = l_current_tile.add(1);
        }
        opj_malloc::opj_free((*p_cp).tcps as OpjStubField);
        (*p_cp).tcps = core::ptr::null_mut();
    }

    if !(*p_cp).ppm_markers.is_null() {
        let ppm_markers = (*p_cp).ppm_markers as *mut opj_ppx_struct;
        for i in 0..(*p_cp).ppm_markers_count {
            let marker = ppm_markers.add(i as usize);
            if !(*marker).m_data.is_null() {
                opj_malloc::opj_free((*marker).m_data as OpjStubField);
            }
        }
        (*p_cp).ppm_markers_count = 0;
        opj_malloc::opj_free((*p_cp).ppm_markers as OpjStubField);
        (*p_cp).ppm_markers = core::ptr::null_mut();
    }

    opj_malloc::opj_free((*p_cp).ppm_buffer as OpjStubField);
    (*p_cp).ppm_buffer = core::ptr::null_mut();
    (*p_cp).ppm_data = core::ptr::null_mut();

    opj_malloc::opj_free((*p_cp).comment as OpjStubField);
    (*p_cp).comment = core::ptr::null_mut();

    if (*p_cp).m_is_decoder == 0 {
        opj_malloc::opj_free((*p_cp).m_specific_param.m_enc.m_matrice as OpjStubField);
        (*p_cp).m_specific_param.m_enc.m_matrice = core::ptr::null_mut();
    }
}

/// Original C function: `opj_j2k_need_nb_tile_parts_correction` (openjpeg/src/lib/openjp2/j2k.c:9593).
pub unsafe fn opj_j2k_need_nb_tile_parts_correction(
    p_stream: OpjStubField,
    tile_no: u32,
    p_correction_needed: *mut i32,
    p_manager: OpjStubField,
) -> i32 {
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_header_data = [0u8; 10];
    let mut l_current_marker = 0u32;
    let mut l_marker_size = 0u32;
    let mut l_tile_no = 0u32;
    let mut l_tot_len = 0u32;
    let mut l_current_part = 0u32;
    let mut l_num_parts = 0u32;

    *p_correction_needed = 0;

    if cio::opj_stream_has_seek(p_stream) == 0 {
        return 1;
    }

    let l_stream_pos_backup = cio::opj_stream_tell(p_stream);
    if l_stream_pos_backup == -1 {
        return 1;
    }

    loop {
        if cio::opj_stream_read_data(p_stream, l_header_data.as_mut_ptr(), 2, p_manager) != 2 {
            if cio::opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
                return 0;
            }
            return 1;
        }

        cio::opj_read_bytes_be(l_header_data.as_mut_ptr(), &mut l_current_marker, 2);

        if l_current_marker != J2K_MS_SOT {
            if cio::opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
                return 0;
            }
            return 1;
        }

        if cio::opj_stream_read_data(p_stream, l_header_data.as_mut_ptr(), 2, p_manager) != 2 {
            event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
            return 0;
        }

        cio::opj_read_bytes_be(l_header_data.as_mut_ptr(), &mut l_marker_size, 2);

        if l_marker_size != 10 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Inconsistent marker size\n".as_ptr(),
            );
            return 0;
        }
        l_marker_size = l_marker_size.wrapping_sub(2);

        if cio::opj_stream_read_data(
            p_stream,
            l_header_data.as_mut_ptr(),
            l_marker_size as usize,
            p_manager,
        ) != l_marker_size as usize
        {
            event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
            return 0;
        }

        if opj_j2k_get_sot_values(
            l_header_data.as_mut_ptr(),
            l_marker_size,
            &mut l_tile_no,
            &mut l_tot_len,
            &mut l_current_part,
            &mut l_num_parts,
            p_manager,
        ) == 0
        {
            return 0;
        }

        if l_tile_no == tile_no {
            break;
        }

        if l_tot_len < 14 {
            if cio::opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
                return 0;
            }
            return 1;
        }
        l_tot_len = l_tot_len.wrapping_sub(12);
        if cio::opj_stream_skip(p_stream, l_tot_len as i64, p_manager) != l_tot_len as i64 {
            if cio::opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
                return 0;
            }
            return 1;
        }
    }

    if l_current_part == l_num_parts {
        *p_correction_needed = 1;
    }

    if cio::opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_tile_header` (openjpeg/src/lib/openjp2/j2k.c:9701).
pub unsafe fn opj_j2k_read_tile_header(
    p_j2k: OpjStubField,
    p_tile_index: OpjStubField,
    p_data_size: OpjStubField,
    p_tile_x0: OpjStubField,
    p_tile_y0: OpjStubField,
    p_tile_x1: OpjStubField,
    p_tile_y1: OpjStubField,
    p_nb_comps: OpjStubField,
    p_go_on: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_tile_index = p_tile_index as *mut u32;
    let p_data_size = p_data_size as *mut u32;
    let p_tile_x0 = p_tile_x0 as *mut i32;
    let p_tile_y0 = p_tile_y0 as *mut i32;
    let p_tile_x1 = p_tile_x1 as *mut i32;
    let p_tile_y1 = p_tile_y1 as *mut i32;
    let p_nb_comps = p_nb_comps as *mut u32;
    let p_go_on = p_go_on as *mut i32;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_current_marker = J2K_MS_SOT;
    let mut l_marker_size = 0u32;
    let mut l_marker_handler: *const opj_dec_memory_marker_handler = core::ptr::null();
    let mut l_tcp: *mut opj_tcp = core::ptr::null_mut();
    let l_nb_tiles = (*p_j2k).m_cp.tw.wrapping_mul((*p_j2k).m_cp.th);

    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_EOC {
        l_current_marker = J2K_MS_EOC;
    } else if (*p_j2k).m_specific_param.m_decoder.m_state != J2K_STATE_TPHSOT {
        return 0;
    }

    while (*p_j2k).m_specific_param.m_decoder.m_can_decode == 0 && l_current_marker != J2K_MS_EOC {
        if (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_num_intersecting_tile_parts
            > 0
            && (*p_j2k)
                .m_specific_param
                .m_decoder
                .m_idx_intersecting_tile_parts
                < (*p_j2k)
                    .m_specific_param
                    .m_decoder
                    .m_num_intersecting_tile_parts
        {
            let next_tp_sot_pos = *((*p_j2k)
                .m_specific_param
                .m_decoder
                .m_intersecting_tile_parts_offset as *mut i64)
                .add(
                    (*p_j2k)
                        .m_specific_param
                        .m_decoder
                        .m_idx_intersecting_tile_parts as usize,
                );
            (*p_j2k)
                .m_specific_param
                .m_decoder
                .m_idx_intersecting_tile_parts += 1;
            if cio::opj_stream_read_seek(p_stream, next_tp_sot_pos, p_manager) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Problem with seek function\n".as_ptr(),
                );
                return 0;
            }
            if cio::opj_stream_read_data(
                p_stream,
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                2,
                p_manager,
            ) != 2
            {
                event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
                return 0;
            }
            cio::opj_read_bytes_be(
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                &mut l_current_marker,
                2,
            );
            if l_current_marker != J2K_MS_SOT {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Did not get expected SOT marker\n".as_ptr(),
                );
                return 0;
            }
        }

        while l_current_marker != J2K_MS_SOD {
            if cio::opj_stream_get_number_byte_left(p_stream) == 0 {
                (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                break;
            }

            if cio::opj_stream_read_data(
                p_stream,
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                2,
                p_manager,
            ) != 2
            {
                event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
                return 0;
            }
            cio::opj_read_bytes_be(
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                &mut l_marker_size,
                2,
            );
            if l_marker_size < 2 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Inconsistent marker size\n".as_ptr(),
                );
                return 0;
            }

            if l_current_marker == 0x8080 && cio::opj_stream_get_number_byte_left(p_stream) == 0 {
                (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                break;
            }

            if ((*p_j2k).m_specific_param.m_decoder.m_state & J2K_STATE_TPH) != 0
                && (*p_j2k).m_specific_param.m_decoder.m_sot_length != 0
            {
                if (*p_j2k).m_specific_param.m_decoder.m_sot_length < l_marker_size + 2 {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Sot length is less than marker size + marker ID\n".as_ptr(),
                    );
                    return 0;
                }
                (*p_j2k).m_specific_param.m_decoder.m_sot_length -= l_marker_size + 2;
            }
            l_marker_size -= 2;

            l_marker_handler = opj_j2k_get_marker_handler(l_current_marker);
            if ((*p_j2k).m_specific_param.m_decoder.m_state & (*l_marker_handler).states) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Marker is not compliant with its position\n".as_ptr(),
                );
                return 0;
            }

            if l_marker_size > (*p_j2k).m_specific_param.m_decoder.m_header_data_size {
                if l_marker_size as i64 > cio::opj_stream_get_number_byte_left(p_stream) {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Marker size inconsistent with stream length\n".as_ptr(),
                    );
                    return 0;
                }
                let new_header_data = opj_malloc::opj_realloc(
                    (*p_j2k).m_specific_param.m_decoder.m_header_data as OpjStubField,
                    l_marker_size as usize,
                ) as *mut u8;
                if new_header_data.is_null() {
                    opj_malloc::opj_free(
                        (*p_j2k).m_specific_param.m_decoder.m_header_data as OpjStubField,
                    );
                    (*p_j2k).m_specific_param.m_decoder.m_header_data = core::ptr::null_mut();
                    (*p_j2k).m_specific_param.m_decoder.m_header_data_size = 0;
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Not enough memory to read header\n".as_ptr(),
                    );
                    return 0;
                }
                (*p_j2k).m_specific_param.m_decoder.m_header_data =
                    new_header_data as *mut core::ffi::c_void;
                (*p_j2k).m_specific_param.m_decoder.m_header_data_size = l_marker_size;
            }

            if cio::opj_stream_read_data(
                p_stream,
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                l_marker_size as usize,
                p_manager,
            ) != l_marker_size as usize
            {
                event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
                return 0;
            }

            if (*l_marker_handler).handler.0.is_null() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not sure how that happened.\n".as_ptr(),
                );
                return 0;
            }
            let handler: unsafe fn(OpjStubField, OpjStubField, u32, OpjStubField) -> i32 =
                core::mem::transmute((*l_marker_handler).handler.0);
            if handler(
                p_j2k as OpjStubField,
                (*p_j2k).m_specific_param.m_decoder.m_header_data as OpjStubField,
                l_marker_size,
                p_manager as OpjStubField,
            ) == 0
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Fail to read the current marker segment\n".as_ptr(),
                );
                return 0;
            }

            if opj_j2k_add_tlmarker(
                (*p_j2k).m_current_tile_number,
                (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index,
                (*l_marker_handler).id,
                cio::opj_stream_tell(p_stream) - l_marker_size as i64 - 4,
                l_marker_size + 4,
            ) == 0
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Not enough memory to add tl marker\n".as_ptr(),
                );
                return 0;
            }

            if (*l_marker_handler).id == J2K_MS_SOT {
                let sot_pos = cio::opj_stream_tell(p_stream) - l_marker_size as i64 - 4;
                if sot_pos > (*p_j2k).m_specific_param.m_decoder.m_last_sot_read_pos {
                    (*p_j2k).m_specific_param.m_decoder.m_last_sot_read_pos = sot_pos;
                }
            }

            if (*p_j2k).m_specific_param.m_decoder.m_skip_data != 0 {
                if cio::opj_stream_skip(
                    p_stream,
                    (*p_j2k).m_specific_param.m_decoder.m_sot_length as i64,
                    p_manager,
                ) != (*p_j2k).m_specific_param.m_decoder.m_sot_length as i64
                {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Stream too short\n".as_ptr(),
                    );
                    return 0;
                }
                l_current_marker = J2K_MS_SOD;
            } else {
                if cio::opj_stream_read_data(
                    p_stream,
                    (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                    2,
                    p_manager,
                ) != 2
                {
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Stream too short\n".as_ptr(),
                    );
                    return 0;
                }
                cio::opj_read_bytes_be(
                    (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                    &mut l_current_marker,
                    2,
                );
            }
        }

        if cio::opj_stream_get_number_byte_left(p_stream) == 0
            && (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_NEOC
        {
            break;
        }

        if (*p_j2k).m_specific_param.m_decoder.m_skip_data == 0 {
            if opj_j2k_read_sod(
                p_j2k as OpjStubField,
                p_stream as OpjStubField,
                p_manager as OpjStubField,
            ) == 0
            {
                return 0;
            }

            if (*p_j2k).m_specific_param.m_decoder.m_can_decode == 0
                && (*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec >= 0
                && (*p_j2k).m_current_tile_number
                    == (*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec as u32
                && (*p_j2k).m_specific_param.m_decoder.m_tlm.m_is_invalid == 0
                && cio::opj_stream_has_seek(p_stream) != 0
            {
                l_tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp)
                    .add((*p_j2k).m_current_tile_number as usize);
                let tile_index = (*((*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index))
                    .tile_index
                    .add((*p_j2k).m_current_tile_number as usize);
                if (*l_tcp).m_nb_tile_parts == (*tile_index).nb_tps
                    && ((*l_tcp).m_current_tile_part_number as u32) + 1 < (*l_tcp).m_nb_tile_parts
                {
                    let next_tp_sot_pos = (*(*tile_index)
                        .tp_index
                        .add(((*l_tcp).m_current_tile_part_number + 1) as usize))
                    .start_pos;
                    if next_tp_sot_pos != cio::opj_stream_tell(p_stream)
                        && cio::opj_stream_read_seek(p_stream, next_tp_sot_pos, p_manager) == 0
                    {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"Problem with seek function\n".as_ptr(),
                        );
                        return 0;
                    }
                    if cio::opj_stream_read_data(
                        p_stream,
                        (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                        2,
                        p_manager,
                    ) != 2
                    {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"Stream too short\n".as_ptr(),
                        );
                        return 0;
                    }
                    cio::opj_read_bytes_be(
                        (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                        &mut l_current_marker,
                        2,
                    );
                    if l_current_marker != J2K_MS_SOT {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"Did not get expected SOT marker\n".as_ptr(),
                        );
                        return 0;
                    }
                    continue;
                }
            }

            if (*p_j2k).m_specific_param.m_decoder.m_can_decode != 0
                && (*p_j2k)
                    .m_specific_param
                    .m_decoder
                    .m_nb_tile_parts_correction_checked
                    == 0
            {
                let mut l_correction_needed = 0i32;
                (*p_j2k)
                    .m_specific_param
                    .m_decoder
                    .m_nb_tile_parts_correction_checked = 1;
                let tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp)
                    .add((*p_j2k).m_current_tile_number as usize);
                if (*tcp).m_nb_tile_parts != 1 {
                    if opj_j2k_need_nb_tile_parts_correction(
                        p_stream as OpjStubField,
                        (*p_j2k).m_current_tile_number,
                        &mut l_correction_needed,
                        p_manager as OpjStubField,
                    ) == 0
                    {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_ERROR,
                            c"opj_j2k_apply_nb_tile_parts_correction error\n".as_ptr(),
                        );
                        return 0;
                    }
                }
                if l_correction_needed != 0 {
                    (*p_j2k).m_specific_param.m_decoder.m_can_decode = 0;
                    (*p_j2k)
                        .m_specific_param
                        .m_decoder
                        .m_nb_tile_parts_correction = 1;
                    let mut l_tile_no = 0u32;
                    while l_tile_no < l_nb_tiles {
                        let tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add(l_tile_no as usize);
                        if (*tcp).m_nb_tile_parts != 0 {
                            (*tcp).m_nb_tile_parts += 1;
                        }
                        l_tile_no += 1;
                    }
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_WARNING,
                        c"Non conformant codestream TPsot==TNsot.\n".as_ptr(),
                    );
                }
            }
        } else {
            (*p_j2k).m_specific_param.m_decoder.m_skip_data = 0;
            (*p_j2k).m_specific_param.m_decoder.m_can_decode = 0;
            (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
        }

        if (*p_j2k).m_specific_param.m_decoder.m_can_decode == 0 {
            if cio::opj_stream_read_data(
                p_stream,
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                2,
                p_manager,
            ) != 2
            {
                if (*p_j2k).m_current_tile_number + 1 == l_nb_tiles {
                    let mut l_tile_no = 0u32;
                    while l_tile_no < l_nb_tiles {
                        let tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add(l_tile_no as usize);
                        if (*tcp).m_current_tile_part_number == 0 && (*tcp).m_nb_tile_parts == 0 {
                            break;
                        }
                        l_tile_no += 1;
                    }
                    if l_tile_no < l_nb_tiles {
                        event::opj_event_msg(
                            p_manager,
                            event::EVT_INFO,
                            c"Tile has TPsot == 0 and TNsot == 0, but no other tile-parts were found. EOC is also missing.\n".as_ptr(),
                        );
                        (*p_j2k).m_current_tile_number = l_tile_no;
                        l_current_marker = J2K_MS_EOC;
                        (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
                        break;
                    }
                }
                event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
                return 0;
            }
            cio::opj_read_bytes_be(
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                &mut l_current_marker,
                2,
            );
        }
    }

    if l_current_marker == J2K_MS_EOC
        && (*p_j2k).m_specific_param.m_decoder.m_state != J2K_STATE_EOC
    {
        (*p_j2k).m_current_tile_number = 0;
        (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
    }

    if (*p_j2k).m_specific_param.m_decoder.m_can_decode == 0 {
        l_tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
        while (*p_j2k).m_current_tile_number < l_nb_tiles && (*l_tcp).m_data.is_null() {
            (*p_j2k).m_current_tile_number += 1;
            l_tcp = l_tcp.add(1);
        }
        if (*p_j2k).m_current_tile_number == l_nb_tiles {
            *p_go_on = 0;
            return 1;
        }
    }

    if opj_j2k_merge_ppt(
        ((*p_j2k).m_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize),
        p_manager,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Failed to merge PPT data\n".as_ptr(),
        );
        return 0;
    }

    if tcd::opj_tcd_init_decode_tile(
        (*p_j2k).m_tcd as OpjStubField,
        (*p_j2k).m_current_tile_number,
        p_manager as OpjStubField,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Cannot decode tile, memory error\n".as_ptr(),
        );
        return 0;
    }

    event::opj_event_msg(
        p_manager,
        event::EVT_INFO,
        c"Header of tile has been read.\n".as_ptr(),
    );

    *p_tile_index = (*p_j2k).m_current_tile_number;
    *p_go_on = 1;
    if !p_data_size.is_null() {
        *p_data_size = tcd::opj_tcd_get_decoded_tile_size((*p_j2k).m_tcd as OpjStubField, 0);
        if *p_data_size == u32::MAX {
            return 0;
        }
    }

    let l_tcd = (*p_j2k).m_tcd as *mut tcd::opj_tcd;
    let l_tile = (*(*l_tcd).tcd_image).tiles;
    *p_tile_x0 = (*l_tile).x0;
    *p_tile_y0 = (*l_tile).y0;
    *p_tile_x1 = (*l_tile).x1;
    *p_tile_y1 = (*l_tile).y1;
    *p_nb_comps = (*l_tile).numcomps;

    (*p_j2k).m_specific_param.m_decoder.m_state |= J2K_STATE_DATA;

    1
}

/// Original C function: `opj_j2k_decode_tile` (openjpeg/src/lib/openjp2/j2k.c:10113).
pub unsafe fn opj_j2k_decode_tile(
    p_j2k: OpjStubField,
    p_tile_index: u32,
    p_data: OpjStubField,
    p_data_size: u32,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_data = p_data as *mut u8;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_current_marker = 0u32;
    let mut l_data = [0u8; 2];

    assert!(!p_stream.is_null());
    assert!(!p_j2k.is_null());
    assert!(!p_manager.is_null());

    if ((*p_j2k).m_specific_param.m_decoder.m_state & J2K_STATE_DATA) == 0
        || p_tile_index != (*p_j2k).m_current_tile_number
    {
        return 0;
    }

    let l_tcp = ((*p_j2k).m_cp.tcps as *mut opj_tcp).add(p_tile_index as usize);
    if (*l_tcp).m_data.is_null() {
        opj_j2k_tcp_destroy(l_tcp);
        return 0;
    }

    let l_image_for_bounds = if !(*p_j2k).m_output_image.is_null() {
        (*p_j2k).m_output_image
    } else {
        (*p_j2k).m_private_image
    } as *mut openjpeg::opj_image;

    if tcd::opj_tcd_decode_tile(
        (*p_j2k).m_tcd as OpjStubField,
        (*l_image_for_bounds).x0,
        (*l_image_for_bounds).y0,
        (*l_image_for_bounds).x1,
        (*l_image_for_bounds).y1,
        (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode,
        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_comps_indices_to_decode as OpjStubField,
        (*l_tcp).m_data as OpjStubField,
        (*l_tcp).m_data_size,
        p_tile_index,
        (*p_j2k).cstr_index as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        opj_j2k_tcp_destroy(l_tcp);
        (*p_j2k).m_specific_param.m_decoder.m_state |= J2K_DEC_STATE_ERR;
        event::opj_event_msg(p_manager, event::EVT_ERROR, c"Failed to decode.\n".as_ptr());
        return 0;
    }

    if !p_data.is_null() {
        if tcd::opj_tcd_update_tile_data(
            (*p_j2k).m_tcd as OpjStubField,
            p_data as OpjStubField,
            p_data_size,
        ) == 0
        {
            return 0;
        }

        opj_j2k_tcp_data_destroy(l_tcp);
    }

    (*p_j2k).m_specific_param.m_decoder.m_can_decode = 0;
    (*p_j2k).m_specific_param.m_decoder.m_state &= !J2K_STATE_DATA;

    if cio::opj_stream_get_number_byte_left(p_stream) == 0
        && (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_NEOC
    {
        return 1;
    }

    if (*p_j2k).m_specific_param.m_decoder.m_state != J2K_STATE_EOC {
        if cio::opj_stream_read_data(p_stream, l_data.as_mut_ptr(), 2, p_manager) != 2 {
            event::opj_event_msg(
                p_manager,
                if (*p_j2k).m_cp.strict != 0 {
                    event::EVT_ERROR
                } else {
                    event::EVT_WARNING
                },
                c"Stream too short\n".as_ptr(),
            );
            return if (*p_j2k).m_cp.strict != 0 { 0 } else { 1 };
        }
        cio::opj_read_bytes_be(l_data.as_ptr(), &mut l_current_marker, 2);

        if l_current_marker == J2K_MS_EOC {
            (*p_j2k).m_current_tile_number = 0;
            (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
        } else if l_current_marker != J2K_MS_SOT {
            if cio::opj_stream_get_number_byte_left(p_stream) == 0 {
                (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"Stream does not end with EOC\n".as_ptr(),
                );
                return 1;
            }
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Stream too short, expected SOT\n".as_ptr(),
            );
            return 0;
        }
    }

    1
}

/// Original C function: `opj_j2k_update_image_data` (openjpeg/src/lib/openjp2/j2k.c:10213).
pub unsafe fn opj_j2k_update_image_data(p_tcd: OpjStubField, p_output_image: OpjStubField) -> i32 {
    let p_tcd = p_tcd as *mut tcd::opj_tcd;
    let p_output_image = p_output_image as *mut openjpeg::opj_image;
    let mut l_tilec = (*(*(*p_tcd).tcd_image).tiles).comps;
    let l_image_src = (*p_tcd).image;
    let mut l_img_comp_src = (*l_image_src).comps as *mut openjpeg::opj_image_comp;
    let mut l_img_comp_dest = (*p_output_image).comps as *mut openjpeg::opj_image_comp;

    for _i in 0..(*l_image_src).numcomps {
        (*l_img_comp_dest).resno_decoded = (*l_img_comp_src).resno_decoded;

        let l_res = (*l_tilec)
            .resolutions
            .add((*l_img_comp_src).resno_decoded as usize);
        let (res_x0, res_y0, res_x1, res_y1, src_data_stride, p_src_data) =
            if (*p_tcd).whole_tile_decoding != 0 {
                let l_min_res = (*l_tilec)
                    .resolutions
                    .add(((*l_tilec).minimum_num_resolutions - 1) as usize);
                (
                    (*l_res).x0,
                    (*l_res).y0,
                    (*l_res).x1,
                    (*l_res).y1,
                    ((*l_min_res).x1 - (*l_min_res).x0) as u32,
                    (*l_tilec).data as *const i32,
                )
            } else {
                (
                    (*l_res).win_x0 as i32,
                    (*l_res).win_y0 as i32,
                    (*l_res).win_x1 as i32,
                    (*l_res).win_y1 as i32,
                    (*l_res).win_x1 - (*l_res).win_x0,
                    (*l_tilec).data_win as *const i32,
                )
            };

        if p_src_data.is_null() {
            l_img_comp_dest = l_img_comp_dest.add(1);
            l_img_comp_src = l_img_comp_src.add(1);
            l_tilec = l_tilec.add(1);
            continue;
        }

        let l_width_src = (res_x1 - res_x0) as u32;
        let l_height_src = (res_y1 - res_y0) as u32;

        let l_x0_dest =
            opj_intmath::opj_uint_ceildivpow2((*l_img_comp_dest).x0, (*l_img_comp_dest).factor);
        let l_y0_dest =
            opj_intmath::opj_uint_ceildivpow2((*l_img_comp_dest).y0, (*l_img_comp_dest).factor);
        let l_x1_dest = l_x0_dest.wrapping_add((*l_img_comp_dest).w);
        let l_y1_dest = l_y0_dest.wrapping_add((*l_img_comp_dest).h);

        let (l_start_x_dest, l_width_dest, l_offset_x0_src, l_offset_x1_src) =
            if l_x0_dest < res_x0 as u32 {
                let l_start_x_dest = (res_x0 as u32).wrapping_sub(l_x0_dest);
                if l_x1_dest >= res_x1 as u32 {
                    (l_start_x_dest, l_width_src, 0, 0)
                } else {
                    let l_width_dest = l_x1_dest.wrapping_sub(res_x0 as u32);
                    (
                        l_start_x_dest,
                        l_width_dest,
                        0,
                        (l_width_src.wrapping_sub(l_width_dest)) as i32,
                    )
                }
            } else {
                let l_offset_x0_src = l_x0_dest as i32 - res_x0;
                if l_x1_dest >= res_x1 as u32 {
                    (
                        0,
                        l_width_src.wrapping_sub(l_offset_x0_src as u32),
                        l_offset_x0_src,
                        0,
                    )
                } else {
                    (
                        0,
                        (*l_img_comp_dest).w,
                        l_offset_x0_src,
                        res_x1 - l_x1_dest as i32,
                    )
                }
            };

        let (l_start_y_dest, l_height_dest, l_offset_y0_src, l_offset_y1_src) =
            if l_y0_dest < res_y0 as u32 {
                let l_start_y_dest = (res_y0 as u32).wrapping_sub(l_y0_dest);
                if l_y1_dest >= res_y1 as u32 {
                    (l_start_y_dest, l_height_src, 0, 0)
                } else {
                    let l_height_dest = l_y1_dest.wrapping_sub(res_y0 as u32);
                    (
                        l_start_y_dest,
                        l_height_dest,
                        0,
                        (l_height_src.wrapping_sub(l_height_dest)) as i32,
                    )
                }
            } else {
                let l_offset_y0_src = l_y0_dest as i32 - res_y0;
                if l_y1_dest >= res_y1 as u32 {
                    (
                        0,
                        l_height_src.wrapping_sub(l_offset_y0_src as u32),
                        l_offset_y0_src,
                        0,
                    )
                } else {
                    (
                        0,
                        (*l_img_comp_dest).h,
                        l_offset_y0_src,
                        res_y1 - l_y1_dest as i32,
                    )
                }
            };

        if l_offset_x0_src < 0 || l_offset_y0_src < 0 || l_offset_x1_src < 0 || l_offset_y1_src < 0
        {
            return 0;
        }
        if (l_width_dest as i32) < 0 || (l_height_dest as i32) < 0 {
            return 0;
        }

        let l_start_offset_src = l_offset_x0_src as usize
            + (l_offset_y0_src as usize).wrapping_mul(src_data_stride as usize);
        let l_start_offset_dest = l_start_x_dest as usize
            + (l_start_y_dest as usize).wrapping_mul((*l_img_comp_dest).w as usize);

        if (*l_img_comp_dest).data.is_null()
            && l_start_offset_src == 0
            && l_start_offset_dest == 0
            && src_data_stride == (*l_img_comp_dest).w
            && l_width_dest == (*l_img_comp_dest).w
            && l_height_dest == (*l_img_comp_dest).h
        {
            if (*p_tcd).whole_tile_decoding != 0 {
                (*l_img_comp_dest).data = (*l_tilec).data as *mut core::ffi::c_void;
                (*l_tilec).data = core::ptr::null_mut();
            } else {
                (*l_img_comp_dest).data = (*l_tilec).data_win as *mut core::ffi::c_void;
                (*l_tilec).data_win = core::ptr::null_mut();
            }

            l_img_comp_dest = l_img_comp_dest.add(1);
            l_img_comp_src = l_img_comp_src.add(1);
            l_tilec = l_tilec.add(1);
            continue;
        } else if (*l_img_comp_dest).data.is_null() {
            let l_width = (*l_img_comp_dest).w as usize;
            let l_height = (*l_img_comp_dest).h as usize;
            if l_height == 0
                || l_width > usize::MAX / l_height
                || l_width.wrapping_mul(l_height) > usize::MAX / core::mem::size_of::<i32>()
            {
                return 0;
            }

            let l_data_size = l_width
                .wrapping_mul(l_height)
                .wrapping_mul(core::mem::size_of::<i32>());
            (*l_img_comp_dest).data = openjpeg::opj_image_data_alloc(l_data_size);
            if (*l_img_comp_dest).data.is_null() {
                return 0;
            }

            if (*l_img_comp_dest).w != l_width_dest || (*l_img_comp_dest).h != l_height_dest {
                core::ptr::write_bytes((*l_img_comp_dest).data as *mut u8, 0, l_data_size);
            }
        }

        let mut l_dest_ptr = ((*l_img_comp_dest).data as *mut i32).add(l_start_offset_dest);
        let mut l_src_ptr = p_src_data.add(l_start_offset_src);
        for _j in 0..l_height_dest {
            core::ptr::copy_nonoverlapping(l_src_ptr, l_dest_ptr, l_width_dest as usize);
            l_dest_ptr = l_dest_ptr.add((*l_img_comp_dest).w as usize);
            l_src_ptr = l_src_ptr.add(src_data_stride as usize);
        }

        l_img_comp_dest = l_img_comp_dest.add(1);
        l_img_comp_src = l_img_comp_src.add(1);
        l_tilec = l_tilec.add(1);
    }

    1
}

/// Original C function: `opj_j2k_update_image_dimensions` (openjpeg/src/lib/openjp2/j2k.c:10430).
pub unsafe fn opj_j2k_update_image_dimensions(
    p_image: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_image = p_image as *mut openjpeg::opj_image;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_img_comp = (*p_image).comps as *mut openjpeg::opj_image_comp;

    for _it_comp in 0..(*p_image).numcomps {
        if (*p_image).x0 > i32::MAX as u32
            || (*p_image).y0 > i32::MAX as u32
            || (*p_image).x1 > i32::MAX as u32
            || (*p_image).y1 > i32::MAX as u32
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Image coordinates above INT_MAX are not supported\n".as_ptr(),
            );
            return 0;
        }

        (*l_img_comp).x0 = opj_intmath::opj_uint_ceildiv((*p_image).x0, (*l_img_comp).dx);
        (*l_img_comp).y0 = opj_intmath::opj_uint_ceildiv((*p_image).y0, (*l_img_comp).dy);
        let l_comp_x1 = opj_intmath::opj_int_ceildiv((*p_image).x1 as i32, (*l_img_comp).dx as i32);
        let l_comp_y1 = opj_intmath::opj_int_ceildiv((*p_image).y1 as i32, (*l_img_comp).dy as i32);

        let l_w = opj_intmath::opj_int_ceildivpow2(l_comp_x1, (*l_img_comp).factor as i32)
            - opj_intmath::opj_int_ceildivpow2(
                (*l_img_comp).x0 as i32,
                (*l_img_comp).factor as i32,
            );
        if l_w < 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Size x of the decoded component image is incorrect.\n".as_ptr(),
            );
            return 0;
        }
        (*l_img_comp).w = l_w as u32;

        let l_h = opj_intmath::opj_int_ceildivpow2(l_comp_y1, (*l_img_comp).factor as i32)
            - opj_intmath::opj_int_ceildivpow2(
                (*l_img_comp).y0 as i32,
                (*l_img_comp).factor as i32,
            );
        if l_h < 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Size y of the decoded component image is incorrect.\n".as_ptr(),
            );
            return 0;
        }
        (*l_img_comp).h = l_h as u32;

        l_img_comp = l_img_comp.add(1);
    }

    1
}

/// Original C function: `opj_j2k_set_decoded_components` (openjpeg/src/lib/openjp2/j2k.c:10480).
pub unsafe fn opj_j2k_set_decoded_components(
    p_j2k: OpjStubField,
    numcomps: u32,
    comps_indices: u32,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let comps_indices = comps_indices as usize as *const u32;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    if (*p_j2k).m_private_image.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"opj_read_header() should be called before opj_set_decoded_components().\n".as_ptr(),
        );
        return 0;
    }

    let private_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
    let already_mapped = opj_malloc::opj_calloc(
        core::mem::size_of::<i32>(),
        (*private_image).numcomps as usize,
    ) as *mut i32;
    if already_mapped.is_null() {
        return 0;
    }

    for i in 0..numcomps {
        let comp_index = *comps_indices.add(i as usize);
        if comp_index >= (*private_image).numcomps {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Invalid component index\n".as_ptr(),
            );
            opj_malloc::opj_free(already_mapped as OpjStubField);
            return 0;
        }
        if *already_mapped.add(comp_index as usize) != 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Component index used several times\n".as_ptr(),
            );
            opj_malloc::opj_free(already_mapped as OpjStubField);
            return 0;
        }
        *already_mapped.add(comp_index as usize) = 1;
    }
    opj_malloc::opj_free(already_mapped as OpjStubField);

    opj_malloc::opj_free(
        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_comps_indices_to_decode as OpjStubField,
    );
    if numcomps != 0 {
        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_comps_indices_to_decode =
            opj_malloc::opj_malloc(numcomps as usize * core::mem::size_of::<u32>())
                as *mut core::ffi::c_void;
        if (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_comps_indices_to_decode
            .is_null()
        {
            (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode = 0;
            return 0;
        }
        core::ptr::copy_nonoverlapping(
            comps_indices,
            (*p_j2k)
                .m_specific_param
                .m_decoder
                .m_comps_indices_to_decode as *mut u32,
            numcomps as usize,
        );
    } else {
        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_comps_indices_to_decode = core::ptr::null_mut();
    }
    (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode = numcomps;

    1
}

/// Original C function: `opj_j2k_set_decode_area` (openjpeg/src/lib/openjp2/j2k.c:10540).
pub unsafe fn opj_j2k_set_decode_area(
    p_j2k: OpjStubField,
    p_image: OpjStubField,
    p_start_x: i32,
    p_start_y: i32,
    p_end_x: i32,
    p_end_y: i32,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_image = p_image as *mut openjpeg::opj_image;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;

    if (*p_j2k).m_cp.tw == 1
        && (*p_j2k).m_cp.th == 1
        && !((*(*p_j2k).m_cp.tcps.cast::<opj_tcp>()).m_data).is_null()
    {
    } else if (*p_j2k).m_specific_param.m_decoder.m_state != J2K_STATE_TPHSOT {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Need to decode the main header before begin to decode the remaining codestream.\n"
                .as_ptr(),
        );
        return 0;
    }

    let mut it_comp = 0;
    while it_comp < (*p_image).numcomps {
        (*((*p_image).comps as *mut openjpeg::opj_image_comp).add(it_comp as usize)).factor =
            (*p_j2k).m_cp.m_specific_param.m_dec.m_reduce;
        it_comp += 1;
    }

    if p_start_x == 0 && p_start_y == 0 && p_end_x == 0 && p_end_y == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_INFO,
            c"No decoded area parameters, set the decoded area to the whole image\n".as_ptr(),
        );

        (*p_j2k).m_specific_param.m_decoder.m_start_tile_x = 0;
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_y = 0;
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_x = (*l_cp).tw;
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_y = (*l_cp).th;

        (*p_image).x0 = (*l_image).x0;
        (*p_image).y0 = (*l_image).y0;
        (*p_image).x1 = (*l_image).x1;
        (*p_image).y1 = (*l_image).y1;

        return opj_j2k_update_image_dimensions(p_image as OpjStubField, p_manager as OpjStubField);
    }

    if p_start_x < 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Left position of the decoded area should be >= 0.\n".as_ptr(),
        );
        return 0;
    } else if p_start_x as u32 > (*l_image).x1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Left position of the decoded area is outside the image area.\n".as_ptr(),
        );
        return 0;
    } else if (p_start_x as u32) < (*l_image).x0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Left position of the decoded area is outside the image area.\n".as_ptr(),
        );
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_x = 0;
        (*p_image).x0 = (*l_image).x0;
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_x =
            ((p_start_x as u32).wrapping_sub((*l_cp).tx0)) / (*l_cp).tdx;
        (*p_image).x0 = p_start_x as u32;
    }

    if p_start_y < 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Up position of the decoded area should be >= 0.\n".as_ptr(),
        );
        return 0;
    } else if p_start_y as u32 > (*l_image).y1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Up position of the decoded area is outside the image area.\n".as_ptr(),
        );
        return 0;
    } else if (p_start_y as u32) < (*l_image).y0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Up position of the decoded area is outside the image area.\n".as_ptr(),
        );
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_y = 0;
        (*p_image).y0 = (*l_image).y0;
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_start_tile_y =
            ((p_start_y as u32).wrapping_sub((*l_cp).ty0)) / (*l_cp).tdy;
        (*p_image).y0 = p_start_y as u32;
    }

    if p_end_x <= 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Right position of the decoded area should be > 0.\n".as_ptr(),
        );
        return 0;
    } else if (p_end_x as u32) < (*l_image).x0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Right position of the decoded area is outside the image area.\n".as_ptr(),
        );
        return 0;
    } else if p_end_x as u32 > (*l_image).x1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Right position of the decoded area is outside the image area.\n".as_ptr(),
        );
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_x = (*l_cp).tw;
        (*p_image).x1 = (*l_image).x1;
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_x =
            opj_intmath::opj_uint_ceildiv((p_end_x as u32).wrapping_sub((*l_cp).tx0), (*l_cp).tdx);
        (*p_image).x1 = p_end_x as u32;
    }

    if p_end_y <= 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Bottom position of the decoded area should be > 0.\n".as_ptr(),
        );
        return 0;
    } else if (p_end_y as u32) < (*l_image).y0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Bottom position of the decoded area is outside the image area.\n".as_ptr(),
        );
        return 0;
    }

    if p_end_y as u32 > (*l_image).y1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_WARNING,
            c"Bottom position of the decoded area is outside the image area.\n".as_ptr(),
        );
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_y = (*l_cp).th;
        (*p_image).y1 = (*l_image).y1;
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_end_tile_y =
            opj_intmath::opj_uint_ceildiv((p_end_y as u32).wrapping_sub((*l_cp).ty0), (*l_cp).tdy);
        (*p_image).y1 = p_end_y as u32;
    }

    (*p_j2k).m_specific_param.m_decoder.m_discard_tiles = 1;

    let ret = opj_j2k_update_image_dimensions(p_image as OpjStubField, p_manager as OpjStubField);
    if ret != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_INFO,
            c"Setting decoding area\n".as_ptr(),
        );
    }

    ret
}

/// Original C function: `opj_j2k_create_decompress` (openjpeg/src/lib/openjp2/j2k.c:10695).
pub unsafe fn opj_j2k_create_decompress() -> *mut opj_j2k {
    let l_j2k = opj_malloc::opj_calloc(1, core::mem::size_of::<opj_j2k>()) as *mut opj_j2k;
    if l_j2k.is_null() {
        return core::ptr::null_mut();
    }

    (*l_j2k).m_is_decoder = 1;
    (*l_j2k).m_cp.m_is_decoder = 1;
    (*l_j2k).m_cp.allow_different_bit_depth_sign = 1;
    (*l_j2k).m_cp.strict = 1;

    (*l_j2k).m_specific_param.m_decoder.m_default_tcp =
        opj_malloc::opj_calloc(1, core::mem::size_of::<opj_tcp>()) as *mut core::ffi::c_void;
    if (*l_j2k).m_specific_param.m_decoder.m_default_tcp.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    (*l_j2k).m_specific_param.m_decoder.m_header_data =
        opj_malloc::opj_calloc(1, OPJ_J2K_DEFAULT_HEADER_SIZE) as *mut core::ffi::c_void;
    if (*l_j2k).m_specific_param.m_decoder.m_header_data.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    (*l_j2k).m_specific_param.m_decoder.m_header_data_size = OPJ_J2K_DEFAULT_HEADER_SIZE as u32;
    (*l_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec = -1;
    (*l_j2k).m_specific_param.m_decoder.m_last_sot_read_pos = 0;

    (*l_j2k).cstr_index = opj_j2k_create_cstr_index() as *mut core::ffi::c_void;
    if (*l_j2k).cstr_index.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    (*l_j2k).m_validation_list =
        function_list::opj_procedure_list_create() as *mut core::ffi::c_void;
    if (*l_j2k).m_validation_list.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    (*l_j2k).m_procedure_list =
        function_list::opj_procedure_list_create() as *mut core::ffi::c_void;
    if (*l_j2k).m_procedure_list.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    (*l_j2k).m_tp = thread::opj_thread_pool_create(opj_j2k_get_default_thread_count())
        as *mut core::ffi::c_void;
    if (*l_j2k).m_tp.is_null() {
        (*l_j2k).m_tp = thread::opj_thread_pool_create(0) as *mut core::ffi::c_void;
    }
    if (*l_j2k).m_tp.is_null() {
        opj_j2k_destroy(l_j2k);
        return core::ptr::null_mut();
    }

    l_j2k
}

/// Original C function: `opj_j2k_create_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:10769).
pub unsafe fn opj_j2k_create_cstr_index() -> *mut openjpeg::opj_codestream_index {
    let cstr_index =
        opj_malloc::opj_calloc(1, core::mem::size_of::<openjpeg::opj_codestream_index>())
            as *mut openjpeg::opj_codestream_index;
    if cstr_index.is_null() {
        return core::ptr::null_mut();
    }

    (*cstr_index).maxmarknum = 100;
    (*cstr_index).marknum = 0;
    (*cstr_index).marker = opj_malloc::opj_calloc(
        (*cstr_index).maxmarknum as usize,
        core::mem::size_of::<openjpeg::opj_marker_info>(),
    ) as *mut openjpeg::opj_marker_info;
    if (*cstr_index).marker.is_null() {
        opj_malloc::opj_free(cstr_index as OpjStubField);
        return core::ptr::null_mut();
    }

    (*cstr_index).tile_index = core::ptr::null_mut();
    cstr_index
}

/// Original C function: `opj_j2k_get_SPCod_SPCoc_size` (openjpeg/src/lib/openjp2/j2k.c:10791).
pub unsafe fn opj_j2k_get_sp_cod_sp_coc_size(
    p_j2k: OpjStubField,
    p_tile_no: u32,
    p_comp_no: u32,
) -> u32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add(p_tile_no as usize);
    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(p_comp_no as usize);

    if (*l_tccp).csty & J2K_CCP_CSTY_PRT != 0 {
        5 + (*l_tccp).numresolutions
    } else {
        5
    }
}

/// Original C function: `opj_j2k_compare_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10817).
pub unsafe fn opj_j2k_compare_sp_cod_sp_coc(
    p_j2k: OpjStubField,
    p_tile_no: u32,
    p_first_comp_no: u32,
    p_second_comp_no: u32,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add(p_tile_no as usize);
    let l_tccp0 = ((*l_tcp).tccps as *mut opj_tccp).add(p_first_comp_no as usize);
    let l_tccp1 = ((*l_tcp).tccps as *mut opj_tccp).add(p_second_comp_no as usize);

    if (*l_tccp0).numresolutions != (*l_tccp1).numresolutions {
        return 0;
    }
    if (*l_tccp0).cblkw != (*l_tccp1).cblkw {
        return 0;
    }
    if (*l_tccp0).cblkh != (*l_tccp1).cblkh {
        return 0;
    }
    if (*l_tccp0).cblksty != (*l_tccp1).cblksty {
        return 0;
    }
    if (*l_tccp0).qmfbid != (*l_tccp1).qmfbid {
        return 0;
    }
    if ((*l_tccp0).csty & J2K_CCP_CSTY_PRT) != ((*l_tccp1).csty & J2K_CCP_CSTY_PRT) {
        return 0;
    }

    let l_prcw0 = (*l_tccp0).prcw as *const u32;
    let l_prch0 = (*l_tccp0).prch as *const u32;
    let l_prcw1 = (*l_tccp1).prcw as *const u32;
    let l_prch1 = (*l_tccp1).prch as *const u32;
    for i in 0..(*l_tccp0).numresolutions {
        if *l_prcw0.add(i as usize) != *l_prcw1.add(i as usize) {
            return 0;
        }
        if *l_prch0.add(i as usize) != *l_prch1.add(i as usize) {
            return 0;
        }
    }
    1
}

/// Original C function: `opj_j2k_write_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10864).
pub unsafe fn opj_j2k_write_sp_cod_sp_coc(
    p_j2k: OpjStubField,
    p_tile_no: u32,
    p_comp_no: u32,
    p_data: *mut u8,
    p_header_size: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add(p_tile_no as usize);
    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(p_comp_no as usize);
    let mut p_data = p_data;

    if *p_header_size < 5 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error writing SPCod SPCoc element\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_write_bytes_be(p_data, (*l_tccp).numresolutions - 1, 1);
    p_data = p_data.add(1);
    cio::opj_write_bytes_be(p_data, (*l_tccp).cblkw - 2, 1);
    p_data = p_data.add(1);
    cio::opj_write_bytes_be(p_data, (*l_tccp).cblkh - 2, 1);
    p_data = p_data.add(1);
    cio::opj_write_bytes_be(p_data, (*l_tccp).cblksty, 1);
    p_data = p_data.add(1);
    cio::opj_write_bytes_be(p_data, (*l_tccp).qmfbid, 1);
    p_data = p_data.add(1);

    *p_header_size -= 5;

    if (*l_tccp).csty & J2K_CCP_CSTY_PRT != 0 {
        if *p_header_size < (*l_tccp).numresolutions {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error writing SPCod SPCoc element\n".as_ptr(),
            );
            return 0;
        }

        let l_prcw = (*l_tccp).prcw as *const u32;
        let l_prch = (*l_tccp).prch as *const u32;
        for i in 0..(*l_tccp).numresolutions {
            cio::opj_write_bytes_be(
                p_data,
                *l_prcw.add(i as usize) + (*l_prch.add(i as usize) << 4),
                1,
            );
            p_data = p_data.add(1);
        }

        *p_header_size -= (*l_tccp).numresolutions;
    }

    1
}

/// Original C function: `opj_j2k_read_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10933).
pub unsafe fn opj_j2k_read_sp_cod_sp_coc(
    p_j2k: OpjStubField,
    compno: u32,
    p_header_data: *mut u8,
    p_header_size: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        (l_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };
    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(compno as usize);
    let mut l_current_ptr = p_header_data;

    if *p_header_size < 5 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading SPCod SPCoc element\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(l_current_ptr, &mut (*l_tccp).numresolutions, 1);
    (*l_tccp).numresolutions += 1;
    if (*l_tccp).numresolutions > OPJ_J2K_MAXRLVLS {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Invalid value for numresolutions\n".as_ptr(),
        );
        return 0;
    }
    l_current_ptr = l_current_ptr.add(1);

    if l_cp.m_specific_param.m_dec.m_reduce >= (*l_tccp).numresolutions {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error decoding component: reduce is greater or equal than component resolutions\n"
                .as_ptr(),
        );
        (*p_j2k).m_specific_param.m_decoder.m_state |= J2K_DEC_STATE_ERR;
        return 0;
    }

    cio::opj_read_bytes_be(l_current_ptr, &mut (*l_tccp).cblkw, 1);
    l_current_ptr = l_current_ptr.add(1);
    (*l_tccp).cblkw += 2;

    cio::opj_read_bytes_be(l_current_ptr, &mut (*l_tccp).cblkh, 1);
    l_current_ptr = l_current_ptr.add(1);
    (*l_tccp).cblkh += 2;

    if (*l_tccp).cblkw > 10 || (*l_tccp).cblkh > 10 || ((*l_tccp).cblkw + (*l_tccp).cblkh) > 12 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading SPCod SPCoc element, Invalid cblkw/cblkh combination\n".as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(l_current_ptr, &mut (*l_tccp).cblksty, 1);
    l_current_ptr = l_current_ptr.add(1);
    if (*l_tccp).cblksty & J2K_CCP_CBLKSTY_HTMIXED != 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading SPCod SPCoc element. Unsupported Mixed HT code-block style found\n"
                .as_ptr(),
        );
        return 0;
    }

    cio::opj_read_bytes_be(l_current_ptr, &mut (*l_tccp).qmfbid, 1);
    l_current_ptr = l_current_ptr.add(1);

    if (*l_tccp).qmfbid > 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading SPCod SPCoc element, Invalid transformation found\n".as_ptr(),
        );
        return 0;
    }

    *p_header_size -= 5;

    let l_prcw = (*l_tccp).prcw as *mut u32;
    let l_prch = (*l_tccp).prch as *mut u32;
    if (*l_tccp).csty & J2K_CCP_CSTY_PRT != 0 {
        if *p_header_size < (*l_tccp).numresolutions {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error reading SPCod SPCoc element\n".as_ptr(),
            );
            return 0;
        }

        for i in 0..(*l_tccp).numresolutions {
            let mut l_tmp = 0u32;
            cio::opj_read_bytes_be(l_current_ptr, &mut l_tmp, 1);
            l_current_ptr = l_current_ptr.add(1);
            if i != 0 && ((l_tmp & 0xf) == 0 || (l_tmp >> 4) == 0) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Invalid precinct size\n".as_ptr(),
                );
                return 0;
            }
            *l_prcw.add(i as usize) = l_tmp & 0xf;
            *l_prch.add(i as usize) = l_tmp >> 4;
        }

        *p_header_size -= (*l_tccp).numresolutions;
    } else {
        for i in 0..(*l_tccp).numresolutions {
            *l_prcw.add(i as usize) = 15;
            *l_prch.add(i as usize) = 15;
        }
    }

    1
}

/// Original C function: `opj_j2k_copy_tile_component_parameters` (openjpeg/src/lib/openjp2/j2k.c:11085).
pub unsafe fn opj_j2k_copy_tile_component_parameters(p_j2k: OpjStubField) {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        (l_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };
    let l_ref_tccp = (*l_tcp).tccps as *mut opj_tccp;
    let mut l_copied_tccp = l_ref_tccp.add(1);
    let l_ref_prcw = (*l_ref_tccp).prcw as *const u32;
    let l_ref_prch = (*l_ref_tccp).prch as *const u32;
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;

    for _ in 1..(*l_image).numcomps {
        (*l_copied_tccp).numresolutions = (*l_ref_tccp).numresolutions;
        (*l_copied_tccp).cblkw = (*l_ref_tccp).cblkw;
        (*l_copied_tccp).cblkh = (*l_ref_tccp).cblkh;
        (*l_copied_tccp).cblksty = (*l_ref_tccp).cblksty;
        (*l_copied_tccp).qmfbid = (*l_ref_tccp).qmfbid;
        core::ptr::copy_nonoverlapping(
            l_ref_prcw,
            (*l_copied_tccp).prcw as *mut u32,
            (*l_ref_tccp).numresolutions as usize,
        );
        core::ptr::copy_nonoverlapping(
            l_ref_prch,
            (*l_copied_tccp).prch as *mut u32,
            (*l_ref_tccp).numresolutions as usize,
        );
        l_copied_tccp = l_copied_tccp.add(1);
    }
}

/// Original C function: `opj_j2k_get_SQcd_SQcc_size` (openjpeg/src/lib/openjp2/j2k.c:11119).
pub unsafe fn opj_j2k_get_s_qcd_s_qcc_size(
    p_j2k: OpjStubField,
    p_tile_no: u32,
    p_comp_no: u32,
) -> u32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add(p_tile_no as usize);
    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(p_comp_no as usize);
    let l_num_bands = if (*l_tccp).qntsty == J2K_CCP_QNTSTY_SIQNT {
        1
    } else {
        (*l_tccp).numresolutions * 3 - 2
    };

    if (*l_tccp).qntsty == J2K_CCP_QNTSTY_NOQNT {
        1 + l_num_bands
    } else {
        1 + 2 * l_num_bands
    }
}

/// Original C function: `opj_j2k_compare_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11150).
pub unsafe fn opj_j2k_compare_s_qcd_s_qcc(
    p_j2k: OpjStubField,
    p_tile_no: u32,
    p_first_comp_no: u32,
    p_second_comp_no: u32,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add(p_tile_no as usize);
    let l_tccp0 = ((*l_tcp).tccps as *mut opj_tccp).add(p_first_comp_no as usize);
    let l_tccp1 = ((*l_tcp).tccps as *mut opj_tccp).add(p_second_comp_no as usize);

    if (*l_tccp0).qntsty != (*l_tccp1).qntsty {
        return 0;
    }
    if (*l_tccp0).numgbits != (*l_tccp1).numgbits {
        return 0;
    }

    let l_num_bands = if (*l_tccp0).qntsty == J2K_CCP_QNTSTY_SIQNT {
        1
    } else {
        let l_num_bands = (*l_tccp0).numresolutions * 3 - 2;
        if l_num_bands != ((*l_tccp1).numresolutions * 3 - 2) {
            return 0;
        }
        l_num_bands
    };

    let l_stepsizes0 = (*l_tccp0).stepsizes as *const opj_stepsize;
    let l_stepsizes1 = (*l_tccp1).stepsizes as *const opj_stepsize;
    for l_band_no in 0..l_num_bands {
        if (*l_stepsizes0.add(l_band_no as usize)).expn
            != (*l_stepsizes1.add(l_band_no as usize)).expn
        {
            return 0;
        }
    }
    if (*l_tccp0).qntsty != J2K_CCP_QNTSTY_NOQNT {
        for l_band_no in 0..l_num_bands {
            if (*l_stepsizes0.add(l_band_no as usize)).mant
                != (*l_stepsizes1.add(l_band_no as usize)).mant
            {
                return 0;
            }
        }
    }
    1
}

/// Original C function: `opj_j2k_write_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11198).
pub unsafe fn opj_j2k_write_s_qcd_s_qcc(
    p_j2k: OpjStubField,
    p_tile_no: u32,
    p_comp_no: u32,
    p_data: *mut u8,
    p_header_size: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = (l_cp.tcps as *mut opj_tcp).add(p_tile_no as usize);
    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(p_comp_no as usize);
    let mut p_data = p_data;
    let l_stepsizes = (*l_tccp).stepsizes as *const opj_stepsize;
    let l_num_bands = if (*l_tccp).qntsty == J2K_CCP_QNTSTY_SIQNT {
        1
    } else {
        (*l_tccp).numresolutions * 3 - 2
    };

    if (*l_tccp).qntsty == J2K_CCP_QNTSTY_NOQNT {
        let l_header_size = 1 + l_num_bands;
        if *p_header_size < l_header_size {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error writing SQcd SQcc element\n".as_ptr(),
            );
            return 0;
        }

        cio::opj_write_bytes_be(p_data, (*l_tccp).qntsty + ((*l_tccp).numgbits << 5), 1);
        p_data = p_data.add(1);

        for l_band_no in 0..l_num_bands {
            let l_expn = (*l_stepsizes.add(l_band_no as usize)).expn as u32;
            cio::opj_write_bytes_be(p_data, l_expn << 3, 1);
            p_data = p_data.add(1);
        }

        *p_header_size -= l_header_size;
    } else {
        let l_header_size = 1 + 2 * l_num_bands;
        if *p_header_size < l_header_size {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error writing SQcd SQcc element\n".as_ptr(),
            );
            return 0;
        }

        cio::opj_write_bytes_be(p_data, (*l_tccp).qntsty + ((*l_tccp).numgbits << 5), 1);
        p_data = p_data.add(1);

        for l_band_no in 0..l_num_bands {
            let l_expn = (*l_stepsizes.add(l_band_no as usize)).expn as u32;
            let l_mant = (*l_stepsizes.add(l_band_no as usize)).mant as u32;
            cio::opj_write_bytes_be(p_data, (l_expn << 11) + l_mant, 2);
            p_data = p_data.add(2);
        }

        *p_header_size -= l_header_size;
    }

    1
}

/// Original C function: `opj_j2k_read_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11273).
pub unsafe fn opj_j2k_read_s_qcd_s_qcc(
    p_j2k: OpjStubField,
    p_comp_no: u32,
    p_header_data: *mut u8,
    p_header_size: *mut u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        (l_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };
    let l_tccp = ((*l_tcp).tccps as *mut opj_tccp).add(p_comp_no as usize);
    let mut l_current_ptr = p_header_data;
    let l_stepsizes = (*l_tccp).stepsizes as *mut opj_stepsize;

    if *p_header_size < 1 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error reading SQcd or SQcc element\n".as_ptr(),
        );
        return 0;
    }
    *p_header_size -= 1;

    let mut l_tmp = 0u32;
    cio::opj_read_bytes_be(l_current_ptr, &mut l_tmp, 1);
    l_current_ptr = l_current_ptr.add(1);

    (*l_tccp).qntsty = l_tmp & 0x1f;
    (*l_tccp).numgbits = l_tmp >> 5;
    let l_num_band = if (*l_tccp).qntsty == J2K_CCP_QNTSTY_SIQNT {
        1
    } else {
        let l_num_band = if (*l_tccp).qntsty == J2K_CCP_QNTSTY_NOQNT {
            *p_header_size
        } else {
            *p_header_size / 2
        };
        if l_num_band > OPJ_J2K_MAXBANDS {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"While reading CCP_QNTSTY element inside QCD or QCC marker segment, number of subbands is greater than OPJ_J2K_MAXBANDS; skipping the rest.\n".as_ptr(),
            );
        }
        l_num_band
    };

    if (*l_tccp).qntsty == J2K_CCP_QNTSTY_NOQNT {
        for l_band_no in 0..l_num_band {
            cio::opj_read_bytes_be(l_current_ptr, &mut l_tmp, 1);
            l_current_ptr = l_current_ptr.add(1);
            if l_band_no < OPJ_J2K_MAXBANDS {
                (*l_stepsizes.add(l_band_no as usize)).expn = (l_tmp >> 3) as i32;
                (*l_stepsizes.add(l_band_no as usize)).mant = 0;
            }
        }

        if *p_header_size < l_num_band {
            return 0;
        }
        *p_header_size -= l_num_band;
    } else {
        for l_band_no in 0..l_num_band {
            cio::opj_read_bytes_be(l_current_ptr, &mut l_tmp, 2);
            l_current_ptr = l_current_ptr.add(2);
            if l_band_no < OPJ_J2K_MAXBANDS {
                (*l_stepsizes.add(l_band_no as usize)).expn = (l_tmp >> 11) as i32;
                (*l_stepsizes.add(l_band_no as usize)).mant = (l_tmp & 0x7ff) as i32;
            }
        }

        if *p_header_size < 2 * l_num_band {
            return 0;
        }
        *p_header_size -= 2 * l_num_band;
    }

    if (*l_tccp).qntsty == J2K_CCP_QNTSTY_SIQNT {
        for l_band_no in 1..OPJ_J2K_MAXBANDS {
            let l_expn = (*l_stepsizes).expn - ((l_band_no - 1) / 3) as i32;
            (*l_stepsizes.add(l_band_no as usize)).expn = if l_expn > 0 { l_expn } else { 0 };
            (*l_stepsizes.add(l_band_no as usize)).mant = (*l_stepsizes).mant;
        }
    }

    1
}

/// Original C function: `opj_j2k_copy_tile_quantization_parameters` (openjpeg/src/lib/openjp2/j2k.c:11400).
pub unsafe fn opj_j2k_copy_tile_quantization_parameters(p_j2k: OpjStubField) {
    let p_j2k = p_j2k as *mut opj_j2k;
    let l_cp = &mut (*p_j2k).m_cp;
    let l_tcp = if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        (l_cp.tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize)
    } else {
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp
    };
    let l_ref_tccp = (*l_tcp).tccps as *mut opj_tccp;
    let mut l_copied_tccp = l_ref_tccp.add(1);
    let l_ref_stepsizes = (*l_ref_tccp).stepsizes as *const opj_stepsize;
    let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;

    for _ in 1..(*l_image).numcomps {
        (*l_copied_tccp).qntsty = (*l_ref_tccp).qntsty;
        (*l_copied_tccp).numgbits = (*l_ref_tccp).numgbits;
        core::ptr::copy_nonoverlapping(
            l_ref_stepsizes,
            (*l_copied_tccp).stepsizes as *mut opj_stepsize,
            OPJ_J2K_MAXBANDS as usize,
        );
        l_copied_tccp = l_copied_tccp.add(1);
    }
}

/// Original C function: `opj_j2k_dump_tile_info` (openjpeg/src/lib/openjp2/j2k.c:11429).
pub unsafe fn opj_j2k_dump_tile_info(
    l_default_tile: OpjStubField,
    numcomps: i32,
    out_stream: OpjStubField,
) {
    let l_default_tile = l_default_tile as *mut opj_tcp;
    let out_stream = out_stream as *mut core::ffi::c_void;

    if !l_default_tile.is_null() {
        fprintf(out_stream, c"\t default tile {\n".as_ptr());
        fprintf(
            out_stream,
            c"\t\t csty=%#x\n".as_ptr(),
            (*l_default_tile).csty,
        );
        fprintf(
            out_stream,
            c"\t\t prg=%#x\n".as_ptr(),
            (*l_default_tile).prg as u32,
        );
        fprintf(
            out_stream,
            c"\t\t numlayers=%d\n".as_ptr(),
            (*l_default_tile).numlayers as i32,
        );
        fprintf(out_stream, c"\t\t mct=%x\n".as_ptr(), (*l_default_tile).mct);

        for compno in 0..numcomps {
            let l_tccp = ((*l_default_tile).tccps as *mut opj_tccp).add(compno as usize);

            fprintf(out_stream, c"\t\t comp %d {\n".as_ptr(), compno);
            fprintf(out_stream, c"\t\t\t csty=%#x\n".as_ptr(), (*l_tccp).csty);
            fprintf(
                out_stream,
                c"\t\t\t numresolutions=%d\n".as_ptr(),
                (*l_tccp).numresolutions as i32,
            );
            fprintf(
                out_stream,
                c"\t\t\t cblkw=2^%d\n".as_ptr(),
                (*l_tccp).cblkw as i32,
            );
            fprintf(
                out_stream,
                c"\t\t\t cblkh=2^%d\n".as_ptr(),
                (*l_tccp).cblkh as i32,
            );
            fprintf(
                out_stream,
                c"\t\t\t cblksty=%#x\n".as_ptr(),
                (*l_tccp).cblksty,
            );
            fprintf(
                out_stream,
                c"\t\t\t qmfbid=%d\n".as_ptr(),
                (*l_tccp).qmfbid as i32,
            );

            fprintf(out_stream, c"\t\t\t preccintsize (w,h)=".as_ptr());
            for resno in 0..(*l_tccp).numresolutions {
                fprintf(
                    out_stream,
                    c"(%d,%d) ".as_ptr(),
                    *((*l_tccp).prcw as *mut u32).add(resno as usize) as i32,
                    *((*l_tccp).prch as *mut u32).add(resno as usize) as i32,
                );
            }
            fprintf(out_stream, c"\n".as_ptr());

            fprintf(
                out_stream,
                c"\t\t\t qntsty=%d\n".as_ptr(),
                (*l_tccp).qntsty as i32,
            );
            fprintf(
                out_stream,
                c"\t\t\t numgbits=%d\n".as_ptr(),
                (*l_tccp).numgbits as i32,
            );
            fprintf(out_stream, c"\t\t\t stepsizes (m,e)=".as_ptr());
            let numbands = if (*l_tccp).qntsty == J2K_CCP_QNTSTY_SIQNT {
                1
            } else {
                (*l_tccp).numresolutions as i32 * 3 - 2
            };
            for bandno in 0..numbands {
                let l_stepsize = ((*l_tccp).stepsizes as *mut opj_stepsize).add(bandno as usize);
                fprintf(
                    out_stream,
                    c"(%d,%d) ".as_ptr(),
                    (*l_stepsize).mant,
                    (*l_stepsize).expn,
                );
            }
            fprintf(out_stream, c"\n".as_ptr());

            fprintf(
                out_stream,
                c"\t\t\t roishift=%d\n".as_ptr(),
                (*l_tccp).roishift,
            );

            fprintf(out_stream, c"\t\t }\n".as_ptr());
        }
        fprintf(out_stream, c"\t }\n".as_ptr());
    }
}

/// Original C function: `j2k_dump` (openjpeg/src/lib/openjp2/j2k.c:11482).
pub unsafe fn j2k_dump(p_j2k: OpjStubField, flag: i32, out_stream: OpjStubField) {
    let p_j2k = p_j2k as *mut opj_j2k;
    let out_stream_ptr = out_stream as *mut core::ffi::c_void;

    if (flag & OPJ_JP2_INFO) != 0 || (flag & OPJ_JP2_IND) != 0 {
        fprintf(out_stream_ptr, c"Wrong flag\n".as_ptr());
        return;
    }

    if (flag & OPJ_IMG_INFO) != 0 && !(*p_j2k).m_private_image.is_null() {
        j2k_dump_image_header((*p_j2k).m_private_image as OpjStubField, 0, out_stream);
    }

    if (flag & OPJ_J2K_MH_INFO) != 0 && !(*p_j2k).m_private_image.is_null() {
        opj_j2k_dump_mh_info(p_j2k as OpjStubField, out_stream);
    }

    if (flag & OPJ_J2K_TCH_INFO) != 0 {
        let l_nb_tiles = (*p_j2k).m_cp.th * (*p_j2k).m_cp.tw;
        let mut l_tcp = (*p_j2k).m_cp.tcps as *mut opj_tcp;
        if !(*p_j2k).m_private_image.is_null() {
            for _i in 0..l_nb_tiles {
                opj_j2k_dump_tile_info(
                    l_tcp as OpjStubField,
                    (*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).numcomps as i32,
                    out_stream,
                );
                l_tcp = l_tcp.add(1);
            }
        }
    }

    if (flag & OPJ_J2K_TH_INFO) != 0 {}

    if (flag & OPJ_J2K_MH_IND) != 0 {
        opj_j2k_dump_mh_index(p_j2k as OpjStubField, out_stream);
    }

    if (flag & OPJ_J2K_TH_IND) != 0 {}
}

/// Original C function: `opj_j2k_dump_MH_index` (openjpeg/src/lib/openjp2/j2k.c:11534).
pub unsafe fn opj_j2k_dump_mh_index(p_j2k: OpjStubField, out_stream: OpjStubField) {
    let p_j2k = p_j2k as *mut opj_j2k;
    let out_stream = out_stream as *mut core::ffi::c_void;
    let cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;

    fprintf(
        out_stream,
        c"Codestream index from main header: {\n".as_ptr(),
    );

    fprintf(
        out_stream,
        c"\t Main header start position=%ld\n\t Main header end position=%ld\n".as_ptr(),
        (*cstr_index).main_head_start,
        (*cstr_index).main_head_end,
    );

    fprintf(out_stream, c"\t Marker list: {\n".as_ptr());

    if !(*cstr_index).marker.is_null() {
        for it_marker in 0..(*cstr_index).marknum {
            let marker = (*cstr_index).marker.add(it_marker as usize);
            fprintf(
                out_stream,
                c"\t\t type=%#x, pos=%ld, len=%d\n".as_ptr(),
                (*marker).type_ as u32,
                (*marker).pos,
                (*marker).len,
            );
        }
    }

    fprintf(out_stream, c"\t }\n".as_ptr());

    if !(*cstr_index).tile_index.is_null() {
        let mut l_acc_nb_of_tile_part = 0u32;
        for it_tile in 0..(*cstr_index).nb_of_tiles {
            let tile_index = (*cstr_index).tile_index.add(it_tile as usize);
            l_acc_nb_of_tile_part = l_acc_nb_of_tile_part.wrapping_add((*tile_index).nb_tps);
            if (*tile_index).nb_tps != 0
                && !(*tile_index).tp_index.is_null()
                && (*(*tile_index).tp_index).start_pos > 0
                && (*(*tile_index).tp_index).end_header == 0
                && !getenv(c"OJP_DO_NOT_DISPLAY_TILE_INDEX_IF_TLM".as_ptr()).is_null()
            {
                l_acc_nb_of_tile_part = 0;
                break;
            }
        }

        if l_acc_nb_of_tile_part != 0 {
            fprintf(out_stream, c"\t Tile index: {\n".as_ptr());

            for it_tile in 0..(*cstr_index).nb_of_tiles {
                let tile_index = (*cstr_index).tile_index.add(it_tile as usize);
                let nb_of_tile_part = (*tile_index).nb_tps;

                fprintf(
                    out_stream,
                    c"\t\t nb of tile-part in tile [%d]=%d\n".as_ptr(),
                    it_tile as i32,
                    nb_of_tile_part as i32,
                );

                if !(*tile_index).tp_index.is_null() {
                    for it_tile_part in 0..nb_of_tile_part {
                        let tp_index = (*tile_index).tp_index.add(it_tile_part as usize);
                        fprintf(
                            out_stream,
                            c"\t\t\t tile-part[%d]: star_pos=%ld, end_header=%ld, end_pos=%ld.\n"
                                .as_ptr(),
                            it_tile_part as i32,
                            (*tp_index).start_pos,
                            (*tp_index).end_header,
                            (*tp_index).end_pos,
                        );
                    }
                }

                if !(*tile_index).marker.is_null() {
                    for it_marker in 0..(*tile_index).marknum {
                        let marker = (*tile_index).marker.add(it_marker as usize);
                        fprintf(
                            out_stream,
                            c"\t\t type=%#x, pos=%ld, len=%d\n".as_ptr(),
                            (*marker).type_ as u32,
                            (*marker).pos,
                            (*marker).len,
                        );
                    }
                }
            }
            fprintf(out_stream, c"\t }\n".as_ptr());
        }
    }

    fprintf(out_stream, c"}\n".as_ptr());
}

/// Original C function: `opj_j2k_dump_MH_info` (openjpeg/src/lib/openjp2/j2k.c:11616).
pub unsafe fn opj_j2k_dump_mh_info(p_j2k: OpjStubField, out_stream: OpjStubField) {
    let p_j2k = p_j2k as *mut opj_j2k;
    let out_stream_ptr = out_stream as *mut core::ffi::c_void;

    fprintf(
        out_stream_ptr,
        c"Codestream info from main header: {\n".as_ptr(),
    );

    fprintf(
        out_stream_ptr,
        c"\t tx0=%u, ty0=%u\n".as_ptr(),
        (*p_j2k).m_cp.tx0,
        (*p_j2k).m_cp.ty0,
    );
    fprintf(
        out_stream_ptr,
        c"\t tdx=%u, tdy=%u\n".as_ptr(),
        (*p_j2k).m_cp.tdx,
        (*p_j2k).m_cp.tdy,
    );
    fprintf(
        out_stream_ptr,
        c"\t tw=%u, th=%u\n".as_ptr(),
        (*p_j2k).m_cp.tw,
        (*p_j2k).m_cp.th,
    );
    opj_j2k_dump_tile_info(
        (*p_j2k).m_specific_param.m_decoder.m_default_tcp as OpjStubField,
        (*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).numcomps as i32,
        out_stream,
    );
    fprintf(out_stream_ptr, c"}\n".as_ptr());
}

/// Original C function: `j2k_dump_image_header` (openjpeg/src/lib/openjp2/j2k.c:11632).
pub unsafe fn j2k_dump_image_header(
    img_header: OpjStubField,
    dev_dump_flag: i32,
    out_stream: OpjStubField,
) {
    let img_header = img_header as *mut openjpeg::opj_image;
    let out_stream = out_stream as *mut core::ffi::c_void;
    let tab = if dev_dump_flag != 0 {
        fprintf(stdout, c"[DEV] Dump an image_header struct {\n".as_ptr());
        c"".as_ptr()
    } else {
        fprintf(out_stream, c"Image info {\n".as_ptr());
        c"\t".as_ptr()
    };

    fprintf(
        out_stream,
        c"%s x0=%d, y0=%d\n".as_ptr(),
        tab,
        (*img_header).x0 as i32,
        (*img_header).y0 as i32,
    );
    fprintf(
        out_stream,
        c"%s x1=%d, y1=%d\n".as_ptr(),
        tab,
        (*img_header).x1 as i32,
        (*img_header).y1 as i32,
    );
    fprintf(
        out_stream,
        c"%s numcomps=%d\n".as_ptr(),
        tab,
        (*img_header).numcomps as i32,
    );

    if !(*img_header).comps.is_null() {
        for compno in 0..(*img_header).numcomps {
            fprintf(
                out_stream,
                c"%s\t component %d {\n".as_ptr(),
                tab,
                compno as i32,
            );
            j2k_dump_image_comp_header(
                ((*img_header).comps as *mut openjpeg::opj_image_comp).add(compno as usize)
                    as OpjStubField,
                dev_dump_flag,
                out_stream as OpjStubField,
            );
            fprintf(out_stream, c"%s}\n".as_ptr(), tab);
        }
    }

    fprintf(out_stream, c"}\n".as_ptr());
}

/// Original C function: `j2k_dump_image_comp_header` (openjpeg/src/lib/openjp2/j2k.c:11664).
pub unsafe fn j2k_dump_image_comp_header(
    comp_header: OpjStubField,
    dev_dump_flag: i32,
    out_stream: OpjStubField,
) {
    let comp_header = comp_header as *mut openjpeg::opj_image_comp;
    let out_stream = out_stream as *mut core::ffi::c_void;
    let tab = if dev_dump_flag != 0 {
        fprintf(
            stdout,
            c"[DEV] Dump an image_comp_header struct {\n".as_ptr(),
        );
        c"".as_ptr()
    } else {
        c"\t\t".as_ptr()
    };

    fprintf(
        out_stream,
        c"%s dx=%d, dy=%d\n".as_ptr(),
        tab,
        (*comp_header).dx as i32,
        (*comp_header).dy as i32,
    );
    fprintf(
        out_stream,
        c"%s prec=%d\n".as_ptr(),
        tab,
        (*comp_header).prec as i32,
    );
    fprintf(
        out_stream,
        c"%s sgnd=%d\n".as_ptr(),
        tab,
        (*comp_header).sgnd as i32,
    );

    if dev_dump_flag != 0 {
        fprintf(out_stream, c"}\n".as_ptr());
    }
}

/// Original C function: `j2k_get_cstr_info` (openjpeg/src/lib/openjp2/j2k.c:11687).
pub unsafe fn j2k_get_cstr_info(p_j2k: OpjStubField) -> OpjStubField {
    let p_j2k = p_j2k as *mut opj_j2k;
    let numcomps = (*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).numcomps;
    let cstr_info =
        opj_malloc::opj_calloc(1, core::mem::size_of::<openjpeg::opj_codestream_info_v2>())
            as *mut openjpeg::opj_codestream_info_v2;
    if cstr_info.is_null() {
        return 0;
    }

    (*cstr_info).nbcomps = numcomps;
    (*cstr_info).tx0 = (*p_j2k).m_cp.tx0;
    (*cstr_info).ty0 = (*p_j2k).m_cp.ty0;
    (*cstr_info).tdx = (*p_j2k).m_cp.tdx;
    (*cstr_info).tdy = (*p_j2k).m_cp.tdy;
    (*cstr_info).tw = (*p_j2k).m_cp.tw;
    (*cstr_info).th = (*p_j2k).m_cp.th;
    (*cstr_info).tile_info = core::ptr::null_mut();

    let l_default_tile = (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp;
    (*cstr_info).m_default_tile_info.csty = (*l_default_tile).csty;
    (*cstr_info).m_default_tile_info.prg = (*l_default_tile).prg as i32;
    (*cstr_info).m_default_tile_info.numlayers = (*l_default_tile).numlayers;
    (*cstr_info).m_default_tile_info.mct = (*l_default_tile).mct;

    (*cstr_info).m_default_tile_info.tccp_info = opj_malloc::opj_calloc(
        (*cstr_info).nbcomps as usize,
        core::mem::size_of::<openjpeg::opj_tccp_info>(),
    ) as *mut openjpeg::opj_tccp_info;
    if (*cstr_info).m_default_tile_info.tccp_info.is_null() {
        let mut cstr_info_to_destroy = cstr_info;
        openjpeg::opj_destroy_cstr_info(&mut cstr_info_to_destroy);
        return 0;
    }

    for compno in 0..numcomps {
        let l_tccp = ((*l_default_tile).tccps as *mut opj_tccp).add(compno as usize);
        let l_tccp_info = (*cstr_info)
            .m_default_tile_info
            .tccp_info
            .add(compno as usize);

        (*l_tccp_info).csty = (*l_tccp).csty;
        (*l_tccp_info).numresolutions = (*l_tccp).numresolutions;
        (*l_tccp_info).cblkw = (*l_tccp).cblkw;
        (*l_tccp_info).cblkh = (*l_tccp).cblkh;
        (*l_tccp_info).cblksty = (*l_tccp).cblksty;
        (*l_tccp_info).qmfbid = (*l_tccp).qmfbid;
        if (*l_tccp).numresolutions < OPJ_J2K_MAXRLVLS {
            core::ptr::copy_nonoverlapping(
                (*l_tccp).prch as *const u8,
                (*l_tccp_info).prch.as_mut_ptr() as *mut u8,
                (*l_tccp).numresolutions as usize,
            );
            core::ptr::copy_nonoverlapping(
                (*l_tccp).prcw as *const u8,
                (*l_tccp_info).prcw.as_mut_ptr() as *mut u8,
                (*l_tccp).numresolutions as usize,
            );
        }

        (*l_tccp_info).qntsty = (*l_tccp).qntsty;
        (*l_tccp_info).numgbits = (*l_tccp).numgbits;

        let numbands = if (*l_tccp).qntsty == J2K_CCP_QNTSTY_SIQNT {
            1
        } else {
            (*l_tccp).numresolutions as i32 * 3 - 2
        };
        if numbands < OPJ_J2K_MAXBANDS as i32 {
            for bandno in 0..numbands {
                let l_stepsize = ((*l_tccp).stepsizes as *mut opj_stepsize).add(bandno as usize);
                (*l_tccp_info).stepsizes_mant[bandno as usize] = (*l_stepsize).mant as u32;
                (*l_tccp_info).stepsizes_expn[bandno as usize] = (*l_stepsize).expn as u32;
            }
        }

        (*l_tccp_info).roishift = (*l_tccp).roishift;
    }

    cstr_info as OpjStubField
}

/// Original C function: `j2k_get_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:11763).
pub unsafe fn j2k_get_cstr_index(p_j2k: OpjStubField) -> OpjStubField {
    let p_j2k = p_j2k as *mut opj_j2k;
    let src_cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;
    let l_cstr_index =
        opj_malloc::opj_calloc(1, core::mem::size_of::<openjpeg::opj_codestream_index>())
            as *mut openjpeg::opj_codestream_index;
    if l_cstr_index.is_null() {
        return 0;
    }

    (*l_cstr_index).main_head_start = (*src_cstr_index).main_head_start;
    (*l_cstr_index).main_head_end = (*src_cstr_index).main_head_end;
    (*l_cstr_index).codestream_size = (*src_cstr_index).codestream_size;

    (*l_cstr_index).marknum = (*src_cstr_index).marknum;
    (*l_cstr_index).marker = opj_malloc::opj_malloc(
        (*l_cstr_index).marknum as usize * core::mem::size_of::<openjpeg::opj_marker_info>(),
    ) as *mut openjpeg::opj_marker_info;
    if (*l_cstr_index).marker.is_null() {
        opj_malloc::opj_free(l_cstr_index as OpjStubField);
        return 0;
    }

    if !(*src_cstr_index).marker.is_null() {
        core::ptr::copy_nonoverlapping(
            (*src_cstr_index).marker,
            (*l_cstr_index).marker,
            (*l_cstr_index).marknum as usize,
        );
    } else {
        opj_malloc::opj_free((*l_cstr_index).marker as OpjStubField);
        (*l_cstr_index).marker = core::ptr::null_mut();
    }

    (*l_cstr_index).nb_of_tiles = (*src_cstr_index).nb_of_tiles;
    (*l_cstr_index).tile_index = opj_malloc::opj_calloc(
        (*l_cstr_index).nb_of_tiles as usize,
        core::mem::size_of::<openjpeg::opj_tile_index>(),
    ) as *mut openjpeg::opj_tile_index;
    if (*l_cstr_index).tile_index.is_null() {
        opj_malloc::opj_free((*l_cstr_index).marker as OpjStubField);
        opj_malloc::opj_free(l_cstr_index as OpjStubField);
        return 0;
    }

    if (*src_cstr_index).tile_index.is_null() {
        opj_malloc::opj_free((*l_cstr_index).tile_index as OpjStubField);
        (*l_cstr_index).tile_index = core::ptr::null_mut();
    } else {
        for it_tile in 0..(*l_cstr_index).nb_of_tiles {
            let dst_tile = (*l_cstr_index).tile_index.add(it_tile as usize);
            let src_tile = (*src_cstr_index).tile_index.add(it_tile as usize);

            (*dst_tile).marknum = (*src_tile).marknum;
            (*dst_tile).marker = opj_malloc::opj_malloc(
                (*dst_tile).marknum as usize * core::mem::size_of::<openjpeg::opj_marker_info>(),
            ) as *mut openjpeg::opj_marker_info;
            if (*dst_tile).marker.is_null() {
                for it_tile_free in 0..it_tile {
                    opj_malloc::opj_free(
                        (*(*l_cstr_index).tile_index.add(it_tile_free as usize)).marker
                            as OpjStubField,
                    );
                }
                opj_malloc::opj_free((*l_cstr_index).tile_index as OpjStubField);
                opj_malloc::opj_free((*l_cstr_index).marker as OpjStubField);
                opj_malloc::opj_free(l_cstr_index as OpjStubField);
                return 0;
            }

            if !(*src_tile).marker.is_null() {
                core::ptr::copy_nonoverlapping(
                    (*src_tile).marker,
                    (*dst_tile).marker,
                    (*dst_tile).marknum as usize,
                );
            } else {
                opj_malloc::opj_free((*dst_tile).marker as OpjStubField);
                (*dst_tile).marker = core::ptr::null_mut();
            }

            (*dst_tile).nb_tps = (*src_tile).nb_tps;
            (*dst_tile).tp_index = opj_malloc::opj_malloc(
                (*dst_tile).nb_tps as usize * core::mem::size_of::<openjpeg::opj_tp_index>(),
            ) as *mut openjpeg::opj_tp_index;
            if (*dst_tile).tp_index.is_null() {
                for it_tile_free in 0..it_tile {
                    let tile_to_free = (*l_cstr_index).tile_index.add(it_tile_free as usize);
                    opj_malloc::opj_free((*tile_to_free).marker as OpjStubField);
                    opj_malloc::opj_free((*tile_to_free).tp_index as OpjStubField);
                }
                opj_malloc::opj_free((*l_cstr_index).tile_index as OpjStubField);
                opj_malloc::opj_free((*l_cstr_index).marker as OpjStubField);
                opj_malloc::opj_free(l_cstr_index as OpjStubField);
                return 0;
            }

            if !(*src_tile).tp_index.is_null() {
                core::ptr::copy_nonoverlapping(
                    (*src_tile).tp_index,
                    (*dst_tile).tp_index,
                    (*dst_tile).nb_tps as usize,
                );
            } else {
                opj_malloc::opj_free((*dst_tile).tp_index as OpjStubField);
                (*dst_tile).tp_index = core::ptr::null_mut();
            }

            (*dst_tile).nb_packet = 0;
            (*dst_tile).packet_index = core::ptr::null_mut();
        }
    }

    l_cstr_index as OpjStubField
}

/// Original C function: `opj_j2k_allocate_tile_element_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:11878).
pub unsafe fn opj_j2k_allocate_tile_element_cstr_index(p_j2k: OpjStubField) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;
    let mut it_tile = 0;

    (*cstr_index).nb_of_tiles = (*p_j2k).m_cp.tw * (*p_j2k).m_cp.th;
    (*cstr_index).tile_index = opj_malloc::opj_calloc(
        (*cstr_index).nb_of_tiles as usize,
        core::mem::size_of::<openjpeg::opj_tile_index>(),
    ) as *mut openjpeg::opj_tile_index;
    if (*cstr_index).tile_index.is_null() {
        return 0;
    }

    while it_tile < (*cstr_index).nb_of_tiles {
        let tile_index = (*cstr_index).tile_index.add(it_tile as usize);
        (*tile_index).maxmarknum = 100;
        (*tile_index).marknum = 0;
        (*tile_index).marker = opj_malloc::opj_calloc(
            (*tile_index).maxmarknum as usize,
            core::mem::size_of::<openjpeg::opj_marker_info>(),
        ) as *mut openjpeg::opj_marker_info;
        if (*tile_index).marker.is_null() {
            return 0;
        }
        it_tile += 1;
    }

    1
}

/// Original C function: `opj_j2k_are_all_used_components_decoded` (openjpeg/src/lib/openjp2/j2k.c:11903).
pub unsafe fn opj_j2k_are_all_used_components_decoded(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    let mut decoded_all_used_components = 1;

    let output_image = (*p_j2k).m_output_image as *mut openjpeg::opj_image;
    if (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode != 0 {
        let comps_indices = (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_comps_indices_to_decode as *mut u32;
        for compno in 0..(*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode {
            let dec_compno = *comps_indices.add(compno as usize);
            let comp =
                ((*output_image).comps as *mut openjpeg::opj_image_comp).add(dec_compno as usize);
            if (*comp).data.is_null() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"Failed to decode component\n".as_ptr(),
                );
                decoded_all_used_components = 0;
            }
        }
    } else {
        for compno in 0..(*output_image).numcomps {
            let comp =
                ((*output_image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            if (*comp).data.is_null() {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_WARNING,
                    c"Failed to decode component\n".as_ptr(),
                );
                decoded_all_used_components = 0;
            }
        }
    }

    if decoded_all_used_components == 0 {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Failed to decode all used components\n".as_ptr(),
        );
        return 0;
    }

    1
}

/// Original C function: `CompareOffT` (openjpeg/src/lib/openjp2/j2k.c:11938).
pub unsafe fn compare_off_t(a: *const core::ffi::c_void, b: *const core::ffi::c_void) -> i32 {
    let off_a = *(a as *const i64);
    let off_b = *(b as *const i64);
    if off_a < off_b {
        -1
    } else if off_a == off_b {
        0
    } else {
        1
    }
}

/// Original C function: `opj_j2k_decode_tiles` (openjpeg/src/lib/openjp2/j2k.c:11951).
pub unsafe fn opj_j2k_decode_tiles(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_go_on = 1i32;
    let mut l_current_tile_no = 0u32;
    let mut l_tile_x0 = 0i32;
    let mut l_tile_y0 = 0i32;
    let mut l_tile_x1 = 0i32;
    let mut l_tile_y1 = 0i32;
    let mut l_nb_comps = 0u32;
    let mut nr_tiles = 0u32;
    let mut end_pos = 0i64;

    let l_output_image = (*p_j2k).m_output_image as *mut openjpeg::opj_image;
    if (*p_j2k).m_cp.tw == 1
        && (*p_j2k).m_cp.th == 1
        && (*p_j2k).m_cp.tx0 == 0
        && (*p_j2k).m_cp.ty0 == 0
        && (*l_output_image).x0 == 0
        && (*l_output_image).y0 == 0
        && (*l_output_image).x1 == (*p_j2k).m_cp.tdx
        && (*l_output_image).y1 == (*p_j2k).m_cp.tdy
    {
        if opj_j2k_read_tile_header(
            p_j2k as OpjStubField,
            &mut l_current_tile_no as *mut u32 as OpjStubField,
            0,
            &mut l_tile_x0 as *mut i32 as OpjStubField,
            &mut l_tile_y0 as *mut i32 as OpjStubField,
            &mut l_tile_x1 as *mut i32 as OpjStubField,
            &mut l_tile_y1 as *mut i32 as OpjStubField,
            &mut l_nb_comps as *mut u32 as OpjStubField,
            &mut l_go_on as *mut i32 as OpjStubField,
            p_stream as OpjStubField,
            p_manager as OpjStubField,
        ) == 0
        {
            return 0;
        }

        if l_go_on == 0
            || opj_j2k_decode_tile(
                p_j2k as OpjStubField,
                l_current_tile_no,
                0,
                0,
                p_stream as OpjStubField,
                p_manager as OpjStubField,
            ) == 0
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Failed to decode tile 1/1\n".as_ptr(),
            );
            return 0;
        }

        let l_tcd = (*p_j2k).m_tcd as *mut tcd::opj_tcd;
        let mut i = 0u32;
        while i < (*l_output_image).numcomps {
            let l_output_comp =
                ((*l_output_image).comps as *mut openjpeg::opj_image_comp).add(i as usize);
            let l_tile_comp = (*(*(*l_tcd).tcd_image).tiles).comps.add(i as usize);
            let l_tcd_comp =
                ((*(*l_tcd).image).comps as *mut openjpeg::opj_image_comp).add(i as usize);

            openjpeg::opj_image_data_free((*l_output_comp).data);
            (*l_output_comp).data = (*l_tile_comp).data as *mut core::ffi::c_void;
            (*l_output_comp).resno_decoded = (*l_tcd_comp).resno_decoded;
            (*l_tile_comp).data = core::ptr::null_mut();
            i += 1;
        }

        return 1;
    }

    (*p_j2k)
        .m_specific_param
        .m_decoder
        .m_num_intersecting_tile_parts = 0;
    (*p_j2k)
        .m_specific_param
        .m_decoder
        .m_idx_intersecting_tile_parts = 0;
    opj_malloc::opj_free(
        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_intersecting_tile_parts_offset as OpjStubField,
    );
    (*p_j2k)
        .m_specific_param
        .m_decoder
        .m_intersecting_tile_parts_offset = core::ptr::null_mut();

    if !((*p_j2k).m_specific_param.m_decoder.m_start_tile_x == 0
        && (*p_j2k).m_specific_param.m_decoder.m_start_tile_y == 0
        && (*p_j2k).m_specific_param.m_decoder.m_end_tile_x == (*p_j2k).m_cp.tw
        && (*p_j2k).m_specific_param.m_decoder.m_end_tile_y == (*p_j2k).m_cp.th)
        && (*p_j2k).m_specific_param.m_decoder.m_tlm.m_is_invalid == 0
        && cio::opj_stream_has_seek(p_stream) != 0
    {
        let mut m_num_intersecting_tile_parts = 0u32;
        let cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;

        let mut j = 0u32;
        while j < (*p_j2k).m_cp.tw.wrapping_mul((*p_j2k).m_cp.th) {
            let tile_index = (*cstr_index).tile_index.add(j as usize);
            if (*tile_index).nb_tps > 0 {
                let last_tp = (*tile_index)
                    .tp_index
                    .add((*tile_index).nb_tps.wrapping_sub(1) as usize);
                if (*last_tp).end_pos > end_pos {
                    end_pos = (*last_tp).end_pos;
                }
            }
            j += 1;
        }

        j = (*p_j2k).m_specific_param.m_decoder.m_start_tile_y;
        while j < (*p_j2k).m_specific_param.m_decoder.m_end_tile_y {
            let mut i = (*p_j2k).m_specific_param.m_decoder.m_start_tile_x;
            while i < (*p_j2k).m_specific_param.m_decoder.m_end_tile_x {
                let tile_number = j.wrapping_mul((*p_j2k).m_cp.tw).wrapping_add(i);
                m_num_intersecting_tile_parts = m_num_intersecting_tile_parts
                    .wrapping_add((*(*cstr_index).tile_index.add(tile_number as usize)).nb_tps);
                i += 1;
            }
            j += 1;
        }

        (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_intersecting_tile_parts_offset = opj_malloc::opj_malloc(
            m_num_intersecting_tile_parts as usize * core::mem::size_of::<i64>(),
        ) as *mut core::ffi::c_void;
        if m_num_intersecting_tile_parts > 0
            && !(*p_j2k)
                .m_specific_param
                .m_decoder
                .m_intersecting_tile_parts_offset
                .is_null()
        {
            let mut idx = 0u32;
            j = (*p_j2k).m_specific_param.m_decoder.m_start_tile_y;
            while j < (*p_j2k).m_specific_param.m_decoder.m_end_tile_y {
                let mut i = (*p_j2k).m_specific_param.m_decoder.m_start_tile_x;
                while i < (*p_j2k).m_specific_param.m_decoder.m_end_tile_x {
                    let tile_number = j.wrapping_mul((*p_j2k).m_cp.tw).wrapping_add(i);
                    let tile_index = (*cstr_index).tile_index.add(tile_number as usize);
                    let mut k = 0u32;
                    while k < (*tile_index).nb_tps {
                        let next_tp_sot_pos = (*(*tile_index).tp_index.add(k as usize)).start_pos;
                        *((*p_j2k)
                            .m_specific_param
                            .m_decoder
                            .m_intersecting_tile_parts_offset
                            as *mut i64)
                            .add(idx as usize) = next_tp_sot_pos;
                        idx += 1;
                        k += 1;
                    }
                    i += 1;
                }
                j += 1;
            }

            (*p_j2k)
                .m_specific_param
                .m_decoder
                .m_num_intersecting_tile_parts = idx;

            let offsets = core::slice::from_raw_parts_mut(
                (*p_j2k)
                    .m_specific_param
                    .m_decoder
                    .m_intersecting_tile_parts_offset as *mut i64,
                (*p_j2k)
                    .m_specific_param
                    .m_decoder
                    .m_num_intersecting_tile_parts as usize,
            );
            offsets.sort_by(|a, b| {
                match compare_off_t(
                    a as *const i64 as *const core::ffi::c_void,
                    b as *const i64 as *const core::ffi::c_void,
                ) {
                    x if x < 0 => core::cmp::Ordering::Less,
                    0 => core::cmp::Ordering::Equal,
                    _ => core::cmp::Ordering::Greater,
                }
            });
        }
    }

    loop {
        if (*p_j2k).m_cp.tw == 1
            && (*p_j2k).m_cp.th == 1
            && !(*((*p_j2k).m_cp.tcps as *mut opj_tcp)).m_data.is_null()
        {
            l_current_tile_no = 0;
            (*p_j2k).m_current_tile_number = 0;
            (*p_j2k).m_specific_param.m_decoder.m_state |= J2K_STATE_DATA;
        } else {
            if opj_j2k_read_tile_header(
                p_j2k as OpjStubField,
                &mut l_current_tile_no as *mut u32 as OpjStubField,
                0,
                &mut l_tile_x0 as *mut i32 as OpjStubField,
                &mut l_tile_y0 as *mut i32 as OpjStubField,
                &mut l_tile_x1 as *mut i32 as OpjStubField,
                &mut l_tile_y1 as *mut i32 as OpjStubField,
                &mut l_nb_comps as *mut u32 as OpjStubField,
                &mut l_go_on as *mut i32 as OpjStubField,
                p_stream as OpjStubField,
                p_manager as OpjStubField,
            ) == 0
            {
                return 0;
            }

            if l_go_on == 0 {
                break;
            }
        }

        if opj_j2k_decode_tile(
            p_j2k as OpjStubField,
            l_current_tile_no,
            0,
            0,
            p_stream as OpjStubField,
            p_manager as OpjStubField,
        ) == 0
        {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Failed to decode tile\n".as_ptr(),
            );
            return 0;
        }

        event::opj_event_msg(
            p_manager,
            event::EVT_INFO,
            c"Tile has been decoded.\n".as_ptr(),
        );

        if opj_j2k_update_image_data(
            (*p_j2k).m_tcd as OpjStubField,
            (*p_j2k).m_output_image as OpjStubField,
        ) == 0
        {
            return 0;
        }

        let l_private_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
        if (*p_j2k).m_cp.tw == 1
            && (*p_j2k).m_cp.th == 1
            && !((*l_output_image).x0 == (*l_private_image).x0
                && (*l_output_image).y0 == (*l_private_image).y0
                && (*l_output_image).x1 == (*l_private_image).x1
                && (*l_output_image).y1 == (*l_private_image).y1)
        {
        } else {
            opj_j2k_tcp_data_destroy(
                ((*p_j2k).m_cp.tcps as *mut opj_tcp).add(l_current_tile_no as usize),
            );
        }

        event::opj_event_msg(
            p_manager,
            event::EVT_INFO,
            c"Image data has been updated with tile.\n\n".as_ptr(),
        );

        if cio::opj_stream_get_number_byte_left(p_stream) == 0
            && (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_NEOC
        {
            break;
        }
        nr_tiles += 1;
        if nr_tiles == (*p_j2k).m_cp.th.wrapping_mul((*p_j2k).m_cp.tw) {
            break;
        }
        if (*p_j2k)
            .m_specific_param
            .m_decoder
            .m_num_intersecting_tile_parts
            > 0
            && (*p_j2k)
                .m_specific_param
                .m_decoder
                .m_idx_intersecting_tile_parts
                == (*p_j2k)
                    .m_specific_param
                    .m_decoder
                    .m_num_intersecting_tile_parts
        {
            cio::opj_stream_seek(p_stream, end_pos + 2, p_manager);
            break;
        }
    }

    if opj_j2k_are_all_used_components_decoded(p_j2k, p_manager) == 0 {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_setup_decoding` (openjpeg/src/lib/openjp2/j2k.c:12151).
pub unsafe fn opj_j2k_setup_decoding(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_decode_tiles as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_decode_one_tile` (openjpeg/src/lib/openjp2/j2k.c:12170).
pub unsafe fn opj_j2k_decode_one_tile(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_go_on = 1i32;
    let mut l_current_tile_no = 0u32;
    let l_tile_no_to_dec = (*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec as u32;
    let mut l_tile_x0 = 0i32;
    let mut l_tile_y0 = 0i32;
    let mut l_tile_x1 = 0i32;
    let mut l_tile_y1 = 0i32;
    let mut l_nb_comps = 0u32;

    let cstr_index = (*p_j2k).cstr_index as *mut openjpeg::opj_codestream_index;
    if !(*cstr_index).tile_index.is_null() && !(*(*cstr_index).tile_index).tp_index.is_null() {
        let tile_index = (*cstr_index).tile_index.add(l_tile_no_to_dec as usize);
        if (*tile_index).nb_tps == 0 {
            if cio::opj_stream_read_seek(p_stream, (*cstr_index).main_head_end + 2, p_manager) == 0
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Problem with seek function\n".as_ptr(),
                );
                return 0;
            }
        } else {
            let sot_pos = (*(*tile_index).tp_index).start_pos;
            let mut l_marker = 0u32;
            if cio::opj_stream_read_seek(p_stream, sot_pos, p_manager) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Problem with seek function\n".as_ptr(),
                );
                return 0;
            }
            if cio::opj_stream_read_data(
                p_stream,
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                2,
                p_manager,
            ) != 2
            {
                event::opj_event_msg(p_manager, event::EVT_ERROR, c"Stream too short\n".as_ptr());
                return 0;
            }
            cio::opj_read_bytes_be(
                (*p_j2k).m_specific_param.m_decoder.m_header_data as *mut u8,
                &mut l_marker,
                2,
            );
            if l_marker != J2K_MS_SOT {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Did not get expected SOT marker\n".as_ptr(),
                );
                return 0;
            }
        }

        if (*p_j2k).m_specific_param.m_decoder.m_state == J2K_STATE_EOC {
            (*p_j2k).m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
        }
    }

    let l_nb_tiles = (*p_j2k).m_cp.tw.wrapping_mul((*p_j2k).m_cp.th);
    let mut i = 0u32;
    while i < l_nb_tiles {
        (*((*p_j2k).m_cp.tcps as *mut opj_tcp).add(i as usize)).m_current_tile_part_number = -1;
        i += 1;
    }

    loop {
        if opj_j2k_read_tile_header(
            p_j2k as OpjStubField,
            &mut l_current_tile_no as *mut u32 as OpjStubField,
            0,
            &mut l_tile_x0 as *mut i32 as OpjStubField,
            &mut l_tile_y0 as *mut i32 as OpjStubField,
            &mut l_tile_x1 as *mut i32 as OpjStubField,
            &mut l_tile_y1 as *mut i32 as OpjStubField,
            &mut l_nb_comps as *mut u32 as OpjStubField,
            &mut l_go_on as *mut i32 as OpjStubField,
            p_stream as OpjStubField,
            p_manager as OpjStubField,
        ) == 0
        {
            return 0;
        }

        if l_go_on == 0 {
            break;
        }

        if opj_j2k_decode_tile(
            p_j2k as OpjStubField,
            l_current_tile_no,
            0,
            0,
            p_stream as OpjStubField,
            p_manager as OpjStubField,
        ) == 0
        {
            return 0;
        }
        event::opj_event_msg(
            p_manager,
            event::EVT_INFO,
            c"Tile has been decoded.\n".as_ptr(),
        );

        if opj_j2k_update_image_data(
            (*p_j2k).m_tcd as OpjStubField,
            (*p_j2k).m_output_image as OpjStubField,
        ) == 0
        {
            return 0;
        }
        opj_j2k_tcp_data_destroy(
            ((*p_j2k).m_cp.tcps as *mut opj_tcp).add(l_current_tile_no as usize),
        );

        event::opj_event_msg(
            p_manager,
            event::EVT_INFO,
            c"Image data has been updated with tile.\n\n".as_ptr(),
        );

        if l_current_tile_no == l_tile_no_to_dec {
            if cio::opj_stream_read_seek(p_stream, (*cstr_index).main_head_end + 2, p_manager) == 0
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Problem with seek function\n".as_ptr(),
                );
                return 0;
            }
            break;
        } else {
            event::opj_event_msg(
                p_manager,
                event::EVT_WARNING,
                c"Tile read, decoded and updated is not the desired one.\n".as_ptr(),
            );
        }
    }

    if opj_j2k_are_all_used_components_decoded(p_j2k, p_manager) == 0 {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_setup_decoding_tile` (openjpeg/src/lib/openjp2/j2k.c:12310).
pub unsafe fn opj_j2k_setup_decoding_tile(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_decode_one_tile as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_move_data_from_codec_to_output_image` (openjpeg/src/lib/openjp2/j2k.c:12326).
pub unsafe fn opj_j2k_move_data_from_codec_to_output_image(
    p_j2k: OpjStubField,
    p_image: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_image = p_image as *mut openjpeg::opj_image;
    let p_output_image = (*p_j2k).m_output_image as *mut openjpeg::opj_image;

    if (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode > 0 {
        let newcomps = opj_malloc::opj_malloc(
            (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode as usize
                * core::mem::size_of::<openjpeg::opj_image_comp>(),
        ) as *mut openjpeg::opj_image_comp;
        if newcomps.is_null() {
            image::opj_image_destroy((*p_j2k).m_private_image as *mut openjpeg::opj_image);
            (*p_j2k).m_private_image = core::ptr::null_mut();
            return 0;
        }

        let p_image_comps = (*p_image).comps as *mut openjpeg::opj_image_comp;
        let output_comps = (*p_output_image).comps as *mut openjpeg::opj_image_comp;

        let mut compno = 0;
        while compno < (*p_image).numcomps {
            let comp = p_image_comps.add(compno as usize);
            openjpeg::opj_image_data_free((*comp).data);
            (*comp).data = core::ptr::null_mut();
            compno += 1;
        }

        compno = 0;
        while compno < (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode {
            let src_compno = *((*p_j2k)
                .m_specific_param
                .m_decoder
                .m_comps_indices_to_decode as *mut u32)
                .add(compno as usize);
            let src_comp = output_comps.add(src_compno as usize);
            let dst_comp = newcomps.add(compno as usize);
            core::ptr::copy_nonoverlapping(src_comp, dst_comp, 1);
            (*dst_comp).resno_decoded = (*src_comp).resno_decoded;
            (*dst_comp).data = (*src_comp).data;
            (*src_comp).data = core::ptr::null_mut();
            compno += 1;
        }

        compno = 0;
        while compno < (*p_image).numcomps {
            let comp = output_comps.add(compno as usize);
            debug_assert!((*comp).data.is_null());
            openjpeg::opj_image_data_free((*comp).data);
            (*comp).data = core::ptr::null_mut();
            compno += 1;
        }

        (*p_image).numcomps = (*p_j2k).m_specific_param.m_decoder.m_numcomps_to_decode;
        opj_malloc::opj_free((*p_image).comps as OpjStubField);
        (*p_image).comps = newcomps as *mut core::ffi::c_void;
    } else {
        let p_image_comps = (*p_image).comps as *mut openjpeg::opj_image_comp;
        let output_comps = (*p_output_image).comps as *mut openjpeg::opj_image_comp;
        let mut compno = 0;
        while compno < (*p_image).numcomps {
            let dst_comp = p_image_comps.add(compno as usize);
            let src_comp = output_comps.add(compno as usize);
            (*dst_comp).resno_decoded = (*src_comp).resno_decoded;
            openjpeg::opj_image_data_free((*dst_comp).data);
            (*dst_comp).data = (*src_comp).data;
            (*src_comp).data = core::ptr::null_mut();
            compno += 1;
        }
    }

    1
}

/// Original C function: `opj_j2k_decode` (openjpeg/src/lib/openjp2/j2k.c:12386).
pub unsafe fn opj_j2k_decode(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_image: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_image = p_image as *mut openjpeg::opj_image;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    if p_image.is_null() {
        return 0;
    }

    if (*p_j2k).m_cp.m_specific_param.m_dec.m_reduce > 0
        && !(*p_j2k).m_private_image.is_null()
        && (*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).numcomps > 0
        && !(*((*p_j2k).m_private_image as *mut openjpeg::opj_image))
            .comps
            .is_null()
        && (*((*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).comps
            as *mut openjpeg::opj_image_comp))
            .factor
            == (*p_j2k).m_cp.m_specific_param.m_dec.m_reduce
        && (*p_image).numcomps > 0
        && !(*p_image).comps.is_null()
        && (*((*p_image).comps as *mut openjpeg::opj_image_comp)).factor == 0
        && (*((*p_image).comps as *mut openjpeg::opj_image_comp))
            .data
            .is_null()
    {
        let mut it_comp = 0;
        while it_comp < (*p_image).numcomps {
            (*((*p_image).comps as *mut openjpeg::opj_image_comp).add(it_comp as usize)).factor =
                (*p_j2k).m_cp.m_specific_param.m_dec.m_reduce;
            it_comp += 1;
        }
        if opj_j2k_update_image_dimensions(p_image as OpjStubField, p_manager as OpjStubField) == 0
        {
            return 0;
        }
    }

    if (*p_j2k).m_output_image.is_null() {
        (*p_j2k).m_output_image = image::opj_image_create0() as *mut core::ffi::c_void;
        if (*p_j2k).m_output_image.is_null() {
            return 0;
        }
    }
    image::opj_copy_image_header(p_image, (*p_j2k).m_output_image as *mut openjpeg::opj_image);

    if opj_j2k_setup_decoding(p_j2k, p_manager) == 0 {
        return 0;
    }

    if opj_j2k_exec(
        p_j2k as OpjStubField,
        (*p_j2k).m_procedure_list as OpjStubField,
        p_stream,
        p_manager as OpjStubField,
    ) == 0
    {
        image::opj_image_destroy((*p_j2k).m_private_image as *mut openjpeg::opj_image);
        (*p_j2k).m_private_image = core::ptr::null_mut();
        return 0;
    }

    opj_j2k_move_data_from_codec_to_output_image(p_j2k as OpjStubField, p_image as OpjStubField)
}

/// Original C function: `opj_j2k_get_tile` (openjpeg/src/lib/openjp2/j2k.c:12444).
pub unsafe fn opj_j2k_get_tile(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_image: OpjStubField,
    p_manager: OpjStubField,
    tile_index: u32,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_image = p_image as *mut openjpeg::opj_image;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let private_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;

    if p_image.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"We need an image previously created.\n".as_ptr(),
        );
        return 0;
    }

    if (*p_image).numcomps < (*private_image).numcomps {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Image has less components than codestream.\n".as_ptr(),
        );
        return 0;
    }

    if tile_index >= (*p_j2k).m_cp.tw.wrapping_mul((*p_j2k).m_cp.th) {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Tile index provided by the user is incorrect.\n".as_ptr(),
        );
        return 0;
    }

    let l_tile_x = tile_index % (*p_j2k).m_cp.tw;
    let l_tile_y = tile_index / (*p_j2k).m_cp.tw;

    (*p_image).x0 = l_tile_x
        .wrapping_mul((*p_j2k).m_cp.tdx)
        .wrapping_add((*p_j2k).m_cp.tx0);
    if (*p_image).x0 < (*private_image).x0 {
        (*p_image).x0 = (*private_image).x0;
    }
    (*p_image).x1 = l_tile_x
        .wrapping_add(1)
        .wrapping_mul((*p_j2k).m_cp.tdx)
        .wrapping_add((*p_j2k).m_cp.tx0);
    if (*p_image).x1 > (*private_image).x1 {
        (*p_image).x1 = (*private_image).x1;
    }

    (*p_image).y0 = l_tile_y
        .wrapping_mul((*p_j2k).m_cp.tdy)
        .wrapping_add((*p_j2k).m_cp.ty0);
    if (*p_image).y0 < (*private_image).y0 {
        (*p_image).y0 = (*private_image).y0;
    }
    (*p_image).y1 = l_tile_y
        .wrapping_add(1)
        .wrapping_mul((*p_j2k).m_cp.tdy)
        .wrapping_add((*p_j2k).m_cp.ty0);
    if (*p_image).y1 > (*private_image).y1 {
        (*p_image).y1 = (*private_image).y1;
    }

    let mut l_img_comp = (*p_image).comps as *mut openjpeg::opj_image_comp;
    let private_comps = (*private_image).comps as *mut openjpeg::opj_image_comp;
    let mut compno = 0;
    while compno < (*private_image).numcomps {
        (*l_img_comp).factor = (*private_comps.add(compno as usize)).factor;

        (*l_img_comp).x0 = opj_intmath::opj_uint_ceildiv((*p_image).x0, (*l_img_comp).dx);
        (*l_img_comp).y0 = opj_intmath::opj_uint_ceildiv((*p_image).y0, (*l_img_comp).dy);
        let l_comp_x1 = opj_intmath::opj_int_ceildiv((*p_image).x1 as i32, (*l_img_comp).dx as i32);
        let l_comp_y1 = opj_intmath::opj_int_ceildiv((*p_image).y1 as i32, (*l_img_comp).dy as i32);

        (*l_img_comp).w = (opj_intmath::opj_int_ceildivpow2(l_comp_x1, (*l_img_comp).factor as i32)
            - opj_intmath::opj_int_ceildivpow2(
                (*l_img_comp).x0 as i32,
                (*l_img_comp).factor as i32,
            )) as u32;
        (*l_img_comp).h = (opj_intmath::opj_int_ceildivpow2(l_comp_y1, (*l_img_comp).factor as i32)
            - opj_intmath::opj_int_ceildivpow2(
                (*l_img_comp).y0 as i32,
                (*l_img_comp).factor as i32,
            )) as u32;

        l_img_comp = l_img_comp.add(1);
        compno += 1;
    }

    if (*p_image).numcomps > (*private_image).numcomps {
        compno = (*private_image).numcomps;
        while compno < (*p_image).numcomps {
            let comp = ((*p_image).comps as *mut openjpeg::opj_image_comp).add(compno as usize);
            openjpeg::opj_image_data_free((*comp).data);
            (*comp).data = core::ptr::null_mut();
            compno += 1;
        }
        (*p_image).numcomps = (*private_image).numcomps;
    }

    if !(*p_j2k).m_output_image.is_null() {
        image::opj_image_destroy((*p_j2k).m_output_image as *mut openjpeg::opj_image);
    }

    (*p_j2k).m_output_image = image::opj_image_create0() as *mut core::ffi::c_void;
    if (*p_j2k).m_output_image.is_null() {
        return 0;
    }
    image::opj_copy_image_header(p_image, (*p_j2k).m_output_image as *mut openjpeg::opj_image);

    (*p_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec = tile_index as i32;

    if opj_j2k_setup_decoding_tile(p_j2k, p_manager) == 0 {
        return 0;
    }

    if opj_j2k_exec(
        p_j2k as OpjStubField,
        (*p_j2k).m_procedure_list as OpjStubField,
        p_stream,
        p_manager as OpjStubField,
    ) == 0
    {
        image::opj_image_destroy((*p_j2k).m_private_image as *mut openjpeg::opj_image);
        (*p_j2k).m_private_image = core::ptr::null_mut();
        return 0;
    }

    opj_j2k_move_data_from_codec_to_output_image(p_j2k as OpjStubField, p_image as OpjStubField)
}

/// Original C function: `opj_j2k_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/j2k.c:12557).
pub unsafe fn opj_j2k_set_decoded_resolution_factor(
    p_j2k: *mut opj_j2k,
    res_factor: u32,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    (*p_j2k).m_cp.m_specific_param.m_dec.m_reduce = res_factor;

    if !(*p_j2k).m_private_image.is_null()
        && !(*((*p_j2k).m_private_image as *mut openjpeg::opj_image))
            .comps
            .is_null()
        && !(*p_j2k).m_specific_param.m_decoder.m_default_tcp.is_null()
        && !(*((*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp))
            .tccps
            .is_null()
    {
        let l_image = (*p_j2k).m_private_image as *mut openjpeg::opj_image;
        let l_default_tcp = (*p_j2k).m_specific_param.m_decoder.m_default_tcp as *mut opj_tcp;
        let l_tccps = (*l_default_tcp).tccps as *mut opj_tccp;
        let l_comps = (*l_image).comps as *mut openjpeg::opj_image_comp;

        for it_comp in 0..(*l_image).numcomps {
            let max_res = (*l_tccps.add(it_comp as usize)).numresolutions;
            if res_factor >= max_res {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Resolution factor is greater than the maximum resolution in the component.\n"
                        .as_ptr(),
                );
                return 0;
            }
            (*l_comps.add(it_comp as usize)).factor = res_factor;
        }
        return 1;
    }

    0
}

/// Original C function: `opj_j2k_encoder_set_extra_options` (openjpeg/src/lib/openjp2/j2k.c:12590).
pub unsafe fn opj_j2k_encoder_set_extra_options(
    p_j2k: *mut opj_j2k,
    p_options: *const *const i8,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    if p_options.is_null() {
        return 1;
    }

    let mut p_option_iter = p_options;
    while !(*p_option_iter).is_null() {
        let option_bytes = std::ffi::CStr::from_ptr(*p_option_iter).to_bytes();

        if option_bytes.starts_with(b"PLT=") {
            if option_bytes == b"PLT=YES" {
                (*p_j2k).m_specific_param.m_encoder.m_plt = 1;
            } else if option_bytes == b"PLT=NO" {
                (*p_j2k).m_specific_param.m_encoder.m_plt = 0;
            } else {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Invalid value for option.\n".as_ptr(),
                );
                return 0;
            }
        } else if option_bytes.starts_with(b"TLM=") {
            if option_bytes == b"TLM=YES" {
                (*p_j2k).m_specific_param.m_encoder.m_tlm = 1;
            } else if option_bytes == b"TLM=NO" {
                (*p_j2k).m_specific_param.m_encoder.m_tlm = 0;
            } else {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Invalid value for option.\n".as_ptr(),
                );
                return 0;
            }
        } else if option_bytes.starts_with(b"GUARD_BITS=") {
            let mut idx = b"GUARD_BITS=".len();
            while idx < option_bytes.len() && option_bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            let mut sign = 1i32;
            if idx < option_bytes.len() && (option_bytes[idx] == b'+' || option_bytes[idx] == b'-')
            {
                if option_bytes[idx] == b'-' {
                    sign = -1;
                }
                idx += 1;
            }
            let mut numgbits = 0i32;
            while idx < option_bytes.len() && option_bytes[idx].is_ascii_digit() {
                numgbits = numgbits
                    .wrapping_mul(10)
                    .wrapping_add((option_bytes[idx] - b'0') as i32);
                idx += 1;
            }
            numgbits = numgbits.wrapping_mul(sign);

            if !(0..=7).contains(&numgbits) {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Invalid value for option. Should be in [0,7]\n".as_ptr(),
                );
                return 0;
            }

            let cp = &mut (*p_j2k).m_cp as *mut opj_cp;
            for tileno in 0..((*cp).tw * (*cp).th) {
                let tcp = ((*cp).tcps as *mut opj_tcp).add(tileno as usize);
                for i in 0..(*p_j2k).m_specific_param.m_encoder.m_nb_comps {
                    let tccp = ((*tcp).tccps as *mut opj_tccp).add(i as usize);
                    (*tccp).numgbits = numgbits as u32;
                }
            }
        } else {
            event::opj_event_msg(p_manager, event::EVT_ERROR, c"Invalid option.\n".as_ptr());
            return 0;
        }

        p_option_iter = p_option_iter.add(1);
    }

    1
}

/// Original C function: `opj_j2k_encode` (openjpeg/src/lib/openjp2/j2k.c:12653).
pub unsafe fn opj_j2k_encode(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let mut l_max_tile_size = 0usize;
    let mut l_current_data: *mut u8 = core::ptr::null_mut();
    let mut l_reuse_data = 0;

    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());

    let p_tcd = (*p_j2k).m_tcd as *mut tcd::opj_tcd;
    let l_nb_tiles = (*p_j2k).m_cp.th.wrapping_mul((*p_j2k).m_cp.tw);
    if l_nb_tiles == 1 {
        l_reuse_data = 1;
    }

    let mut i = 0;
    while i < l_nb_tiles {
        if opj_j2k_pre_write_tile(
            p_j2k as OpjStubField,
            i,
            p_stream as OpjStubField,
            p_manager as OpjStubField,
        ) == 0
        {
            if !l_current_data.is_null() {
                opj_malloc::opj_free(l_current_data as OpjStubField);
            }
            return 0;
        }

        let mut j = 0;
        while j < (*(*p_tcd).image).numcomps {
            let l_tilec = (*(*(*p_tcd).tcd_image).tiles).comps.add(j as usize);
            if l_reuse_data != 0 {
                let l_img_comp =
                    ((*(*p_tcd).image).comps as *mut openjpeg::opj_image_comp).add(j as usize);
                (*l_tilec).data = (*l_img_comp).data as *mut i32;
                (*l_tilec).owns_data = 0;
            } else if tcd::opj_alloc_tile_component_data(l_tilec as OpjStubField) == 0 {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Error allocating tile component data.".as_ptr(),
                );
                if !l_current_data.is_null() {
                    opj_malloc::opj_free(l_current_data as OpjStubField);
                }
                return 0;
            }
            j += 1;
        }

        let l_current_tile_size =
            tcd::opj_tcd_get_encoder_input_buffer_size((*p_j2k).m_tcd as OpjStubField);
        if l_reuse_data == 0 {
            if l_current_tile_size > l_max_tile_size {
                let l_new_current_data =
                    opj_malloc::opj_realloc(l_current_data as OpjStubField, l_current_tile_size)
                        as *mut u8;
                if l_new_current_data.is_null() {
                    if !l_current_data.is_null() {
                        opj_malloc::opj_free(l_current_data as OpjStubField);
                    }
                    event::opj_event_msg(
                        p_manager,
                        event::EVT_ERROR,
                        c"Not enough memory to encode all tiles\n".as_ptr(),
                    );
                    return 0;
                }
                l_current_data = l_new_current_data;
                l_max_tile_size = l_current_tile_size;
            }
            if l_current_data.is_null() {
                debug_assert!(false);
                return 0;
            }

            opj_j2k_get_tile_data((*p_j2k).m_tcd as OpjStubField, l_current_data);

            if tcd::opj_tcd_copy_tile_data(
                (*p_j2k).m_tcd as OpjStubField,
                l_current_data as OpjStubField,
                l_current_tile_size,
            ) == 0
            {
                event::opj_event_msg(
                    p_manager,
                    event::EVT_ERROR,
                    c"Size mismatch between tile data and sent data.".as_ptr(),
                );
                opj_malloc::opj_free(l_current_data as OpjStubField);
                return 0;
            }
        }

        if opj_j2k_post_write_tile(
            p_j2k as OpjStubField,
            p_stream as OpjStubField,
            p_manager as OpjStubField,
        ) == 0
        {
            if !l_current_data.is_null() {
                opj_malloc::opj_free(l_current_data as OpjStubField);
            }
            return 0;
        }
        i += 1;
    }

    if !l_current_data.is_null() {
        opj_malloc::opj_free(l_current_data as OpjStubField);
    }
    1
}

/// Original C function: `opj_j2k_end_compress` (openjpeg/src/lib/openjp2/j2k.c:12761).
pub unsafe fn opj_j2k_end_compress(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    if opj_j2k_setup_end_compress(p_j2k, p_manager) == 0 {
        return 0;
    }

    if opj_j2k_exec(
        p_j2k as OpjStubField,
        (*p_j2k).m_procedure_list as OpjStubField,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_start_compress` (openjpeg/src/lib/openjp2/j2k.c:12777).
pub unsafe fn opj_j2k_start_compress(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_image: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_image = p_image as *mut openjpeg::opj_image;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());

    (*p_j2k).m_private_image = image::opj_image_create0() as *mut core::ffi::c_void;
    if (*p_j2k).m_private_image.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Failed to allocate image header.".as_ptr(),
        );
        return 0;
    }
    image::opj_copy_image_header(
        p_image,
        (*p_j2k).m_private_image as *mut openjpeg::opj_image,
    );

    if !(*p_image).comps.is_null() {
        let image_comps = (*p_image).comps as *mut openjpeg::opj_image_comp;
        let private_comps = (*((*p_j2k).m_private_image as *mut openjpeg::opj_image)).comps
            as *mut openjpeg::opj_image_comp;
        for it_comp in 0..(*p_image).numcomps {
            let image_comp = image_comps.add(it_comp as usize);
            if !(*image_comp).data.is_null() {
                (*private_comps.add(it_comp as usize)).data = (*image_comp).data;
                (*image_comp).data = core::ptr::null_mut();
            }
        }
    }

    if opj_j2k_setup_encoding_validation(p_j2k, p_manager) == 0 {
        return 0;
    }

    if opj_j2k_exec(
        p_j2k as OpjStubField,
        (*p_j2k).m_validation_list as OpjStubField,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    if opj_j2k_setup_header_writing(p_j2k, p_manager) == 0 {
        return 0;
    }

    if opj_j2k_exec(
        p_j2k as OpjStubField,
        (*p_j2k).m_procedure_list as OpjStubField,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_pre_write_tile` (openjpeg/src/lib/openjp2/j2k.c:12829).
pub unsafe fn opj_j2k_pre_write_tile(
    p_j2k: OpjStubField,
    p_tile_index: u32,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let _ = p_stream;
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    if p_tile_index != (*p_j2k).m_current_tile_number {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"The given tile index does not match.".as_ptr(),
        );
        return 0;
    }

    event::opj_event_msg(p_manager, event::EVT_INFO, c"tile number\n".as_ptr());

    (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_current_tile_part_number = 0;
    (*((*p_j2k).m_tcd as *mut tcd::opj_tcd)).cur_totnum_tp =
        (*((*p_j2k).m_cp.tcps as *mut opj_tcp).add(p_tile_index as usize)).m_nb_tile_parts;
    (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_current_poc_tile_part_number = 0;

    if tcd::opj_tcd_init_encode_tile(
        (*p_j2k).m_tcd as OpjStubField,
        (*p_j2k).m_current_tile_number,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_get_tile_dimensions` (openjpeg/src/lib/openjp2/j2k.c:12856).
pub unsafe fn opj_get_tile_dimensions(
    l_image: *mut openjpeg::opj_image,
    l_tilec: *mut tcd::opj_tcd_tilecomp,
    l_img_comp: *mut openjpeg::opj_image_comp,
    l_size_comp: *mut u32,
    l_width: *mut u32,
    l_height: *mut u32,
    l_offset_x: *mut u32,
    l_offset_y: *mut u32,
    l_image_width: *mut u32,
    l_stride: *mut u32,
    l_tile_offset: *mut u32,
) {
    let l_remaining: u32;

    *l_size_comp = (*l_img_comp).prec >> 3;
    l_remaining = (*l_img_comp).prec & 7;
    if l_remaining != 0 {
        *l_size_comp = (*l_size_comp).wrapping_add(1);
    }

    if *l_size_comp == 3 {
        *l_size_comp = 4;
    }

    *l_width = ((*l_tilec).x1 - (*l_tilec).x0) as u32;
    *l_height = ((*l_tilec).y1 - (*l_tilec).y0) as u32;
    *l_offset_x = opj_intmath::opj_uint_ceildiv((*l_image).x0, (*l_img_comp).dx);
    *l_offset_y = opj_intmath::opj_uint_ceildiv((*l_image).y0, (*l_img_comp).dy);
    *l_image_width = opj_intmath::opj_uint_ceildiv((*l_image).x1 - (*l_image).x0, (*l_img_comp).dx);
    *l_stride = (*l_image_width).wrapping_sub(*l_width);
    *l_tile_offset = ((*l_tilec).x0 as u32)
        .wrapping_sub(*l_offset_x)
        .wrapping_add(
            ((*l_tilec).y0 as u32)
                .wrapping_sub(*l_offset_y)
                .wrapping_mul(*l_image_width),
        );
}

/// Original C function: `opj_j2k_get_tile_data` (openjpeg/src/lib/openjp2/j2k.c:12889).
pub unsafe fn opj_j2k_get_tile_data(p_tcd: OpjStubField, mut p_data: *mut u8) {
    let p_tcd = p_tcd as *mut tcd::opj_tcd;
    let mut i = 0;

    while i < (*(*p_tcd).image).numcomps {
        let l_image = (*p_tcd).image;
        let l_tilec = (*(*(*p_tcd).tcd_image).tiles).comps.add(i as usize);
        let l_img_comp = ((*l_image).comps as *mut openjpeg::opj_image_comp).add(i as usize);
        let mut l_size_comp = 0u32;
        let mut l_width = 0u32;
        let mut l_height = 0u32;
        let mut l_offset_x = 0u32;
        let mut l_offset_y = 0u32;
        let mut l_image_width = 0u32;
        let mut l_stride = 0u32;
        let mut l_tile_offset = 0u32;

        opj_get_tile_dimensions(
            l_image,
            l_tilec,
            l_img_comp,
            &mut l_size_comp,
            &mut l_width,
            &mut l_height,
            &mut l_offset_x,
            &mut l_offset_y,
            &mut l_image_width,
            &mut l_stride,
            &mut l_tile_offset,
        );

        let mut l_src_ptr = ((*l_img_comp).data as *mut i32).add(l_tile_offset as usize);

        match l_size_comp {
            1 => {
                let mut l_dest_ptr = p_data as *mut i8;
                let mut j = 0;
                if (*l_img_comp).sgnd != 0 {
                    while j < l_height {
                        let mut k = 0;
                        while k < l_width {
                            *l_dest_ptr = *l_src_ptr as i8;
                            l_dest_ptr = l_dest_ptr.add(1);
                            l_src_ptr = l_src_ptr.add(1);
                            k += 1;
                        }
                        l_src_ptr = l_src_ptr.add(l_stride as usize);
                        j += 1;
                    }
                } else {
                    while j < l_height {
                        let mut k = 0;
                        while k < l_width {
                            *l_dest_ptr = (*l_src_ptr & 0xff) as i8;
                            l_dest_ptr = l_dest_ptr.add(1);
                            l_src_ptr = l_src_ptr.add(1);
                            k += 1;
                        }
                        l_src_ptr = l_src_ptr.add(l_stride as usize);
                        j += 1;
                    }
                }
                p_data = l_dest_ptr as *mut u8;
            }
            2 => {
                let mut l_dest_ptr = p_data as *mut i16;
                let mut j = 0;
                if (*l_img_comp).sgnd != 0 {
                    while j < l_height {
                        let mut k = 0;
                        while k < l_width {
                            *l_dest_ptr = *l_src_ptr as i16;
                            l_dest_ptr = l_dest_ptr.add(1);
                            l_src_ptr = l_src_ptr.add(1);
                            k += 1;
                        }
                        l_src_ptr = l_src_ptr.add(l_stride as usize);
                        j += 1;
                    }
                } else {
                    while j < l_height {
                        let mut k = 0;
                        while k < l_width {
                            *l_dest_ptr = (*l_src_ptr & 0xffff) as i16;
                            l_dest_ptr = l_dest_ptr.add(1);
                            l_src_ptr = l_src_ptr.add(1);
                            k += 1;
                        }
                        l_src_ptr = l_src_ptr.add(l_stride as usize);
                        j += 1;
                    }
                }
                p_data = l_dest_ptr as *mut u8;
            }
            4 => {
                let mut l_dest_ptr = p_data as *mut i32;
                let mut j = 0;
                while j < l_height {
                    let mut k = 0;
                    while k < l_width {
                        *l_dest_ptr = *l_src_ptr;
                        l_dest_ptr = l_dest_ptr.add(1);
                        l_src_ptr = l_src_ptr.add(1);
                        k += 1;
                    }
                    l_src_ptr = l_src_ptr.add(l_stride as usize);
                    j += 1;
                }
                p_data = l_dest_ptr as *mut u8;
            }
            _ => {}
        }

        i += 1;
    }
}

/// Original C function: `opj_j2k_post_write_tile` (openjpeg/src/lib/openjp2/j2k.c:12978).
pub unsafe fn opj_j2k_post_write_tile(
    p_j2k: OpjStubField,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    debug_assert!(!(*p_j2k)
        .m_specific_param
        .m_encoder
        .m_encoded_tile_data
        .is_null());

    let l_tile_size = (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_size;
    let mut l_available_data = l_tile_size;
    let mut l_current_data = (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_data as *mut u8;

    let mut l_nb_bytes_written = 0u32;
    if opj_j2k_write_first_tile_part(
        p_j2k as OpjStubField,
        l_current_data,
        &mut l_nb_bytes_written,
        l_available_data,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    l_current_data = l_current_data.add(l_nb_bytes_written as usize);
    l_available_data = l_available_data.wrapping_sub(l_nb_bytes_written);

    l_nb_bytes_written = 0;
    if opj_j2k_write_all_tile_parts(
        p_j2k as OpjStubField,
        l_current_data,
        &mut l_nb_bytes_written,
        l_available_data,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    l_available_data = l_available_data.wrapping_sub(l_nb_bytes_written);
    l_nb_bytes_written = l_tile_size.wrapping_sub(l_available_data);

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_data as *const u8,
        l_nb_bytes_written as usize,
        p_manager,
    ) != l_nb_bytes_written as usize
    {
        return 0;
    }

    (*p_j2k).m_current_tile_number = (*p_j2k).m_current_tile_number.wrapping_add(1);

    1
}

/// Original C function: `opj_j2k_setup_end_compress` (openjpeg/src/lib/openjp2/j2k.c:13022).
pub unsafe fn opj_j2k_setup_end_compress(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_eoc as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    if (*p_j2k).m_specific_param.m_encoder.m_tlm != 0
        && function_list::opj_procedure_list_add_procedure(
            (*p_j2k).m_procedure_list as OpjStubField,
            opj_j2k_write_updated_tlm as usize,
            p_manager as OpjStubField,
        ) == 0
    {
        return 0;
    }

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_epc as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_end_encoding as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_destroy_header_memory as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_setup_encoding_validation` (openjpeg/src/lib/openjp2/j2k.c:13057).
pub unsafe fn opj_j2k_setup_encoding_validation(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_validation_list as OpjStubField,
        opj_j2k_build_encoder as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_validation_list as OpjStubField,
        opj_j2k_encoding_validation as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_validation_list as OpjStubField,
        opj_j2k_mct_validation as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_setup_header_writing` (openjpeg/src/lib/openjp2/j2k.c:13082).
pub unsafe fn opj_j2k_setup_header_writing(
    p_j2k: *mut opj_j2k,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_init_info as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_soc as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_siz as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_cod as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_qcd as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_all_coc as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_all_qcc as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    if (*p_j2k).m_specific_param.m_encoder.m_tlm != 0 {
        if function_list::opj_procedure_list_add_procedure(
            (*p_j2k).m_procedure_list as OpjStubField,
            opj_j2k_write_tlm as usize,
            p_manager as OpjStubField,
        ) == 0
        {
            return 0;
        }

        if (*p_j2k).m_cp.rsiz == OPJ_PROFILE_CINEMA_4K {
            if function_list::opj_procedure_list_add_procedure(
                (*p_j2k).m_procedure_list as OpjStubField,
                opj_j2k_write_poc as usize,
                p_manager as OpjStubField,
            ) == 0
            {
                return 0;
            }
        }
    }

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_write_regions as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    if !(*p_j2k).m_cp.comment.is_null()
        && function_list::opj_procedure_list_add_procedure(
            (*p_j2k).m_procedure_list as OpjStubField,
            opj_j2k_write_com as usize,
            p_manager as OpjStubField,
        ) == 0
    {
        return 0;
    }

    if ((*p_j2k).m_cp.rsiz & (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT))
        == (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT)
        && function_list::opj_procedure_list_add_procedure(
            (*p_j2k).m_procedure_list as OpjStubField,
            opj_j2k_write_mct_data_group as usize,
            p_manager as OpjStubField,
        ) == 0
    {
        return 0;
    }

    if !(*p_j2k).cstr_index.is_null()
        && function_list::opj_procedure_list_add_procedure(
            (*p_j2k).m_procedure_list as OpjStubField,
            opj_j2k_get_end_header as usize,
            p_manager as OpjStubField,
        ) == 0
    {
        return 0;
    }

    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_create_tcd as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }
    if function_list::opj_procedure_list_add_procedure(
        (*p_j2k).m_procedure_list as OpjStubField,
        opj_j2k_update_rates as usize,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_first_tile_part` (openjpeg/src/lib/openjp2/j2k.c:13173).
pub unsafe fn opj_j2k_write_first_tile_part(
    p_j2k: OpjStubField,
    mut p_data: *mut u8,
    p_data_written: *mut u32,
    mut total_data_size: u32,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_tcd = (*p_j2k).m_tcd as *mut tcd::opj_tcd;
    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    let mut l_nb_bytes_written = 0u32;

    (*l_tcd).cur_pino = 0;
    (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_current_poc_tile_part_number = 0;

    let mut l_current_nb_bytes_written = 0u32;
    let l_begin_data = p_data;
    if opj_j2k_write_sot(
        p_j2k,
        p_data,
        total_data_size,
        &mut l_current_nb_bytes_written,
        p_stream,
        p_manager,
    ) == 0
    {
        return 0;
    }

    l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
    p_data = p_data.add(l_current_nb_bytes_written as usize);
    total_data_size = total_data_size.wrapping_sub(l_current_nb_bytes_written);

    if !(u32::from((*l_cp).rsiz) >= u32::from(OPJ_PROFILE_CINEMA_2K)
        && u32::from((*l_cp).rsiz) <= u32::from(OPJ_PROFILE_CINEMA_S4K))
    {
        let l_tcp = ((*l_cp).tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
        if (*l_tcp).poc != 0 {
            l_current_nb_bytes_written = 0;
            opj_j2k_write_poc_in_memory(p_j2k, p_data, &mut l_current_nb_bytes_written, p_manager);
            l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
            p_data = p_data.add(l_current_nb_bytes_written as usize);
            total_data_size = total_data_size.wrapping_sub(l_current_nb_bytes_written);
        }
    }

    l_current_nb_bytes_written = 0;
    if opj_j2k_write_sod(
        p_j2k as OpjStubField,
        l_tcd as OpjStubField,
        p_data,
        &mut l_current_nb_bytes_written,
        total_data_size,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        return 0;
    }

    l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
    *p_data_written = l_nb_bytes_written;

    cio::opj_write_bytes_be(l_begin_data.add(6), l_nb_bytes_written, 4);

    if (*p_j2k).m_specific_param.m_encoder.m_tlm != 0 {
        opj_j2k_update_tlm(p_j2k, l_nb_bytes_written);
    }

    1
}

/// Original C function: `opj_j2k_write_all_tile_parts` (openjpeg/src/lib/openjp2/j2k.c:13258).
pub unsafe fn opj_j2k_write_all_tile_parts(
    p_j2k: OpjStubField,
    mut p_data: *mut u8,
    p_data_written: *mut u32,
    mut total_data_size: u32,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;
    let l_tcd = (*p_j2k).m_tcd as *mut tcd::opj_tcd;
    let l_cp = &mut (*p_j2k).m_cp as *mut opj_cp;
    let l_tcp = ((*l_cp).tcps as *mut opj_tcp).add((*p_j2k).m_current_tile_number as usize);
    let mut l_nb_bytes_written = 0u32;

    let mut tot_num_tp =
        opj_j2k_get_num_tp(l_cp as OpjStubField, 0, (*p_j2k).m_current_tile_number);

    (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_current_tile_part_number = (*p_j2k)
        .m_specific_param
        .m_encoder
        .m_current_tile_part_number
        .wrapping_add(1);

    let mut tilepartno = 1u32;
    while tilepartno < tot_num_tp {
        (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_current_poc_tile_part_number = tilepartno;
        let mut l_current_nb_bytes_written = 0u32;
        let mut l_part_tile_size = 0u32;
        let l_begin_data = p_data;

        if opj_j2k_write_sot(
            p_j2k,
            p_data,
            total_data_size,
            &mut l_current_nb_bytes_written,
            p_stream,
            p_manager,
        ) == 0
        {
            return 0;
        }

        l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
        p_data = p_data.add(l_current_nb_bytes_written as usize);
        total_data_size = total_data_size.wrapping_sub(l_current_nb_bytes_written);
        l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

        l_current_nb_bytes_written = 0;
        if opj_j2k_write_sod(
            p_j2k as OpjStubField,
            l_tcd as OpjStubField,
            p_data,
            &mut l_current_nb_bytes_written,
            total_data_size,
            p_stream as OpjStubField,
            p_manager as OpjStubField,
        ) == 0
        {
            return 0;
        }

        p_data = p_data.add(l_current_nb_bytes_written as usize);
        l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
        total_data_size = total_data_size.wrapping_sub(l_current_nb_bytes_written);
        l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

        cio::opj_write_bytes_be(l_begin_data.add(6), l_part_tile_size, 4);

        if (*p_j2k).m_specific_param.m_encoder.m_tlm != 0 {
            opj_j2k_update_tlm(p_j2k, l_part_tile_size);
        }

        (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_current_tile_part_number = (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_current_tile_part_number
            .wrapping_add(1);
        tilepartno = tilepartno.wrapping_add(1);
    }

    let mut pino = 1u32;
    while pino <= (*l_tcp).numpocs {
        (*l_tcd).cur_pino = pino;

        tot_num_tp = opj_j2k_get_num_tp(l_cp as OpjStubField, pino, (*p_j2k).m_current_tile_number);
        tilepartno = 0;
        while tilepartno < tot_num_tp {
            (*p_j2k)
                .m_specific_param
                .m_encoder
                .m_current_poc_tile_part_number = tilepartno;
            let mut l_current_nb_bytes_written = 0u32;
            let mut l_part_tile_size = 0u32;
            let l_begin_data = p_data;

            if opj_j2k_write_sot(
                p_j2k,
                p_data,
                total_data_size,
                &mut l_current_nb_bytes_written,
                p_stream,
                p_manager,
            ) == 0
            {
                return 0;
            }

            l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
            p_data = p_data.add(l_current_nb_bytes_written as usize);
            total_data_size = total_data_size.wrapping_sub(l_current_nb_bytes_written);
            l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

            l_current_nb_bytes_written = 0;
            if opj_j2k_write_sod(
                p_j2k as OpjStubField,
                l_tcd as OpjStubField,
                p_data,
                &mut l_current_nb_bytes_written,
                total_data_size,
                p_stream as OpjStubField,
                p_manager as OpjStubField,
            ) == 0
            {
                return 0;
            }

            l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
            p_data = p_data.add(l_current_nb_bytes_written as usize);
            total_data_size = total_data_size.wrapping_sub(l_current_nb_bytes_written);
            l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

            cio::opj_write_bytes_be(l_begin_data.add(6), l_part_tile_size, 4);

            if (*p_j2k).m_specific_param.m_encoder.m_tlm != 0 {
                opj_j2k_update_tlm(p_j2k, l_part_tile_size);
            }

            (*p_j2k)
                .m_specific_param
                .m_encoder
                .m_current_tile_part_number = (*p_j2k)
                .m_specific_param
                .m_encoder
                .m_current_tile_part_number
                .wrapping_add(1);
            tilepartno = tilepartno.wrapping_add(1);
        }

        pino = pino.wrapping_add(1);
    }

    *p_data_written = l_nb_bytes_written;

    1
}

/// Original C function: `opj_j2k_write_updated_tlm` (openjpeg/src/lib/openjp2/j2k.c:13380).
pub unsafe fn opj_j2k_write_updated_tlm(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());

    let size_per_tile_part = if (*p_j2k).m_specific_param.m_encoder.m_ttlmi_is_byte != 0 {
        5usize
    } else {
        6usize
    };
    let l_tlm_size =
        size_per_tile_part * (*p_j2k).m_specific_param.m_encoder.m_total_tile_parts as usize;
    let l_tlm_position = 6 + (*p_j2k).m_specific_param.m_encoder.m_tlm_start;
    let l_current_position = cio::opj_stream_tell(p_stream);

    if cio::opj_stream_seek(p_stream, l_tlm_position, p_manager) == 0 {
        return 0;
    }

    if cio::opj_stream_write_data(
        p_stream,
        (*p_j2k).m_specific_param.m_encoder.m_tlm_sot_offsets_buffer as *const u8,
        l_tlm_size,
        p_manager,
    ) != l_tlm_size
    {
        return 0;
    }

    if cio::opj_stream_seek(p_stream, l_current_position, p_manager) == 0 {
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_end_encoding` (openjpeg/src/lib/openjp2/j2k.c:13416).
pub unsafe fn opj_j2k_end_encoding(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_stream;
    let _ = p_manager;

    tcd::opj_tcd_destroy((*p_j2k).m_tcd as OpjStubField);
    (*p_j2k).m_tcd = core::ptr::null_mut();

    if !(*p_j2k)
        .m_specific_param
        .m_encoder
        .m_tlm_sot_offsets_buffer
        .is_null()
    {
        opj_malloc::opj_free(
            (*p_j2k).m_specific_param.m_encoder.m_tlm_sot_offsets_buffer as OpjStubField,
        );
        (*p_j2k).m_specific_param.m_encoder.m_tlm_sot_offsets_buffer = core::ptr::null_mut();
        (*p_j2k)
            .m_specific_param
            .m_encoder
            .m_tlm_sot_offsets_current = core::ptr::null_mut();
    }

    if !(*p_j2k)
        .m_specific_param
        .m_encoder
        .m_encoded_tile_data
        .is_null()
    {
        opj_malloc::opj_free(
            (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_data as OpjStubField,
        );
        (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_data = core::ptr::null_mut();
    }

    (*p_j2k).m_specific_param.m_encoder.m_encoded_tile_size = 0;

    1
}

/// Original C function: `opj_j2k_destroy_header_memory` (openjpeg/src/lib/openjp2/j2k.c:13450).
pub unsafe fn opj_j2k_destroy_header_memory(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_stream;
    let _ = p_manager;

    if !(*p_j2k)
        .m_specific_param
        .m_encoder
        .m_header_tile_data
        .is_null()
    {
        opj_malloc::opj_free(
            (*p_j2k).m_specific_param.m_encoder.m_header_tile_data as OpjStubField,
        );
        (*p_j2k).m_specific_param.m_encoder.m_header_tile_data = core::ptr::null_mut();
    }

    (*p_j2k).m_specific_param.m_encoder.m_header_tile_data_size = 0;

    1
}

/// Original C function: `opj_j2k_init_info` (openjpeg/src/lib/openjp2/j2k.c:13473).
pub unsafe fn opj_j2k_init_info(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_stream.is_null());
    debug_assert!(!p_manager.is_null());
    let _ = p_stream;

    opj_j2k_calculate_tp(
        p_j2k as OpjStubField,
        &mut (*p_j2k).m_cp as *mut opj_cp as OpjStubField,
        &mut (*p_j2k).m_specific_param.m_encoder.m_total_tile_parts,
        (*p_j2k).m_private_image as OpjStubField,
        p_manager as OpjStubField,
    )
}

/// Original C function: `opj_j2k_create_tcd` (openjpeg/src/lib/openjp2/j2k.c:13538).
pub unsafe fn opj_j2k_create_tcd(
    p_j2k: *mut opj_j2k,
    p_stream: *mut cio::opj_stream_private,
    p_manager: *mut event::opj_event_mgr,
) -> i32 {
    debug_assert!(!p_j2k.is_null());
    debug_assert!(!p_manager.is_null());
    debug_assert!(!p_stream.is_null());
    let _ = p_stream;

    (*p_j2k).m_tcd = tcd::opj_tcd_create(0) as *mut core::ffi::c_void;

    if (*p_j2k).m_tcd.is_null() {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Not enough memory to create Tile Coder\n".as_ptr(),
        );
        return 0;
    }

    if tcd::opj_tcd_init(
        (*p_j2k).m_tcd as OpjStubField,
        (*p_j2k).m_private_image as OpjStubField,
        &mut (*p_j2k).m_cp as *mut opj_cp as OpjStubField,
        (*p_j2k).m_tp as OpjStubField,
    ) == 0
    {
        tcd::opj_tcd_destroy((*p_j2k).m_tcd as OpjStubField);
        (*p_j2k).m_tcd = core::ptr::null_mut();
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_tile` (openjpeg/src/lib/openjp2/j2k.c:13567).
pub unsafe fn opj_j2k_write_tile(
    p_j2k: OpjStubField,
    p_tile_index: u32,
    p_data: *mut u8,
    p_data_size: u32,
    p_stream: OpjStubField,
    p_manager: OpjStubField,
) -> i32 {
    let p_j2k = p_j2k as *mut opj_j2k;
    let p_stream = p_stream as *mut cio::opj_stream_private;
    let p_manager = p_manager as *mut event::opj_event_mgr;

    if opj_j2k_pre_write_tile(
        p_j2k as OpjStubField,
        p_tile_index,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error while opj_j2k_pre_write_tile with tile index\n".as_ptr(),
        );
        return 0;
    }

    let p_tcd = (*p_j2k).m_tcd as *mut tcd::opj_tcd;
    let mut j = 0;
    while j < (*(*p_tcd).image).numcomps {
        let l_tilec = (*(*(*p_tcd).tcd_image).tiles).comps.add(j as usize);
        if tcd::opj_alloc_tile_component_data(l_tilec as OpjStubField) == 0 {
            event::opj_event_msg(
                p_manager,
                event::EVT_ERROR,
                c"Error allocating tile component data.".as_ptr(),
            );
            return 0;
        }
        j += 1;
    }

    if tcd::opj_tcd_copy_tile_data(
        (*p_j2k).m_tcd as OpjStubField,
        p_data as OpjStubField,
        p_data_size as usize,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Size mismatch between tile data and sent data.".as_ptr(),
        );
        return 0;
    }

    if opj_j2k_post_write_tile(
        p_j2k as OpjStubField,
        p_stream as OpjStubField,
        p_manager as OpjStubField,
    ) == 0
    {
        event::opj_event_msg(
            p_manager,
            event::EVT_ERROR,
            c"Error while opj_j2k_post_write_tile with tile index\n".as_ptr(),
        );
        return 0;
    }

    1
}
