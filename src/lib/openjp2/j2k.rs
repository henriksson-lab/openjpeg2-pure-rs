//! JPEG 2000 codestream (`.j2k`) marker reader/writer and decode/encode orchestration.
//!
//! Translated from the OpenJPEG core module `j2k`.

use super::{cio, dwt, event, function_list, image, invert, mct, openjpeg, pi, tcd, thread};
use openjpeg::opj_prog_order::{Cprl, Lrcp, Pcrl, Rlcp, Rpcl, Unknown};
use std::ffi::CStr;
use std::io::Write;

// Translation scaffold for OpenJPEG core module `j2k`.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Thread-pool setup errors for the J2K codec.
pub enum J2kThreadError {
    TcdAlreadyCreated,
    ThreadPool(thread::ThreadError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Error returned when a J2K validation or procedure pipeline fails.
pub enum J2kProcedureError {
    ProcedureFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Errors while writing or encoding start-of-data tile payloads.
pub enum J2kSodError {
    OutputBufferTooSmall,
    TileEncodeFailed,
    PltWriteFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Errors while writing a J2K tile part.
pub enum J2kTilePartError {
    SotWriteFailed,
    SodWriteFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Errors while serializing J2K marker segment bodies.
pub enum J2kMarkerWriteError {
    CocBodyWriteFailed,
    QccBodyWriteFailed,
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
const J2K_TCD_MATRIX_MAX_LAYER_COUNT: i32 = 10;
const J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT: i32 = 10;
const J2K_CCP_QNTSTY_SEQNT: u32 = 2;
const MCT_TYPE_FLOAT: u8 = 2;
const MCT_TYPE_DECORRELATION: u8 = 1;
const MCT_TYPE_OFFSET: u8 = 2;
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
/// Mapping between packet progression enum values and marker strings.
pub struct j2k_prog_order {
    /// C type: `OPJ_PROG_ORDER`
    pub enum_prog: openjpeg::opj_prog_order,
    /// C type: `char[]`
    pub str_prog: &'static str,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
/// Strategy used to allocate quality layers during encoding.
pub enum QualityLayerAllocationStrategy {
    #[default]
    RateDistortionRatio,
    FixedDistortionRatio,
    FixedLayer,
}

#[derive(Clone, Copy, Debug, Default)]
/// Decoder marker dispatch entry for an in-memory marker segment.
struct MarkerHandler {
    /// C type: `u32`
    id: u32,
    /// C type: `u32`
    states: u32,
    /// Rust marker reader callback for a bounded marker payload.
    handler: Option<unsafe fn(&mut opj_j2k, &mut [u8], &mut dyn event::EventReporter) -> i32>,
}

static J2K_MEMORY_MARKER_HANDLER_TAB: [MarkerHandler; 23] = [
    MarkerHandler {
        id: J2K_MS_SOT,
        states: J2K_STATE_MH | J2K_STATE_TPHSOT,
        handler: Some(opj_j2k_read_sot),
    },
    MarkerHandler {
        id: J2K_MS_COD,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_cod),
    },
    MarkerHandler {
        id: J2K_MS_COC,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_coc),
    },
    MarkerHandler {
        id: J2K_MS_RGN,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_rgn),
    },
    MarkerHandler {
        id: J2K_MS_QCD,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_qcd),
    },
    MarkerHandler {
        id: J2K_MS_QCC,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_qcc),
    },
    MarkerHandler {
        id: J2K_MS_POC,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_poc),
    },
    MarkerHandler {
        id: J2K_MS_SIZ,
        states: J2K_STATE_MHSIZ,
        handler: Some(opj_j2k_read_siz),
    },
    MarkerHandler {
        id: J2K_MS_TLM,
        states: J2K_STATE_MH,
        handler: Some(opj_j2k_read_tlm),
    },
    MarkerHandler {
        id: J2K_MS_PLM,
        states: J2K_STATE_MH,
        handler: Some(opj_j2k_read_plm),
    },
    MarkerHandler {
        id: J2K_MS_PLT,
        states: J2K_STATE_TPH,
        handler: Some(opj_j2k_read_plt),
    },
    MarkerHandler {
        id: J2K_MS_PPM,
        states: J2K_STATE_MH,
        handler: Some(opj_j2k_read_ppm),
    },
    MarkerHandler {
        id: J2K_MS_PPT,
        states: J2K_STATE_TPH,
        handler: Some(opj_j2k_read_ppt),
    },
    MarkerHandler {
        id: J2K_MS_SOP,
        states: 0,
        handler: None,
    },
    MarkerHandler {
        id: J2K_MS_CRG,
        states: J2K_STATE_MH,
        handler: Some(opj_j2k_read_crg),
    },
    MarkerHandler {
        id: J2K_MS_COM,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_com),
    },
    MarkerHandler {
        id: J2K_MS_MCT,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_mct),
    },
    MarkerHandler {
        id: J2K_MS_CBD,
        states: J2K_STATE_MH,
        handler: Some(opj_j2k_read_cbd),
    },
    MarkerHandler {
        id: J2K_MS_CAP,
        states: J2K_STATE_MH,
        handler: Some(opj_j2k_read_cap),
    },
    MarkerHandler {
        id: J2K_MS_CPF,
        states: J2K_STATE_MH,
        handler: Some(opj_j2k_read_cpf),
    },
    MarkerHandler {
        id: J2K_MS_MCC,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_mcc),
    },
    MarkerHandler {
        id: J2K_MS_MCO,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: Some(opj_j2k_read_mco),
    },
    MarkerHandler {
        id: J2K_MS_UNK,
        states: J2K_STATE_MH | J2K_STATE_TPH,
        handler: None,
    },
];

#[derive(Clone, Copy, Debug, Default)]
/// Quantization exponent/mantissa pair for one subband.
pub struct opj_stepsize {
    /// C type: `i32`
    pub expn: i32,
    /// C type: `i32`
    pub mant: i32,
}

#[derive(Debug)]
/// Tile-component coding parameters for one component of one tile.
pub struct opj_tccp {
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
    /// C type: `opj_stepsize_t[]`
    pub stepsizes: *mut opj_stepsize,
    pub stepsizes_storage: Vec<opj_stepsize>,
    /// C type: `u32`
    pub numgbits: u32,
    /// C type: `i32`
    pub roishift: i32,
    /// C type: `u32[]`
    pub prcw: *mut u32,
    pub prcw_storage: Vec<u32>,
    /// C type: `u32[]`
    pub prch: *mut u32,
    pub prch_storage: Vec<u32>,
    /// C type: `i32`
    pub m_dc_level_shift: i32,
}

impl Default for opj_tccp {
    fn default() -> Self {
        Self {
            csty: 0,
            numresolutions: 0,
            cblkw: 0,
            cblkh: 0,
            cblksty: 0,
            qmfbid: 0,
            qntsty: 0,
            stepsizes: core::ptr::null_mut(),
            stepsizes_storage: Vec::new(),
            numgbits: 0,
            roishift: 0,
            prcw: core::ptr::null_mut(),
            prcw_storage: Vec::new(),
            prch: core::ptr::null_mut(),
            prch_storage: Vec::new(),
            m_dc_level_shift: 0,
        }
    }
}

impl Clone for opj_tccp {
    fn clone(&self) -> Self {
        let mut cloned = Self {
            csty: self.csty,
            numresolutions: self.numresolutions,
            cblkw: self.cblkw,
            cblkh: self.cblkh,
            cblksty: self.cblksty,
            qmfbid: self.qmfbid,
            qntsty: self.qntsty,
            stepsizes: core::ptr::null_mut(),
            stepsizes_storage: self.stepsizes_storage.clone(),
            numgbits: self.numgbits,
            roishift: self.roishift,
            prcw: core::ptr::null_mut(),
            prcw_storage: self.prcw_storage.clone(),
            prch: core::ptr::null_mut(),
            prch_storage: self.prch_storage.clone(),
            m_dc_level_shift: self.m_dc_level_shift,
        };
        if !cloned.stepsizes_storage.is_empty() {
            cloned.stepsizes = cloned.stepsizes_storage.as_mut_ptr();
        }
        if !cloned.prcw_storage.is_empty() {
            cloned.prcw = cloned.prcw_storage.as_mut_ptr();
        }
        if !cloned.prch_storage.is_empty() {
            cloned.prch = cloned.prch_storage.as_mut_ptr();
        }
        cloned
    }
}

#[derive(Debug, Default)]
/// Multi-component transform array payload.
pub struct opj_mct_data {
    /// C type: `J2K_MCT_ELEMENT_TYPE`
    pub m_element_type: u8,
    /// C type: `J2K_MCT_ARRAY_TYPE`
    pub m_array_type: u8,
    /// C type: `u32`
    pub m_index: u32,
    /// C type: `u8 *`
    pub m_data: *mut u8,
    pub m_data_storage: Vec<u8>,
    /// C type: `u32`
    pub m_data_size: u32,
}

impl Clone for opj_mct_data {
    fn clone(&self) -> Self {
        let mut cloned = Self {
            m_element_type: self.m_element_type,
            m_array_type: self.m_array_type,
            m_index: self.m_index,
            m_data: core::ptr::null_mut(),
            m_data_storage: self.m_data_storage.clone(),
            m_data_size: self.m_data_size,
        };
        if !cloned.m_data_storage.is_empty() {
            cloned.m_data = cloned.m_data_storage.as_mut_ptr();
        }
        cloned
    }
}

#[derive(Clone, Copy, Debug, Default)]
/// Simple MCC decorrelation record linking transform and offset arrays.
pub struct opj_simple_mcc_decorrelation_data {
    /// C type: `u32`
    pub m_index: u32,
    /// C type: `u32`
    pub m_nb_comps: u32,
    /// C type: `opj_mct_data_t *`
    pub m_decorrelation_array: *mut opj_mct_data,
    /// C type: `opj_mct_data_t *`
    pub m_offset_array: *mut opj_mct_data,
    /// C type: `OPJ_BITFIELD`
    pub m_is_irreversible: bool,
}

#[derive(Clone, Copy, Debug, Default)]
/// Packed packet-header marker data for PPM/PPT marker handling.
pub struct opj_ppx_struct {
    /// C type: `u8 *`
    pub m_data: *mut u8,
    /// C type: `u32`
    pub m_data_size: u32,
}

#[derive(Debug)]
/// Tile coding parameters shared by encoder and decoder paths.
pub struct opj_tcp {
    /// C type: `u32`
    pub csty: u32,
    /// C type: `OPJ_PROG_ORDER`
    pub prg: openjpeg::opj_prog_order,
    /// C type: `u32`
    pub numlayers: u32,
    /// C type: `u32`
    pub num_layers_to_decode: u32,
    /// C type: `u32`
    pub mct: u32,
    /// C type: `f32[]`
    pub rates: [f32; 100],
    /// C type: `u32`
    pub numpocs: u32,
    /// C type: `opj_poc_t[]`
    pub pocs: [openjpeg::opj_poc; J2K_MAX_POCS as usize],
    /// C type: `u32`
    pub ppt_markers_count: u32,
    /// C type: `opj_ppx *`
    pub ppt_markers: *mut opj_ppx_struct,
    pub ppt_markers_storage: Vec<opj_ppx_struct>,
    pub ppt_marker_data_storage: Vec<Vec<u8>>,
    /// C type: `u8 *`
    pub ppt_data: *mut u8,
    /// C type: `u8 *`
    pub ppt_buffer: *mut u8,
    pub ppt_buffer_storage: Vec<u8>,
    /// C type: `u32`
    pub ppt_data_size: u32,
    /// C type: `u32`
    pub ppt_len: u32,
    /// C type: `f32[]`
    pub distoratio: [f32; 100],
    /// C type: `opj_tccp_t *`
    pub tccps: *mut opj_tccp,
    pub tccps_storage: Vec<opj_tccp>,
    /// C type: `i32`
    pub m_current_tile_part_number: i32,
    /// C type: `u32`
    pub m_nb_tile_parts: u32,
    /// C type: `u8 *`
    pub m_data: *mut u8,
    pub m_data_storage: Vec<u8>,
    /// C type: `u32`
    pub m_data_size: u32,
    /// C type: `f64 *`
    pub mct_norms: *mut f64,
    pub mct_norms_storage: Vec<f64>,
    /// C type: `f32 *`
    pub m_mct_decoding_matrix: *mut f32,
    pub m_mct_decoding_matrix_storage: Vec<f32>,
    /// C type: `f32 *`
    pub m_mct_coding_matrix: *mut f32,
    pub m_mct_coding_matrix_storage: Vec<f32>,
    /// C type: `opj_mct_data_t *`
    pub m_mct_records: *mut opj_mct_data,
    pub m_mct_records_storage: Vec<opj_mct_data>,
    /// C type: `u32`
    pub m_nb_mct_records: u32,
    /// C type: `u32`
    pub m_nb_max_mct_records: u32,
    /// C type: `opj_simple_mcc_decorrelation_data_t *`
    pub m_mcc_records: *mut opj_simple_mcc_decorrelation_data,
    pub m_mcc_records_storage: Vec<opj_simple_mcc_decorrelation_data>,
    /// C type: `u32`
    pub m_nb_mcc_records: u32,
    /// C type: `u32`
    pub m_nb_max_mcc_records: u32,
    /// C type: `OPJ_BITFIELD`
    pub cod: bool,
    /// C type: `OPJ_BITFIELD`
    pub ppt: bool,
    /// C type: `OPJ_BITFIELD`
    pub poc: bool,
}

impl Default for opj_tcp {
    fn default() -> Self {
        Self {
            csty: 0,
            prg: Unknown,
            numlayers: 0,
            num_layers_to_decode: 0,
            mct: 0,
            rates: [0.0; 100],
            numpocs: 0,
            pocs: [openjpeg::opj_poc::default(); J2K_MAX_POCS as usize],
            ppt_markers_count: 0,
            ppt_markers: core::ptr::null_mut(),
            ppt_markers_storage: Vec::new(),
            ppt_marker_data_storage: Vec::new(),
            ppt_data: core::ptr::null_mut(),
            ppt_buffer: core::ptr::null_mut(),
            ppt_buffer_storage: Vec::new(),
            ppt_data_size: 0,
            ppt_len: 0,
            distoratio: [0.0; 100],
            tccps: core::ptr::null_mut(),
            tccps_storage: Vec::new(),
            m_current_tile_part_number: 0,
            m_nb_tile_parts: 0,
            m_data: core::ptr::null_mut(),
            m_data_storage: Vec::new(),
            m_data_size: 0,
            mct_norms: core::ptr::null_mut(),
            mct_norms_storage: Vec::new(),
            m_mct_decoding_matrix: core::ptr::null_mut(),
            m_mct_decoding_matrix_storage: Vec::new(),
            m_mct_coding_matrix: core::ptr::null_mut(),
            m_mct_coding_matrix_storage: Vec::new(),
            m_mct_records: core::ptr::null_mut(),
            m_mct_records_storage: Vec::new(),
            m_nb_mct_records: 0,
            m_nb_max_mct_records: 0,
            m_mcc_records: core::ptr::null_mut(),
            m_mcc_records_storage: Vec::new(),
            m_nb_mcc_records: 0,
            m_nb_max_mcc_records: 0,
            cod: false,
            ppt: false,
            poc: false,
        }
    }
}

impl Clone for opj_tcp {
    fn clone(&self) -> Self {
        let mut cloned = Self {
            csty: self.csty,
            prg: self.prg,
            numlayers: self.numlayers,
            num_layers_to_decode: self.num_layers_to_decode,
            mct: self.mct,
            rates: self.rates,
            numpocs: self.numpocs,
            pocs: self.pocs,
            ppt_markers_count: self.ppt_markers_count,
            ppt_markers: core::ptr::null_mut(),
            ppt_markers_storage: self.ppt_markers_storage.clone(),
            ppt_marker_data_storage: self.ppt_marker_data_storage.clone(),
            ppt_data: core::ptr::null_mut(),
            ppt_buffer: core::ptr::null_mut(),
            ppt_buffer_storage: self.ppt_buffer_storage.clone(),
            ppt_data_size: self.ppt_data_size,
            ppt_len: self.ppt_len,
            distoratio: self.distoratio,
            tccps: core::ptr::null_mut(),
            tccps_storage: self.tccps_storage.clone(),
            m_current_tile_part_number: self.m_current_tile_part_number,
            m_nb_tile_parts: self.m_nb_tile_parts,
            m_data: core::ptr::null_mut(),
            m_data_storage: self.m_data_storage.clone(),
            m_data_size: self.m_data_size,
            mct_norms: core::ptr::null_mut(),
            mct_norms_storage: self.mct_norms_storage.clone(),
            m_mct_decoding_matrix: core::ptr::null_mut(),
            m_mct_decoding_matrix_storage: self.m_mct_decoding_matrix_storage.clone(),
            m_mct_coding_matrix: core::ptr::null_mut(),
            m_mct_coding_matrix_storage: self.m_mct_coding_matrix_storage.clone(),
            m_mct_records: core::ptr::null_mut(),
            m_mct_records_storage: self.m_mct_records_storage.clone(),
            m_nb_mct_records: self.m_nb_mct_records,
            m_nb_max_mct_records: self.m_nb_max_mct_records,
            m_mcc_records: core::ptr::null_mut(),
            m_mcc_records_storage: self.m_mcc_records_storage.clone(),
            m_nb_mcc_records: self.m_nb_mcc_records,
            m_nb_max_mcc_records: self.m_nb_max_mcc_records,
            cod: self.cod,
            ppt: self.ppt,
            poc: self.poc,
        };
        if !cloned.tccps_storage.is_empty() {
            cloned.tccps = cloned.tccps_storage.as_mut_ptr();
        }
        if !cloned.ppt_markers_storage.is_empty() {
            cloned.ppt_markers = cloned.ppt_markers_storage.as_mut_ptr();
            let mut i = 0;
            while i < cloned.ppt_marker_data_storage.len() && i < cloned.ppt_markers_storage.len() {
                if !cloned.ppt_marker_data_storage[i].is_empty() {
                    cloned.ppt_markers_storage[i].m_data =
                        cloned.ppt_marker_data_storage[i].as_mut_ptr();
                } else {
                    cloned.ppt_markers_storage[i].m_data = core::ptr::null_mut();
                }
                i += 1;
            }
        }
        if !cloned.ppt_buffer_storage.is_empty() {
            cloned.ppt_buffer = cloned.ppt_buffer_storage.as_mut_ptr();
            if self.ppt_data == self.ppt_buffer {
                cloned.ppt_data = cloned.ppt_buffer;
            }
        }
        if !cloned.m_data_storage.is_empty() {
            cloned.m_data = cloned.m_data_storage.as_mut_ptr();
        }
        if !cloned.mct_norms_storage.is_empty() {
            cloned.mct_norms = cloned.mct_norms_storage.as_mut_ptr();
        }
        if !cloned.m_mct_decoding_matrix_storage.is_empty() {
            cloned.m_mct_decoding_matrix = cloned.m_mct_decoding_matrix_storage.as_mut_ptr();
        }
        if !cloned.m_mct_coding_matrix_storage.is_empty() {
            cloned.m_mct_coding_matrix = cloned.m_mct_coding_matrix_storage.as_mut_ptr();
        }
        if !cloned.m_mct_records_storage.is_empty() {
            let old_mct_records = self.m_mct_records;
            let new_mct_records = cloned.m_mct_records_storage.as_mut_ptr();
            cloned.m_mct_records = new_mct_records;
            if !cloned.m_mcc_records_storage.is_empty() {
                cloned.m_mcc_records = cloned.m_mcc_records_storage.as_mut_ptr();
                let mut i = 0;
                while i < cloned.m_mcc_records_storage.len() {
                    if !cloned.m_mcc_records_storage[i]
                        .m_decorrelation_array
                        .is_null()
                        && !old_mct_records.is_null()
                    {
                        let offset = unsafe {
                            cloned.m_mcc_records_storage[i]
                                .m_decorrelation_array
                                .offset_from(old_mct_records)
                        };
                        cloned.m_mcc_records_storage[i].m_decorrelation_array =
                            unsafe { new_mct_records.offset(offset) };
                    }
                    if !cloned.m_mcc_records_storage[i].m_offset_array.is_null()
                        && !old_mct_records.is_null()
                    {
                        let offset = unsafe {
                            cloned.m_mcc_records_storage[i]
                                .m_offset_array
                                .offset_from(old_mct_records)
                        };
                        cloned.m_mcc_records_storage[i].m_offset_array =
                            unsafe { new_mct_records.offset(offset) };
                    }
                    i += 1;
                }
            }
        } else if !cloned.m_mcc_records_storage.is_empty() {
            cloned.m_mcc_records = cloned.m_mcc_records_storage.as_mut_ptr();
        }
        cloned
    }
}

#[derive(Clone, Debug, Default)]
/// Encoder-only coding parameters stored in the coding-parameter union.
pub struct opj_encoding_param {
    /// C type: `u32`
    pub m_max_comp_size: u32,
    /// C type: `i32`
    pub m_tp_pos: i32,
    /// C type: `i32 *`
    pub m_matrice: *mut i32,
    pub m_matrice_storage: Vec<i32>,
    /// C type: `u8`
    pub m_tp_flag: u8,
    /// C type: `J2K_QUALITY_LAYER_ALLOCATION_STRATEGY`
    pub m_quality_layer_alloc_strategy: QualityLayerAllocationStrategy,
    /// C type: `OPJ_BITFIELD`
    pub m_tp_on: bool,
}

#[derive(Clone, Copy, Debug, Default)]
/// Decoder-only reduction and layer selection parameters.
pub struct opj_decoding_param {
    /// C type: `u32`
    pub m_reduce: u32,
    /// C type: `u32`
    pub m_layer: u32,
}

#[derive(Clone, Debug, Default)]
/// Rust representation of the coding-parameter encoder/decoder union.
pub struct opj_cp_specific_param {
    /// C type: `opj_decoding_param_t m_dec`
    pub m_dec: opj_decoding_param,
    /// C type: `opj_encoding_param_t m_enc`
    pub m_enc: opj_encoding_param,
}

#[derive(Clone, Debug, Default)]
/// Codestream coding parameters and tile coding parameter table.
pub struct opj_cp {
    /// C type: `u16`
    pub rsiz: u16,
    /// C type: `u32`
    pub tx0: u32,
    /// C type: `u32`
    pub ty0: u32,
    /// C type: `u32`
    pub tdx: u32,
    /// C type: `u32`
    pub tdy: u32,
    /// C type: `OPJ_CHAR *`
    pub comment: *mut u8,
    pub comment_storage: Vec<u8>,
    /// C type: `u32`
    pub tw: u32,
    /// C type: `u32`
    pub th: u32,
    /// C type: `u32`
    pub ppm_markers_count: u32,
    /// C type: `opj_ppx *`
    pub ppm_markers: *mut opj_ppx_struct,
    pub ppm_markers_storage: Vec<opj_ppx_struct>,
    pub ppm_marker_data_storage: Vec<Vec<u8>>,
    /// C type: `u8 *`
    pub ppm_data: *mut u8,
    /// C type: `u32`
    pub ppm_len: u32,
    /// C type: `u32`
    pub ppm_data_read: u32,
    /// C type: `u8 *`
    pub ppm_data_current: *mut u8,
    /// C type: `u8 *`
    pub ppm_buffer: *mut u8,
    pub ppm_buffer_storage: Vec<u8>,
    /// C type: `u8 *`
    pub ppm_data_first: *mut u8,
    /// C type: `u32`
    pub ppm_data_size: u32,
    /// C type: `i32`
    pub ppm_store: i32,
    /// C type: `i32`
    pub ppm_previous: i32,
    /// C type: `opj_tcp_t *`
    pub tcps: *mut opj_tcp,
    pub tcps_storage: Vec<opj_tcp>,
    /// C type: `union { opj_decoding_param_t m_dec; opj_encoding_param_t m_enc; }`
    pub m_specific_param: opj_cp_specific_param,
    /// C type: `OPJ_BOOL`
    pub strict: bool,
    /// C type: `OPJ_BITFIELD`
    pub ppm: bool,
    /// C type: `OPJ_BITFIELD`
    pub m_is_decoder: bool,
    /// C type: `OPJ_BITFIELD`
    pub allow_different_bit_depth_sign: bool,
}

#[derive(Clone, Copy, Debug, Default)]
/// One TLM marker tile-part length entry.
pub struct opj_j2k_tlm_tile_part_info {
    /// C type: `u16`
    pub m_tile_index: u16,
    /// C type: `u32`
    pub m_length: u32,
}

#[derive(Clone, Debug, Default)]
/// Parsed TLM marker table for tile-part indexing.
pub struct opj_j2k_tlm_info {
    /// C type: `u32`
    pub m_entries_count: u32,
    /// C type: `opj_j2k_tlm_tile_part_info_t *`
    pub m_tile_part_infos: *mut opj_j2k_tlm_tile_part_info,
    pub m_tile_part_infos_storage: Vec<opj_j2k_tlm_tile_part_info>,
    /// C type: `OPJ_BOOL`
    pub m_is_invalid: bool,
}

#[derive(Clone, Debug, Default)]
/// Decoder-specific mutable J2K state.
pub struct opj_j2k_dec {
    /// C type: `u32`
    pub m_state: u32,
    /// Default tile-coding parameters owned by the decoder.
    m_default_tcp_storage: Option<Box<opj_tcp>>,
    /// C type: `u8 *`
    pub m_header_data: *mut u8,
    pub m_header_data_storage: Vec<u8>,
    /// C type: `u32`
    pub m_header_data_size: u32,
    /// C type: `u32`
    pub m_sot_length: u32,
    /// C type: `u32`
    pub m_start_tile_x: u32,
    /// C type: `u32`
    pub m_start_tile_y: u32,
    /// C type: `u32`
    pub m_end_tile_x: u32,
    /// C type: `u32`
    pub m_end_tile_y: u32,
    /// C type: `i32`
    pub m_tile_ind_to_dec: i32,
    /// C type: `i64`
    pub m_last_sot_read_pos: i64,
    /// C type: `OPJ_BOOL`
    pub m_last_tile_part: bool,
    /// C type: `u32`
    pub m_numcomps_to_decode: u32,
    /// C type: `u32 *`
    pub m_comps_indices_to_decode: *mut u32,
    pub m_comps_indices_to_decode_storage: Vec<u32>,
    /// C type: `opj_j2k_tlm_info_t`
    pub m_tlm: opj_j2k_tlm_info,
    /// C type: `u32`
    pub m_idx_intersecting_tile_parts: u32,
    /// C type: `u32`
    pub m_num_intersecting_tile_parts: u32,
    /// C type: `i64 *`
    pub m_intersecting_tile_parts_offset: *mut i64,
    pub m_intersecting_tile_parts_offset_storage: Vec<i64>,
    /// C type: `OPJ_BITFIELD`
    pub m_can_decode: bool,
    /// C type: `OPJ_BITFIELD`
    pub m_discard_tiles: bool,
    /// C type: `OPJ_BITFIELD`
    pub m_skip_data: bool,
    /// C type: `OPJ_BITFIELD`
    pub m_nb_tile_parts_correction_checked: bool,
    /// C type: `OPJ_BITFIELD`
    pub m_nb_tile_parts_correction: bool,
}

#[derive(Clone, Debug, Default)]
/// Encoder-specific mutable J2K state.
pub struct opj_j2k_enc {
    /// C type: `u32`
    pub m_current_poc_tile_part_number: u32,
    /// C type: `u32`
    pub m_current_tile_part_number: u32,
    /// C type: `OPJ_BOOL`
    pub m_tlm: bool,
    /// C type: `OPJ_BOOL`
    pub m_ttlmi_is_byte: bool,
    /// C type: `i64`
    pub m_tlm_start: i64,
    /// C type: `u8 *`
    pub m_tlm_sot_offsets_buffer: *mut u8,
    pub m_tlm_sot_offsets_storage: Vec<u8>,
    /// C type: `u8 *`
    pub m_tlm_sot_offsets_current: *mut u8,
    /// C type: `u32`
    pub m_total_tile_parts: u32,
    /// C type: `u8 *`
    pub m_encoded_tile_data: *mut u8,
    pub m_encoded_tile_data_storage: Vec<u8>,
    /// C type: `u32`
    pub m_encoded_tile_size: u32,
    /// C type: `u8 *`
    pub m_header_tile_data: *mut u8,
    pub m_header_tile_data_storage: Vec<u8>,
    /// C type: `u32`
    pub m_header_tile_data_size: u32,
    /// C type: `OPJ_BOOL`
    pub m_plt: bool,
    /// C type: `u32`
    pub m_reserved_bytes_for_plt: u32,
    /// C type: `u32`
    pub m_nb_comps: u32,
}

#[derive(Clone, Debug, Default)]
/// Rust representation of the J2K encoder/decoder state union.
pub struct opj_j2k_specific_param {
    /// C type: `opj_j2k_dec_t m_decoder`
    pub m_decoder: opj_j2k_dec,
    /// C type: `opj_j2k_enc_t m_encoder`
    pub m_encoder: opj_j2k_enc,
}

#[derive(Default)]
/// Top-level J2K codec state for raw codestream encode/decode.
pub struct opj_j2k {
    /// C type: `OPJ_BOOL`
    pub m_is_decoder: bool,
    /// C type: `union { opj_j2k_dec_t m_decoder; opj_j2k_enc_t m_encoder; }`
    pub m_specific_param: opj_j2k_specific_param,
    /// Private image metadata and component storage owned by the codec.
    m_private_image_storage: Option<Box<openjpeg::opj_image>>,
    /// Output image assembled during decode before moving data to the caller image.
    m_output_image_storage: Option<Box<openjpeg::opj_image>>,
    /// C type: `opj_cp_t`
    pub m_cp: opj_cp,
    /// C type: `opj_procedure_list_t *`
    pub m_procedure_list: Option<function_list::ProcedureList<opj_j2k>>,
    /// C type: `opj_procedure_list_t *`
    pub m_validation_list: Option<function_list::ProcedureList<opj_j2k>>,
    /// C type: `opj_codestream_index_t *`
    cstr_index: *mut openjpeg::opj_codestream_index,
    /// Owned storage backing the transitional raw `cstr_index` view.
    cstr_index_storage: Option<Box<openjpeg::opj_codestream_index>>,
    /// C type: `u32`
    pub m_current_tile_number: u32,
    /// Tile coder owned by the codec while encoding or decoding.
    m_tcd_storage: Option<Box<tcd::opj_tcd>>,
    /// C type: `opj_thread_pool_t *`
    pub m_tp: Option<Box<thread::RustThreadPool>>,
    /// C type: `u32`
    pub ihdr_w: u32,
    /// C type: `u32`
    pub ihdr_h: u32,
    /// C type: `unsigned int`
    pub dump_state: u32,
}

/// Geometry and byte layout for extracting one decoded tile component.
#[derive(Clone, Copy, Debug, Default)]
pub struct TileDimensions {
    pub size_comp: u32,
    pub width: u32,
    pub height: u32,
    pub offset_x: u32,
    pub offset_y: u32,
    pub image_width: u32,
    pub stride: u32,
    pub tile_offset: u32,
}

macro_rules! j2k_procedure {
    ($procedure:ident, $function:ident) => {
        /// Zero-sized J2K procedure command used in the codec procedure pipeline.
        struct $procedure;

        impl function_list::Procedure<opj_j2k> for $procedure {
            fn run(
                &mut self,
                codec: &mut opj_j2k,
                stream: &mut dyn cio::CodecStream,
                events: &mut dyn event::EventReporter,
            ) -> Result<(), function_list::ProcedureError> {
                // Some wrapped procedures are safe fns, others are still `unsafe fn`;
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

j2k_procedure!(J2kReadHeaderProcedure, opj_j2k_read_header_procedure);
j2k_procedure!(
    J2kCopyDefaultTcpAndCreateTcd,
    opj_j2k_copy_default_tcp_and_create_tcd
);
j2k_procedure!(J2kDecodingValidation, opj_j2k_decoding_validation);
j2k_procedure!(J2kDecodeTiles, opj_j2k_decode_tiles);
j2k_procedure!(J2kDecodeOneTile, opj_j2k_decode_one_tile);
j2k_procedure!(J2kWriteEoc, opj_j2k_write_eoc);
j2k_procedure!(J2kWriteUpdatedTlm, opj_j2k_write_updated_tlm);
j2k_procedure!(J2kEncodingValidation, opj_j2k_encoding_validation);
j2k_procedure!(J2kInitInfo, opj_j2k_init_info);
j2k_procedure!(J2kWriteSoc, opj_j2k_write_soc);
j2k_procedure!(J2kWriteSiz, opj_j2k_write_siz);
j2k_procedure!(J2kWriteCod, opj_j2k_write_cod);
j2k_procedure!(J2kWriteQcd, opj_j2k_write_qcd);
j2k_procedure!(J2kWriteAllCoc, opj_j2k_write_all_coc);
j2k_procedure!(J2kWriteAllQcc, opj_j2k_write_all_qcc);
j2k_procedure!(J2kWriteTlm, opj_j2k_write_tlm);
j2k_procedure!(J2kWritePoc, opj_j2k_write_poc);
j2k_procedure!(J2kWriteRegions, opj_j2k_write_regions);
j2k_procedure!(J2kWriteCom, opj_j2k_write_com);
j2k_procedure!(J2kWriteMctDataGroup, opj_j2k_write_mct_data_group);
j2k_procedure!(J2kCreateTcd, opj_j2k_create_tcd);

/// No-op decoder construction procedure kept for translated pipeline shape.
struct J2kBuildDecoder;

impl function_list::Procedure<opj_j2k> for J2kBuildDecoder {
    fn run(
        &mut self,
        _codec: &mut opj_j2k,
        _stream: &mut dyn cio::CodecStream,
        _events: &mut dyn event::EventReporter,
    ) -> Result<(), function_list::ProcedureError> {
        Ok(())
    }
}

/// No-op encoder construction procedure kept for translated pipeline shape.
struct J2kBuildEncoder;

impl function_list::Procedure<opj_j2k> for J2kBuildEncoder {
    fn run(
        &mut self,
        _codec: &mut opj_j2k,
        _stream: &mut dyn cio::CodecStream,
        _events: &mut dyn event::EventReporter,
    ) -> Result<(), function_list::ProcedureError> {
        Ok(())
    }
}

/// J2K procedure command that writes optional EPC marker data.
struct J2kWriteEpc;

impl function_list::Procedure<opj_j2k> for J2kWriteEpc {
    fn run(
        &mut self,
        codec: &mut opj_j2k,
        stream: &mut dyn cio::CodecStream,
        _events: &mut dyn event::EventReporter,
    ) -> Result<(), function_list::ProcedureError> {
        if unsafe { opj_j2k_write_epc(codec, stream) } {
            Ok(())
        } else {
            Err(function_list::ProcedureError)
        }
    }
}

/// J2K procedure command that validates multi-component transform parameters.
struct J2kMctValidation;

impl function_list::Procedure<opj_j2k> for J2kMctValidation {
    fn run(
        &mut self,
        codec: &mut opj_j2k,
        _stream: &mut dyn cio::CodecStream,
        _events: &mut dyn event::EventReporter,
    ) -> Result<(), function_list::ProcedureError> {
        if unsafe { opj_j2k_mct_validation(codec) } {
            Ok(())
        } else {
            Err(function_list::ProcedureError)
        }
    }
}

/// J2K procedure command that records the main-header end position.
struct J2kGetEndHeader;

impl function_list::Procedure<opj_j2k> for J2kGetEndHeader {
    fn run(
        &mut self,
        codec: &mut opj_j2k,
        stream: &mut dyn cio::CodecStream,
        _events: &mut dyn event::EventReporter,
    ) -> Result<(), function_list::ProcedureError> {
        if unsafe { opj_j2k_get_end_header(codec, stream) } {
            Ok(())
        } else {
            Err(function_list::ProcedureError)
        }
    }
}

/// J2K procedure command that updates tile-layer rate targets.
struct J2kUpdateRates;

impl function_list::Procedure<opj_j2k> for J2kUpdateRates {
    fn run(
        &mut self,
        codec: &mut opj_j2k,
        stream: &mut dyn cio::CodecStream,
        _events: &mut dyn event::EventReporter,
    ) -> Result<(), function_list::ProcedureError> {
        if unsafe { opj_j2k_update_rates(codec, stream) } {
            Ok(())
        } else {
            Err(function_list::ProcedureError)
        }
    }
}

/// Original C function: `opj_j2k_update_tlm` (openjpeg/src/lib/openjp2/j2k.c:911).
pub unsafe fn opj_j2k_update_tlm(p_j2k: &mut opj_j2k, p_tile_part_size: u32) {
    unsafe {
        let encoder = &mut p_j2k.m_specific_param.m_encoder;
        let tile_index_bytes = if encoder.m_ttlmi_is_byte { 1 } else { 2 };
        let mut offset = encoder
            .m_tlm_sot_offsets_current
            .offset_from(encoder.m_tlm_sot_offsets_buffer) as usize;

        cio::opj_write_bytes_be_buf(
            &mut encoder.m_tlm_sot_offsets_storage[offset..],
            p_j2k.m_current_tile_number,
            tile_index_bytes,
        );
        offset += tile_index_bytes as usize;

        cio::opj_write_bytes_be_buf(
            &mut encoder.m_tlm_sot_offsets_storage[offset..],
            p_tile_part_size,
            4,
        );
        offset += 4;

        encoder.m_tlm_sot_offsets_current = encoder.m_tlm_sot_offsets_buffer.add(offset);
    }
}

/// Original C function: `opj_j2k_read_int16_to_float` (openjpeg/src/lib/openjp2/j2k.c:1447).
pub fn opj_j2k_read_int16_to_float(p_src_data: &[u8], p_dest_data: &mut [f32]) {
    assert!(p_src_data.len() >= p_dest_data.len() * core::mem::size_of::<i16>());
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<i16>())
        .zip(p_dest_data)
    {
        *dest = cio::opj_read_bytes_be_buf(src, 2) as f32;
    }
}

/// Original C function: `opj_j2k_read_int32_to_float` (openjpeg/src/lib/openjp2/j2k.c:1464).
pub fn opj_j2k_read_int32_to_float(p_src_data: &[u8], p_dest_data: &mut [f32]) {
    assert!(p_src_data.len() >= p_dest_data.len() * core::mem::size_of::<i32>());
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<i32>())
        .zip(p_dest_data)
    {
        *dest = cio::opj_read_bytes_be_buf(src, 4) as f32;
    }
}

/// Original C function: `opj_j2k_read_float32_to_float` (openjpeg/src/lib/openjp2/j2k.c:1481).
pub fn opj_j2k_read_float32_to_float(p_src_data: &[u8], p_dest_data: &mut [f32]) {
    assert!(p_src_data.len() >= std::mem::size_of_val(p_dest_data));
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<f32>())
        .zip(p_dest_data)
    {
        *dest = cio::opj_read_float_be(src);
    }
}

/// Original C function: `opj_j2k_read_float64_to_float` (openjpeg/src/lib/openjp2/j2k.c:1498).
pub fn opj_j2k_read_float64_to_float(p_src_data: &[u8], p_dest_data: &mut [f32]) {
    assert!(p_src_data.len() >= p_dest_data.len() * core::mem::size_of::<f64>());
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<f64>())
        .zip(p_dest_data)
    {
        *dest = cio::opj_read_double_be(src) as f32;
    }
}

/// Original C function: `opj_j2k_read_int16_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1515).
pub fn opj_j2k_read_int16_to_int32(p_src_data: &[u8], p_dest_data: &mut [i32]) {
    assert!(p_src_data.len() >= p_dest_data.len() * core::mem::size_of::<i16>());
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<i16>())
        .zip(p_dest_data)
    {
        *dest = cio::opj_read_bytes_be_buf(src, 2) as i32;
    }
}

/// Original C function: `opj_j2k_read_int32_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1532).
pub fn opj_j2k_read_int32_to_int32(p_src_data: &[u8], p_dest_data: &mut [i32]) {
    assert!(p_src_data.len() >= std::mem::size_of_val(p_dest_data));
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<i32>())
        .zip(p_dest_data)
    {
        *dest = cio::opj_read_bytes_be_buf(src, 4) as i32;
    }
}

/// Original C function: `opj_j2k_read_float32_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1549).
pub fn opj_j2k_read_float32_to_int32(p_src_data: &[u8], p_dest_data: &mut [i32]) {
    assert!(p_src_data.len() >= p_dest_data.len() * core::mem::size_of::<f32>());
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<f32>())
        .zip(p_dest_data)
    {
        *dest = cio::opj_read_float_be(src) as i32;
    }
}

/// Original C function: `opj_j2k_read_float64_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1566).
pub fn opj_j2k_read_float64_to_int32(p_src_data: &[u8], p_dest_data: &mut [i32]) {
    assert!(p_src_data.len() >= p_dest_data.len() * core::mem::size_of::<f64>());
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<f64>())
        .zip(p_dest_data)
    {
        *dest = cio::opj_read_double_be(src) as i32;
    }
}

/// Original C function: `opj_j2k_write_float_to_int16` (openjpeg/src/lib/openjp2/j2k.c:1583).
pub fn opj_j2k_write_float_to_int16(p_src_data: &[f32], p_dest_data: &mut [u8]) {
    assert!(p_dest_data.len() >= p_src_data.len() * core::mem::size_of::<i16>());
    for (src, dest) in p_src_data
        .iter()
        .zip(p_dest_data.chunks_exact_mut(core::mem::size_of::<i16>()))
    {
        cio::opj_write_bytes_be_buf(dest, *src as u32, 2);
    }
}

/// Original C function: `opj_j2k_write_float_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1600).
pub fn opj_j2k_write_float_to_int32(p_src_data: &[f32], p_dest_data: &mut [u8]) {
    assert!(p_dest_data.len() >= p_src_data.len() * core::mem::size_of::<i32>());
    for (src, dest) in p_src_data
        .iter()
        .zip(p_dest_data.chunks_exact_mut(core::mem::size_of::<i32>()))
    {
        cio::opj_write_bytes_be_buf(dest, *src as u32, 4);
    }
}

/// Original C function: `opj_j2k_write_float_to_float` (openjpeg/src/lib/openjp2/j2k.c:1617).
pub fn opj_j2k_write_float_to_float(p_src_data: &[f32], p_dest_data: &mut [u8]) {
    assert!(p_dest_data.len() >= std::mem::size_of_val(p_src_data));
    for (src, dest) in p_src_data
        .iter()
        .zip(p_dest_data.chunks_exact_mut(core::mem::size_of::<f32>()))
    {
        cio::opj_write_float_be(dest, *src);
    }
}

/// Original C function: `opj_j2k_write_float_to_float64` (openjpeg/src/lib/openjp2/j2k.c:1634).
pub fn opj_j2k_write_float_to_float64(p_src_data: &[f32], p_dest_data: &mut [u8]) {
    assert!(p_dest_data.len() >= p_src_data.len() * core::mem::size_of::<f64>());
    for (src, dest) in p_src_data
        .iter()
        .zip(p_dest_data.chunks_exact_mut(core::mem::size_of::<f64>()))
    {
        cio::opj_write_double_be(dest, *src as f64);
    }
}

/// Original C function: `opj_j2k_convert_progression_order` (openjpeg/src/lib/openjp2/j2k.c:1651).
pub fn opj_j2k_convert_progression_order(prg_order: openjpeg::opj_prog_order) -> &'static CStr {
    match prg_order {
        Cprl => c"CPRL",
        Lrcp => c"LRCP",
        Pcrl => c"PCRL",
        Rlcp => c"RLCP",
        Rpcl => c"RPCL",
        _ => c"",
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
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        debug_assert!(p_nb_pocs > 0);

        let step_c = 1u32;
        let step_r = p_num_comps * step_c;
        let step_l = p_nb_resolutions * step_r;
        let packet_array_size = (step_l as usize).saturating_mul(p_num_layers as usize);
        let mut packet_array_storage = vec![0u32; packet_array_size];
        let packet_array = packet_array_storage.as_mut_ptr();

        for i in 0..p_nb_pocs {
            let poc = p_pocs.add(i as usize);
            if tileno + 1 == (*poc).tile {
                let mut index = step_r * (*poc).resno0;
                let res_end = (*poc).resno1.min(p_nb_resolutions);
                let comp_end = (*poc).compno1.min(p_num_comps);
                let lay_end = (*poc).layno1.min(p_num_layers);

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
        let mut loss = false;
        for _layno in 0..p_num_layers {
            for _resno in 0..p_nb_resolutions {
                for _compno in 0..p_num_comps {
                    loss |= *packet_array.add(index as usize) != 1;
                    index += step_c;
                }
            }
        }

        if loss {
            p_manager.emit(
                event::EventKind::Error,
                c"Missing packets possible loss of data\n",
            );
        }

        !loss
    }
}

/// Original C function: `opj_j2k_get_num_tp` (openjpeg/src/lib/openjp2/j2k.c:1749).
pub fn opj_j2k_get_num_tp(cp: &mut opj_cp, pino: u32, tileno: u32) -> u32 {
    let mut tpnum = 1u32;
    let tcp = &cp.tcps_storage[tileno as usize];
    let l_current_poc = &tcp.pocs[pino as usize];
    let prog = opj_j2k_convert_progression_order(tcp.prg);
    let (comp_e, res_e, prc_e, lay_e) = (
        l_current_poc.comp_e,
        l_current_poc.res_e,
        l_current_poc.prc_e,
        l_current_poc.lay_e,
    );

    if cp.m_specific_param.m_enc.m_tp_on {
        let prog = prog.to_bytes();
        let mut i = 0usize;
        while i < 4 {
            let prog_ch = prog[i];
            match prog_ch {
                b'C' => tpnum = tpnum.wrapping_mul(comp_e),
                b'R' => tpnum = tpnum.wrapping_mul(res_e),
                b'P' => tpnum = tpnum.wrapping_mul(prc_e),
                b'L' => tpnum = tpnum.wrapping_mul(lay_e),
                _ => {}
            }
            if cp.m_specific_param.m_enc.m_tp_flag == prog_ch {
                cp.m_specific_param.m_enc.m_tp_pos = i as i32;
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
    cp: &mut opj_cp,
    p_nb_tiles: &mut u32,
    image: &openjpeg::opj_image,
) -> bool {
    unsafe {
        let l_nb_tiles = cp.tw * cp.th;
        let mut tcp = cp.tcps;

        *p_nb_tiles = 0;

        let mut tileno = 0;
        while tileno < l_nb_tiles {
            let mut cur_totnum_tp = 0u32;

            pi::opj_pi_update_encoding_parameters(image, cp, tileno);

            let mut pino = 0;
            while pino <= (*tcp).numpocs {
                let tp_num = opj_j2k_get_num_tp(cp, pino, tileno);
                *p_nb_tiles = (*p_nb_tiles).wrapping_add(tp_num);
                cur_totnum_tp = cur_totnum_tp.wrapping_add(tp_num);
                pino += 1;
            }
            (*tcp).m_nb_tile_parts = cur_totnum_tp;

            tcp = tcp.add(1);
            tileno += 1;
        }

        true
    }
}

/// Original C function: `opj_j2k_write_soc` (openjpeg/src/lib/openjp2/j2k.c:1887).
pub unsafe fn opj_j2k_write_soc(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_start_stream = p_j2k.m_specific_param.m_encoder.m_header_tile_data;

        cio::opj_write_bytes_be_buf(
            core::slice::from_raw_parts_mut(l_start_stream, 2),
            J2K_MS_SOC,
            2,
        );

        if p_stream.write(core::slice::from_raw_parts(l_start_stream, 2), p_manager) != Ok(2) {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_soc` (openjpeg/src/lib/openjp2/j2k.c:1927).
pub unsafe fn opj_j2k_read_soc(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let mut l_data = [0u8; 2];
        let cstr_index = p_j2k.cstr_index;

        if p_stream.read(&mut l_data[..2], &mut *p_manager) != Ok(2) {
            return false;
        }

        let l_marker = cio::opj_read_bytes_be_buf(&l_data, 2);
        if l_marker != J2K_MS_SOC {
            return false;
        }

        p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_MHSIZ;
        (*cstr_index).main_head_start = p_stream.tell() - 2;

        p_manager.emit(event::EventKind::Info, c"Start to read j2k main header.\n");

        opj_j2k_add_mhmarker(cstr_index, J2K_MS_SOC, (*cstr_index).main_head_start, 2);

        true
    }
}

/// Original C function: `opj_j2k_write_siz` (openjpeg/src/lib/openjp2/j2k.c:1968).
pub unsafe fn opj_j2k_write_siz(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_image =
            p_j2k.m_private_image_storage.as_deref_mut().unwrap() as *mut openjpeg::opj_image;
        let cp = &mut p_j2k.m_cp as *mut opj_cp;
        let l_size_len = 40u32 + 3u32.wrapping_mul((*l_image).numcomps);
        let mut l_img_comp = (*l_image).comps;

        let mut l_header_data = vec![0u8; l_size_len as usize];
        let mut offset = 0usize;

        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_SIZ, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_size_len - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*cp).rsiz as u32, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_image).x1, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_image).y1, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_image).x0, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_image).y0, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*cp).tdx, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*cp).tdy, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*cp).tx0, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*cp).ty0, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_image).numcomps, 2);
        offset += 2;

        let mut i = 0;
        while i < (*l_image).numcomps {
            cio::opj_write_bytes_be_buf(
                &mut l_header_data[offset..],
                (*l_img_comp).prec - 1 + ((*l_img_comp).sgnd << 7),
                1,
            );
            offset += 1;
            cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_img_comp).dx, 1);
            offset += 1;
            cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_img_comp).dy, 1);
            offset += 1;
            l_img_comp = l_img_comp.add(1);
            i += 1;
        }

        if p_stream.write(&l_header_data[..l_size_len as usize], p_manager)
            != Ok(l_size_len as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_siz` (openjpeg/src/lib/openjp2/j2k.c:2074).
pub unsafe fn opj_j2k_read_siz(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        let l_image = p_j2k.m_private_image_storage.as_deref_mut().unwrap();
        let l_cp = &mut p_j2k.m_cp;

        if p_header_size < 36 {
            p_manager.emit(event::EventKind::Error, c"Error with SIZ marker size\n");
            return 0;
        }

        let l_remaining_size = p_header_size - 36;
        let l_nb_comp = l_remaining_size / 3;
        let l_nb_comp_remain = l_remaining_size % 3;
        if l_nb_comp_remain != 0 {
            p_manager.emit(event::EventKind::Error, c"Error with SIZ marker size\n");
            return 0;
        }

        let mut offset = 0usize;
        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;
        l_cp.rsiz = l_tmp as u16;
        l_image.x1 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        l_image.y1 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        l_image.x0 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        l_image.y0 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        l_cp.tdx = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        l_cp.tdy = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        l_cp.tx0 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        l_cp.ty0 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
        offset += 4;
        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;

        if l_tmp < 16385 {
            l_image.numcomps = l_tmp;
        } else {
            p_manager.emit(
                event::EventKind::Error,
                c"Error with SIZ marker: number of component is illegal\n",
            );
            return 0;
        }

        if l_image.numcomps != l_nb_comp {
            p_manager.emit(event::EventKind::Error, c"Error with SIZ marker: number of component is not compatible with the remaining number of parameters\n");
            return 0;
        }

        if l_image.x0 >= l_image.x1 || l_image.y0 >= l_image.y1 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error with SIZ marker: negative or zero image size\n",
            );
            return 0;
        }

        if l_cp.tdx == 0 || l_cp.tdy == 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error with SIZ marker: invalid tile size\n",
            );
            return 0;
        }

        let l_tx1 = l_cp.tx0.saturating_add(l_cp.tdx);
        let l_ty1 = l_cp.ty0.saturating_add(l_cp.tdy);
        if l_cp.tx0 > l_image.x0
            || l_cp.ty0 > l_image.y0
            || l_tx1 <= l_image.x0
            || l_ty1 <= l_image.y0
        {
            p_manager.emit(
                event::EventKind::Error,
                c"Error with SIZ marker: illegal tile offset\n",
            );
            return 0;
        }

        if p_j2k.dump_state == 0 {
            let siz_w = l_image.x1 - l_image.x0;
            let siz_h = l_image.y1 - l_image.y0;
            if p_j2k.ihdr_w > 0
                && p_j2k.ihdr_h > 0
                && (p_j2k.ihdr_w != siz_w || p_j2k.ihdr_h != siz_h)
            {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Error with SIZ marker: IHDR dimensions do not match SIZ dimensions\n",
                );
                return 0;
            }
        }

        l_image.comps_storage =
            vec![openjpeg::opj_image_comp::default(); l_image.numcomps as usize];
        l_image.comps = l_image.comps_storage.as_mut_ptr();

        let mut l_img_comp = l_image.comps;
        let mut l_prec0 = 0u32;
        let mut l_sgnd0 = 0u32;
        let mut i = 0u32;
        while i < l_image.numcomps {
            let tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;
            (*l_img_comp).prec = (tmp & 0x7f) + 1;
            (*l_img_comp).sgnd = tmp >> 7;

            if p_j2k.dump_state == 0 {
                if i == 0 {
                    l_prec0 = (*l_img_comp).prec;
                    l_sgnd0 = (*l_img_comp).sgnd;
                } else if !l_cp.allow_different_bit_depth_sign
                    && ((*l_img_comp).prec != l_prec0 || (*l_img_comp).sgnd != l_sgnd0)
                {
                    p_manager.emit(event::EventKind::Warning, c"Despite JP2 BPC!=255, precision and/or sgnd values differ between components\n");
                }
            }

            let tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;
            (*l_img_comp).dx = tmp;
            let tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;
            (*l_img_comp).dy = tmp;

            if (*l_img_comp).dx < 1
                || (*l_img_comp).dx > 255
                || (*l_img_comp).dy < 1
                || (*l_img_comp).dy > 255
            {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Invalid component dx/dy values in SIZ marker\n",
                );
                return 0;
            }

            if (*l_img_comp).prec > 31 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Invalid component precision in SIZ marker\n",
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

        l_cp.tw = (l_image.x1 - l_cp.tx0).div_ceil(l_cp.tdx);
        l_cp.th = (l_image.y1 - l_cp.ty0).div_ceil(l_cp.tdy);

        if l_cp.tw == 0 || l_cp.th == 0 || l_cp.tw > 65535 / l_cp.th {
            p_manager.emit(event::EventKind::Error, c"Invalid number of tiles\n");
            return 0;
        }
        let l_nb_tiles = l_cp.tw.wrapping_mul(l_cp.th);

        if p_j2k.m_specific_param.m_decoder.m_discard_tiles {
            p_j2k.m_specific_param.m_decoder.m_start_tile_x =
                (p_j2k.m_specific_param.m_decoder.m_start_tile_x - l_cp.tx0) / l_cp.tdx;
            p_j2k.m_specific_param.m_decoder.m_start_tile_y =
                (p_j2k.m_specific_param.m_decoder.m_start_tile_y - l_cp.ty0) / l_cp.tdy;
            p_j2k.m_specific_param.m_decoder.m_end_tile_x =
                (p_j2k.m_specific_param.m_decoder.m_end_tile_x - l_cp.tx0).div_ceil(l_cp.tdx);
            p_j2k.m_specific_param.m_decoder.m_end_tile_y =
                (p_j2k.m_specific_param.m_decoder.m_end_tile_y - l_cp.ty0).div_ceil(l_cp.tdy);
        } else {
            p_j2k.m_specific_param.m_decoder.m_start_tile_x = 0;
            p_j2k.m_specific_param.m_decoder.m_start_tile_y = 0;
            p_j2k.m_specific_param.m_decoder.m_end_tile_x = l_cp.tw;
            p_j2k.m_specific_param.m_decoder.m_end_tile_y = l_cp.th;
        }

        l_cp.tcps_storage
            .resize(l_nb_tiles as usize, opj_tcp::default());
        l_cp.tcps = l_cp.tcps_storage.as_mut_ptr();

        let l_default_tcp = p_j2k
            .m_specific_param
            .m_decoder
            .m_default_tcp_storage
            .as_deref_mut()
            .unwrap() as *mut opj_tcp;
        (*l_default_tcp)
            .tccps_storage
            .resize(l_image.numcomps as usize, opj_tccp::default());
        (*l_default_tcp).tccps = (*l_default_tcp).tccps_storage.as_mut_ptr();
        i = 0;
        while i < l_image.numcomps {
            let tccp = (*l_default_tcp).tccps.add(i as usize);
            (*tccp)
                .stepsizes_storage
                .resize(OPJ_J2K_MAXBANDS as usize, opj_stepsize::default());
            (*tccp).stepsizes = (*tccp).stepsizes_storage.as_mut_ptr();
            (*tccp).prcw_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
            (*tccp).prcw = (*tccp).prcw_storage.as_mut_ptr();
            (*tccp).prch_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
            (*tccp).prch = (*tccp).prch_storage.as_mut_ptr();
            i += 1;
        }

        (*l_default_tcp).m_mct_records_storage.resize(
            OPJ_J2K_MCT_DEFAULT_NB_RECORDS as usize,
            opj_mct_data::default(),
        );
        (*l_default_tcp).m_mct_records = (*l_default_tcp).m_mct_records_storage.as_mut_ptr();
        (*l_default_tcp).m_nb_max_mct_records = OPJ_J2K_MCT_DEFAULT_NB_RECORDS;

        (*l_default_tcp).m_mcc_records_storage.resize(
            OPJ_J2K_MCC_DEFAULT_NB_RECORDS as usize,
            opj_simple_mcc_decorrelation_data::default(),
        );
        (*l_default_tcp).m_mcc_records = (*l_default_tcp).m_mcc_records_storage.as_mut_ptr();
        (*l_default_tcp).m_nb_max_mcc_records = OPJ_J2K_MCC_DEFAULT_NB_RECORDS;

        i = 0;
        while i < l_image.numcomps {
            let comp = l_image.comps.add(i as usize);
            if (*comp).sgnd == 0 {
                (*(*l_default_tcp).tccps.add(i as usize)).m_dc_level_shift =
                    1i32 << ((*comp).prec - 1);
            }
            i += 1;
        }

        let mut l_current_tile_param = l_cp.tcps;
        i = 0;
        while i < l_nb_tiles {
            (*l_current_tile_param)
                .tccps_storage
                .resize(l_image.numcomps as usize, opj_tccp::default());
            (*l_current_tile_param).tccps = (*l_current_tile_param).tccps_storage.as_mut_ptr();
            let mut j = 0;
            while j < l_image.numcomps {
                let tccp = (*l_current_tile_param).tccps.add(j as usize);
                (*tccp)
                    .stepsizes_storage
                    .resize(OPJ_J2K_MAXBANDS as usize, opj_stepsize::default());
                (*tccp).stepsizes = (*tccp).stepsizes_storage.as_mut_ptr();
                (*tccp).prcw_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
                (*tccp).prcw = (*tccp).prcw_storage.as_mut_ptr();
                (*tccp).prch_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
                (*tccp).prch = (*tccp).prch_storage.as_mut_ptr();
                j += 1;
            }

            l_current_tile_param = l_current_tile_param.add(1);
            i += 1;
        }

        image::opj_image_comp_header_update(l_image, l_cp);
        opj_j2k_allocate_tile_element_cstr_index(p_j2k);

        p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_MH;

        1
    }
}

/// Original C function: `opj_j2k_write_com` (openjpeg/src/lib/openjp2/j2k.c:2498).
pub unsafe fn opj_j2k_write_com(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_comment = p_j2k.m_cp.comment as *const i8;
        let l_comment_size = std::ffi::CStr::from_ptr(l_comment).to_bytes().len() as u32;
        let l_total_com_size = l_comment_size + 6;
        let encoder = &mut p_j2k.m_specific_param.m_encoder;

        if l_total_com_size > encoder.m_header_tile_data_size {
            encoder
                .m_header_tile_data_storage
                .resize(l_total_com_size as usize, 0);
            encoder.m_header_tile_data = encoder.m_header_tile_data_storage.as_mut_ptr();
            encoder.m_header_tile_data_size = l_total_com_size;
        }

        let l_header_data =
            core::slice::from_raw_parts_mut(encoder.m_header_tile_data, l_total_com_size as usize);
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_COM, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_total_com_size - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], 1, 2);
        offset += 2;
        l_header_data[offset..offset + l_comment_size as usize].copy_from_slice(
            core::slice::from_raw_parts(l_comment as *const u8, l_comment_size as usize),
        );

        if p_stream.write(&l_header_data[..l_total_com_size as usize], p_manager)
            != Ok(l_total_com_size as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_com` (openjpeg/src/lib/openjp2/j2k.c:2563).
pub unsafe fn opj_j2k_read_com(
    _p_j2k: &mut opj_j2k,
    _p_header_data: &mut [u8],
    _p_manager: &mut dyn event::EventReporter,
) -> i32 {
    1
}

/// Original C function: `opj_j2k_write_cod` (openjpeg/src/lib/openjp2/j2k.c:2582).
pub unsafe fn opj_j2k_write_cod(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_cp = &mut p_j2k.m_cp;
        let l_tcp = l_cp.tcps.add(p_j2k.m_current_tile_number as usize);
        let l_code_size = 9 + opj_j2k_get_sp_cod_sp_coc_size(p_j2k, p_j2k.m_current_tile_number, 0);
        let mut l_remaining_size = l_code_size;

        let mut l_header_data = vec![0u8; l_code_size as usize];
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_COD, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_code_size - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_tcp).csty, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_tcp).prg as u32, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_tcp).numlayers, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_tcp).mct, 1);
        offset += 1;

        l_remaining_size -= 9;
        if !opj_j2k_write_sp_cod_sp_coc(
            p_j2k,
            p_j2k.m_current_tile_number,
            0,
            &mut l_header_data[offset..],
            &mut l_remaining_size,
            p_manager,
        ) {
            p_manager.emit(event::EventKind::Error, c"Error writing COD marker\n");
            return false;
        }

        if l_remaining_size != 0 {
            p_manager.emit(event::EventKind::Error, c"Error writing COD marker\n");
            return false;
        }

        if p_stream.write(&l_header_data[..l_code_size as usize], p_manager)
            != Ok(l_code_size as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_cod` (openjpeg/src/lib/openjp2/j2k.c:2665).
pub unsafe fn opj_j2k_read_cod(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_cp = &mut p_j2k.m_cp;
        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            l_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap() as *mut opj_tcp
        };
        let mut p_header_size = p_header_size;

        (*l_tcp).cod = true;

        if p_header_size < 5 {
            p_manager.emit(event::EventKind::Error, c"Error reading COD marker\n");
            return 0;
        }

        let mut offset = 0usize;
        (*l_tcp).csty = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        if ((*l_tcp).csty & !(J2K_CP_CSTY_PRT | J2K_CP_CSTY_SOP | J2K_CP_CSTY_EPH)) != 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Unknown Scod value in COD marker\n",
            );
            return 0;
        }

        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        (*l_tcp).prg = match l_tmp {
            0 => Lrcp,
            1 => Rlcp,
            2 => Rpcl,
            3 => Pcrl,
            4 => Cprl,
            _ => Unknown,
        };
        if (*l_tcp).prg == Unknown {
            p_manager.emit(
                event::EventKind::Error,
                c"Unknown progression order in COD marker\n",
            );
            (*l_tcp).prg = Unknown;
        }

        (*l_tcp).numlayers = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;
        if (*l_tcp).numlayers < 1 || (*l_tcp).numlayers > 65535 {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid number of layers in COD marker\n",
            );
            return 0;
        }

        if l_cp.m_specific_param.m_dec.m_layer != 0 {
            (*l_tcp).num_layers_to_decode = l_cp.m_specific_param.m_dec.m_layer;
        } else {
            (*l_tcp).num_layers_to_decode = (*l_tcp).numlayers;
        }

        (*l_tcp).mct = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        if (*l_tcp).mct > 1 {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid multiple component transformation\n",
            );
            return 0;
        }

        p_header_size -= 5;
        let l_tccps = (*l_tcp).tccps;
        for i in 0..l_nb_comp {
            (*l_tccps.add(i as usize)).csty = (*l_tcp).csty & J2K_CCP_CSTY_PRT;
        }

        if opj_j2k_read_sp_cod_sp_coc(
            p_j2k,
            0,
            &p_header_data[offset..],
            &mut p_header_size,
            p_manager,
        ) == 0
        {
            p_manager.emit(event::EventKind::Error, c"Error reading COD marker\n");
            return 0;
        }

        if p_header_size != 0 {
            p_manager.emit(event::EventKind::Error, c"Error reading COD marker\n");
            return 0;
        }

        opj_j2k_copy_tile_component_parameters(&mut *p_j2k);
        1
    }
}

/// Original C function: `opj_j2k_write_coc` (openjpeg/src/lib/openjp2/j2k.c:2792).
pub fn opj_j2k_write_coc(
    p_j2k: &mut opj_j2k,
    p_comp_no: u32,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let l_nb_comps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let l_comp_room = if l_nb_comps <= 256 { 1 } else { 2 };
    let l_coc_size = 5
        + l_comp_room
        + opj_j2k_get_sp_cod_sp_coc_size(p_j2k, p_j2k.m_current_tile_number, p_comp_no);
    if l_coc_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
        p_j2k
            .m_specific_param
            .m_encoder
            .m_header_tile_data_storage
            .resize(l_coc_size as usize, 0);
        p_j2k.m_specific_param.m_encoder.m_header_tile_data = p_j2k
            .m_specific_param
            .m_encoder
            .m_header_tile_data_storage
            .as_mut_ptr();
        p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_coc_size;
    }

    // Move the header scratch out so write_coc_in_memory can take &mut p_j2k
    // without aliasing it; restored after streaming (heap buffer preserved).
    let mut buf = core::mem::take(&mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage);
    let result =
        opj_j2k_write_coc_in_memory(p_j2k, p_comp_no, &mut buf[..l_coc_size as usize], p_manager);
    let ok = match result {
        Ok(l_written_size) => {
            p_stream.write(&buf[..l_written_size as usize], p_manager)
                == Ok(l_written_size as usize)
        }
        Err(_) => false,
    };
    p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage = buf;

    ok
}

/// Original C function: `opj_j2k_compare_coc` (openjpeg/src/lib/openjp2/j2k.c:2843).
pub fn opj_j2k_compare_coc(p_j2k: &opj_j2k, p_first_comp_no: u32, p_second_comp_no: u32) -> bool {
    let l_cp = &p_j2k.m_cp;
    let l_tcp = &l_cp.tcps_storage[p_j2k.m_current_tile_number as usize];

    if l_tcp.tccps_storage[p_first_comp_no as usize].csty
        != l_tcp.tccps_storage[p_second_comp_no as usize].csty
    {
        return false;
    }

    opj_j2k_compare_sp_cod_sp_coc(
        p_j2k,
        p_j2k.m_current_tile_number,
        p_first_comp_no,
        p_second_comp_no,
    )
}

/// Original C function: `opj_j2k_write_coc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:2864).
pub fn opj_j2k_write_coc_in_memory(
    p_j2k: &mut opj_j2k,
    p_comp_no: u32,
    p_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> Result<u32, J2kMarkerWriteError> {
    let tile = p_j2k.m_current_tile_number as usize;
    let l_nb_comps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let l_comp_room = if l_nb_comps <= 256 { 1 } else { 2 };
    let l_coc_size = 5
        + l_comp_room
        + opj_j2k_get_sp_cod_sp_coc_size(p_j2k, p_j2k.m_current_tile_number, p_comp_no);
    let mut l_remaining_size = l_coc_size;
    // Copy csty before the write_sp_cod_sp_coc call re-borrows p_j2k mutably.
    let l_csty = p_j2k.m_cp.tcps_storage[tile].tccps_storage[p_comp_no as usize].csty;

    assert!(p_data.len() >= l_coc_size as usize);
    let mut offset = 0usize;
    cio::opj_write_bytes_be_buf(&mut p_data[offset..], J2K_MS_COC, 2);
    offset += 2;
    cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_coc_size - 2, 2);
    offset += 2;
    cio::opj_write_bytes_be_buf(&mut p_data[offset..], p_comp_no, l_comp_room);
    offset += l_comp_room as usize;
    cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_csty, 1);
    offset += 1;

    l_remaining_size -= 5 + l_comp_room;
    // Safety: forwards p_j2k to the still-unsafe body writer; no aliasing since
    // every earlier p_j2k read was copied into a local above.
    let ok = unsafe {
        opj_j2k_write_sp_cod_sp_coc(
            p_j2k,
            p_j2k.m_current_tile_number,
            0,
            &mut p_data[offset..],
            &mut l_remaining_size,
            p_manager,
        )
    };
    if !ok {
        return Err(J2kMarkerWriteError::CocBodyWriteFailed);
    }
    Ok(l_coc_size)
}

/// Original C function: `opj_j2k_get_max_coc_size` (openjpeg/src/lib/openjp2/j2k.c:2914).
pub fn opj_j2k_get_max_coc_size(p_j2k: &opj_j2k) -> u32 {
    let l_nb_tiles = p_j2k.m_cp.tw * p_j2k.m_cp.th;
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let mut l_max = 0u32;

    for i in 0..l_nb_tiles {
        for j in 0..l_nb_comp {
            l_max = l_max.max(opj_j2k_get_sp_cod_sp_coc_size(p_j2k, i, j));
        }
    }

    6 + l_max
}

/// Original C function: `opj_j2k_read_coc` (openjpeg/src/lib/openjp2/j2k.c:2942).
pub fn opj_j2k_read_coc(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let l_comp_room = if l_nb_comp <= 256 { 1 } else { 2 };
    let mut p_header_size = p_header_size;

    if p_header_size < l_comp_room + 1 {
        p_manager.emit(event::EventKind::Error, c"Error reading COC marker\n");
        return 0;
    }
    let mut offset = 0usize;
    let l_comp_no = cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_comp_room);
    offset += l_comp_room as usize;
    p_header_size -= l_comp_room + 1;
    if l_comp_no >= l_nb_comp {
        p_manager.emit(
            event::EventKind::Error,
            c"Error reading COC marker (bad number of components)\n",
        );
        return 0;
    }

    let l_csty = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    offset += 1;
    // Write csty into the in-use tcp (tile-part header state selects the tile's
    // tcp, otherwise the decoder's default tcp); scope the borrow so p_j2k is
    // free again for the read_sp_cod_sp_coc delegation below.
    {
        let l_tccp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            let tile = p_j2k.m_current_tile_number as usize;
            &mut p_j2k.m_cp.tcps_storage[tile].tccps_storage[l_comp_no as usize]
        } else {
            &mut p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap()
                .tccps_storage[l_comp_no as usize]
        };
        l_tccp.csty = l_csty;
    }

    // Safety: read_sp_cod_sp_coc is still an unsafe function; the tccp borrow
    // above has ended, so p_j2k is exclusively borrowed here.
    let sp_ok = unsafe {
        opj_j2k_read_sp_cod_sp_coc(
            p_j2k,
            l_comp_no,
            &p_header_data[offset..],
            &mut p_header_size,
            p_manager,
        )
    };
    if sp_ok == 0 {
        p_manager.emit(event::EventKind::Error, c"Error reading COC marker\n");
        return 0;
    }

    if p_header_size != 0 {
        p_manager.emit(event::EventKind::Error, c"Error reading COC marker\n");
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_write_qcd` (openjpeg/src/lib/openjp2/j2k.c:3001).
pub unsafe fn opj_j2k_write_qcd(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_qcd_size = 4 + opj_j2k_get_s_qcd_s_qcc_size(p_j2k, p_j2k.m_current_tile_number, 0);
        let mut l_remaining_size = l_qcd_size;

        let mut l_header_data = vec![0u8; l_qcd_size as usize];
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_QCD, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_qcd_size - 2, 2);
        offset += 2;
        l_remaining_size -= 4;

        if !opj_j2k_write_s_qcd_s_qcc(
            p_j2k,
            p_j2k.m_current_tile_number,
            0,
            &mut l_header_data[offset..],
            &mut l_remaining_size,
            p_manager,
        ) {
            p_manager.emit(event::EventKind::Error, c"Error writing QCD marker\n");
            return false;
        }

        if l_remaining_size != 0 {
            p_manager.emit(event::EventKind::Error, c"Error writing QCD marker\n");
            return false;
        }

        if p_stream.write(&l_header_data, p_manager) != Ok(l_qcd_size as usize) {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_qcd` (openjpeg/src/lib/openjp2/j2k.c:3069).
pub unsafe fn opj_j2k_read_qcd(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let mut p_header_size = p_header_data.len() as u32;
        if opj_j2k_read_s_qcd_s_qcc(p_j2k, 0, p_header_data, &mut p_header_size, p_manager) == 0 {
            p_manager.emit(event::EventKind::Error, c"Error reading QCD marker\n");
            return 0;
        }

        if p_header_size != 0 {
            p_manager.emit(event::EventKind::Error, c"Error reading QCD marker\n");
            return 0;
        }

        opj_j2k_copy_tile_quantization_parameters(p_j2k);
        1
    }
}

/// Original C function: `opj_j2k_write_qcc` (openjpeg/src/lib/openjp2/j2k.c:3097).
pub fn opj_j2k_write_qcc(
    p_j2k: &mut opj_j2k,
    p_comp_no: u32,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let l_qcc_size = 5
        + opj_j2k_get_s_qcd_s_qcc_size(p_j2k, p_j2k.m_current_tile_number, p_comp_no)
        + if l_numcomps <= 256 { 0 } else { 1 };
    if l_qcc_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
        p_j2k
            .m_specific_param
            .m_encoder
            .m_header_tile_data_storage
            .resize(l_qcc_size as usize, 0);
        p_j2k.m_specific_param.m_encoder.m_header_tile_data = p_j2k
            .m_specific_param
            .m_encoder
            .m_header_tile_data_storage
            .as_mut_ptr();
        p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_qcc_size;
    }

    // Move the header scratch out so write_qcc_in_memory can take &mut p_j2k
    // without aliasing it; restored after streaming (heap buffer preserved).
    let mut buf = core::mem::take(&mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage);
    let result =
        opj_j2k_write_qcc_in_memory(p_j2k, p_comp_no, &mut buf[..l_qcc_size as usize], p_manager);
    let ok = match result {
        Ok(l_written_size) => {
            p_stream.write(&buf[..l_written_size as usize], p_manager)
                == Ok(l_written_size as usize)
        }
        Err(_) => false,
    };
    p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage = buf;

    ok
}

/// Original C function: `opj_j2k_compare_qcc` (openjpeg/src/lib/openjp2/j2k.c:3142).
pub fn opj_j2k_compare_qcc(p_j2k: &opj_j2k, p_first_comp_no: u32, p_second_comp_no: u32) -> bool {
    opj_j2k_compare_s_qcd_s_qcc(
        p_j2k,
        p_j2k.m_current_tile_number,
        p_first_comp_no,
        p_second_comp_no,
    )
}

/// Original C function: `opj_j2k_write_qcc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:3149).
pub fn opj_j2k_write_qcc_in_memory(
    p_j2k: &mut opj_j2k,
    p_comp_no: u32,
    p_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> Result<u32, J2kMarkerWriteError> {
    let numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let comp_room = if numcomps <= 256 { 1 } else { 2 };
    let quantization_payload_size =
        opj_j2k_get_s_qcd_s_qcc_size(p_j2k, p_j2k.m_current_tile_number, p_comp_no);
    let mut l_qcc_size = 6 + quantization_payload_size;
    let mut l_remaining_size = l_qcc_size;
    assert!(p_data.len() >= (4 + comp_room + quantization_payload_size) as usize);
    let mut offset = 0usize;

    cio::opj_write_bytes_be_buf(&mut p_data[offset..], J2K_MS_QCC, 2);
    offset += 2;

    if comp_room == 1 {
        l_qcc_size -= 1;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_qcc_size - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], p_comp_no, 1);
        offset += 1;
        l_remaining_size -= 6;
    } else {
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_qcc_size - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], p_comp_no, 2);
        offset += 2;
        l_remaining_size -= 6;
    }

    // Safety: forwards p_j2k to the still-unsafe body writer; this wrapper only
    // reads p_j2k scalars (all copied into locals) before the call.
    let ok = unsafe {
        opj_j2k_write_s_qcd_s_qcc(
            p_j2k,
            p_j2k.m_current_tile_number,
            p_comp_no,
            &mut p_data[offset..],
            &mut l_remaining_size,
            p_manager,
        )
    };
    if !ok {
        return Err(J2kMarkerWriteError::QccBodyWriteFailed);
    }

    Ok(l_qcc_size)
}

/// Original C function: `opj_j2k_get_max_qcc_size` (openjpeg/src/lib/openjp2/j2k.c:3199).
pub fn opj_j2k_get_max_qcc_size(p_j2k: &mut opj_j2k) -> u32 {
    opj_j2k_get_max_coc_size(p_j2k)
}

/// Original C function: `opj_j2k_read_qcc` (openjpeg/src/lib/openjp2/j2k.c:3211).
pub unsafe fn opj_j2k_read_qcc(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let l_image = p_j2k.m_private_image_storage.as_deref().unwrap();
        let l_num_comp = l_image.numcomps;
        let mut p_header_size = p_header_data.len() as u32;
        let mut offset = 0usize;
        let comp_room = if l_num_comp <= 256 { 1 } else { 2 };

        if p_header_size < comp_room {
            p_manager.emit(event::EventKind::Error, c"Error reading QCC marker\n");
            return 0;
        }
        let l_comp_no = cio::opj_read_bytes_be_buf(&p_header_data[offset..], comp_room);
        offset += comp_room as usize;
        p_header_size -= comp_room;
        if l_comp_no >= l_image.numcomps {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid component number regarding the number of components\n",
            );
            return 0;
        }

        if opj_j2k_read_s_qcd_s_qcc(
            p_j2k,
            l_comp_no,
            &p_header_data[offset..],
            &mut p_header_size,
            p_manager,
        ) == 0
        {
            p_manager.emit(event::EventKind::Error, c"Error reading QCC marker\n");
            return 0;
        }

        if p_header_size != 0 {
            p_manager.emit(event::EventKind::Error, c"Error reading QCC marker\n");
            return 0;
        }

        1
    }
}

/// Original C function: `opj_j2k_write_poc` (openjpeg/src/lib/openjp2/j2k.c:3291).
pub fn opj_j2k_write_poc(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let tile = p_j2k.m_current_tile_number as usize;
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let l_nb_poc = 1u32.wrapping_add(p_j2k.m_cp.tcps_storage[tile].numpocs);
    let l_poc_room = if l_nb_comp <= 256 { 1 } else { 2 };
    let l_poc_size = 4u32
        .wrapping_add((5u32.wrapping_add(2u32.wrapping_mul(l_poc_room))).wrapping_mul(l_nb_poc));
    if l_poc_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
        p_j2k
            .m_specific_param
            .m_encoder
            .m_header_tile_data_storage
            .resize(l_poc_size as usize, 0);
        p_j2k.m_specific_param.m_encoder.m_header_tile_data = p_j2k
            .m_specific_param
            .m_encoder
            .m_header_tile_data_storage
            .as_mut_ptr();
        p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_poc_size;
    }

    // Move the header scratch out so write_poc_in_memory can take &mut p_j2k
    // without aliasing it; the heap buffer (and m_header_tile_data) is preserved
    // across the move and restored below.
    let mut buf = core::mem::take(&mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage);
    let _l_written_size = opj_j2k_write_poc_in_memory(p_j2k, &mut buf[..l_poc_size as usize]);
    let write_ok =
        p_stream.write(&buf[..l_poc_size as usize], p_manager) == Ok(l_poc_size as usize);
    p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage = buf;

    write_ok
}

/// Original C function: `opj_j2k_write_poc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:3346).
pub fn opj_j2k_write_poc_in_memory(p_j2k: &mut opj_j2k, p_data: &mut [u8]) -> u32 {
    let tile = p_j2k.m_current_tile_number as usize;
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    // Copy the scalar clamps before taking the mutable poc borrow below.
    let l_numresolutions = p_j2k.m_cp.tcps_storage[tile].tccps_storage[0].numresolutions;
    let l_tcp = &mut p_j2k.m_cp.tcps_storage[tile];
    let l_numlayers = l_tcp.numlayers;
    let l_nb_poc = 1u32.wrapping_add(l_tcp.numpocs);
    let l_poc_room = if l_nb_comp <= 256 { 1 } else { 2 };
    let l_poc_size = 4u32
        .wrapping_add((5u32.wrapping_add(2u32.wrapping_mul(l_poc_room))).wrapping_mul(l_nb_poc));

    assert!(p_data.len() >= l_poc_size as usize);
    let mut offset = 0usize;
    cio::opj_write_bytes_be_buf(&mut p_data[offset..], J2K_MS_POC, 2);
    offset += 2;
    cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_poc_size.wrapping_sub(2), 2);
    offset += 2;

    for i in 0..l_nb_poc as usize {
        let l_current_poc = &mut l_tcp.pocs[i];
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_current_poc.resno0, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_current_poc.compno0, l_poc_room);
        offset += l_poc_room as usize;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_current_poc.layno1, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_current_poc.resno1, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_current_poc.compno1, l_poc_room);
        offset += l_poc_room as usize;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_current_poc.prg as u32, 1);
        offset += 1;

        l_current_poc.layno1 = (l_current_poc.layno1 as i32).min(l_numlayers as i32) as u32;
        l_current_poc.resno1 = (l_current_poc.resno1 as i32).min(l_numresolutions as i32) as u32;
        l_current_poc.compno1 = (l_current_poc.compno1 as i32).min(l_nb_comp as i32) as u32;
    }

    l_poc_size
}

/// Original C function: `opj_j2k_get_max_poc_size` (openjpeg/src/lib/openjp2/j2k.c:3433).
pub fn opj_j2k_get_max_poc_size(p_j2k: &opj_j2k) -> u32 {
    let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
    let l_max_poc = p_j2k
        .m_cp
        .tcps_storage
        .iter()
        .take(l_nb_tiles as usize)
        .map(|l_tcp| l_tcp.numpocs)
        .max()
        .unwrap_or(0)
        .wrapping_add(1);
    4u32.wrapping_add(9u32.wrapping_mul(l_max_poc))
}

/// Original C function: `opj_j2k_get_max_toc_size` (openjpeg/src/lib/openjp2/j2k.c:3453).
pub fn opj_j2k_get_max_toc_size(p_j2k: &opj_j2k) -> u32 {
    let l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);
    let l_max = p_j2k
        .m_cp
        .tcps_storage
        .iter()
        .take(l_nb_tiles as usize)
        .map(|l_tcp| l_tcp.m_nb_tile_parts)
        .max()
        .unwrap_or(0);

    12u32.wrapping_mul(l_max)
}

/// Original C function: `opj_j2k_get_specific_header_sizes` (openjpeg/src/lib/openjp2/j2k.c:3472).
pub unsafe fn opj_j2k_get_specific_header_sizes(p_j2k: &mut opj_j2k) -> u32 {
    let mut l_nb_bytes = 0u32;
    let l_nb_comps = p_j2k
        .m_private_image_storage
        .as_deref()
        .unwrap()
        .numcomps
        .wrapping_sub(1);

    l_nb_bytes = l_nb_bytes.wrapping_add(opj_j2k_get_max_toc_size(p_j2k));

    if !(u32::from(p_j2k.m_cp.rsiz) >= u32::from(OPJ_PROFILE_CINEMA_2K)
        && u32::from(p_j2k.m_cp.rsiz) <= u32::from(OPJ_PROFILE_CINEMA_S4K))
    {
        let l_coc_bytes = opj_j2k_get_max_coc_size(p_j2k);
        l_nb_bytes = l_nb_bytes.wrapping_add(l_nb_comps.wrapping_mul(l_coc_bytes));

        let l_qcc_bytes = opj_j2k_get_max_qcc_size(p_j2k);
        l_nb_bytes = l_nb_bytes.wrapping_add(l_nb_comps.wrapping_mul(l_qcc_bytes));
    }

    l_nb_bytes = l_nb_bytes.wrapping_add(opj_j2k_get_max_poc_size(p_j2k));

    if p_j2k.m_specific_param.m_encoder.m_plt {
        let mut l_max_packet_count = 0u32;
        for i in 0..p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw) {
            l_max_packet_count = l_max_packet_count.max(pi::opj_get_encoding_packet_count(
                p_j2k.m_private_image_storage.as_deref().unwrap(),
                &p_j2k.m_cp,
                i,
            ));
        }
        p_j2k.m_specific_param.m_encoder.m_reserved_bytes_for_plt =
            6u32.wrapping_mul(l_max_packet_count.div_ceil(16382));
        l_nb_bytes = l_nb_bytes.wrapping_add(5u32.wrapping_mul(l_max_packet_count));
        p_j2k.m_specific_param.m_encoder.m_reserved_bytes_for_plt = p_j2k
            .m_specific_param
            .m_encoder
            .m_reserved_bytes_for_plt
            .wrapping_add(l_nb_bytes);
        p_j2k.m_specific_param.m_encoder.m_reserved_bytes_for_plt = p_j2k
            .m_specific_param
            .m_encoder
            .m_reserved_bytes_for_plt
            .wrapping_add(1);
        l_nb_bytes =
            l_nb_bytes.wrapping_add(p_j2k.m_specific_param.m_encoder.m_reserved_bytes_for_plt);
    }

    l_nb_bytes
}

/// Original C function: `opj_j2k_read_poc` (openjpeg/src/lib/openjp2/j2k.c:3526).
pub unsafe fn opj_j2k_read_poc(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_comp_room = if l_nb_comp <= 256 { 1 } else { 2 };
        let l_chunk_size = 5u32.wrapping_add(2u32.wrapping_mul(l_comp_room));
        let mut l_current_poc_nb = p_header_size / l_chunk_size;
        let l_current_poc_remaining = p_header_size % l_chunk_size;

        if l_current_poc_nb == 0 || l_current_poc_remaining != 0 {
            p_manager.emit(event::EventKind::Error, c"Error reading POC marker\n");
            return 0;
        }

        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap() as *mut opj_tcp
        };
        let l_old_poc_nb = if (*l_tcp).poc {
            (*l_tcp).numpocs.wrapping_add(1)
        } else {
            0
        };
        l_current_poc_nb = l_current_poc_nb.wrapping_add(l_old_poc_nb);

        if l_current_poc_nb >= J2K_MAX_POCS {
            p_manager.emit(event::EventKind::Error, c"Too many POCs\n");
            return 0;
        }

        (*l_tcp).poc = true;

        let mut l_current_poc = (*l_tcp).pocs.as_mut_ptr().add(l_old_poc_nb as usize);
        let mut offset = 0usize;
        for _ in l_old_poc_nb..l_current_poc_nb {
            (*l_current_poc).resno0 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;
            (*l_current_poc).compno0 =
                cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_comp_room);
            offset += l_comp_room as usize;
            (*l_current_poc).layno1 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
            (*l_current_poc).layno1 = (*l_current_poc).layno1.min((*l_tcp).numlayers);
            offset += 2;
            (*l_current_poc).resno1 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;
            (*l_current_poc).compno1 =
                cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_comp_room);
            offset += l_comp_room as usize;
            let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;
            (*l_current_poc).prg = match l_tmp {
                0 => Lrcp,
                1 => Rlcp,
                2 => Rpcl,
                3 => Pcrl,
                4 => Cprl,
                _ => Unknown,
            };
            (*l_current_poc).compno1 = (*l_current_poc).compno1.min(l_nb_comp);
            l_current_poc = l_current_poc.add(1);
        }

        (*l_tcp).numpocs = l_current_poc_nb.wrapping_sub(1);
        1
    }
}

/// Original C function: `opj_j2k_read_crg` (openjpeg/src/lib/openjp2/j2k.c:3617).
pub unsafe fn opj_j2k_read_crg(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;

    if p_header_size != l_nb_comp.wrapping_mul(4) {
        p_manager.emit(event::EventKind::Error, c"Error reading CRG marker\n");
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_tlm` (openjpeg/src/lib/openjp2/j2k.c:3659).
pub unsafe fn opj_j2k_read_tlm(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let mut p_header_size = p_header_data.len() as u32;
    let l_tlm = &mut p_j2k.m_specific_param.m_decoder.m_tlm;

    if p_header_size < 2 {
        p_manager.emit(event::EventKind::Error, c"Error reading TLM marker.\n");
        return 0;
    }
    p_header_size = p_header_size.wrapping_sub(2);

    if l_tlm.m_is_invalid {
        return 1;
    }

    let mut offset = 0usize;
    let _l_ztlm = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    offset += 1;
    let l_stlm = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    offset += 1;

    let l_st = (l_stlm >> 4) & 0x3;
    if l_st == 3 {
        l_tlm.m_is_invalid = true;
        p_manager.emit(
            event::EventKind::Warning,
            c"opj_j2k_read_tlm(): ST = 3 is invalid.\n",
        );
        return 1;
    }
    let l_sp = (l_stlm >> 6) & 0x1;

    let l_ptlm_size = l_sp.wrapping_add(1).wrapping_mul(2);
    let l_entry_size = l_ptlm_size.wrapping_add(l_st);

    if !p_header_size.is_multiple_of(l_entry_size) {
        l_tlm.m_is_invalid = true;
        p_manager.emit(
            event::EventKind::Warning,
            c"opj_j2k_read_tlm(): TLM marker not of expected size.\n",
        );
        return 1;
    }

    let l_num_tileparts = p_header_size / l_entry_size;
    if l_num_tileparts == 0 {
        return 1;
    }

    if l_tlm.m_entries_count > u32::MAX.wrapping_sub(l_num_tileparts)
        || l_tlm.m_entries_count.wrapping_add(l_num_tileparts)
            > (u32::MAX as usize / core::mem::size_of::<opj_j2k_tlm_tile_part_info>()) as u32
    {
        l_tlm.m_is_invalid = true;
        p_manager.emit(
            event::EventKind::Warning,
            c"opj_j2k_read_tlm(): too many TLM markers.\n",
        );
        return 1;
    }

    let l_new_count = l_tlm.m_entries_count.wrapping_add(l_num_tileparts) as usize;
    l_tlm
        .m_tile_part_infos_storage
        .resize(l_new_count, opj_j2k_tlm_tile_part_info::default());
    l_tlm.m_tile_part_infos = l_tlm.m_tile_part_infos_storage.as_mut_ptr();

    for _ in 0..l_num_tileparts {
        let l_tile_index = if l_st == 0 {
            l_tlm.m_entries_count
        } else {
            let l_tile_index = cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_st);
            offset += l_st as usize;
            l_tile_index
        };

        if l_tile_index >= p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th) {
            l_tlm.m_is_invalid = true;
            p_manager.emit(
                event::EventKind::Warning,
                c"opj_j2k_read_tlm(): invalid tile number\n",
            );
            return 1;
        }

        let l_length = cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_ptlm_size);
        offset += l_ptlm_size as usize;

        let tile_part_info = &mut l_tlm.m_tile_part_infos_storage[l_tlm.m_entries_count as usize];
        tile_part_info.m_tile_index = l_tile_index as u16;
        tile_part_info.m_length = l_length;
        l_tlm.m_entries_count = l_tlm.m_entries_count.wrapping_add(1);
    }

    1
}

/// Original C function: `opj_j2k_read_plm` (openjpeg/src/lib/openjp2/j2k.c:3784).
pub unsafe fn opj_j2k_read_plm(
    _p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;

    if p_header_size < 1 {
        p_manager.emit(event::EventKind::Error, c"Error reading PLM marker\n");
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_plt` (openjpeg/src/lib/openjp2/j2k.c:3857).
pub unsafe fn opj_j2k_read_plt(
    _p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    let mut l_packet_len = 0u32;

    if p_header_size < 1 {
        p_manager.emit(event::EventKind::Error, c"Error reading PLT marker\n");
        return 0;
    }

    let mut offset = 0usize;
    let _l_zplt = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    offset += 1;

    while offset < p_header_size as usize {
        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        l_packet_len |= l_tmp & 0x7f;
        if (l_tmp & 0x80) != 0 {
            l_packet_len <<= 7;
        } else {
            l_packet_len = 0;
        }
    }

    if l_packet_len != 0 {
        p_manager.emit(event::EventKind::Error, c"Error reading PLT marker\n");
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_ppm` (openjpeg/src/lib/openjp2/j2k.c:3911).
pub unsafe fn opj_j2k_read_ppm(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        if p_header_size < 2 {
            p_manager.emit(event::EventKind::Error, c"Error reading PPM marker\n");
            return 0;
        }

        let l_cp = &mut p_j2k.m_cp;
        l_cp.ppm = true;

        let mut offset = 0usize;
        let l_z_ppm = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        let marker_payload_size = p_header_size.wrapping_sub(1);

        if l_cp.ppm_markers.is_null() {
            let l_new_count = l_z_ppm.wrapping_add(1);
            l_cp.ppm_markers_storage
                .resize(l_new_count as usize, opj_ppx_struct::default());
            l_cp.ppm_marker_data_storage
                .resize(l_new_count as usize, Vec::new());
            l_cp.ppm_markers = l_cp.ppm_markers_storage.as_mut_ptr();
            l_cp.ppm_markers_count = l_new_count;
        } else if l_cp.ppm_markers_count <= l_z_ppm {
            let l_new_count = l_z_ppm.wrapping_add(1);
            l_cp.ppm_markers_storage
                .resize(l_new_count as usize, opj_ppx_struct::default());
            l_cp.ppm_marker_data_storage
                .resize(l_new_count as usize, Vec::new());
            l_cp.ppm_markers = l_cp.ppm_markers_storage.as_mut_ptr();
            l_cp.ppm_markers_count = l_new_count;
        }

        let l_ppm_markers = l_cp.ppm_markers;
        let l_current_ppm_marker = l_ppm_markers.add(l_z_ppm as usize);
        if !(*l_current_ppm_marker).m_data.is_null() {
            p_manager.emit(event::EventKind::Error, c"Zppm already read\n");
            return 0;
        }

        l_cp.ppm_marker_data_storage[l_z_ppm as usize] = p_header_data[offset..].to_vec();
        (*l_current_ppm_marker).m_data =
            l_cp.ppm_marker_data_storage[l_z_ppm as usize].as_mut_ptr();
        (*l_current_ppm_marker).m_data_size = marker_payload_size;

        1
    }
}

/// Original C function: `opj_j2k_merge_ppm` (openjpeg/src/lib/openjp2/j2k.c:3989).
pub fn opj_j2k_merge_ppm(cp: &mut opj_cp, p_manager: &mut dyn event::EventReporter) -> bool {
    if !cp.ppm {
        return true;
    }

    let mut l_n_ppm_remaining = 0u32;
    let mut ppm_buffer_storage = Vec::new();
    for i in 0..cp.ppm_markers_count {
        let marker = &cp.ppm_markers_storage[i as usize];
        if !marker.m_data.is_null() {
            let marker_data =
                &cp.ppm_marker_data_storage[i as usize][..marker.m_data_size as usize];
            let mut offset;

            if l_n_ppm_remaining >= marker_data.len() as u32 {
                ppm_buffer_storage.extend_from_slice(marker_data);
                l_n_ppm_remaining = l_n_ppm_remaining.wrapping_sub(marker_data.len() as u32);
                offset = marker_data.len();
            } else {
                let remaining = l_n_ppm_remaining as usize;
                ppm_buffer_storage.extend_from_slice(&marker_data[..remaining]);
                offset = remaining;
                l_n_ppm_remaining = 0;
            }

            while offset < marker_data.len() {
                if marker_data.len() - offset < 4 {
                    p_manager.emit(event::EventKind::Error, c"Not enough bytes to read Nppm\n");
                    return false;
                }
                let l_n_ppm = cio::opj_read_bytes_be_buf(&marker_data[offset..], 4);
                offset += 4;
                if ppm_buffer_storage.len() > (u32::MAX.wrapping_sub(l_n_ppm)) as usize {
                    p_manager.emit(event::EventKind::Error, c"Too large value for Nppm\n");
                    return false;
                }

                let available = marker_data.len() - offset;
                if available >= l_n_ppm as usize {
                    ppm_buffer_storage
                        .extend_from_slice(&marker_data[offset..offset + l_n_ppm as usize]);
                    offset += l_n_ppm as usize;
                } else {
                    ppm_buffer_storage.extend_from_slice(&marker_data[offset..]);
                    l_n_ppm_remaining = l_n_ppm.wrapping_sub(available as u32);
                    offset = marker_data.len();
                }
            }
        }
    }

    if l_n_ppm_remaining != 0 {
        p_manager.emit(event::EventKind::Error, c"Corrupted PPM markers\n");
        return false;
    }

    cp.ppm_buffer_storage = ppm_buffer_storage;
    cp.ppm_buffer = cp.ppm_buffer_storage.as_mut_ptr();
    cp.ppm_len = cp.ppm_buffer_storage.len() as u32;
    cp.ppm_data = cp.ppm_buffer;
    cp.ppm_data_size = cp.ppm_len;
    cp.ppm_markers_count = 0;
    cp.ppm_markers_storage.clear();
    cp.ppm_marker_data_storage.clear();
    cp.ppm_markers = core::ptr::null_mut();

    true
}

/// Original C function: `opj_j2k_read_ppt` (openjpeg/src/lib/openjp2/j2k.c:4132).
pub unsafe fn opj_j2k_read_ppt(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        if p_header_size < 2 {
            p_manager.emit(event::EventKind::Error, c"Error reading PPT marker\n");
            return 0;
        }

        let l_cp = &mut p_j2k.m_cp;
        if l_cp.ppm {
            p_manager.emit(event::EventKind::Error, c"Error reading PPT marker: packet header have been previously found in the main header (PPM marker).\n");
            return 0;
        }

        let l_tcp = l_cp.tcps.add(p_j2k.m_current_tile_number as usize);
        (*l_tcp).ppt = true;

        let mut offset = 0usize;
        let l_z_ppt = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        let marker_payload_size = p_header_size.wrapping_sub(1);

        if (*l_tcp).ppt_markers.is_null() {
            let l_new_count = l_z_ppt.wrapping_add(1);
            (*l_tcp)
                .ppt_markers_storage
                .resize(l_new_count as usize, opj_ppx_struct::default());
            (*l_tcp)
                .ppt_marker_data_storage
                .resize(l_new_count as usize, Vec::new());
            (*l_tcp).ppt_markers = (*l_tcp).ppt_markers_storage.as_mut_ptr();
            (*l_tcp).ppt_markers_count = l_new_count;
        } else if (*l_tcp).ppt_markers_count <= l_z_ppt {
            let l_new_count = l_z_ppt.wrapping_add(1);
            (*l_tcp)
                .ppt_markers_storage
                .resize(l_new_count as usize, opj_ppx_struct::default());
            (*l_tcp)
                .ppt_marker_data_storage
                .resize(l_new_count as usize, Vec::new());
            (*l_tcp).ppt_markers = (*l_tcp).ppt_markers_storage.as_mut_ptr();
            (*l_tcp).ppt_markers_count = l_new_count;
        }

        let l_ppt_markers = (*l_tcp).ppt_markers;
        let l_current_ppt_marker = l_ppt_markers.add(l_z_ppt as usize);
        if !(*l_current_ppt_marker).m_data.is_null() {
            p_manager.emit(event::EventKind::Error, c"Zppt already read\n");
            return 0;
        }

        (&mut (*l_tcp).ppt_marker_data_storage)[l_z_ppt as usize] =
            p_header_data[offset..].to_vec();
        (*l_current_ppt_marker).m_data =
            (&mut (*l_tcp).ppt_marker_data_storage)[l_z_ppt as usize].as_mut_ptr();
        (*l_current_ppt_marker).m_data_size = marker_payload_size;

        1
    }
}

/// Original C function: `opj_j2k_merge_ppt` (openjpeg/src/lib/openjp2/j2k.c:4217).
pub fn opj_j2k_merge_ppt(tcp: &mut opj_tcp, p_manager: &mut dyn event::EventReporter) -> bool {
    if !tcp.ppt_buffer.is_null() {
        p_manager.emit(
            event::EventKind::Error,
            c"opj_j2k_merge_ppt() has already been called\n",
        );
        return false;
    }

    if !tcp.ppt {
        return true;
    }

    let mut ppt_buffer_storage = Vec::new();
    for i in 0..tcp.ppt_markers_count {
        let marker = &tcp.ppt_markers_storage[i as usize];
        if !marker.m_data.is_null() {
            ppt_buffer_storage.extend_from_slice(
                &tcp.ppt_marker_data_storage[i as usize][..marker.m_data_size as usize],
            );
        }
    }

    tcp.ppt_buffer_storage = ppt_buffer_storage;
    tcp.ppt_buffer = tcp.ppt_buffer_storage.as_mut_ptr();
    tcp.ppt_len = tcp.ppt_buffer_storage.len() as u32;
    tcp.ppt_markers_count = 0;
    tcp.ppt_markers_storage.clear();
    tcp.ppt_marker_data_storage.clear();
    tcp.ppt_markers = core::ptr::null_mut();

    tcp.ppt_data = tcp.ppt_buffer;
    tcp.ppt_data_size = tcp.ppt_len;
    true
}

/// Original C function: `opj_j2k_write_tlm` (openjpeg/src/lib/openjp2/j2k.c:4270).
pub unsafe fn opj_j2k_write_tlm(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let size_per_tile_part;
        let encoder = &mut p_j2k.m_specific_param.m_encoder;

        if encoder.m_total_tile_parts > 10921 {
            p_manager.emit(
                event::EventKind::Error,
                c"A maximum of 10921 tile-parts are supported currently when writing TLM marker\n",
            );
            return false;
        }

        if encoder.m_total_tile_parts <= 255 {
            size_per_tile_part = 5u32;
            encoder.m_ttlmi_is_byte = true;
        } else {
            size_per_tile_part = 6u32;
            encoder.m_ttlmi_is_byte = false;
        }

        let l_tlm_size = 2u32
            .wrapping_add(4)
            .wrapping_add(size_per_tile_part.wrapping_mul(encoder.m_total_tile_parts));

        if l_tlm_size > encoder.m_header_tile_data_size {
            encoder
                .m_header_tile_data_storage
                .resize(l_tlm_size as usize, 0);
            encoder.m_header_tile_data = encoder.m_header_tile_data_storage.as_mut_ptr();
            encoder.m_header_tile_data_size = l_tlm_size;
        }

        let l_header_data =
            core::slice::from_raw_parts_mut(encoder.m_header_tile_data, l_tlm_size as usize);
        l_header_data.fill(0);
        let mut offset = 0usize;
        encoder.m_tlm_start = p_stream.tell();

        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_TLM, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_tlm_size.wrapping_sub(2), 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], 0, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(
            &mut l_header_data[offset..],
            if size_per_tile_part == 5 { 0x50 } else { 0x60 },
            1,
        );

        if p_stream.write(&l_header_data[..l_tlm_size as usize], p_manager)
            != Ok(l_tlm_size as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_write_sot` (openjpeg/src/lib/openjp2/j2k.c:4355).
pub unsafe fn opj_j2k_write_sot(
    p_j2k: &mut opj_j2k,
    p_data: &mut [u8],
    p_data_written: &mut u32,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let _ = p_stream;

        if p_data.len() < 12 {
            p_manager.emit(
                event::EventKind::Error,
                c"Not enough bytes in output buffer to write SOT marker\n",
            );
            return false;
        }

        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], J2K_MS_SOT, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], 10, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], p_j2k.m_current_tile_number, 2);
        offset += 2;
        offset += 4;
        cio::opj_write_bytes_be_buf(
            &mut p_data[offset..],
            p_j2k.m_specific_param.m_encoder.m_current_tile_part_number,
            1,
        );
        offset += 1;

        let tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], (*tcp).m_nb_tile_parts, 1);

        *p_data_written = 12;
        true
    }
}

/// Original C function: `opj_j2k_get_sot_values` (openjpeg/src/lib/openjp2/j2k.c:4415).
pub unsafe fn opj_j2k_get_sot_values(
    p_header_data: &[u8],
    p_manager: &mut dyn event::EventReporter,
) -> Option<(u32, u32, u32, u32)> {
    if p_header_data.len() != 8 {
        p_manager.emit(event::EventKind::Error, c"Error reading SOT marker\n");
        return None;
    }

    let mut offset = 0usize;
    let tile_no = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
    offset += 2;
    let tot_len = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 4);
    offset += 4;
    let current_part = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    offset += 1;
    let num_parts = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    Some((tile_no, tot_len, current_part, num_parts))
}

/// Original C function: `opj_j2k_read_sot` (openjpeg/src/lib/openjp2/j2k.c:4444).
pub unsafe fn opj_j2k_read_sot(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let Some((current_tile_number, l_tot_len, l_current_part, mut l_num_parts)) =
            opj_j2k_get_sot_values(p_header_data, &mut *p_manager)
        else {
            p_manager.emit(event::EventKind::Error, c"Error reading SOT marker\n");
            return 0;
        };
        p_j2k.m_current_tile_number = current_tile_number;

        let l_cp = &mut p_j2k.m_cp;
        if p_j2k.m_current_tile_number >= l_cp.tw.wrapping_mul(l_cp.th) {
            p_manager.emit(event::EventKind::Error, c"Invalid tile number\n");
            return 0;
        }

        let l_tcp = l_cp.tcps.add(p_j2k.m_current_tile_number as usize);
        let l_tile_x = p_j2k.m_current_tile_number % l_cp.tw;
        let l_tile_y = p_j2k.m_current_tile_number / l_cp.tw;

        if p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec < 0
            || p_j2k.m_current_tile_number
                == p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec as u32
        {
            if (*l_tcp).m_current_tile_part_number + 1 != l_current_part as i32 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Invalid tile part index for tile number\n",
                );
                return 0;
            }
        }

        (*l_tcp).m_current_tile_part_number = l_current_part as i32;

        if l_tot_len != 0 && l_tot_len < 14 {
            if l_tot_len == 12 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Empty SOT marker detected: Psot=12.\n",
                );
            } else {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Psot value is not correct regards to the JPEG2000 norm.\n",
                );
                return 0;
            }
        }

        if l_tot_len == 0 {
            p_manager.emit(event::EventKind::Info, c"Psot value of the current tile-part is equal to zero, we assuming it is the last tile-part of the codestream.\n");
            p_j2k.m_specific_param.m_decoder.m_last_tile_part = true;
        }

        if (*l_tcp).m_nb_tile_parts != 0 && l_current_part >= (*l_tcp).m_nb_tile_parts {
            p_manager.emit(event::EventKind::Error, c"In SOT marker, TPSot is not valid regards to the previous number of tile-part, giving up\n");
            p_j2k.m_specific_param.m_decoder.m_last_tile_part = true;
            return 0;
        }

        if l_num_parts != 0 {
            l_num_parts = l_num_parts.wrapping_add(u32::from(
                p_j2k.m_specific_param.m_decoder.m_nb_tile_parts_correction,
            ));
            if (*l_tcp).m_nb_tile_parts != 0 && l_current_part >= (*l_tcp).m_nb_tile_parts {
                p_manager.emit(event::EventKind::Error, c"In SOT marker, TPSot is not valid regards to the current number of tile-part, giving up\n");
                p_j2k.m_specific_param.m_decoder.m_last_tile_part = true;
                return 0;
            }
            if l_current_part >= l_num_parts {
                p_manager.emit(event::EventKind::Error, c"In SOT marker, TPSot is not valid regards to the current number of tile-part (header), giving up\n");
                p_j2k.m_specific_param.m_decoder.m_last_tile_part = true;
                return 0;
            }
            (*l_tcp).m_nb_tile_parts = l_num_parts;
        }

        if (*l_tcp).m_nb_tile_parts != 0 && (*l_tcp).m_nb_tile_parts == l_current_part + 1 {
            p_j2k.m_specific_param.m_decoder.m_can_decode = true;
        }

        if !p_j2k.m_specific_param.m_decoder.m_last_tile_part {
            p_j2k.m_specific_param.m_decoder.m_sot_length = l_tot_len.wrapping_sub(12);
        } else {
            p_j2k.m_specific_param.m_decoder.m_sot_length = 0;
        }

        p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPH;

        if p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec == -1 {
            p_j2k.m_specific_param.m_decoder.m_skip_data = l_tile_x
                < p_j2k.m_specific_param.m_decoder.m_start_tile_x
                || l_tile_x >= p_j2k.m_specific_param.m_decoder.m_end_tile_x
                || l_tile_y < p_j2k.m_specific_param.m_decoder.m_start_tile_y
                || l_tile_y >= p_j2k.m_specific_param.m_decoder.m_end_tile_y;
        } else {
            debug_assert!(p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec >= 0);
            p_j2k.m_specific_param.m_decoder.m_skip_data = p_j2k.m_current_tile_number
                != p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec as u32;
        }

        let cstr_index = p_j2k.cstr_index;
        debug_assert!(!(*cstr_index).tile_index.is_null());
        let tile_index = (*cstr_index)
            .tile_index
            .add(p_j2k.m_current_tile_number as usize);
        (*tile_index).tileno = p_j2k.m_current_tile_number;
        (*tile_index).current_tpsno = l_current_part;

        if !p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid
            && l_num_parts > (*tile_index).nb_tps
        {
            p_manager.emit(
                event::EventKind::Warning,
                c"SOT marker for tile declares more tile-parts than found in TLM marker.",
            );
            p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid = true;
        }

        if !p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid {
        } else if l_num_parts != 0 {
            (*tile_index).nb_tps = l_num_parts;
            (*tile_index).current_nb_tps = l_num_parts;
            (*tile_index)
                .tp_index_storage
                .resize(l_num_parts as usize, openjpeg::opj_tp_index::default());
            (*tile_index).tp_index = (*tile_index).tp_index_storage.as_mut_ptr();
        } else {
            if (*tile_index).tp_index.is_null() {
                (*tile_index).current_nb_tps = 10;
                (*tile_index).tp_index_storage.resize(
                    (*tile_index).current_nb_tps as usize,
                    openjpeg::opj_tp_index::default(),
                );
                (*tile_index).tp_index = (*tile_index).tp_index_storage.as_mut_ptr();
            }

            if l_current_part >= (*tile_index).current_nb_tps {
                (*tile_index).current_nb_tps = l_current_part + 1;
                (*tile_index).tp_index_storage.resize(
                    (*tile_index).current_nb_tps as usize,
                    openjpeg::opj_tp_index::default(),
                );
                (*tile_index).tp_index = (*tile_index).tp_index_storage.as_mut_ptr();
            }
        }

        1
    }
}

/// Original C function: `opj_j2k_write_plt_in_memory` (openjpeg/src/lib/openjp2/j2k.c:4751).
///
/// # Safety
/// `p_manager` must be null or a valid event manager for the duration of the
/// call; it is only used when reporting marker-size errors.
pub unsafe fn opj_j2k_write_plt_in_memory(
    marker_info: &mut tcd::opj_tcd_marker_info,
    p_data: &mut [u8],
    p_data_written: &mut u32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let mut zplt: u8 = 0;
    let mut offset = 0usize;
    let mut p_data_lplt = 2usize;

    cio::opj_write_bytes_be_buf(&mut p_data[offset..], J2K_MS_PLT, 2);
    offset += 4;

    cio::opj_write_bytes_be_buf(&mut p_data[offset..], zplt as u32, 1);
    offset += 1;

    let mut lplt: u16 = 3;
    for i in 0..marker_info.packet_count {
        let mut var_bytes = [0u8; 5];
        let mut var_bytes_size: u8 = 0;
        let mut packet_size = marker_info.p_packet_size[i as usize];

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
                p_manager.emit(
                    event::EventKind::Error,
                    c"More than 255 PLT markers would be needed for current tile-part !\n",
                );
                return false;
            }

            cio::opj_write_bytes_be_buf(&mut p_data[p_data_lplt..], lplt as u32, 2);
            cio::opj_write_bytes_be_buf(&mut p_data[offset..], J2K_MS_PLT, 2);
            offset += 2;

            p_data_lplt = offset;
            offset += 2;

            zplt = zplt.wrapping_add(1);
            cio::opj_write_bytes_be_buf(&mut p_data[offset..], zplt as u32, 1);
            offset += 1;

            lplt = 3;
        }

        lplt = (lplt as u32).wrapping_add(var_bytes_size as u32) as u16;
        while var_bytes_size > 0 {
            var_bytes_size = var_bytes_size.wrapping_sub(1);
            cio::opj_write_bytes_be_buf(
                &mut p_data[offset..],
                var_bytes[var_bytes_size as usize] as u32,
                1,
            );
            offset += 1;
        }
    }

    *p_data_written = offset as u32;
    cio::opj_write_bytes_be_buf(&mut p_data[p_data_lplt..], lplt as u32, 2);
    true
}

/// Original C function: `opj_j2k_write_sod` (openjpeg/src/lib/openjp2/j2k.c:4835).
pub unsafe fn opj_j2k_write_sod(
    p_j2k: &mut opj_j2k,
    p_tile_coder: &mut tcd::opj_tcd,
    p_data: &mut [u8],
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Result<u32, J2kSodError> {
    unsafe {
        let _ = p_stream;
        let l_cstr_info: *mut openjpeg::opj_codestream_info = core::ptr::null_mut();
        let mut marker_info: Option<Box<tcd::opj_tcd_marker_info>> = None;

        if p_data.len() < 4 {
            p_manager.emit(
                event::EventKind::Error,
                c"Not enough bytes in output buffer to write SOD marker\n",
            );
            return Err(J2kSodError::OutputBufferTooSmall);
        }

        cio::opj_write_bytes_be_buf(p_data, J2K_MS_SOD, 2);

        let mut l_remaining_data = p_data.len() as u32 - 4;
        let encoder = &p_j2k.m_specific_param.m_encoder;
        let current_poc_tile_part_number = encoder.m_current_poc_tile_part_number;
        let current_tile_part_number = encoder.m_current_tile_part_number;
        let write_plt = encoder.m_plt;
        let reserved_bytes_for_plt = encoder.m_reserved_bytes_for_plt;

        p_tile_coder.tp_num = current_poc_tile_part_number;
        p_tile_coder.cur_tp_num = current_tile_part_number;

        if current_tile_part_number == 0 {
            (*(*p_tile_coder.tcd_image).tiles).packno = 0;
        }

        if write_plt {
            marker_info = Some(tcd::opj_tcd_marker_info_create(write_plt));
        }

        if l_remaining_data < reserved_bytes_for_plt {
            p_manager.emit(
                event::EventKind::Error,
                c"Not enough bytes in output buffer to write SOD marker\n",
            );
            return Err(J2kSodError::OutputBufferTooSmall);
        }
        l_remaining_data = l_remaining_data.wrapping_sub(reserved_bytes_for_plt);

        let encoded_tile_bytes = match tcd::opj_tcd_encode_tile(
            p_tile_coder,
            p_j2k.m_current_tile_number,
            &mut p_data[2..2 + l_remaining_data as usize],
            l_cstr_info,
            marker_info
                .as_deref_mut()
                .map_or(core::ptr::null_mut(), |marker_info| marker_info as *mut _),
            p_manager,
        ) {
            Ok(bytes_written) => bytes_written,
            Err(_) => {
                p_manager.emit(event::EventKind::Error, c"Cannot encode tile\n");
                return Err(J2kSodError::TileEncodeFailed);
            }
        };
        let mut data_written = encoded_tile_bytes.wrapping_add(2);

        if write_plt {
            let mut l_data_written_plt = 0u32;
            let mut plt_buffer_storage = vec![0u8; reserved_bytes_for_plt as usize];
            let marker_info = marker_info.as_mut().unwrap();
            if !opj_j2k_write_plt_in_memory(
                marker_info,
                plt_buffer_storage.as_mut_slice(),
                &mut l_data_written_plt,
                p_manager,
            ) {
                return Err(J2kSodError::PltWriteFailed);
            }

            debug_assert!(l_data_written_plt <= reserved_bytes_for_plt);

            p_data.copy_within(..data_written as usize, l_data_written_plt as usize);
            p_data[..l_data_written_plt as usize]
                .copy_from_slice(&plt_buffer_storage[..l_data_written_plt as usize]);
            data_written = data_written.wrapping_add(l_data_written_plt);
        }

        Ok(data_written)
    }
}

/// Original C function: `opj_j2k_read_sod` (openjpeg/src/lib/openjp2/j2k.c:4978).
pub unsafe fn opj_j2k_read_sod(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let mut l_sot_length_pb_detected = 0;
        let l_tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);

        if p_j2k.m_specific_param.m_decoder.m_last_tile_part {
            p_j2k.m_specific_param.m_decoder.m_sot_length = (p_stream.remaining() - 2) as u32;
        } else if p_j2k.m_specific_param.m_decoder.m_sot_length >= 2 {
            p_j2k.m_specific_param.m_decoder.m_sot_length = p_j2k
                .m_specific_param
                .m_decoder
                .m_sot_length
                .wrapping_sub(2);
        }

        let l_tile_len = &mut (*l_tcp).m_data_size as *mut u32;

        if p_j2k.m_specific_param.m_decoder.m_sot_length != 0 {
            if p_j2k.m_specific_param.m_decoder.m_sot_length as i64 > p_stream.remaining() {
                if p_j2k.m_cp.strict {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Tile part length size inconsistent with stream length\n",
                    );
                    return 0;
                } else {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"Tile part length size inconsistent with stream length\n",
                    );
                }
            }

            if p_j2k.m_specific_param.m_decoder.m_sot_length
                > u32::MAX.wrapping_sub(OPJ_COMMON_CBLK_DATA_EXTRA)
            {
                p_manager.emit(
                    event::EventKind::Error,
                    c"m_sot_length > UINT_MAX - OPJ_COMMON_CBLK_DATA_EXTRA",
                );
                return 0;
            }

            if *l_tile_len
                > u32::MAX
                    .wrapping_sub(OPJ_COMMON_CBLK_DATA_EXTRA)
                    .wrapping_sub(p_j2k.m_specific_param.m_decoder.m_sot_length)
            {
                p_manager.emit(
                    event::EventKind::Error,
                    c"*l_tile_len > UINT_MAX - OPJ_COMMON_CBLK_DATA_EXTRA - m_sot_length",
                );
                return 0;
            }

            (*l_tcp).m_data_storage.resize(
                (*l_tile_len)
                    .wrapping_add(p_j2k.m_specific_param.m_decoder.m_sot_length)
                    .wrapping_add(OPJ_COMMON_CBLK_DATA_EXTRA) as usize,
                0,
            );
            (*l_tcp).m_data = (*l_tcp).m_data_storage.as_mut_ptr();
        } else {
            l_sot_length_pb_detected = 1;
        }

        let l_cstr_index = p_j2k.cstr_index;
        let l_current_pos = p_stream.tell() - 2;
        let l_tile_index = (*l_cstr_index)
            .tile_index
            .add(p_j2k.m_current_tile_number as usize);
        let l_current_tile_part = (*l_tile_index).current_tpsno;
        if !(*l_tile_index).tp_index.is_null() && l_current_tile_part < (*l_tile_index).nb_tps {
            let l_tp_index = (*l_tile_index).tp_index.add(l_current_tile_part as usize);
            (*l_tp_index).end_header = l_current_pos;
            (*l_tp_index).end_pos =
                l_current_pos + p_j2k.m_specific_param.m_decoder.m_sot_length as i64 + 2;
        }

        opj_j2k_add_tlmarker(
            p_j2k.m_current_tile_number,
            l_cstr_index,
            J2K_MS_SOD,
            l_current_pos,
            p_j2k
                .m_specific_param
                .m_decoder
                .m_sot_length
                .wrapping_add(2),
        );

        let l_current_read_size_result = if l_sot_length_pb_detected == 0 {
            p_stream.read(
                core::slice::from_raw_parts_mut(
                    (*l_tcp).m_data.add(*l_tile_len as usize),
                    p_j2k.m_specific_param.m_decoder.m_sot_length as usize,
                ),
                p_manager,
            )
        } else {
            Ok(0)
        };
        let l_current_read_size = match l_current_read_size_result {
            Ok(size) => size,
            Err(_) => {
                p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                return 0;
            }
        };

        if l_current_read_size != p_j2k.m_specific_param.m_decoder.m_sot_length as usize {
            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
        } else {
            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
        }

        *l_tile_len = (*l_tile_len).wrapping_add(l_current_read_size as u32);
        1
    }
}

/// Original C function: `opj_j2k_write_rgn` (openjpeg/src/lib/openjp2/j2k.c:5133).
pub unsafe fn opj_j2k_write_rgn(
    p_j2k: &mut opj_j2k,
    p_tile_no: u32,
    p_comp_no: u32,
    nb_comps: u32,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_cp = &mut p_j2k.m_cp as *mut opj_cp;
        let l_tcp = (*l_cp).tcps.add(p_tile_no as usize);
        let l_tccp = (*l_tcp).tccps.add(p_comp_no as usize);
        let l_comp_room = if nb_comps <= 256 { 1 } else { 2 };
        let l_rgn_size = 6u32.wrapping_add(l_comp_room);

        let l_header_data = core::slice::from_raw_parts_mut(
            p_j2k.m_specific_param.m_encoder.m_header_tile_data,
            l_rgn_size as usize,
        );
        let mut offset = 0usize;

        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_RGN, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_rgn_size.wrapping_sub(2), 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], p_comp_no, l_comp_room);
        offset += l_comp_room as usize;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], 0, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], (*l_tccp).roishift as u32, 1);

        if p_stream.write(&l_header_data[..l_rgn_size as usize], p_manager)
            != Ok(l_rgn_size as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_write_eoc` (openjpeg/src/lib/openjp2/j2k.c:5196).
pub fn opj_j2k_write_eoc(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    // The encoder header scratch always holds >= 2 bytes (SOC wrote into it first).
    let buf = &mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage;
    cio::opj_write_bytes_be_buf(&mut buf[..2], J2K_MS_EOC, 2);

    if p_stream.write(&buf[..2], p_manager) != Ok(2) {
        return false;
    }

    if p_stream.flush(p_manager).is_err() {
        return false;
    }

    true
}

/// Original C function: `opj_j2k_read_rgn` (openjpeg/src/lib/openjp2/j2k.c:5237).
pub unsafe fn opj_j2k_read_rgn(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_comp_room = if l_nb_comp <= 256 { 1 } else { 2 };

        if p_header_size != 2u32.wrapping_add(l_comp_room) {
            p_manager.emit(event::EventKind::Error, c"Error reading RGN marker\n");
            return 0;
        }

        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap() as *mut opj_tcp
        };

        let mut offset = 0usize;
        let l_comp_no = cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_comp_room);
        offset += l_comp_room as usize;
        let _l_roi_sty = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;

        if l_comp_no >= l_nb_comp {
            p_manager.emit(event::EventKind::Error, c"bad component number in RGN\n");
            return 0;
        }

        let l_tccp = (*l_tcp).tccps.add(l_comp_no as usize);
        let l_roishift = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        (*l_tccp).roishift = l_roishift as i32;

        1
    }
}

/// Original C function: `opj_j2k_get_tp_stride` (openjpeg/src/lib/openjp2/j2k.c:5311).
pub fn opj_j2k_get_tp_stride(p_tcp: &opj_tcp) -> f32 {
    (p_tcp.m_nb_tile_parts.wrapping_sub(1) * 14) as f32
}

/// Original C function: `opj_j2k_get_default_stride` (openjpeg/src/lib/openjp2/j2k.c:5316).
pub fn opj_j2k_get_default_stride(p_tcp: &opj_tcp) -> f32 {
    let _ = p_tcp;
    0.0
}

/// Original C function: `opj_j2k_update_rates` (openjpeg/src/lib/openjp2/j2k.c:5322).
pub unsafe fn opj_j2k_update_rates(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
) -> bool {
    unsafe {
        let l_cp = &mut p_j2k.m_cp as *mut opj_cp;
        let l_image =
            p_j2k.m_private_image_storage.as_deref().unwrap() as *const openjpeg::opj_image;
        let mut l_tcp = (*l_cp).tcps;
        let l_first_comp = (*l_image).comps;

        let l_bits_empty = 8u32
            .wrapping_mul((*l_first_comp).dx)
            .wrapping_mul((*l_first_comp).dy);
        let l_size_pixel = (*l_image).numcomps.wrapping_mul((*l_first_comp).prec);
        let l_sot_remove = p_stream.tell() as f32 / ((*l_cp).th.wrapping_mul((*l_cp).tw)) as f32;

        let l_tp_stride_func: fn(&opj_tcp) -> f32 = if (*l_cp).m_specific_param.m_enc.m_tp_on {
            opj_j2k_get_tp_stride
        } else {
            opj_j2k_get_default_stride
        };

        let mut i = 0;
        while i < (*l_cp).th {
            let mut j = 0;
            while j < (*l_cp).tw {
                let l_offset = l_tp_stride_func(&*l_tcp) / (*l_tcp).numlayers as f32;

                let l_x0 = ((*l_cp).tx0.wrapping_add(j.wrapping_mul((*l_cp).tdx)) as i32)
                    .max((*l_image).x0 as i32);
                let l_y0 = ((*l_cp).ty0.wrapping_add(i.wrapping_mul((*l_cp).tdy)) as i32)
                    .max((*l_image).y0 as i32);
                let l_x1 = ((*l_cp)
                    .tx0
                    .wrapping_add(j.wrapping_add(1).wrapping_mul((*l_cp).tdx))
                    as i32)
                    .min((*l_image).x1 as i32);
                let l_y1 = ((*l_cp)
                    .ty0
                    .wrapping_add(i.wrapping_add(1).wrapping_mul((*l_cp).tdy))
                    as i32)
                    .min((*l_image).y1 as i32);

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

        l_tcp = (*l_cp).tcps;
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

        let mut l_img_comp = (*l_image).comps;
        let mut l_tile_size = 0u64;
        i = 0;
        while i < (*l_image).numcomps {
            l_tile_size = l_tile_size.wrapping_add(
                (*l_cp).tdx.div_ceil((*l_img_comp).dx) as u64
                    * (*l_cp).tdy.div_ceil((*l_img_comp).dy) as u64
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

        p_j2k.m_specific_param.m_encoder.m_encoded_tile_size = l_tile_size as u32;
        p_j2k
            .m_specific_param
            .m_encoder
            .m_encoded_tile_data_storage
            .resize(
                p_j2k.m_specific_param.m_encoder.m_encoded_tile_size as usize,
                0,
            );
        p_j2k.m_specific_param.m_encoder.m_encoded_tile_data = p_j2k
            .m_specific_param
            .m_encoder
            .m_encoded_tile_data_storage
            .as_mut_ptr();

        if p_j2k.m_specific_param.m_encoder.m_tlm {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_tlm_sot_offsets_storage
                .resize(
                    6usize
                        .wrapping_mul(p_j2k.m_specific_param.m_encoder.m_total_tile_parts as usize),
                    0,
                );
            p_j2k.m_specific_param.m_encoder.m_tlm_sot_offsets_buffer = p_j2k
                .m_specific_param
                .m_encoder
                .m_tlm_sot_offsets_storage
                .as_mut_ptr();

            p_j2k.m_specific_param.m_encoder.m_tlm_sot_offsets_current =
                p_j2k.m_specific_param.m_encoder.m_tlm_sot_offsets_buffer;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_eoc` (openjpeg/src/lib/openjp2/j2k.c:5498).
pub unsafe fn opj_j2k_read_eoc(
    _p_j2k: &mut opj_j2k,
    _p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    1
}

/// Original C function: `opj_j2k_get_end_header` (openjpeg/src/lib/openjp2/j2k.c:5549).
pub unsafe fn opj_j2k_get_end_header(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
) -> bool {
    unsafe {
        let l_cstr_index = p_j2k.cstr_index;
        if !l_cstr_index.is_null() {
            (*l_cstr_index).main_head_end = p_stream.tell();
        }
        true
    }
}

/// Original C function: `opj_j2k_write_mct_data_group` (openjpeg/src/lib/openjp2/j2k.c:5565).
pub unsafe fn opj_j2k_write_mct_data_group(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        if !opj_j2k_write_cbd(p_j2k, p_stream, p_manager) {
            return false;
        }

        let l_tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
        let mut l_mct_record = (*l_tcp).m_mct_records;
        for _ in 0..(*l_tcp).m_nb_mct_records {
            if !opj_j2k_write_mct_record(p_j2k, &*l_mct_record, p_stream, p_manager) {
                return false;
            }
            l_mct_record = l_mct_record.add(1);
        }

        let mut l_mcc_record = (*l_tcp).m_mcc_records;
        for _ in 0..(*l_tcp).m_nb_mcc_records {
            if !opj_j2k_write_mcc_record(p_j2k, &*l_mcc_record, p_stream, p_manager) {
                return false;
            }
            l_mcc_record = l_mcc_record.add(1);
        }

        if !opj_j2k_write_mco(p_j2k, p_stream, p_manager) {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_write_all_coc` (openjpeg/src/lib/openjp2/j2k.c:5613).
pub unsafe fn opj_j2k_write_all_coc(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    for compno in 1..l_numcomps {
        if !opj_j2k_compare_coc(p_j2k, 0, compno)
            && !opj_j2k_write_coc(p_j2k, compno, p_stream, p_manager)
        {
            return false;
        }
    }
    true
}

/// Original C function: `opj_j2k_write_all_qcc` (openjpeg/src/lib/openjp2/j2k.c:5637).
pub unsafe fn opj_j2k_write_all_qcc(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    for compno in 1..l_numcomps {
        if !opj_j2k_compare_qcc(p_j2k, 0, compno)
            && !opj_j2k_write_qcc(p_j2k, compno, p_stream, p_manager)
        {
            return false;
        }
    }
    true
}

/// Original C function: `opj_j2k_write_regions` (openjpeg/src/lib/openjp2/j2k.c:5660).
pub unsafe fn opj_j2k_write_regions(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let mut l_tccp = (*p_j2k.m_cp.tcps).tccps;
        for compno in 0..l_numcomps {
            if (*l_tccp).roishift != 0
                && !opj_j2k_write_rgn(p_j2k, 0, compno, l_numcomps, p_stream, p_manager)
            {
                return false;
            }
            l_tccp = l_tccp.add(1);
        }
        true
    }
}

/// Original C function: `opj_j2k_write_epc` (openjpeg/src/lib/openjp2/j2k.c:5689).
pub unsafe fn opj_j2k_write_epc(p_j2k: &mut opj_j2k, p_stream: &mut dyn cio::CodecStream) -> bool {
    unsafe {
        let l_cstr_index = p_j2k.cstr_index;
        if !l_cstr_index.is_null() {
            (*l_cstr_index).codestream_size = p_stream.tell() as u64;
            (*l_cstr_index).codestream_size = (*l_cstr_index)
                .codestream_size
                .wrapping_sub((*l_cstr_index).main_head_start as u64);
        }
        true
    }
}

/// Original C function: `opj_j2k_read_unk` (openjpeg/src/lib/openjp2/j2k.c:5729).
unsafe fn opj_j2k_read_unk(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Result<u32, ()> {
    unsafe {
        let mut l_size_unk = 2u32;

        p_manager.emit(event::EventKind::Warning, c"Unknown marker\n");

        let mut l_marker_handler: &MarkerHandler;
        loop {
            if p_stream.read(
                core::slice::from_raw_parts_mut(p_j2k.m_specific_param.m_decoder.m_header_data, 2),
                p_manager,
            ) != Ok(2)
            {
                p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                return Err(());
            }

            let l_unknown_marker = cio::opj_read_bytes_be_buf(
                core::slice::from_raw_parts(
                    p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                    2,
                ),
                2,
            );

            if l_unknown_marker >= 0xff00 {
                l_marker_handler = opj_j2k_get_marker_handler(l_unknown_marker);

                if (p_j2k.m_specific_param.m_decoder.m_state & l_marker_handler.states) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Marker is not compliant with its position\n",
                    );
                    return Err(());
                } else if l_marker_handler.id != J2K_MS_UNK {
                    if l_marker_handler.id != J2K_MS_SOT {
                        opj_j2k_add_mhmarker(
                            p_j2k.cstr_index,
                            J2K_MS_UNK,
                            (p_stream.tell() as u32).wrapping_sub(l_size_unk) as i64,
                            l_size_unk,
                        );
                    }
                    break;
                } else {
                    l_size_unk = l_size_unk.wrapping_add(2);
                }
            }
        }

        Ok(l_marker_handler.id)
    }
}

/// Original C function: `opj_j2k_write_mct_record` (openjpeg/src/lib/openjp2/j2k.c:5792).
pub unsafe fn opj_j2k_write_mct_record(
    p_j2k: &mut opj_j2k,
    p_mct_record: &opj_mct_data,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_mct_size = 10u32.wrapping_add(p_mct_record.m_data_size);

        if l_mct_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_mct_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data = p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .as_mut_ptr();
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_mct_size;
        }

        let l_current_data = core::slice::from_raw_parts_mut(
            p_j2k.m_specific_param.m_encoder.m_header_tile_data,
            l_mct_size as usize,
        );
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], J2K_MS_MCT, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_mct_size.wrapping_sub(2), 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], 0, 2);
        offset += 2;

        let l_tmp = (p_mct_record.m_index & 0xff)
            | ((p_mct_record.m_array_type as u32) << 8)
            | ((p_mct_record.m_element_type as u32) << 10);
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_tmp, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], 0, 2);
        offset += 2;

        let mct_data = if p_mct_record.m_data_size == 0 {
            &[]
        } else {
            core::slice::from_raw_parts(p_mct_record.m_data, p_mct_record.m_data_size as usize)
        };
        l_current_data[offset..offset + mct_data.len()].copy_from_slice(mct_data);

        if p_stream.write(&l_current_data[..l_mct_size as usize], p_manager)
            != Ok(l_mct_size as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_mct` (openjpeg/src/lib/openjp2/j2k.c:5866).
pub unsafe fn opj_j2k_read_mct(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap() as *mut opj_tcp
        };

        if p_header_size < 2 {
            p_manager.emit(event::EventKind::Error, c"Error reading MCT marker\n");
            return 0;
        }

        let mut offset = 0usize;
        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;
        if l_tmp != 0 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Cannot take in charge mct data within multiple MCT records\n",
            );
            return 1;
        }

        if p_header_size <= 6 {
            p_manager.emit(event::EventKind::Error, c"Error reading MCT marker\n");
            return 0;
        }

        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;

        let l_indix = l_tmp & 0xff;
        let mut l_mct_data = (*l_tcp).m_mct_records;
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
                let old_mct_records = (*l_tcp).m_mct_records;
                (*l_tcp).m_nb_max_mct_records = (*l_tcp).m_nb_max_mct_records.wrapping_add(10);
                (*l_tcp).m_mct_records_storage.resize(
                    (*l_tcp).m_nb_max_mct_records as usize,
                    opj_mct_data::default(),
                );
                let new_mct_records = (*l_tcp).m_mct_records_storage.as_mut_ptr();

                if new_mct_records != old_mct_records && !old_mct_records.is_null() {
                    let mut j = 0u32;
                    let mut l_mcc_record = (*l_tcp).m_mcc_records;
                    while j < (*l_tcp).m_nb_mcc_records {
                        if !(*l_mcc_record).m_decorrelation_array.is_null() {
                            let offset = (*l_mcc_record)
                                .m_decorrelation_array
                                .offset_from(old_mct_records);
                            (*l_mcc_record).m_decorrelation_array = new_mct_records.offset(offset);
                        }
                        if !(*l_mcc_record).m_offset_array.is_null() {
                            let offset =
                                (*l_mcc_record).m_offset_array.offset_from(old_mct_records);
                            (*l_mcc_record).m_offset_array = new_mct_records.offset(offset);
                        }
                        l_mcc_record = l_mcc_record.add(1);
                        j = j.wrapping_add(1);
                    }
                }

                (*l_tcp).m_mct_records = new_mct_records;
            }

            l_mct_data = (*l_tcp)
                .m_mct_records
                .add((*l_tcp).m_nb_mct_records as usize);
            (*l_tcp).m_nb_mct_records = (*l_tcp).m_nb_mct_records.wrapping_add(1);
        }

        (*l_mct_data).m_data_storage.clear();
        (*l_mct_data).m_data = core::ptr::null_mut();
        (*l_mct_data).m_data_size = 0;

        (*l_mct_data).m_index = l_indix;
        (*l_mct_data).m_array_type = ((l_tmp >> 8) & 3) as u8;
        (*l_mct_data).m_element_type = ((l_tmp >> 10) & 3) as u8;

        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;
        if l_tmp != 0 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Cannot take in charge multiple MCT markers\n",
            );
            return 1;
        }

        (*l_mct_data).m_data_storage = p_header_data[offset..].to_vec();
        (*l_mct_data).m_data = (*l_mct_data).m_data_storage.as_mut_ptr();
        (*l_mct_data).m_data_size = (*l_mct_data).m_data_storage.len() as u32;

        1
    }
}

/// Original C function: `opj_j2k_write_mcc_record` (openjpeg/src/lib/openjp2/j2k.c:5999).
pub unsafe fn opj_j2k_write_mcc_record(
    p_j2k: &mut opj_j2k,
    p_mcc_record: &opj_simple_mcc_decorrelation_data,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let (l_nb_bytes_for_comp, l_mask) = if p_mcc_record.m_nb_comps > 255 {
            (2u32, 0x8000u32)
        } else {
            (1u32, 0u32)
        };

        let l_mcc_size = p_mcc_record
            .m_nb_comps
            .wrapping_mul(2)
            .wrapping_mul(l_nb_bytes_for_comp)
            .wrapping_add(19);
        if l_mcc_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_mcc_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data = p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .as_mut_ptr();
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_mcc_size;
        }

        let l_current_data = core::slice::from_raw_parts_mut(
            p_j2k.m_specific_param.m_encoder.m_header_tile_data,
            l_mcc_size as usize,
        );
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], J2K_MS_MCC, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_mcc_size.wrapping_sub(2), 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], 0, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], p_mcc_record.m_index, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], 0, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], 1, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], 0x1, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(
            &mut l_current_data[offset..],
            p_mcc_record.m_nb_comps | l_mask,
            2,
        );
        offset += 2;

        for i in 0..p_mcc_record.m_nb_comps {
            cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], i, l_nb_bytes_for_comp);
            offset += l_nb_bytes_for_comp as usize;
        }

        cio::opj_write_bytes_be_buf(
            &mut l_current_data[offset..],
            p_mcc_record.m_nb_comps | l_mask,
            2,
        );
        offset += 2;

        for i in 0..p_mcc_record.m_nb_comps {
            cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], i, l_nb_bytes_for_comp);
            offset += l_nb_bytes_for_comp as usize;
        }

        let mut l_tmcc = ((!p_mcc_record.m_is_irreversible) as u32 & 1) << 16;
        if !p_mcc_record.m_decorrelation_array.is_null() {
            l_tmcc |= (*p_mcc_record.m_decorrelation_array).m_index;
        }
        if !p_mcc_record.m_offset_array.is_null() {
            l_tmcc |= (*p_mcc_record.m_offset_array).m_index << 8;
        }

        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_tmcc, 3);

        if p_stream.write(&l_current_data[..l_mcc_size as usize], p_manager)
            != Ok(l_mcc_size as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_mcc` (openjpeg/src/lib/openjp2/j2k.c:6114).
pub unsafe fn opj_j2k_read_mcc(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let mut p_header_size = p_header_data.len() as u32;
        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap() as *mut opj_tcp
        };

        if p_header_size < 2 {
            p_manager.emit(event::EventKind::Error, c"Error reading MCC marker\n");
            return 0;
        }

        let mut offset = 0usize;
        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;
        if l_tmp != 0 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Cannot take in charge multiple data spanning\n",
            );
            return 1;
        }

        if p_header_size < 7 {
            p_manager.emit(event::EventKind::Error, c"Error reading MCC marker\n");
            return 0;
        }

        let mut l_indix = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;

        let mut l_mcc_record = (*l_tcp).m_mcc_records;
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
                (*l_tcp).m_mcc_records_storage.resize(
                    (*l_tcp).m_nb_max_mcc_records as usize,
                    opj_simple_mcc_decorrelation_data::default(),
                );
                let new_mcc_records = (*l_tcp).m_mcc_records_storage.as_mut_ptr();
                (*l_tcp).m_mcc_records = new_mcc_records;
            }
            l_mcc_record = (*l_tcp)
                .m_mcc_records
                .add((*l_tcp).m_nb_mcc_records as usize);
            l_new_mcc = 1;
        }
        (*l_mcc_record).m_index = l_indix;

        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;
        if l_tmp != 0 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Cannot take in charge multiple data spanning\n",
            );
            return 1;
        }

        let l_nb_collections = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;

        if l_nb_collections > 1 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Cannot take in charge multiple collections\n",
            );
            return 1;
        }

        p_header_size = p_header_size.wrapping_sub(7);

        i = 0;
        while i < l_nb_collections {
            if p_header_size < 3 {
                p_manager.emit(event::EventKind::Error, c"Error reading MCC marker\n");
                return 0;
            }

            let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;

            if l_tmp != 1 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Cannot take in charge collections other than array decorrelation\n",
                );
                return 1;
            }

            let mut l_nb_comps = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
            offset += 2;
            p_header_size = p_header_size.wrapping_sub(3);

            let mut l_nb_bytes_by_comp = 1u32.wrapping_add(l_nb_comps >> 15);
            (*l_mcc_record).m_nb_comps = l_nb_comps & 0x7fff;

            if p_header_size
                < l_nb_bytes_by_comp
                    .wrapping_mul((*l_mcc_record).m_nb_comps)
                    .wrapping_add(2)
            {
                p_manager.emit(event::EventKind::Error, c"Error reading MCC marker\n");
                return 0;
            }

            p_header_size = p_header_size.wrapping_sub(
                l_nb_bytes_by_comp
                    .wrapping_mul((*l_mcc_record).m_nb_comps)
                    .wrapping_add(2),
            );

            let mut j = 0u32;
            while j < (*l_mcc_record).m_nb_comps {
                let l_tmp =
                    cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_nb_bytes_by_comp);
                offset += l_nb_bytes_by_comp as usize;
                if l_tmp != j {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"Cannot take in charge collections with indix shuffle\n",
                    );
                    return 1;
                }
                j = j.wrapping_add(1);
            }

            l_nb_comps = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
            offset += 2;

            l_nb_bytes_by_comp = 1u32.wrapping_add(l_nb_comps >> 15);
            l_nb_comps &= 0x7fff;

            if l_nb_comps != (*l_mcc_record).m_nb_comps {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Cannot take in charge collections without same number of indixes\n",
                );
                return 1;
            }

            if p_header_size
                < l_nb_bytes_by_comp
                    .wrapping_mul((*l_mcc_record).m_nb_comps)
                    .wrapping_add(3)
            {
                p_manager.emit(event::EventKind::Error, c"Error reading MCC marker\n");
                return 0;
            }

            p_header_size = p_header_size.wrapping_sub(
                l_nb_bytes_by_comp
                    .wrapping_mul((*l_mcc_record).m_nb_comps)
                    .wrapping_add(3),
            );

            j = 0;
            while j < (*l_mcc_record).m_nb_comps {
                let l_tmp =
                    cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_nb_bytes_by_comp);
                offset += l_nb_bytes_by_comp as usize;
                if l_tmp != j {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"Cannot take in charge collections with indix shuffle\n",
                    );
                    return 1;
                }
                j = j.wrapping_add(1);
            }

            let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 3);
            offset += 3;

            (*l_mcc_record).m_is_irreversible = ((l_tmp >> 16) & 1) == 0;
            (*l_mcc_record).m_decorrelation_array = core::ptr::null_mut();
            (*l_mcc_record).m_offset_array = core::ptr::null_mut();

            l_indix = l_tmp & 0xff;
            if l_indix != 0 {
                let mut l_mct_data = (*l_tcp).m_mct_records;
                j = 0;
                while j < (*l_tcp).m_nb_mct_records {
                    if (*l_mct_data).m_index == l_indix {
                        (*l_mcc_record).m_decorrelation_array = l_mct_data;
                        break;
                    }
                    l_mct_data = l_mct_data.add(1);
                    j = j.wrapping_add(1);
                }

                if (*l_mcc_record).m_decorrelation_array.is_null() {
                    p_manager.emit(event::EventKind::Error, c"Error reading MCC marker\n");
                    return 0;
                }
            }

            l_indix = (l_tmp >> 8) & 0xff;
            if l_indix != 0 {
                let mut l_mct_data = (*l_tcp).m_mct_records;
                j = 0;
                while j < (*l_tcp).m_nb_mct_records {
                    if (*l_mct_data).m_index == l_indix {
                        (*l_mcc_record).m_offset_array = l_mct_data;
                        break;
                    }
                    l_mct_data = l_mct_data.add(1);
                    j = j.wrapping_add(1);
                }

                if (*l_mcc_record).m_offset_array.is_null() {
                    p_manager.emit(event::EventKind::Error, c"Error reading MCC marker\n");
                    return 0;
                }
            }

            i = i.wrapping_add(1);
        }

        if p_header_size != 0 {
            p_manager.emit(event::EventKind::Error, c"Error reading MCC marker\n");
            return 0;
        }

        if l_new_mcc != 0 {
            (*l_tcp).m_nb_mcc_records = (*l_tcp).m_nb_mcc_records.wrapping_add(1);
        }

        1
    }
}

/// Original C function: `opj_j2k_write_mco` (openjpeg/src/lib/openjp2/j2k.c:6347).
pub unsafe fn opj_j2k_write_mco(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
        let l_mco_size = 5u32.wrapping_add((*l_tcp).m_nb_mcc_records);

        if l_mco_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_mco_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data = p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .as_mut_ptr();
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_mco_size;
        }

        let l_current_data = core::slice::from_raw_parts_mut(
            p_j2k.m_specific_param.m_encoder.m_header_tile_data,
            l_mco_size as usize,
        );
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], J2K_MS_MCO, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_mco_size.wrapping_sub(2), 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], (*l_tcp).m_nb_mcc_records, 1);
        offset += 1;

        let mut l_mcc_record = (*l_tcp).m_mcc_records;
        for _ in 0..(*l_tcp).m_nb_mcc_records {
            cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], (*l_mcc_record).m_index, 1);
            offset += 1;
            l_mcc_record = l_mcc_record.add(1);
        }

        if p_stream.write(&l_current_data[..l_mco_size as usize], p_manager)
            != Ok(l_mco_size as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_mco` (openjpeg/src/lib/openjp2/j2k.c:6418).
pub unsafe fn opj_j2k_read_mco(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        let l_image = p_j2k.m_private_image_storage.as_deref().unwrap();
        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap() as *mut opj_tcp
        };

        if p_header_size < 1 {
            p_manager.emit(event::EventKind::Error, c"Error reading MCO marker\n");
            return 0;
        }

        let mut offset = 0usize;
        let l_nb_stages = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;

        if l_nb_stages > 1 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Cannot take in charge multiple transformation stages.\n",
            );
            return 1;
        }

        if p_header_size != l_nb_stages.wrapping_add(1) {
            p_manager.emit(event::EventKind::Warning, c"Error reading MCO marker\n");
            return 0;
        }

        let mut l_tccp = (*l_tcp).tccps;
        for _ in 0..l_image.numcomps {
            (*l_tccp).m_dc_level_shift = 0;
            l_tccp = l_tccp.add(1);
        }

        (*l_tcp).m_mct_decoding_matrix_storage.clear();
        (*l_tcp).m_mct_decoding_matrix = core::ptr::null_mut();

        for _ in 0..l_nb_stages {
            let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;

            if !opj_j2k_add_mct(&mut *l_tcp, l_image, l_tmp) {
                return 0;
            }
        }

        1
    }
}

/// Original C function: `opj_j2k_add_mct` (openjpeg/src/lib/openjp2/j2k.c:6484).
pub unsafe fn opj_j2k_add_mct(
    p_tcp: &mut opj_tcp,
    p_image: &openjpeg::opj_image,
    p_index: u32,
) -> bool {
    unsafe {
        let mut i = 0u32;
        let l_mcc_record = p_tcp.m_mcc_records;

        while i < p_tcp.m_nb_mcc_records {
            if (*l_mcc_record).m_index == p_index {
                break;
            }
            i = i.wrapping_add(1);
        }

        if i == p_tcp.m_nb_mcc_records {
            return true;
        }

        if (*l_mcc_record).m_nb_comps != p_image.numcomps {
            return true;
        }

        let l_deco_array = (*l_mcc_record).m_decorrelation_array;
        if !l_deco_array.is_null() {
            let l_element_type = (*l_deco_array).m_element_type as usize;
            let l_element_size = match l_element_type {
                0 => 2u32,
                1 => 4u32,
                2 => 4u32,
                3 => 8u32,
                _ => return false,
            };
            let l_data_size = l_element_size
                .wrapping_mul(p_image.numcomps)
                .wrapping_mul(p_image.numcomps);
            if (*l_deco_array).m_data_size != l_data_size {
                return false;
            }

            let l_nb_elem = p_image.numcomps.wrapping_mul(p_image.numcomps);
            let l_mct_size = l_nb_elem.wrapping_mul(core::mem::size_of::<f32>() as u32);
            let _ = l_mct_size;
            p_tcp
                .m_mct_decoding_matrix_storage
                .resize(l_nb_elem as usize, 0.0);
            p_tcp.m_mct_decoding_matrix = p_tcp.m_mct_decoding_matrix_storage.as_mut_ptr();

            let l_deco_data = core::slice::from_raw_parts(
                (*l_deco_array).m_data as *const u8,
                (*l_deco_array).m_data_size as usize,
            );
            let l_mct_decoding_matrix =
                core::slice::from_raw_parts_mut(p_tcp.m_mct_decoding_matrix, l_nb_elem as usize);
            match l_element_type {
                0 => opj_j2k_read_int16_to_float(l_deco_data, l_mct_decoding_matrix),
                1 => opj_j2k_read_int32_to_float(l_deco_data, l_mct_decoding_matrix),
                2 => opj_j2k_read_float32_to_float(l_deco_data, l_mct_decoding_matrix),
                3 => opj_j2k_read_float64_to_float(l_deco_data, l_mct_decoding_matrix),
                _ => return false,
            }
        }

        let l_offset_array = (*l_mcc_record).m_offset_array;
        if !l_offset_array.is_null() {
            let l_element_type = (*l_offset_array).m_element_type as usize;
            let l_element_size = match l_element_type {
                0 => 2u32,
                1 => 4u32,
                2 => 4u32,
                3 => 8u32,
                _ => return false,
            };
            let l_data_size = l_element_size.wrapping_mul(p_image.numcomps);
            if (*l_offset_array).m_data_size != l_data_size {
                return false;
            }

            let l_nb_elem = p_image.numcomps;
            let mut l_offset_storage = vec![0i32; l_nb_elem as usize];
            let l_offset_data = l_offset_storage.as_mut_ptr();

            let l_offset_src_data = core::slice::from_raw_parts(
                (*l_offset_array).m_data as *const u8,
                (*l_offset_array).m_data_size as usize,
            );
            match l_element_type {
                0 => {
                    opj_j2k_read_int16_to_int32(l_offset_src_data, l_offset_storage.as_mut_slice())
                }
                1 => {
                    opj_j2k_read_int32_to_int32(l_offset_src_data, l_offset_storage.as_mut_slice())
                }
                2 => opj_j2k_read_float32_to_int32(
                    l_offset_src_data,
                    l_offset_storage.as_mut_slice(),
                ),
                3 => opj_j2k_read_float64_to_int32(
                    l_offset_src_data,
                    l_offset_storage.as_mut_slice(),
                ),
                _ => return false,
            }

            let mut l_tccp = p_tcp.tccps;
            let mut l_current_offset_data = l_offset_data;
            for _ in 0..p_image.numcomps {
                (*l_tccp).m_dc_level_shift = *l_current_offset_data;
                l_current_offset_data = l_current_offset_data.add(1);
                l_tccp = l_tccp.add(1);
            }
        }

        true
    }
}

/// Original C function: `opj_j2k_write_cbd` (openjpeg/src/lib/openjp2/j2k.c:6571).
pub unsafe fn opj_j2k_write_cbd(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_image = p_j2k.m_private_image_storage.as_deref().unwrap();
        let l_cbd_size = 6u32.wrapping_add(l_image.numcomps);

        if l_cbd_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_cbd_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data = p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .as_mut_ptr();
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_cbd_size;
        }

        let l_current_data = core::slice::from_raw_parts_mut(
            p_j2k.m_specific_param.m_encoder.m_header_tile_data,
            l_cbd_size as usize,
        );
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], J2K_MS_CBD, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_cbd_size.wrapping_sub(2), 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_image.numcomps, 2);
        offset += 2;

        let mut l_comp = l_image.comps;
        for _ in 0..l_image.numcomps {
            cio::opj_write_bytes_be_buf(
                &mut l_current_data[offset..],
                ((*l_comp).sgnd << 7) | ((*l_comp).prec.wrapping_sub(1)),
                1,
            );
            offset += 1;
            l_comp = l_comp.add(1);
        }

        if p_stream.write(&l_current_data[..l_cbd_size as usize], p_manager)
            != Ok(l_cbd_size as usize)
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_cbd` (openjpeg/src/lib/openjp2/j2k.c:6640).
pub unsafe fn opj_j2k_read_cbd(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let p_header_size = p_header_data.len() as u32;
        let l_image = p_j2k.m_private_image_storage.as_deref_mut().unwrap();
        let l_num_comp = l_image.numcomps;

        if p_header_size != l_num_comp.wrapping_add(2) {
            p_manager.emit(event::EventKind::Error, c"Crror reading CBD marker\n");
            return 0;
        }

        let mut offset = 0usize;
        let l_nb_comp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;

        if l_nb_comp != l_num_comp {
            p_manager.emit(event::EventKind::Error, c"Crror reading CBD marker\n");
            return 0;
        }

        let mut l_comp = l_image.comps;
        for i in 0..l_num_comp {
            let l_comp_def = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
            offset += 1;

            (*l_comp).sgnd = (l_comp_def >> 7) & 1;
            (*l_comp).prec = (l_comp_def & 0x7f).wrapping_add(1);

            if (*l_comp).prec > 31 {
                let _ = i;
                p_manager.emit(
                    event::EventKind::Error,
                    c"Invalid values for component precision in CBD marker\n",
                );
                return 0;
            }
            l_comp = l_comp.add(1);
        }

        1
    }
}

/// Original C function: `opj_j2k_read_cap` (openjpeg/src/lib/openjp2/j2k.c:6701).
pub unsafe fn opj_j2k_read_cap(
    _p_j2k: &mut opj_j2k,
    _p_header_data: &mut [u8],
    _p_manager: &mut dyn event::EventReporter,
) -> i32 {
    1
}

/// Original C function: `opj_j2k_read_cpf` (openjpeg/src/lib/openjp2/j2k.c:6727).
pub unsafe fn opj_j2k_read_cpf(
    _p_j2k: &mut opj_j2k,
    _p_header_data: &mut [u8],
    _p_manager: &mut dyn event::EventReporter,
) -> i32 {
    1
}

/// Original C function: `opj_j2k_setup_decoder` (openjpeg/src/lib/openjp2/j2k.c:6750).
pub fn opj_j2k_setup_decoder(j2k: &mut opj_j2k, parameters: &openjpeg::opj_dparameters) {
    j2k.m_cp.m_specific_param.m_dec.m_layer = parameters.cp_layer;
    j2k.m_cp.m_specific_param.m_dec.m_reduce = parameters.cp_reduce;
    j2k.dump_state = parameters.flags & 0x0002;
}

/// Original C function: `opj_j2k_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/j2k.c:6765).
pub fn opj_j2k_decoder_set_strict_mode(j2k: &mut opj_j2k, strict: bool) {
    j2k.m_cp.strict = strict;
    if strict {
        j2k.m_specific_param
            .m_decoder
            .m_nb_tile_parts_correction_checked = true;
    }
}

/// Original C function: `opj_j2k_set_threads` (openjpeg/src/lib/openjp2/j2k.c:6775).
///
pub fn opj_j2k_set_threads(j2k: &mut opj_j2k, num_threads: u32) -> Result<(), J2kThreadError> {
    if j2k.m_tcd_storage.is_some() {
        return Err(J2kThreadError::TcdAlreadyCreated);
    }

    j2k.m_tp = None;
    match thread::opj_thread_pool_create(num_threads as usize) {
        Ok(pool) => {
            j2k.m_tp = Some(pool);
            Ok(())
        }
        Err(err) => {
            j2k.m_tp = Some(
                thread::opj_thread_pool_create(0)
                    .expect("single-thread fallback pool creation is infallible"),
            );
            Err(J2kThreadError::ThreadPool(err))
        }
    }
}

/// Original C function: `opj_j2k_get_default_thread_count` (openjpeg/src/lib/openjp2/j2k.c:6794).
pub unsafe fn opj_j2k_get_default_thread_count() -> usize {
    let Ok(num_threads_str) = std::env::var("OPJ_NUM_THREADS") else {
        return 0;
    };
    let mut num_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);
    if num_threads_str == "ALL_CPUS" {
        return num_cpus;
    }
    if num_cpus == 0 {
        num_cpus = 32;
    }
    let mut num_threads = num_threads_str.parse::<usize>().unwrap_or(0);
    if num_threads > 2 * num_cpus {
        num_threads = 2 * num_cpus;
    }
    num_threads
}

/// Original C function: `opj_j2k_create_compress` (openjpeg/src/lib/openjp2/j2k.c:6823).
pub unsafe fn opj_j2k_create_compress() -> Box<opj_j2k> {
    unsafe {
        let mut j2k = Box::new(opj_j2k::default());
        let l_j2k = j2k.as_mut() as *mut opj_j2k;

        (*l_j2k).m_is_decoder = false;
        (*l_j2k).m_cp.m_is_decoder = false;

        (*l_j2k)
            .m_specific_param
            .m_encoder
            .m_header_tile_data_storage
            .resize(OPJ_J2K_DEFAULT_HEADER_SIZE, 0);
        (*l_j2k).m_specific_param.m_encoder.m_header_tile_data = (*l_j2k)
            .m_specific_param
            .m_encoder
            .m_header_tile_data_storage
            .as_mut_ptr();

        (*l_j2k).m_specific_param.m_encoder.m_header_tile_data_size =
            OPJ_J2K_DEFAULT_HEADER_SIZE as u32;

        (*l_j2k).m_validation_list = Some(function_list::ProcedureList::default());
        (*l_j2k).m_procedure_list = Some(function_list::ProcedureList::default());

        (*l_j2k).m_tp = Some(
            thread::opj_thread_pool_create(opj_j2k_get_default_thread_count()).unwrap_or_else(
                |_| {
                    thread::opj_thread_pool_create(0)
                        .expect("single-thread fallback pool creation is infallible")
                },
            ),
        );

        j2k
    }
}

/// Original C function: `opj_j2k_initialise_4K_poc` (openjpeg/src/lib/openjp2/j2k.c:6870).
pub fn opj_j2k_initialise_4_k_poc(poc: &mut [openjpeg::opj_poc], numres: i32) -> u32 {
    assert!(poc.len() >= 2);
    poc[0].tile = 1;
    poc[0].resno0 = 0;
    poc[0].compno0 = 0;
    poc[0].layno1 = 1;
    poc[0].resno1 = (numres - 1) as u32;
    poc[0].compno1 = 3;
    poc[0].prg1 = Cprl;

    poc[1].tile = 1;
    poc[1].resno0 = (numres - 1) as u32;
    poc[1].compno0 = 0;
    poc[1].layno1 = 1;
    poc[1].resno1 = numres as u32;
    poc[1].compno1 = 3;
    poc[1].prg1 = Cprl;

    2
}

/// Original C function: `opj_j2k_set_cinema_parameters` (openjpeg/src/lib/openjp2/j2k.c:6889).
pub unsafe fn opj_j2k_set_cinema_parameters(
    parameters: &mut openjpeg::opj_cparameters,
    image: &openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) {
    parameters.tile_size_on = false;
    parameters.cp_tdx = 1;
    parameters.cp_tdy = 1;

    parameters.tp_flag = b'C' as i8;
    parameters.tp_on = 1;

    parameters.cp_tx0 = 0;
    parameters.cp_ty0 = 0;
    parameters.image_offset_x0 = 0;
    parameters.image_offset_y0 = 0;

    parameters.cblockw_init = 32;
    parameters.cblockh_init = 32;

    parameters.mode = 0;
    parameters.roi_compno = -1;
    parameters.subsampling_dx = 1;
    parameters.subsampling_dy = 1;
    parameters.irreversible = true;

    if parameters.tcp_numlayers > 1 {
        p_manager.emit(
            event::EventKind::Warning,
            c"JPEG 2000 cinema profile requires one quality layer.\n",
        );
        parameters.tcp_rates[0] = parameters.tcp_rates[(parameters.tcp_numlayers - 1) as usize];
        parameters.tcp_numlayers = 1;
    }

    match parameters.rsiz {
        OPJ_PROFILE_CINEMA_2K => {
            if parameters.numresolution > 6 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"JPEG 2000 cinema 2K profile requires <= 5 decomposition levels.\n",
                );
                parameters.numresolution = 6;
            }
        }
        OPJ_PROFILE_CINEMA_4K => {
            if parameters.numresolution < 2 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"JPEG 2000 cinema 4K profile requires at least one decomposition level.\n",
                );
                parameters.numresolution = 1;
            } else if parameters.numresolution > 7 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"JPEG 2000 cinema 4K profile requires <= 6 decomposition levels.\n",
                );
                parameters.numresolution = 7;
            }
        }
        _ => {}
    }

    parameters.csty |= J2K_CP_CSTY_PRT as i32;
    if parameters.numresolution == 1 {
        parameters.res_spec = 1;
        parameters.prcw_init[0] = 128;
        parameters.prch_init[0] = 128;
    } else {
        parameters.res_spec = parameters.numresolution - 1;
        let mut i = 0;
        while i < parameters.res_spec {
            parameters.prcw_init[i as usize] = 256;
            parameters.prch_init[i as usize] = 256;
            i += 1;
        }
    }

    parameters.prog_order = Cprl;

    if parameters.rsiz == OPJ_PROFILE_CINEMA_4K {
        parameters.numpocs =
            opj_j2k_initialise_4_k_poc(&mut parameters.poc, parameters.numresolution);
    } else {
        parameters.numpocs = 0;
    }

    parameters.cp_disto_alloc = true;
    if parameters.max_cs_size <= 0 {
        parameters.max_cs_size = OPJ_CINEMA_24_CS;
        p_manager.emit(
            event::EventKind::Warning,
            c"JPEG 2000 cinema profile codestream size limit will be used.\n",
        );
    } else if parameters.max_cs_size > OPJ_CINEMA_24_CS {
        p_manager.emit(
            event::EventKind::Warning,
            c"JPEG 2000 cinema profile codestream size exceeds the limit.\n",
        );
        parameters.max_cs_size = OPJ_CINEMA_24_CS;
    }

    if parameters.max_comp_size <= 0 {
        parameters.max_comp_size = OPJ_CINEMA_24_COMP;
        p_manager.emit(
            event::EventKind::Warning,
            c"JPEG 2000 cinema profile component size limit will be used.\n",
        );
    } else if parameters.max_comp_size > OPJ_CINEMA_24_COMP {
        p_manager.emit(
            event::EventKind::Warning,
            c"JPEG 2000 cinema profile component size exceeds the limit.\n",
        );
        parameters.max_comp_size = OPJ_CINEMA_24_COMP;
    }

    let comps = &image.comps_storage;
    let Some(first_comp) = comps.first() else {
        return;
    };
    parameters.tcp_rates[0] = (image.numcomps as f32
        * first_comp.w as f32
        * first_comp.h as f32
        * first_comp.prec as f32)
        / ((parameters.max_cs_size as u32).wrapping_mul(8) as f32
            * first_comp.dx as f32
            * first_comp.dy as f32);
}

/// Original C function: `opj_j2k_is_cinema_compliant` (openjpeg/src/lib/openjp2/j2k.c:7037).
pub unsafe fn opj_j2k_is_cinema_compliant(
    image: &openjpeg::opj_image,
    rsiz: u16,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    if image.numcomps != 3 {
        p_manager.emit(
            event::EventKind::Warning,
            c"JPEG 2000 cinema profile requires 3 components.\n",
        );
        return false;
    }

    let comps = &image.comps_storage;
    for comp in comps.iter().take(image.numcomps as usize) {
        if (comp.prec != 12) | (comp.sgnd != 0) {
            p_manager.emit(
                event::EventKind::Warning,
                c"JPEG 2000 cinema profile requires 12-bit unsigned components.\n",
            );
            return false;
        }
    }

    let Some(first_comp) = comps.first() else {
        return false;
    };

    match rsiz {
        OPJ_PROFILE_CINEMA_2K => {
            if (first_comp.w > 2048) | (first_comp.h > 1080) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"JPEG 2000 cinema 2K profile requires width <= 2048 and height <= 1080.\n",
                );
                return false;
            }
        }
        OPJ_PROFILE_CINEMA_4K => {
            if (first_comp.w > 4096) | (first_comp.h > 2160) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"JPEG 2000 cinema 4K profile requires width <= 4096 and height <= 2160.\n",
                );
                return false;
            }
        }
        _ => {}
    }

    true
}

/// Original C function: `opj_j2k_get_imf_max_NL` (openjpeg/src/lib/openjp2/j2k.c:7100).
pub unsafe fn opj_j2k_get_imf_max_nl(
    parameters: &openjpeg::opj_cparameters,
    image: &openjpeg::opj_image,
) -> i32 {
    let rsiz = parameters.rsiz;
    let profile = rsiz & 0xff00;
    let xtsiz = if parameters.tile_size_on {
        parameters.cp_tdx as u32
    } else {
        image.x1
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
    parameters: &mut openjpeg::opj_cparameters,
    image: &openjpeg::opj_image,
) {
    unsafe {
        let rsiz = parameters.rsiz;
        let profile = rsiz & 0xff00;

        if parameters.cblockw_init == OPJ_COMP_PARAM_DEFAULT_CBLOCKW
            && parameters.cblockh_init == OPJ_COMP_PARAM_DEFAULT_CBLOCKH
        {
            parameters.cblockw_init = 32;
            parameters.cblockh_init = 32;
        }

        parameters.tp_flag = b'C' as i8;
        parameters.tp_on = 1;

        if parameters.prog_order == Lrcp {
            parameters.prog_order = Cprl;
        }

        if profile == OPJ_PROFILE_IMF_2K
            || profile == OPJ_PROFILE_IMF_4K
            || profile == OPJ_PROFILE_IMF_8K
        {
            parameters.irreversible = true;
        }

        if parameters.numresolution == OPJ_COMP_PARAM_DEFAULT_NUMRESOLUTION
            && image.x0 == 0
            && image.y0 == 0
        {
            let max_nl = opj_j2k_get_imf_max_nl(parameters, image);
            if max_nl >= 0 && parameters.numresolution > max_nl {
                parameters.numresolution = max_nl + 1;
            }

            if !parameters.tile_size_on {
                while parameters.numresolution > 0 {
                    if image.x1 < (1_u32 << (parameters.numresolution as u32 - 1)) {
                        parameters.numresolution -= 1;
                        continue;
                    }
                    if image.y1 < (1_u32 << (parameters.numresolution as u32 - 1)) {
                        parameters.numresolution -= 1;
                        continue;
                    }
                    break;
                }
            }
        }

        if parameters.csty == 0 {
            parameters.csty |= J2K_CP_CSTY_PRT as i32;
            if parameters.numresolution == 1 {
                parameters.res_spec = 1;
                parameters.prcw_init[0] = 128;
                parameters.prch_init[0] = 128;
            } else {
                let mut i = 0;
                parameters.res_spec = parameters.numresolution - 1;
                while i < parameters.res_spec {
                    parameters.prcw_init[i as usize] = 256;
                    parameters.prch_init[i as usize] = 256;
                    i += 1;
                }
            }
        }
    }
}

/// Original C function: `opj_j2k_is_imf_compliant` (openjpeg/src/lib/openjp2/j2k.c:7240).
pub unsafe fn opj_j2k_is_imf_compliant(
    parameters: &openjpeg::opj_cparameters,
    image: &openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let rsiz = parameters.rsiz;
    let profile = rsiz & 0xff00;
    let mainlevel = rsiz & 0x000f;
    let sublevel = (rsiz >> 4) & 0x000f;
    let nl = parameters.numresolution - 1;
    let xtsiz = if parameters.tile_size_on {
        parameters.cp_tdx as u32
    } else {
        image.x1
    };
    let mut ret = true;

    if mainlevel > OPJ_IMF_MAINLEVEL_MAX {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profile requires mainlevel <= 11.\n",
        );
        ret = false;
    } else {
        debug_assert!(
            core::mem::size_of_val(&TAB_MAX_SUBLEVEL_FROM_MAINLEVEL)
                == ((OPJ_IMF_MAINLEVEL_MAX as usize) + 1) * core::mem::size_of::<u16>()
        );
        if sublevel > TAB_MAX_SUBLEVEL_FROM_MAINLEVEL[mainlevel as usize] {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF profile sublevel is not compliant with mainlevel.\n",
            );
            ret = false;
        }
    }

    if image.numcomps > 3 {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profiles require at most 3 components.\n",
        );
        ret = false;
    }

    if image.x0 != 0 || image.y0 != 0 {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profiles require image origin to be at 0,0.\n",
        );
        ret = false;
    }

    if parameters.cp_tx0 != 0 || parameters.cp_ty0 != 0 {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profiles require tile origin to be at 0,0.\n",
        );
        ret = false;
    }

    if parameters.tile_size_on {
        if profile == OPJ_PROFILE_IMF_2K
            || profile == OPJ_PROFILE_IMF_4K
            || profile == OPJ_PROFILE_IMF_8K
        {
            if (parameters.cp_tdx as u32) < image.x1 || (parameters.cp_tdy as u32) < image.y1 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 2K/4K/8K single tile profiles require tile size >= image size.\n",
                );
                ret = false;
            }
        } else if (parameters.cp_tdx as u32 >= image.x1 && parameters.cp_tdy as u32 >= image.y1)
            || (parameters.cp_tdx == 1024 && parameters.cp_tdy == 1024)
            || (parameters.cp_tdx == 2048
                && parameters.cp_tdy == 2048
                && (profile == OPJ_PROFILE_IMF_4K_R || profile == OPJ_PROFILE_IMF_8K_R))
            || (parameters.cp_tdx == 4096
                && parameters.cp_tdy == 4096
                && profile == OPJ_PROFILE_IMF_8K_R)
        {
        } else {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF reversible profile tile size is not conformant.\n",
            );
            ret = false;
        }
    }

    let comps = &image.comps_storage;
    for comp in comps.iter().take(image.numcomps as usize) {
        if !(comp.prec >= 8 && comp.prec <= 16) || comp.sgnd != 0 {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF profiles require 8-16 bit unsigned components.\n",
            );
            ret = false;
        }
    }

    for (i, comp) in comps.iter().take(image.numcomps as usize).enumerate() {
        if i == 0 && comp.dx != 1 {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF profiles require XRSiz1 == 1.\n",
            );
            ret = false;
        }
        if i == 1 && comp.dx != 1 && comp.dx != 2 {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF profiles require XRSiz2 == 1 or 2.\n",
            );
            ret = false;
        }
        if i > 1 && comp.dx != comps[i - 1].dx {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF profiles require XRSiz values after component 2 to match XRSiz2.\n",
            );
            ret = false;
        }
        if comp.dy != 1 {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF profiles require YRsiz == 1.\n",
            );
            ret = false;
        }
    }

    let Some(first_comp) = comps.first() else {
        return false;
    };

    match profile {
        OPJ_PROFILE_IMF_2K | OPJ_PROFILE_IMF_2K_R => {
            if first_comp.w > 2048 || first_comp.h > 1556 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 2K/2K_R profile requires width <= 2048 and height <= 1556.\n",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_4K | OPJ_PROFILE_IMF_4K_R => {
            if first_comp.w > 4096 || first_comp.h > 3112 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 4K/4K_R profile requires width <= 4096 and height <= 3112.\n",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_8K | OPJ_PROFILE_IMF_8K_R => {
            if first_comp.w > 8192 || first_comp.h > 6224 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 8K/8K_R profile requires width <= 8192 and height <= 6224.\n",
                );
                ret = false;
            }
        }
        _ => {
            debug_assert!(false);
            return false;
        }
    }

    if parameters.roi_compno != -1 {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profile forbids RGN / region of interest marker.\n",
        );
        ret = false;
    }

    if parameters.cblockw_init != 32 || parameters.cblockh_init != 32 {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profile requires code block size 32x32.\n",
        );
        ret = false;
    }

    if parameters.prog_order != Cprl {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profile requires CPRL progression order.\n",
        );
        ret = false;
    }

    if parameters.numpocs != 0 {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profile forbids POC markers.\n",
        );
        ret = false;
    }

    if parameters.mode != 0 {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profile forbids mode switch in code block style.\n",
        );
        ret = false;
    }

    if profile == OPJ_PROFILE_IMF_2K
        || profile == OPJ_PROFILE_IMF_4K
        || profile == OPJ_PROFILE_IMF_8K
    {
        if !parameters.irreversible {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF 2K/4K/8K profiles require 9-7 irreversible transform.\n",
            );
            ret = false;
        }
    } else if parameters.irreversible {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF reversible profiles require 5-3 reversible transform.\n",
        );
        ret = false;
    }

    if parameters.tcp_numlayers != 1 {
        p_manager.emit(
            event::EventKind::Warning,
            c"IMF profiles require one quality layer.\n",
        );
        ret = false;
    }

    match profile {
        OPJ_PROFILE_IMF_2K => {
            if !(1..=5).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 2K profile requires 1 <= NL <= 5.\n",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_4K => {
            if !(1..=6).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 4K profile requires 1 <= NL <= 6.\n",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_8K => {
            if !(1..=7).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 8K profile requires 1 <= NL <= 7.\n",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_2K_R => {
            if xtsiz >= 2048 {
                if !(1..=5).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"IMF 2K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.\n",
                    );
                    ret = false;
                }
            } else if xtsiz >= 1024 && !(1..=4).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 2K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.\n",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_4K_R => {
            if xtsiz >= 4096 {
                if !(1..=6).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"IMF 4K_R profile requires 1 <= NL <= 6 for XTsiz >= 4096.\n",
                    );
                    ret = false;
                }
            } else if xtsiz >= 2048 {
                if !(1..=5).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"IMF 4K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.\n",
                    );
                    ret = false;
                }
            } else if xtsiz >= 1024 && !(1..=4).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 4K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.\n",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_8K_R => {
            if xtsiz >= 8192 {
                if !(1..=7).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"IMF 8K_R profile requires 1 <= NL <= 7 for XTsiz >= 8192.\n",
                    );
                    ret = false;
                }
            } else if xtsiz >= 4096 {
                if !(1..=6).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"IMF 8K_R profile requires 1 <= NL <= 6 for XTsiz >= 4096.\n",
                    );
                    ret = false;
                }
            } else if xtsiz >= 2048 {
                if !(1..=5).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"IMF 8K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.\n",
                    );
                    ret = false;
                }
            } else if xtsiz >= 1024 && !(1..=4).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF 8K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.\n",
                );
                ret = false;
            }
        }
        _ => {}
    }

    if parameters.numresolution == 1 {
        if parameters.res_spec != 1
            || parameters.prcw_init[0] != 128
            || parameters.prch_init[0] != 128
        {
            p_manager.emit(
                event::EventKind::Warning,
                c"IMF profiles require PPx = PPy = 7 for NLLL band, else 8.\n",
            );
            ret = false;
        }
    } else {
        let mut prec_i = 0;
        while prec_i < parameters.res_spec {
            if parameters.prcw_init[prec_i as usize] != 256
                || parameters.prch_init[prec_i as usize] != 256
            {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"IMF profiles require PPx = PPy = 7 for NLLL band, else 8.\n",
                );
                ret = false;
            }
            prec_i += 1;
        }
    }

    ret
}

/// Original C function: `opj_j2k_setup_encoder` (openjpeg/src/lib/openjp2/j2k.c:7681).
pub unsafe fn opj_j2k_setup_encoder(
    p_j2k: &mut opj_j2k,
    parameters: &mut openjpeg::opj_cparameters,
    image: &openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        if parameters.numresolution <= 0 || parameters.numresolution > OPJ_J2K_MAXRLVLS as i32 {
            p_manager.emit(event::EventKind::Error, c"Invalid number of resolutions\n");
            return false;
        }
        if parameters.cblockw_init < 4 || parameters.cblockw_init > 1024 {
            p_manager.emit(event::EventKind::Error, c"Invalid value for cblockw_init\n");
            return false;
        }
        if parameters.cblockh_init < 4 || parameters.cblockh_init > 1024 {
            p_manager.emit(event::EventKind::Error, c"Invalid value for cblockh_init\n");
            return false;
        }
        if parameters.cblockw_init * parameters.cblockh_init > 4096 {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid value for cblockw_init * cblockh_init\n",
            );
            return false;
        }

        let cblkw = parameters.cblockw_init.checked_ilog2().unwrap_or(0);
        let cblkh = parameters.cblockh_init.checked_ilog2().unwrap_or(0);
        if parameters.cblockw_init != (1 << cblkw) {
            p_manager.emit(event::EventKind::Error, c"Invalid value for cblockw_init\n");
            return false;
        }
        if parameters.cblockh_init != (1 << cblkh) {
            p_manager.emit(event::EventKind::Error, c"Invalid value for cblockh_init\n");
            return false;
        }

        if parameters.cp_fixed_alloc {
            if parameters.cp_matrice.is_null() {
                p_manager.emit(
                    event::EventKind::Error,
                    c"cp_fixed_alloc set, but cp_matrice missing\n",
                );
                return false;
            }
            if parameters.tcp_numlayers > J2K_TCD_MATRIX_MAX_LAYER_COUNT {
                p_manager.emit(
                    event::EventKind::Error,
                    c"tcp_numlayers is too large for fixed allocation\n",
                );
                return false;
            }
            if parameters.numresolution > J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT {
                p_manager.emit(
                    event::EventKind::Error,
                    c"numresolution is too large for fixed allocation\n",
                );
                return false;
            }
        }

        p_j2k.m_specific_param.m_encoder.m_nb_comps = image.numcomps;
        let cp = &mut p_j2k.m_cp;
        cp.tw = 1;
        cp.th = 1;

        if parameters.rsiz == OPJ_PROFILE_NONE {
            let mut deprecated_used = 0;
            match parameters.cp_cinema {
                OPJ_CINEMA2K_24 => {
                    parameters.rsiz = OPJ_PROFILE_CINEMA_2K;
                    parameters.max_cs_size = OPJ_CINEMA_24_CS;
                    parameters.max_comp_size = OPJ_CINEMA_24_COMP;
                    deprecated_used = 1;
                }
                OPJ_CINEMA2K_48 => {
                    parameters.rsiz = OPJ_PROFILE_CINEMA_2K;
                    parameters.max_cs_size = OPJ_CINEMA_48_CS;
                    parameters.max_comp_size = OPJ_CINEMA_48_COMP;
                    deprecated_used = 1;
                }
                OPJ_CINEMA4K_24 => {
                    parameters.rsiz = OPJ_PROFILE_CINEMA_4K;
                    parameters.max_cs_size = OPJ_CINEMA_24_CS;
                    parameters.max_comp_size = OPJ_CINEMA_24_COMP;
                    deprecated_used = 1;
                }
                _ => {}
            }
            match parameters.cp_rsiz {
                OPJ_CINEMA2K => {
                    parameters.rsiz = OPJ_PROFILE_CINEMA_2K;
                    deprecated_used = 1;
                }
                OPJ_CINEMA4K => {
                    parameters.rsiz = OPJ_PROFILE_CINEMA_4K;
                    deprecated_used = 1;
                }
                OPJ_MCT => {
                    parameters.rsiz = OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT;
                    deprecated_used = 1;
                }
                OPJ_STD_RSIZ => {}
                _ => {}
            }
            if deprecated_used != 0 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Deprecated fields cp_cinema or cp_rsiz are used\n",
                );
            }
        }

        if parameters.tcp_numlayers == 0 {
            parameters.tcp_numlayers = 1;
            parameters.cp_disto_alloc = true;
            parameters.tcp_rates[0] = 0.0;
        }

        if parameters.cp_disto_alloc {
            let mut i = 1u32;
            while i < parameters.tcp_numlayers as u32 {
                let mut rate_i_corr = parameters.tcp_rates[i as usize];
                let mut rate_i_m_1_corr = parameters.tcp_rates[i as usize - 1];
                if rate_i_corr <= 1.0 {
                    rate_i_corr = 1.0;
                }
                if rate_i_m_1_corr <= 1.0 {
                    rate_i_m_1_corr = 1.0;
                }
                if rate_i_corr >= rate_i_m_1_corr {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"tcp_rates should be strictly decreasing\n",
                    );
                }
                i += 1;
            }
        } else if parameters.cp_fixed_quality {
            let mut i = 1u32;
            while i < parameters.tcp_numlayers as u32 {
                if parameters.tcp_distoratio[i as usize] < parameters.tcp_distoratio[i as usize - 1]
                    && !(i == parameters.tcp_numlayers as u32 - 1
                        && parameters.tcp_distoratio[i as usize] == 0.0)
                {
                    p_manager.emit(
                        event::EventKind::Warning,
                        c"tcp_distoratio should be strictly increasing\n",
                    );
                }
                i += 1;
            }
        }

        let image_comps = &image.comps_storage;
        let Some(first_image_comp) = image_comps.first() else {
            return false;
        };
        if parameters.max_cs_size <= 0 {
            if parameters.tcp_rates[(parameters.tcp_numlayers - 1) as usize] > 0.0 {
                let temp_size = (image.numcomps as f64
                    * first_image_comp.w as f64
                    * first_image_comp.h as f64
                    * first_image_comp.prec as f64)
                    / (parameters.tcp_rates[(parameters.tcp_numlayers - 1) as usize] as f64
                        * 8.0
                        * first_image_comp.dx as f64
                        * first_image_comp.dy as f64);
                if temp_size > i32::MAX as f64 {
                    parameters.max_cs_size = i32::MAX;
                } else {
                    parameters.max_cs_size = temp_size.floor() as i32;
                }
            } else {
                parameters.max_cs_size = 0;
            }
        } else {
            let is_imf = parameters.rsiz >= OPJ_PROFILE_IMF_2K
                && parameters.rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b);
            if is_imf
                && parameters.max_cs_size > 0
                && parameters.tcp_numlayers == 1
                && parameters.tcp_rates[0] == 0.0
            {
                parameters.tcp_rates[0] = (image.numcomps as f32
                    * first_image_comp.w as f32
                    * first_image_comp.h as f32
                    * first_image_comp.prec as f32)
                    / ((parameters.max_cs_size as u32) as f32
                        * 8.0
                        * first_image_comp.dx as f32
                        * first_image_comp.dy as f32);
            }

            let temp_rate = (image.numcomps as f64
                * first_image_comp.w as f64
                * first_image_comp.h as f64
                * first_image_comp.prec as f64)
                / (parameters.max_cs_size as f64
                    * 8.0
                    * first_image_comp.dx as f64
                    * first_image_comp.dy as f64);
            let mut cap = 0;
            let mut i = 0u32;
            while i < parameters.tcp_numlayers as u32 {
                if parameters.tcp_rates[i as usize] < temp_rate as f32 {
                    parameters.tcp_rates[i as usize] = temp_rate as f32;
                    cap = 1;
                }
                i += 1;
            }
            if cap != 0 {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"The desired maximum codestream size has limited at least one quality layer\n",
                );
            }
        }

        if (parameters.rsiz >= OPJ_PROFILE_CINEMA_2K && parameters.rsiz <= OPJ_PROFILE_CINEMA_S4K)
            || (parameters.rsiz >= OPJ_PROFILE_IMF_2K
                && parameters.rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b))
        {
            p_j2k.m_specific_param.m_encoder.m_tlm = true;
        }

        if parameters.rsiz >= OPJ_PROFILE_CINEMA_2K && parameters.rsiz <= OPJ_PROFILE_CINEMA_S4K {
            if parameters.rsiz == OPJ_PROFILE_CINEMA_S2K
                || parameters.rsiz == OPJ_PROFILE_CINEMA_S4K
            {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"JPEG 2000 Scalable Digital Cinema profiles not yet supported\n",
                );
                parameters.rsiz = OPJ_PROFILE_NONE;
            } else {
                opj_j2k_set_cinema_parameters(parameters, image, p_manager);
                if !opj_j2k_is_cinema_compliant(image, parameters.rsiz, p_manager) {
                    parameters.rsiz = OPJ_PROFILE_NONE;
                }
            }
        } else if parameters.rsiz == OPJ_PROFILE_CINEMA_LTS {
            p_manager.emit(
                event::EventKind::Warning,
                c"JPEG 2000 Long Term Storage profile not yet supported\n",
            );
            parameters.rsiz = OPJ_PROFILE_NONE;
        } else if parameters.rsiz >= OPJ_PROFILE_BC_SINGLE
            && parameters.rsiz <= (OPJ_PROFILE_BC_MULTI_R | 0x000b)
        {
            p_manager.emit(
                event::EventKind::Warning,
                c"JPEG 2000 Broadcast profiles not yet supported\n",
            );
            parameters.rsiz = OPJ_PROFILE_NONE;
        } else if parameters.rsiz >= OPJ_PROFILE_IMF_2K
            && parameters.rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b)
        {
            opj_j2k_set_imf_parameters(parameters, image);
            if !opj_j2k_is_imf_compliant(parameters, image, p_manager) {
                parameters.rsiz = OPJ_PROFILE_NONE;
            }
        } else if (parameters.rsiz & OPJ_PROFILE_PART2) != 0 {
            if parameters.rsiz == (OPJ_PROFILE_PART2 | OPJ_EXTENSION_NONE) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"JPEG 2000 Part-2 profile defined but no Part-2 extension enabled\n",
                );
                parameters.rsiz = OPJ_PROFILE_NONE;
            } else if parameters.rsiz != (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT) {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Unsupported Part-2 extension enabled\n",
                );
                parameters.rsiz = OPJ_PROFILE_NONE;
            }
        }

        cp.m_specific_param.m_enc.m_max_comp_size = parameters.max_comp_size as u32;
        cp.rsiz = parameters.rsiz;
        if parameters.cp_fixed_alloc {
            cp.m_specific_param.m_enc.m_quality_layer_alloc_strategy =
                QualityLayerAllocationStrategy::FixedLayer;
        } else if parameters.cp_fixed_quality {
            cp.m_specific_param.m_enc.m_quality_layer_alloc_strategy =
                QualityLayerAllocationStrategy::FixedDistortionRatio;
        } else {
            cp.m_specific_param.m_enc.m_quality_layer_alloc_strategy =
                QualityLayerAllocationStrategy::RateDistortionRatio;
        }

        if parameters.cp_fixed_alloc {
            let matrix_len =
                parameters.tcp_numlayers as usize * parameters.numresolution as usize * 3;
            cp.m_specific_param.m_enc.m_matrice_storage =
                core::slice::from_raw_parts(parameters.cp_matrice, matrix_len).to_vec();
            cp.m_specific_param.m_enc.m_matrice =
                cp.m_specific_param.m_enc.m_matrice_storage.as_mut_ptr();
        }

        cp.tdx = parameters.cp_tdx as u32;
        cp.tdy = parameters.cp_tdy as u32;
        cp.tx0 = parameters.cp_tx0 as u32;
        cp.ty0 = parameters.cp_ty0 as u32;

        if !parameters.cp_comment.is_null() {
            let comment = parameters.cp_comment as *const i8;
            cp.comment_storage = std::ffi::CStr::from_ptr(comment)
                .to_bytes_with_nul()
                .to_vec();
            cp.comment = cp.comment_storage.as_mut_ptr();
        } else {
            let comment = c"Created by OpenJPEG version 2.5.4";
            cp.comment_storage = comment.to_bytes_with_nul().to_vec();
            cp.comment = cp.comment_storage.as_mut_ptr();
        }

        if parameters.tile_size_on {
            if cp.tdx == 0 {
                p_manager.emit(event::EventKind::Error, c"Invalid tile width\n");
                return false;
            }
            if cp.tdy == 0 {
                p_manager.emit(event::EventKind::Error, c"Invalid tile height\n");
                return false;
            }
            cp.tw = (image.x1 - cp.tx0).div_ceil(cp.tdx);
            cp.th = (image.y1 - cp.ty0).div_ceil(cp.tdy);
            if cp.tw > 65535 / cp.th {
                p_manager.emit(event::EventKind::Error, c"Invalid number of tiles\n");
                return false;
            }
        } else {
            cp.tdx = image.x1 - cp.tx0;
            cp.tdy = image.y1 - cp.ty0;
        }

        if parameters.tp_on != 0 {
            cp.m_specific_param.m_enc.m_tp_flag = parameters.tp_flag as u8;
            cp.m_specific_param.m_enc.m_tp_on = true;
        }

        cp.tcps_storage
            .resize(cp.tw.wrapping_mul(cp.th) as usize, opj_tcp::default());
        cp.tcps = cp.tcps_storage.as_mut_ptr();

        let mut tileno = 0u32;
        while tileno < cp.tw.wrapping_mul(cp.th) {
            let tcp = cp.tcps.add(tileno as usize);
            let fixed_distoratio = (cp.m_specific_param.m_enc.m_quality_layer_alloc_strategy
                == QualityLayerAllocationStrategy::FixedDistortionRatio)
                as i32;
            (*tcp).numlayers = parameters.tcp_numlayers as u32;

            let is_profile_cinema_or_imf = ((cp.rsiz >= OPJ_PROFILE_CINEMA_2K
                && cp.rsiz <= OPJ_PROFILE_CINEMA_S4K)
                || (cp.rsiz >= OPJ_PROFILE_IMF_2K && cp.rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b)))
                as i32;

            let mut j = 0u32;
            while j < (*tcp).numlayers {
                if is_profile_cinema_or_imf != 0 {
                    if fixed_distoratio != 0 {
                        (*tcp).distoratio[j as usize] = parameters.tcp_distoratio[j as usize];
                    }
                    (*tcp).rates[j as usize] = parameters.tcp_rates[j as usize];
                } else {
                    if fixed_distoratio != 0 {
                        (*tcp).distoratio[j as usize] = parameters.tcp_distoratio[j as usize];
                    } else {
                        (*tcp).rates[j as usize] = parameters.tcp_rates[j as usize];
                    }
                }
                if fixed_distoratio == 0 && (*tcp).rates[j as usize] <= 1.0 {
                    (*tcp).rates[j as usize] = 0.0;
                }
                j += 1;
            }

            (*tcp).csty = parameters.csty as u32;
            (*tcp).prg = parameters.prog_order;
            (*tcp).mct = parameters.tcp_mct as u32;
            let mut numpocs_tile = 0u32;
            (*tcp).poc = false;

            if parameters.numpocs != 0 {
                let mut i = 0u32;
                while i < parameters.numpocs {
                    if tileno + 1 == parameters.poc[i as usize].tile {
                        let tcp_poc = (*tcp).pocs.as_mut_ptr().add(numpocs_tile as usize);
                        if parameters.poc[numpocs_tile as usize].compno0 >= image.numcomps {
                            p_manager.emit(event::EventKind::Error, c"Invalid compno0 for POC\n");
                            return false;
                        }
                        (*tcp_poc).resno0 = parameters.poc[numpocs_tile as usize].resno0;
                        (*tcp_poc).compno0 = parameters.poc[numpocs_tile as usize].compno0;
                        (*tcp_poc).layno1 = parameters.poc[numpocs_tile as usize].layno1;
                        (*tcp_poc).resno1 = parameters.poc[numpocs_tile as usize].resno1;
                        (*tcp_poc).compno1 = parameters.poc[numpocs_tile as usize]
                            .compno1
                            .min(image.numcomps);
                        (*tcp_poc).prg1 = parameters.poc[numpocs_tile as usize].prg1;
                        (*tcp_poc).tile = parameters.poc[numpocs_tile as usize].tile;
                        numpocs_tile += 1;
                    }
                    i += 1;
                }
                if numpocs_tile != 0 {
                    opj_j2k_check_poc_val(
                        parameters.poc.as_ptr(),
                        tileno,
                        parameters.numpocs,
                        parameters.numresolution as u32,
                        image.numcomps,
                        parameters.tcp_numlayers as u32,
                        p_manager,
                    );
                    (*tcp).poc = true;
                    (*tcp).numpocs = numpocs_tile - 1;
                }
            } else {
                (*tcp).numpocs = 0;
            }

            (*tcp)
                .tccps_storage
                .resize(image.numcomps as usize, opj_tccp::default());
            (*tcp).tccps = (*tcp).tccps_storage.as_mut_ptr();

            let mut i = 0u32;
            while i < image.numcomps {
                let tccp = (*tcp).tccps.add(i as usize);
                (*tccp)
                    .stepsizes_storage
                    .resize(OPJ_J2K_MAXBANDS as usize, opj_stepsize::default());
                (*tccp).stepsizes = (*tccp).stepsizes_storage.as_mut_ptr();
                (*tccp).prcw_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
                (*tccp).prcw = (*tccp).prcw_storage.as_mut_ptr();
                (*tccp).prch_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
                (*tccp).prch = (*tccp).prch_storage.as_mut_ptr();
                i += 1;
            }

            if !parameters.mct_data.is_null() {
                let l_mct_size = image
                    .numcomps
                    .wrapping_mul(image.numcomps)
                    .wrapping_mul(core::mem::size_of::<f32>() as u32);
                let l_nb_mct_values = image.numcomps.wrapping_mul(image.numcomps) as usize;
                let mut l_tmp_buf_storage = vec![0f32; l_nb_mct_values];
                let l_tmp_buf = l_tmp_buf_storage.as_mut_ptr();
                let l_dc_shift = (parameters.mct_data).add(l_mct_size as usize) as *mut i32;
                (*tcp).mct = 2;
                (*tcp)
                    .m_mct_coding_matrix_storage
                    .resize(l_nb_mct_values, 0.0);
                (*tcp).m_mct_coding_matrix = (*tcp).m_mct_coding_matrix_storage.as_mut_ptr();
                core::ptr::copy_nonoverlapping(
                    parameters.mct_data as *const u8,
                    (*tcp).m_mct_coding_matrix as *mut u8,
                    l_mct_size as usize,
                );
                core::ptr::copy_nonoverlapping(
                    parameters.mct_data as *const u8,
                    l_tmp_buf as *mut u8,
                    l_mct_size as usize,
                );

                (*tcp)
                    .m_mct_decoding_matrix_storage
                    .resize(l_nb_mct_values, 0.0);
                (*tcp).m_mct_decoding_matrix = (*tcp).m_mct_decoding_matrix_storage.as_mut_ptr();
                if invert::opj_matrix_inversion_f(
                    &mut l_tmp_buf_storage,
                    &mut (*tcp).m_mct_decoding_matrix_storage,
                    image.numcomps as usize,
                )
                .is_err()
                {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Failed to inverse encoder MCT decoding matrix\n",
                    );
                    return false;
                }

                (*tcp)
                    .mct_norms_storage
                    .resize(image.numcomps as usize, 0.0);
                (*tcp).mct_norms = (*tcp).mct_norms_storage.as_mut_ptr();
                mct::opj_calculate_norms(
                    core::slice::from_raw_parts_mut((*tcp).mct_norms, image.numcomps as usize),
                    image.numcomps,
                    core::slice::from_raw_parts(
                        (*tcp).m_mct_decoding_matrix,
                        image.numcomps as usize * image.numcomps as usize,
                    ),
                );

                i = 0;
                while i < image.numcomps {
                    let tccp = (*tcp).tccps.add(i as usize);
                    (*tccp).m_dc_level_shift = *l_dc_shift.add(i as usize);
                    i += 1;
                }

                if !opj_j2k_setup_mct_encoding(&mut *tcp, image) {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Failed to setup j2k mct encoding\n",
                    );
                    return false;
                }
            } else {
                if (*tcp).mct == 1 && image.numcomps >= 3 {
                    let [c0, c1, c2, ..] = image_comps.as_slice() else {
                        return false;
                    };
                    if c0.dx != c1.dx || c0.dx != c2.dx || c0.dy != c1.dy || c0.dy != c2.dy {
                        p_manager.emit(
                        event::EventKind::Warning,
                        c"Cannot perform MCT on components with different sizes. Disabling MCT.\n",
                    );
                        (*tcp).mct = 0;
                    }
                }
                i = 0;
                while i < image.numcomps {
                    let tccp = (*tcp).tccps.add(i as usize);
                    let comp = &image_comps[i as usize];
                    if comp.sgnd == 0 {
                        (*tccp).m_dc_level_shift = 1 << (comp.prec - 1);
                    }
                    i += 1;
                }
            }

            i = 0;
            while i < image.numcomps {
                let tccp = (*tcp).tccps.add(i as usize);
                (*tccp).csty = (parameters.csty as u32) & 0x01;
                (*tccp).numresolutions = parameters.numresolution as u32;
                (*tccp).cblkw = parameters.cblockw_init.checked_ilog2().unwrap_or(0);
                (*tccp).cblkh = parameters.cblockh_init.checked_ilog2().unwrap_or(0);
                (*tccp).cblksty = parameters.mode as u32;
                (*tccp).qmfbid = if parameters.irreversible { 0 } else { 1 };
                (*tccp).qntsty = if parameters.irreversible {
                    J2K_CCP_QNTSTY_SEQNT
                } else {
                    J2K_CCP_QNTSTY_NOQNT
                };
                (*tccp).numgbits = if (parameters.rsiz >= OPJ_PROFILE_CINEMA_2K
                    && parameters.rsiz <= OPJ_PROFILE_CINEMA_S4K)
                    && parameters.rsiz == OPJ_PROFILE_CINEMA_2K
                {
                    1
                } else {
                    2
                };
                if i as i32 == parameters.roi_compno {
                    (*tccp).roishift = parameters.roi_shift;
                } else {
                    (*tccp).roishift = 0;
                }

                let l_prcw = (*tccp).prcw;
                let l_prch = (*tccp).prch;
                if (parameters.csty as u32 & J2K_CCP_CSTY_PRT) != 0 {
                    let mut p = 0i32;
                    let mut it_res = (*tccp).numresolutions as i32 - 1;
                    while it_res >= 0 {
                        if p < parameters.res_spec {
                            if parameters.prcw_init[p as usize] < 1 {
                                *l_prcw.add(it_res as usize) = 1;
                            } else {
                                *l_prcw.add(it_res as usize) = parameters.prcw_init[p as usize]
                                    .checked_ilog2()
                                    .unwrap_or(0);
                            }
                            if parameters.prch_init[p as usize] < 1 {
                                *l_prch.add(it_res as usize) = 1;
                            } else {
                                *l_prch.add(it_res as usize) = parameters.prch_init[p as usize]
                                    .checked_ilog2()
                                    .unwrap_or(0);
                            }
                        } else {
                            let res_spec = parameters.res_spec;
                            debug_assert!(res_spec > 0);
                            let size_prcw = parameters.prcw_init[(res_spec - 1) as usize]
                                >> (p - (res_spec - 1));
                            let size_prch = parameters.prch_init[(res_spec - 1) as usize]
                                >> (p - (res_spec - 1));
                            if size_prcw < 1 {
                                *l_prcw.add(it_res as usize) = 1;
                            } else {
                                *l_prcw.add(it_res as usize) =
                                    size_prcw.checked_ilog2().unwrap_or(0);
                            }
                            if size_prch < 1 {
                                *l_prch.add(it_res as usize) = 1;
                            } else {
                                *l_prch.add(it_res as usize) =
                                    size_prch.checked_ilog2().unwrap_or(0);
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

                dwt::opj_dwt_calc_explicit_stepsizes(&mut *tccp, image_comps[i as usize].prec);
                i += 1;
            }

            tileno += 1;
        }

        if !parameters.mct_data.is_null() {
            parameters.mct_data_storage.clear();
            parameters.mct_data = core::ptr::null_mut();
        }

        true
    }
}

/// Original C function: `opj_j2k_add_mhmarker` (openjpeg/src/lib/openjp2/j2k.c:8394).
pub unsafe fn opj_j2k_add_mhmarker(
    cstr_index: *mut openjpeg::opj_codestream_index,
    type_: u32,
    pos: i64,
    len: u32,
) {
    unsafe {
        debug_assert!(!cstr_index.is_null());

        if ((*cstr_index).marknum + 1) > (*cstr_index).maxmarknum {
            (*cstr_index).maxmarknum += 100;
            (*cstr_index).marker_storage.resize(
                (*cstr_index).maxmarknum as usize,
                openjpeg::opj_marker_info::default(),
            );
            (*cstr_index).marker = (*cstr_index).marker_storage.as_mut_ptr();
        }

        let marker = (*cstr_index).marker.add((*cstr_index).marknum as usize);
        (*marker).type_ = type_ as u16;
        (*marker).pos = pos;
        (*marker).len = len as i32;
        (*cstr_index).marknum += 1;
    }
}

/// Original C function: `opj_j2k_add_tlmarker` (openjpeg/src/lib/openjp2/j2k.c:8425).
pub unsafe fn opj_j2k_add_tlmarker(
    tileno: u32,
    cstr_index: *mut openjpeg::opj_codestream_index,
    type_: u32,
    pos: i64,
    len: u32,
) {
    unsafe {
        debug_assert!(!cstr_index.is_null());
        debug_assert!(!(*cstr_index).tile_index.is_null());

        let tile_index = (*cstr_index).tile_index.add(tileno as usize);
        if ((*tile_index).marknum + 1) > (*tile_index).maxmarknum {
            (*tile_index).maxmarknum += 100;
            (*tile_index).marker_storage.resize(
                (*tile_index).maxmarknum as usize,
                openjpeg::opj_marker_info::default(),
            );
            (*tile_index).marker = (*tile_index).marker_storage.as_mut_ptr();
        }

        let marker = (*tile_index).marker.add((*tile_index).marknum as usize);
        (*marker).type_ = type_ as u16;
        (*marker).pos = pos;
        (*marker).len = len as i32;
        (*tile_index).marknum += 1;
    }
}

/// Original C function: `opj_j2k_end_decompress` (openjpeg/src/lib/openjp2/j2k.c:8479).
pub fn opj_j2k_end_decompress() -> bool {
    true
}

/// Original C function: `opj_j2k_read_header` (openjpeg/src/lib/openjp2/j2k.c:8490).
pub unsafe fn opj_j2k_read_header(
    p_stream: &mut dyn cio::CodecStream,
    p_j2k: &mut opj_j2k,
    p_manager: &mut dyn event::EventReporter,
) -> Option<Box<openjpeg::opj_image>> {
    unsafe {
        p_j2k.m_private_image_storage = Some(image::opj_image_create0());

        opj_j2k_setup_decoding_validation(p_j2k);

        // Leave an empty placeholder (not None) so validators that inspect
        // `m_validation_list`/`m_procedure_list` during execution still see `Some`,
        // matching the C where the list stays attached to the struct while running.
        let mut validation_list = core::mem::replace(
            &mut p_j2k.m_validation_list,
            Some(function_list::ProcedureList::default()),
        )
        .unwrap();
        let validation_result = opj_j2k_exec(p_j2k, &mut validation_list, p_stream, p_manager);
        p_j2k.m_validation_list = Some(validation_list);
        if validation_result.is_err() {
            return None;
        }

        opj_j2k_setup_header_reading(p_j2k);

        let mut procedure_list = core::mem::replace(
            &mut p_j2k.m_procedure_list,
            Some(function_list::ProcedureList::default()),
        )
        .unwrap();
        let procedure_result = opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return None;
        }

        let mut image = image::opj_image_create0();
        image::opj_copy_image_header(
            p_j2k.m_private_image_storage.as_deref().unwrap(),
            &mut image,
        );
        Some(image)
    }
}

/// Original C function: `opj_j2k_setup_header_reading` (openjpeg/src/lib/openjp2/j2k.c:8545).
pub fn opj_j2k_setup_header_reading(p_j2k: &mut opj_j2k) {
    p_j2k
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(J2kReadHeaderProcedure);

    p_j2k
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(J2kCopyDefaultTcpAndCreateTcd);
}

/// Original C function: `opj_j2k_setup_decoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8566).
pub fn opj_j2k_setup_decoding_validation(p_j2k: &mut opj_j2k) {
    p_j2k
        .m_validation_list
        .as_mut()
        .unwrap()
        .add(J2kBuildDecoder);
    p_j2k
        .m_validation_list
        .as_mut()
        .unwrap()
        .add(J2kDecodingValidation);
}

/// Original C function: `opj_j2k_mct_validation` (openjpeg/src/lib/openjp2/j2k.c:8586).
pub unsafe fn opj_j2k_mct_validation(p_j2k: &mut opj_j2k) -> bool {
    unsafe {
        let mut l_is_valid = 1;

        if (p_j2k.m_cp.rsiz & 0x8200) == 0x8200 {
            let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
            let mut l_tcp = p_j2k.m_cp.tcps;

            for _ in 0..l_nb_tiles {
                if (*l_tcp).mct == 2 {
                    let mut l_tccp = (*l_tcp).tccps;
                    l_is_valid &= (!(*l_tcp).m_mct_coding_matrix.is_null()) as i32;

                    for _ in 0..p_j2k.m_private_image_storage.as_deref().unwrap().numcomps {
                        l_is_valid &= (((*l_tccp).qmfbid & 1) == 0) as i32;
                        l_tccp = l_tccp.add(1);
                    }
                }
                l_tcp = l_tcp.add(1);
            }
        }

        l_is_valid != 0
    }
}

/// Original C function: `opj_j2k_setup_mct_encoding` (openjpeg/src/lib/openjp2/j2k.c:8622).
pub unsafe fn opj_j2k_setup_mct_encoding(
    p_tcp: &mut opj_tcp,
    p_image: &openjpeg::opj_image,
) -> bool {
    unsafe {
        let mut l_indix = 1u32;
        let mut l_mct_deco_data: *mut opj_mct_data = core::ptr::null_mut();
        let mut l_mct_offset_data: *mut opj_mct_data;
        let l_mcc_data: *mut opj_simple_mcc_decorrelation_data;

        if p_tcp.mct != 2 {
            return true;
        }

        if !p_tcp.m_mct_decoding_matrix.is_null() {
            if p_tcp.m_nb_mct_records == p_tcp.m_nb_max_mct_records {
                p_tcp.m_nb_max_mct_records = p_tcp
                    .m_nb_max_mct_records
                    .wrapping_add(OPJ_J2K_MCT_DEFAULT_NB_RECORDS);

                p_tcp
                    .m_mct_records_storage
                    .resize(p_tcp.m_nb_max_mct_records as usize, opj_mct_data::default());
                let new_mct_records = p_tcp.m_mct_records_storage.as_mut_ptr();
                p_tcp.m_mct_records = new_mct_records;
            }

            l_mct_deco_data = p_tcp.m_mct_records.add(p_tcp.m_nb_mct_records as usize);

            (*l_mct_deco_data).m_data_storage.clear();
            (*l_mct_deco_data).m_data = core::ptr::null_mut();

            (*l_mct_deco_data).m_index = l_indix;
            l_indix = l_indix.wrapping_add(1);
            (*l_mct_deco_data).m_array_type = MCT_TYPE_DECORRELATION;
            (*l_mct_deco_data).m_element_type = MCT_TYPE_FLOAT;
            let l_nb_elem = p_image.numcomps.wrapping_mul(p_image.numcomps);
            let l_mct_size = l_nb_elem.wrapping_mul(core::mem::size_of::<f32>() as u32);
            (*l_mct_deco_data)
                .m_data_storage
                .resize(l_mct_size as usize, 0);
            (*l_mct_deco_data).m_data = (*l_mct_deco_data).m_data_storage.as_mut_ptr();

            let l_mct_decoding_matrix =
                core::slice::from_raw_parts(p_tcp.m_mct_decoding_matrix, l_nb_elem as usize);
            let l_mct_record_data =
                core::slice::from_raw_parts_mut((*l_mct_deco_data).m_data, l_mct_size as usize);
            opj_j2k_write_float_to_float(l_mct_decoding_matrix, l_mct_record_data);
            (*l_mct_deco_data).m_data_size = l_mct_size;
            p_tcp.m_nb_mct_records = p_tcp.m_nb_mct_records.wrapping_add(1);
        }

        if p_tcp.m_nb_mct_records == p_tcp.m_nb_max_mct_records {
            p_tcp.m_nb_max_mct_records = p_tcp
                .m_nb_max_mct_records
                .wrapping_add(OPJ_J2K_MCT_DEFAULT_NB_RECORDS);
            p_tcp
                .m_mct_records_storage
                .resize(p_tcp.m_nb_max_mct_records as usize, opj_mct_data::default());
            let new_mct_records = p_tcp.m_mct_records_storage.as_mut_ptr();
            p_tcp.m_mct_records = new_mct_records;
            l_mct_offset_data = new_mct_records.add(p_tcp.m_nb_mct_records as usize);

            if !l_mct_deco_data.is_null() {
                l_mct_deco_data = l_mct_offset_data.sub(1);
            }
        }

        l_mct_offset_data = p_tcp.m_mct_records.add(p_tcp.m_nb_mct_records as usize);

        (*l_mct_offset_data).m_data_storage.clear();
        (*l_mct_offset_data).m_data = core::ptr::null_mut();

        (*l_mct_offset_data).m_index = l_indix;
        l_indix = l_indix.wrapping_add(1);
        (*l_mct_offset_data).m_array_type = MCT_TYPE_OFFSET;
        (*l_mct_offset_data).m_element_type = MCT_TYPE_FLOAT;
        let l_nb_elem = p_image.numcomps;
        let l_mct_size = l_nb_elem.wrapping_mul(core::mem::size_of::<f32>() as u32);
        (*l_mct_offset_data)
            .m_data_storage
            .resize(l_mct_size as usize, 0);
        (*l_mct_offset_data).m_data = (*l_mct_offset_data).m_data_storage.as_mut_ptr();

        let mut l_data = vec![0f32; l_nb_elem as usize];

        let mut l_tccp = p_tcp.tccps;
        let mut l_current_data = l_data.as_mut_ptr();
        let mut i = 0;
        while i < l_nb_elem {
            *l_current_data = (*l_tccp).m_dc_level_shift as f32;
            l_current_data = l_current_data.add(1);
            l_tccp = l_tccp.add(1);
            i += 1;
        }

        let l_mct_offset_record_data =
            core::slice::from_raw_parts_mut((*l_mct_offset_data).m_data, l_mct_size as usize);
        opj_j2k_write_float_to_float(l_data.as_slice(), l_mct_offset_record_data);
        (*l_mct_offset_data).m_data_size = l_mct_size;
        p_tcp.m_nb_mct_records = p_tcp.m_nb_mct_records.wrapping_add(1);

        if p_tcp.m_nb_mcc_records == p_tcp.m_nb_max_mcc_records {
            p_tcp.m_nb_max_mcc_records = p_tcp
                .m_nb_max_mcc_records
                .wrapping_add(OPJ_J2K_MCT_DEFAULT_NB_RECORDS);
            p_tcp.m_mcc_records_storage.resize(
                p_tcp.m_nb_max_mcc_records as usize,
                opj_simple_mcc_decorrelation_data::default(),
            );
            let new_mcc_records = p_tcp.m_mcc_records_storage.as_mut_ptr();
            p_tcp.m_mcc_records = new_mcc_records;
        }

        l_mcc_data = p_tcp.m_mcc_records.add(p_tcp.m_nb_mcc_records as usize);
        (*l_mcc_data).m_decorrelation_array = l_mct_deco_data;
        (*l_mcc_data).m_is_irreversible = true;
        (*l_mcc_data).m_nb_comps = p_image.numcomps;
        (*l_mcc_data).m_index = l_indix;
        (*l_mcc_data).m_offset_array = l_mct_offset_data;
        p_tcp.m_nb_mcc_records = p_tcp.m_nb_mcc_records.wrapping_add(1);

        true
    }
}

/// Original C function: `opj_j2k_encoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8809).
pub unsafe fn opj_j2k_encoding_validation(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let _ = p_stream;

        let mut l_is_valid = 1;

        l_is_valid &= (p_j2k.m_specific_param.m_decoder.m_state == 0) as i32;
        l_is_valid &= (p_j2k.m_procedure_list.is_some()) as i32;
        l_is_valid &= (p_j2k.m_validation_list.is_some()) as i32;

        let l_tccp = (*p_j2k.m_cp.tcps).tccps;
        if (*l_tccp).numresolutions == 0 || (*l_tccp).numresolutions > 32 {
            p_manager.emit(
                event::EventKind::Error,
                c"Number of resolutions is too high in comparison to the size of tiles\n",
            );
            return false;
        }

        if p_j2k.m_cp.tdx < (1u32 << ((*l_tccp).numresolutions - 1)) {
            p_manager.emit(
                event::EventKind::Error,
                c"Number of resolutions is too high in comparison to the size of tiles\n",
            );
            return false;
        }

        if p_j2k.m_cp.tdy < (1u32 << ((*l_tccp).numresolutions - 1)) {
            p_manager.emit(
                event::EventKind::Error,
                c"Number of resolutions is too high in comparison to the size of tiles\n",
            );
            return false;
        }

        l_is_valid != 0
    }
}

/// Original C function: `opj_j2k_decoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8860).
pub unsafe fn opj_j2k_decoding_validation(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let _ = p_stream;

    let mut l_is_valid = true;
    if p_j2k.m_specific_param.m_decoder.m_state != 0 {
        p_manager.emit(
            event::EventKind::Error,
            c"Invalid J2K decoder state for validation\n",
        );
        l_is_valid = false;
    }
    if p_j2k.m_procedure_list.is_none() {
        p_manager.emit(event::EventKind::Error, c"Missing J2K procedure list\n");
        l_is_valid = false;
    }
    if p_j2k.m_validation_list.is_none() {
        p_manager.emit(event::EventKind::Error, c"Missing J2K validation list\n");
        l_is_valid = false;
    }
    l_is_valid
}

/// Original C function: `opj_j2k_build_tp_index_from_tlm` (openjpeg/src/lib/openjp2/j2k.c:8894).
pub unsafe fn opj_j2k_build_tp_index_from_tlm(
    p_j2k: &mut opj_j2k,
    p_manager: &mut dyn event::EventReporter,
) {
    unsafe {
        let cstr_index = p_j2k.cstr_index;
        debug_assert!((*cstr_index).main_head_end > 0);
        debug_assert!((*cstr_index).nb_of_tiles > 0);
        debug_assert!(!(*cstr_index).tile_index.is_null());

        let l_tlm = &mut p_j2k.m_specific_param.m_decoder.m_tlm as *mut opj_j2k_tlm_info;
        let l_tile_part_infos = (*l_tlm).m_tile_part_infos;

        if (*l_tlm).m_entries_count == 0 {
            (*l_tlm).m_is_invalid = true;
            return;
        }

        if (*l_tlm).m_is_invalid {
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
                p_manager.emit(event::EventKind::Error, c"opj_j2k_build_tp_index_from_tlm(): tile has no registered tile-part in TLM marker segments.\n");
                (*l_tlm).m_is_invalid = true;
                let mut j = 0;
                while j < (*l_tlm).m_entries_count {
                    let l_tile_index_no = (*l_tile_part_infos.add(j as usize)).m_tile_index as u32;
                    let l_tile_index = (*cstr_index).tile_index.add(l_tile_index_no as usize);
                    (*l_tile_index).current_nb_tps = 0;
                    (*l_tile_index).tp_index_storage.clear();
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
                (*l_tile_index).tp_index_storage.resize(
                    (*l_tile_index).current_nb_tps as usize,
                    openjpeg::opj_tp_index::default(),
                );
                (*l_tile_index).tp_index = (*l_tile_index).tp_index_storage.as_mut_ptr();
            }

            debug_assert!((*l_tile_index).nb_tps < (*l_tile_index).current_nb_tps);
            let tp_index = (*l_tile_index)
                .tp_index
                .add((*l_tile_index).nb_tps as usize);
            (*tp_index).start_pos = l_cur_offset;
            (*tp_index).end_pos =
                l_cur_offset + (*l_tile_part_infos.add(i as usize)).m_length as i64;
            (*l_tile_index).nb_tps = (*l_tile_index).nb_tps.wrapping_add(1);

            l_cur_offset += (*l_tile_part_infos.add(i as usize)).m_length as i64;
            i += 1;
        }
    }
}

/// Original C function: `opj_j2k_read_header_procedure` (openjpeg/src/lib/openjp2/j2k.c:8974).
pub unsafe fn opj_j2k_read_header_procedure(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let mut l_current_marker;
        let mut l_marker_size;
        let mut l_has_siz = 0;
        let mut l_has_cod = 0;
        let mut l_has_qcd = 0;

        p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_MHSOC;

        if !opj_j2k_read_soc(p_j2k, p_stream, p_manager) {
            p_manager.emit(event::EventKind::Error, c"Expected a SOC marker \n");
            return false;
        }

        if p_stream.read(
            core::slice::from_raw_parts_mut(p_j2k.m_specific_param.m_decoder.m_header_data, 2),
            p_manager,
        ) != Ok(2)
        {
            p_manager.emit(event::EventKind::Error, c"Stream too short\n");
            return false;
        }

        l_current_marker = cio::opj_read_bytes_be_buf(
            core::slice::from_raw_parts(
                p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                2,
            ),
            2,
        );

        while l_current_marker != J2K_MS_SOT {
            if l_current_marker < 0xff00 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"A marker ID was expected (0xff--) instead of %.8x\n",
                );
                return false;
            }

            let mut l_marker_handler = opj_j2k_get_marker_handler(l_current_marker);

            if l_marker_handler.id == J2K_MS_UNK {
                l_current_marker = match opj_j2k_read_unk(p_j2k, p_stream, p_manager) {
                    Ok(marker) => marker,
                    Err(()) => {
                        p_manager.emit(
                            event::EventKind::Error,
                            c"Unknown marker has been detected and generated error.\n",
                        );
                        return false;
                    }
                };

                if l_current_marker == J2K_MS_SOT {
                    break;
                } else {
                    l_marker_handler = opj_j2k_get_marker_handler(l_current_marker);
                }
            }

            if l_marker_handler.id == J2K_MS_SIZ {
                l_has_siz = 1;
            }
            if l_marker_handler.id == J2K_MS_COD {
                l_has_cod = 1;
            }
            if l_marker_handler.id == J2K_MS_QCD {
                l_has_qcd = 1;
            }

            if (p_j2k.m_specific_param.m_decoder.m_state & l_marker_handler.states) == 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Marker is not compliant with its position\n",
                );
                return false;
            }

            if p_stream.read(
                core::slice::from_raw_parts_mut(p_j2k.m_specific_param.m_decoder.m_header_data, 2),
                p_manager,
            ) != Ok(2)
            {
                p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                return false;
            }

            l_marker_size = cio::opj_read_bytes_be_buf(
                core::slice::from_raw_parts(
                    p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                    2,
                ),
                2,
            );
            if l_marker_size < 2 {
                p_manager.emit(event::EventKind::Error, c"Invalid marker size\n");
                return false;
            }
            l_marker_size -= 2;

            if l_marker_size > p_j2k.m_specific_param.m_decoder.m_header_data_size {
                p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_header_data_storage
                    .resize(l_marker_size as usize, 0);
                p_j2k.m_specific_param.m_decoder.m_header_data = p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_header_data_storage
                    .as_mut_ptr();
                p_j2k.m_specific_param.m_decoder.m_header_data_size = l_marker_size;
            }

            if p_stream.read(
                core::slice::from_raw_parts_mut(
                    p_j2k.m_specific_param.m_decoder.m_header_data,
                    l_marker_size as usize,
                ),
                p_manager,
            ) != Ok(l_marker_size as usize)
            {
                p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                return false;
            }

            let Some(handler) = l_marker_handler.handler else {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Marker handler function is missing\n",
                );
                return false;
            };
            let marker_payload = core::slice::from_raw_parts_mut(
                p_j2k.m_specific_param.m_decoder.m_header_data,
                l_marker_size as usize,
            );
            if handler(p_j2k, marker_payload, p_manager) == 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Marker handler function failed to read the marker segment\n",
                );
                return false;
            }

            opj_j2k_add_mhmarker(
                p_j2k.cstr_index,
                l_marker_handler.id,
                p_stream.tell() - l_marker_size as i64 - 4,
                l_marker_size + 4,
            );

            if p_stream.read(
                core::slice::from_raw_parts_mut(p_j2k.m_specific_param.m_decoder.m_header_data, 2),
                p_manager,
            ) != Ok(2)
            {
                p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                return false;
            }

            l_current_marker = cio::opj_read_bytes_be_buf(
                core::slice::from_raw_parts(
                    p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                    2,
                ),
                2,
            );
        }

        if l_has_siz == 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"required SIZ marker not found in main header\n",
            );
            return false;
        }
        if l_has_cod == 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"required COD marker not found in main header\n",
            );
            return false;
        }
        if l_has_qcd == 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"required QCD marker not found in main header\n",
            );
            return false;
        }

        if !opj_j2k_merge_ppm(&mut p_j2k.m_cp, p_manager) {
            p_manager.emit(event::EventKind::Error, c"Failed to merge PPM data\n");
            return false;
        }

        p_manager.emit(
            event::EventKind::Info,
            c"Main header has been correctly decoded.\n",
        );

        (*(p_j2k.cstr_index)).main_head_end = p_stream.tell() - 2;

        opj_j2k_build_tp_index_from_tlm(p_j2k, p_manager);

        p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;

        true
    }
}

/// Original C function: `opj_j2k_exec` (openjpeg/src/lib/openjp2/j2k.c:9162).
pub unsafe fn opj_j2k_exec(
    p_j2k: &mut opj_j2k,
    p_procedure_list: &mut function_list::ProcedureList<opj_j2k>,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Result<(), J2kProcedureError> {
    let mut result = Ok(());

    for mut procedure in p_procedure_list.procedures.drain(..) {
        if result.is_ok() && procedure.run(p_j2k, p_stream, p_manager).is_err() {
            result = Err(J2kProcedureError::ProcedureFailed);
        }
    }

    result
}

/// Original C function: `opj_j2k_copy_default_tcp_and_create_tcd` (openjpeg/src/lib/openjp2/j2k.c:9193).
pub unsafe fn opj_j2k_copy_default_tcp_and_create_tcd(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let _ = p_stream;

        let l_image =
            p_j2k.m_private_image_storage.as_deref_mut().unwrap() as *mut openjpeg::opj_image;
        let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
        let mut l_tcp = p_j2k.m_cp.tcps;
        let l_default_tcp = p_j2k
            .m_specific_param
            .m_decoder
            .m_default_tcp_storage
            .as_deref()
            .unwrap() as *const opj_tcp as *mut opj_tcp;
        let l_mct_size = (*l_image)
            .numcomps
            .wrapping_mul((*l_image).numcomps)
            .wrapping_mul(core::mem::size_of::<f32>() as u32);

        let mut i = 0;
        while i < l_nb_tiles {
            *l_tcp = (*l_default_tcp).clone();

            (*l_tcp).cod = false;
            (*l_tcp).ppt = false;
            (*l_tcp).ppt_markers_count = 0;
            (*l_tcp).ppt_markers_storage.clear();
            (*l_tcp).ppt_marker_data_storage.clear();
            (*l_tcp).ppt_markers = core::ptr::null_mut();
            (*l_tcp).ppt_data = core::ptr::null_mut();
            (*l_tcp).ppt_buffer_storage.clear();
            (*l_tcp).ppt_buffer = core::ptr::null_mut();
            (*l_tcp).ppt_data_size = 0;
            (*l_tcp).ppt_len = 0;
            (*l_tcp).m_current_tile_part_number = -1;
            (*l_tcp).m_mct_decoding_matrix_storage.clear();
            (*l_tcp).m_mct_decoding_matrix = core::ptr::null_mut();
            (*l_tcp).m_nb_max_mct_records = 0;
            (*l_tcp).m_mct_records = core::ptr::null_mut();
            (*l_tcp).m_mct_records_storage.clear();
            (*l_tcp).m_nb_max_mcc_records = 0;
            (*l_tcp).m_mcc_records = core::ptr::null_mut();
            (*l_tcp).m_mcc_records_storage.clear();

            if !(*l_default_tcp).m_mct_decoding_matrix.is_null() {
                let l_nb_mct_values = l_mct_size / core::mem::size_of::<f32>() as u32;
                (*l_tcp)
                    .m_mct_decoding_matrix_storage
                    .resize(l_nb_mct_values as usize, 0.0);
                (*l_tcp).m_mct_decoding_matrix =
                    (*l_tcp).m_mct_decoding_matrix_storage.as_mut_ptr();
                core::ptr::copy_nonoverlapping(
                    (*l_default_tcp).m_mct_decoding_matrix as *const u8,
                    (*l_tcp).m_mct_decoding_matrix as *mut u8,
                    l_mct_size as usize,
                );
            }

            let l_mct_records_size = (*l_default_tcp)
                .m_nb_max_mct_records
                .wrapping_mul(core::mem::size_of::<opj_mct_data>() as u32);
            let _ = l_mct_records_size;
            (*l_tcp).m_mct_records_storage.resize(
                (*l_default_tcp).m_nb_max_mct_records as usize,
                opj_mct_data::default(),
            );
            (*l_tcp).m_mct_records = (*l_tcp).m_mct_records_storage.as_mut_ptr();
            let mut l_src_mct_rec = (*l_default_tcp).m_mct_records;
            let mut j = 0;
            while j < (*l_default_tcp).m_nb_max_mct_records {
                (&mut (*l_tcp).m_mct_records_storage)[j as usize] = (*l_src_mct_rec).clone();
                l_src_mct_rec = l_src_mct_rec.add(1);
                if j < (*l_default_tcp).m_nb_mct_records {
                    (*l_tcp).m_nb_max_mct_records = (*l_tcp).m_nb_max_mct_records.wrapping_add(1);
                }
                j += 1;
            }

            let l_mcc_records_size = (*l_default_tcp)
                .m_nb_max_mcc_records
                .wrapping_mul(core::mem::size_of::<opj_simple_mcc_decorrelation_data>() as u32);
            let _ = l_mcc_records_size;
            (*l_tcp).m_mcc_records_storage.resize(
                (*l_default_tcp).m_nb_max_mcc_records as usize,
                opj_simple_mcc_decorrelation_data::default(),
            );
            (*l_tcp).m_mcc_records = (*l_tcp).m_mcc_records_storage.as_mut_ptr();
            core::ptr::copy_nonoverlapping(
                (*l_default_tcp).m_mcc_records as *const opj_simple_mcc_decorrelation_data,
                (*l_tcp).m_mcc_records,
                (*l_default_tcp).m_nb_max_mcc_records as usize,
            );
            (*l_tcp).m_nb_max_mcc_records = (*l_default_tcp).m_nb_max_mcc_records;

            let mut l_src_mcc_rec = (*l_default_tcp).m_mcc_records;
            let mut l_dest_mcc_rec = (*l_tcp).m_mcc_records;
            j = 0;
            while j < (*l_default_tcp).m_nb_max_mcc_records {
                if !(*l_src_mcc_rec).m_decorrelation_array.is_null() {
                    let l_offset = (*l_src_mcc_rec)
                        .m_decorrelation_array
                        .offset_from((*l_default_tcp).m_mct_records)
                        as usize;
                    (*l_dest_mcc_rec).m_decorrelation_array = (*l_tcp).m_mct_records.add(l_offset);
                }

                if !(*l_src_mcc_rec).m_offset_array.is_null() {
                    let l_offset = (*l_src_mcc_rec)
                        .m_offset_array
                        .offset_from((*l_default_tcp).m_mct_records)
                        as usize;
                    (*l_dest_mcc_rec).m_offset_array = (*l_tcp).m_mct_records.add(l_offset);
                }

                l_src_mcc_rec = l_src_mcc_rec.add(1);
                l_dest_mcc_rec = l_dest_mcc_rec.add(1);
                j += 1;
            }

            l_tcp = l_tcp.add(1);
            i += 1;
        }

        p_j2k.m_tcd_storage = Some(tcd::opj_tcd_create(true));

        let thread_pool = p_j2k.m_tp.as_deref_mut();
        tcd::opj_tcd_init(
            p_j2k.m_tcd_storage.as_deref_mut().unwrap(),
            &mut *l_image,
            &mut p_j2k.m_cp,
            thread_pool,
        );

        true
    }
}

/// Original C function: `opj_j2k_get_marker_handler` (openjpeg/src/lib/openjp2/j2k.c:9343).
fn opj_j2k_get_marker_handler(p_id: u32) -> &'static MarkerHandler {
    J2K_MEMORY_MARKER_HANDLER_TAB
        .iter()
        .find(|handler| handler.id == p_id)
        .unwrap_or_else(|| J2K_MEMORY_MARKER_HANDLER_TAB.last().unwrap())
}

/// Original C function: `opj_j2k_need_nb_tile_parts_correction` (openjpeg/src/lib/openjp2/j2k.c:9593).
unsafe fn opj_j2k_need_nb_tile_parts_correction(
    p_stream: &mut dyn cio::CodecStream,
    tile_no: u32,
    p_manager: &mut dyn event::EventReporter,
) -> Result<bool, ()> {
    unsafe {
        let mut l_header_data = [0u8; 10];
        let final_current_part;
        let final_num_parts;

        if !p_stream.has_seek() {
            return Ok(false);
        }

        let l_stream_pos_backup = p_stream.tell();
        if l_stream_pos_backup == -1 {
            return Ok(false);
        }

        loop {
            if p_stream.read(&mut l_header_data[..2], p_manager) != Ok(2) {
                if p_stream.seek(l_stream_pos_backup, p_manager).is_err() {
                    return Err(());
                }
                return Ok(false);
            }

            let l_current_marker = cio::opj_read_bytes_be_buf(&l_header_data, 2);

            if l_current_marker != J2K_MS_SOT {
                if p_stream.seek(l_stream_pos_backup, p_manager).is_err() {
                    return Err(());
                }
                return Ok(false);
            }

            if p_stream.read(&mut l_header_data[..2], p_manager) != Ok(2) {
                p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                return Err(());
            }

            let mut l_marker_size = cio::opj_read_bytes_be_buf(&l_header_data, 2);

            if l_marker_size != 10 {
                p_manager.emit(event::EventKind::Error, c"Inconsistent marker size\n");
                return Err(());
            }
            l_marker_size = l_marker_size.wrapping_sub(2);

            if p_stream.read(&mut l_header_data[..l_marker_size as usize], p_manager)
                != Ok(l_marker_size as usize)
            {
                p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                return Err(());
            }

            let Some((tile_no_value, tot_len, current_part, num_parts)) =
                opj_j2k_get_sot_values(&l_header_data[..l_marker_size as usize], p_manager)
            else {
                return Err(());
            };
            if tile_no_value == tile_no {
                final_current_part = current_part;
                final_num_parts = num_parts;
                break;
            }

            if tot_len < 14 {
                if p_stream.seek(l_stream_pos_backup, p_manager).is_err() {
                    return Err(());
                }
                return Ok(false);
            }
            let skip_len = tot_len.wrapping_sub(12);
            if !matches!(
                p_stream.skip(skip_len as i64, p_manager),
                Ok(skip) if skip.bytes == skip_len as i64
            ) {
                if p_stream.seek(l_stream_pos_backup, p_manager).is_err() {
                    return Err(());
                }
                return Ok(false);
            }
        }

        let correction_needed = final_current_part == final_num_parts;

        if p_stream.seek(l_stream_pos_backup, p_manager).is_err() {
            return Err(());
        }

        Ok(correction_needed)
    }
}

/// Original C function: `opj_j2k_read_tile_header` (openjpeg/src/lib/openjp2/j2k.c:9701).
pub unsafe fn opj_j2k_read_tile_header(
    p_j2k: &mut opj_j2k,
    read_data_size: bool,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Result<openjpeg::TileHeader, ()> {
    unsafe {
        let mut l_current_marker = J2K_MS_SOT;
        let mut l_marker_size;
        let l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);

        if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_EOC {
            l_current_marker = J2K_MS_EOC;
        } else if p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_TPHSOT {
            return Err(());
        }

        while !p_j2k.m_specific_param.m_decoder.m_can_decode && l_current_marker != J2K_MS_EOC {
            if p_j2k
                .m_specific_param
                .m_decoder
                .m_num_intersecting_tile_parts
                > 0
                && p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_idx_intersecting_tile_parts
                    < p_j2k
                        .m_specific_param
                        .m_decoder
                        .m_num_intersecting_tile_parts
            {
                let next_tp_sot_pos = *(p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_intersecting_tile_parts_offset)
                    .add(
                        p_j2k
                            .m_specific_param
                            .m_decoder
                            .m_idx_intersecting_tile_parts as usize,
                    );
                p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_idx_intersecting_tile_parts += 1;
                if p_stream.seek(next_tp_sot_pos, p_manager).is_err() {
                    p_manager.emit(event::EventKind::Error, c"Problem with seek function\n");
                    return Err(());
                }
                if p_stream.read(
                    core::slice::from_raw_parts_mut(
                        p_j2k.m_specific_param.m_decoder.m_header_data,
                        2,
                    ),
                    p_manager,
                ) != Ok(2)
                {
                    p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                    return Err(());
                }
                l_current_marker = cio::opj_read_bytes_be_buf(
                    core::slice::from_raw_parts(
                        p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                        2,
                    ),
                    2,
                );
                if l_current_marker != J2K_MS_SOT {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Did not get expected SOT marker\n",
                    );
                    return Err(());
                }
            }

            while l_current_marker != J2K_MS_SOD {
                if p_stream.remaining() == 0 {
                    p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                    break;
                }

                if p_stream.read(
                    core::slice::from_raw_parts_mut(
                        p_j2k.m_specific_param.m_decoder.m_header_data,
                        2,
                    ),
                    p_manager,
                ) != Ok(2)
                {
                    p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                    return Err(());
                }
                l_marker_size = cio::opj_read_bytes_be_buf(
                    core::slice::from_raw_parts(
                        p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                        2,
                    ),
                    2,
                );
                if l_marker_size < 2 {
                    p_manager.emit(event::EventKind::Error, c"Inconsistent marker size\n");
                    return Err(());
                }

                if l_current_marker == 0x8080 && p_stream.remaining() == 0 {
                    p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                    break;
                }

                if (p_j2k.m_specific_param.m_decoder.m_state & J2K_STATE_TPH) != 0
                    && p_j2k.m_specific_param.m_decoder.m_sot_length != 0
                {
                    if p_j2k.m_specific_param.m_decoder.m_sot_length < l_marker_size + 2 {
                        p_manager.emit(
                            event::EventKind::Error,
                            c"Sot length is less than marker size + marker ID\n",
                        );
                        return Err(());
                    }
                    p_j2k.m_specific_param.m_decoder.m_sot_length -= l_marker_size + 2;
                }
                l_marker_size -= 2;

                let l_marker_handler = opj_j2k_get_marker_handler(l_current_marker);
                if (p_j2k.m_specific_param.m_decoder.m_state & l_marker_handler.states) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Marker is not compliant with its position\n",
                    );
                    return Err(());
                }

                if l_marker_size > p_j2k.m_specific_param.m_decoder.m_header_data_size {
                    if l_marker_size as i64 > p_stream.remaining() {
                        p_manager.emit(
                            event::EventKind::Error,
                            c"Marker size inconsistent with stream length\n",
                        );
                        return Err(());
                    }
                    p_j2k
                        .m_specific_param
                        .m_decoder
                        .m_header_data_storage
                        .resize(l_marker_size as usize, 0);
                    p_j2k.m_specific_param.m_decoder.m_header_data = p_j2k
                        .m_specific_param
                        .m_decoder
                        .m_header_data_storage
                        .as_mut_ptr();
                    p_j2k.m_specific_param.m_decoder.m_header_data_size = l_marker_size;
                }

                if p_stream.read(
                    core::slice::from_raw_parts_mut(
                        p_j2k.m_specific_param.m_decoder.m_header_data,
                        l_marker_size as usize,
                    ),
                    p_manager,
                ) != Ok(l_marker_size as usize)
                {
                    p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                    return Err(());
                }

                let Some(handler) = l_marker_handler.handler else {
                    p_manager.emit(event::EventKind::Error, c"Not sure how that happened.\n");
                    return Err(());
                };
                let marker_payload = core::slice::from_raw_parts_mut(
                    p_j2k.m_specific_param.m_decoder.m_header_data,
                    l_marker_size as usize,
                );
                if handler(p_j2k, marker_payload, p_manager) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Fail to read the current marker segment\n",
                    );
                    return Err(());
                }

                opj_j2k_add_tlmarker(
                    p_j2k.m_current_tile_number,
                    p_j2k.cstr_index,
                    l_marker_handler.id,
                    p_stream.tell() - l_marker_size as i64 - 4,
                    l_marker_size + 4,
                );

                if l_marker_handler.id == J2K_MS_SOT {
                    let sot_pos = p_stream.tell() - l_marker_size as i64 - 4;
                    if sot_pos > p_j2k.m_specific_param.m_decoder.m_last_sot_read_pos {
                        p_j2k.m_specific_param.m_decoder.m_last_sot_read_pos = sot_pos;
                    }
                }

                if p_j2k.m_specific_param.m_decoder.m_skip_data {
                    if !matches!(
                        p_stream.skip(
                            p_j2k.m_specific_param.m_decoder.m_sot_length as i64,
                            p_manager,
                        ),
                        Ok(skip) if skip.bytes == p_j2k.m_specific_param.m_decoder.m_sot_length as i64
                    ) {
                        p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                        return Err(());
                    }
                    l_current_marker = J2K_MS_SOD;
                } else {
                    if p_stream.read(
                        core::slice::from_raw_parts_mut(
                            p_j2k.m_specific_param.m_decoder.m_header_data,
                            2,
                        ),
                        p_manager,
                    ) != Ok(2)
                    {
                        p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                        return Err(());
                    }
                    l_current_marker = cio::opj_read_bytes_be_buf(
                        core::slice::from_raw_parts(
                            p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                            2,
                        ),
                        2,
                    );
                }
            }

            if p_stream.remaining() == 0
                && p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_NEOC
            {
                break;
            }

            if !p_j2k.m_specific_param.m_decoder.m_skip_data {
                if opj_j2k_read_sod(p_j2k, p_stream, p_manager) == 0 {
                    return Err(());
                }

                if !p_j2k.m_specific_param.m_decoder.m_can_decode
                    && p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec >= 0
                    && p_j2k.m_current_tile_number
                        == p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec as u32
                    && !p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid
                    && p_stream.has_seek()
                {
                    let l_tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
                    let tile_index = (*(p_j2k.cstr_index))
                        .tile_index
                        .add(p_j2k.m_current_tile_number as usize);
                    if (*l_tcp).m_nb_tile_parts == (*tile_index).nb_tps
                        && ((*l_tcp).m_current_tile_part_number as u32) + 1
                            < (*l_tcp).m_nb_tile_parts
                    {
                        let next_tp_sot_pos = (*(*tile_index)
                            .tp_index
                            .add(((*l_tcp).m_current_tile_part_number + 1) as usize))
                        .start_pos;
                        if next_tp_sot_pos != p_stream.tell()
                            && p_stream.seek(next_tp_sot_pos, p_manager).is_err()
                        {
                            p_manager
                                .emit(event::EventKind::Error, c"Problem with seek function\n");
                            return Err(());
                        }
                        if p_stream.read(
                            core::slice::from_raw_parts_mut(
                                p_j2k.m_specific_param.m_decoder.m_header_data,
                                2,
                            ),
                            p_manager,
                        ) != Ok(2)
                        {
                            p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                            return Err(());
                        }
                        l_current_marker = cio::opj_read_bytes_be_buf(
                            core::slice::from_raw_parts(
                                p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                                2,
                            ),
                            2,
                        );
                        if l_current_marker != J2K_MS_SOT {
                            p_manager.emit(
                                event::EventKind::Error,
                                c"Did not get expected SOT marker\n",
                            );
                            return Err(());
                        }
                        continue;
                    }
                }

                if p_j2k.m_specific_param.m_decoder.m_can_decode
                    && !p_j2k
                        .m_specific_param
                        .m_decoder
                        .m_nb_tile_parts_correction_checked
                {
                    let mut l_correction_needed = false;
                    p_j2k
                        .m_specific_param
                        .m_decoder
                        .m_nb_tile_parts_correction_checked = true;
                    let tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
                    if (*tcp).m_nb_tile_parts != 1 {
                        l_correction_needed = match opj_j2k_need_nb_tile_parts_correction(
                            p_stream,
                            p_j2k.m_current_tile_number,
                            p_manager,
                        ) {
                            Ok(correction_needed) => correction_needed,
                            Err(()) => {
                                p_manager.emit(
                                    event::EventKind::Error,
                                    c"opj_j2k_apply_nb_tile_parts_correction error\n",
                                );
                                return Err(());
                            }
                        };
                    }
                    if l_correction_needed {
                        p_j2k.m_specific_param.m_decoder.m_can_decode = false;
                        p_j2k.m_specific_param.m_decoder.m_nb_tile_parts_correction = true;
                        let mut l_tile_no = 0u32;
                        while l_tile_no < l_nb_tiles {
                            let tcp = p_j2k.m_cp.tcps.add(l_tile_no as usize);
                            if (*tcp).m_nb_tile_parts != 0 {
                                (*tcp).m_nb_tile_parts += 1;
                            }
                            l_tile_no += 1;
                        }
                        p_manager.emit(
                            event::EventKind::Warning,
                            c"Non conformant codestream TPsot==TNsot.\n",
                        );
                    }
                }
            } else {
                p_j2k.m_specific_param.m_decoder.m_skip_data = false;
                p_j2k.m_specific_param.m_decoder.m_can_decode = false;
                p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
            }

            if !p_j2k.m_specific_param.m_decoder.m_can_decode {
                if p_stream.read(
                    core::slice::from_raw_parts_mut(
                        p_j2k.m_specific_param.m_decoder.m_header_data,
                        2,
                    ),
                    p_manager,
                ) != Ok(2)
                {
                    if p_j2k.m_current_tile_number + 1 == l_nb_tiles {
                        let mut l_tile_no = 0u32;
                        while l_tile_no < l_nb_tiles {
                            let tcp = p_j2k.m_cp.tcps.add(l_tile_no as usize);
                            if (*tcp).m_current_tile_part_number == 0 && (*tcp).m_nb_tile_parts == 0
                            {
                                break;
                            }
                            l_tile_no += 1;
                        }
                        if l_tile_no < l_nb_tiles {
                            p_manager.emit(event::EventKind::Info, c"Tile has TPsot == 0 and TNsot == 0, but no other tile-parts were found. EOC is also missing.\n");
                            p_j2k.m_current_tile_number = l_tile_no;
                            l_current_marker = J2K_MS_EOC;
                            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
                            break;
                        }
                    }
                    p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                    return Err(());
                }
                l_current_marker = cio::opj_read_bytes_be_buf(
                    core::slice::from_raw_parts(
                        p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                        2,
                    ),
                    2,
                );
            }
        }

        if l_current_marker == J2K_MS_EOC
            && p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_EOC
        {
            p_j2k.m_current_tile_number = 0;
            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
        }

        if !p_j2k.m_specific_param.m_decoder.m_can_decode {
            let mut l_tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
            while p_j2k.m_current_tile_number < l_nb_tiles && (*l_tcp).m_data.is_null() {
                p_j2k.m_current_tile_number += 1;
                l_tcp = l_tcp.add(1);
            }
            if p_j2k.m_current_tile_number == l_nb_tiles {
                return Ok(openjpeg::TileHeader {
                    tile_index: p_j2k.m_current_tile_number,
                    data_size: 0,
                    tile_x0: None,
                    tile_y0: None,
                    tile_x1: None,
                    tile_y1: None,
                    nb_comps: None,
                    should_go_on: false,
                });
            }
        }

        let current_tcp = &mut *p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
        if !opj_j2k_merge_ppt(current_tcp, p_manager) {
            p_manager.emit(event::EventKind::Error, c"Failed to merge PPT data\n");
            return Err(());
        }

        if !tcd::opj_tcd_init_decode_tile(
            p_j2k.m_tcd_storage.as_deref_mut().unwrap(),
            p_j2k.m_current_tile_number,
            p_manager,
        ) {
            p_manager.emit(
                event::EventKind::Error,
                c"Cannot decode tile, memory error\n",
            );
            return Err(());
        }

        p_manager.emit(event::EventKind::Info, c"Header of tile has been read.\n");

        let data_size = if read_data_size {
            let Ok(data_size) =
                tcd::opj_tcd_get_decoded_tile_size(p_j2k.m_tcd_storage.as_deref().unwrap(), false)
            else {
                return Err(());
            };
            data_size
        } else {
            0
        };

        let l_tcd = p_j2k.m_tcd_storage.as_deref().unwrap();
        let l_tile = (*l_tcd.tcd_image).tiles;

        p_j2k.m_specific_param.m_decoder.m_state |= J2K_STATE_DATA;

        Ok(openjpeg::TileHeader {
            tile_index: p_j2k.m_current_tile_number,
            data_size,
            tile_x0: Some((*l_tile).x0),
            tile_y0: Some((*l_tile).y0),
            tile_x1: Some((*l_tile).x1),
            tile_y1: Some((*l_tile).y1),
            nb_comps: Some((*l_tile).numcomps),
            should_go_on: true,
        })
    }
}

/// Original C function: `opj_j2k_decode_tile` (openjpeg/src/lib/openjp2/j2k.c:10113).
pub unsafe fn opj_j2k_decode_tile(
    p_j2k: &mut opj_j2k,
    p_tile_index: u32,
    p_data: Option<&mut [u8]>,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_current_marker;
        let mut l_data = [0u8; 2];

        if (p_j2k.m_specific_param.m_decoder.m_state & J2K_STATE_DATA) == 0
            || p_tile_index != p_j2k.m_current_tile_number
        {
            return false;
        }

        let l_tcp = p_j2k.m_cp.tcps.add(p_tile_index as usize);
        if (*l_tcp).m_data.is_null() {
            (*l_tcp).m_data_storage.clear();
            (*l_tcp).m_data = core::ptr::null_mut();
            (*l_tcp).m_data_size = 0;
            return false;
        }

        let l_image_for_bounds = p_j2k.m_output_image_storage.as_deref().map_or(
            p_j2k.m_private_image_storage.as_deref().unwrap() as *const openjpeg::opj_image,
            |image| image as *const openjpeg::opj_image,
        );
        let numcomps_to_decode = p_j2k.m_specific_param.m_decoder.m_numcomps_to_decode;
        let comps_indices_to_decode = p_j2k.m_specific_param.m_decoder.m_comps_indices_to_decode;
        let cstr_index = p_j2k.cstr_index;

        if tcd::opj_tcd_decode_tile(
            p_j2k.m_tcd_storage.as_deref_mut().unwrap(),
            (*l_image_for_bounds).x0,
            (*l_image_for_bounds).y0,
            (*l_image_for_bounds).x1,
            (*l_image_for_bounds).y1,
            numcomps_to_decode,
            comps_indices_to_decode,
            core::slice::from_raw_parts((*l_tcp).m_data, (*l_tcp).m_data_size as usize),
            p_tile_index,
            cstr_index as *mut openjpeg::opj_codestream_info_v2,
            p_manager,
        )
        .is_err()
        {
            (*l_tcp).m_data_storage.clear();
            (*l_tcp).m_data = core::ptr::null_mut();
            (*l_tcp).m_data_size = 0;
            p_j2k.m_specific_param.m_decoder.m_state |= J2K_DEC_STATE_ERR;
            p_manager.emit(event::EventKind::Error, c"Failed to decode.\n");
            return false;
        }

        if let Some(p_data) = p_data {
            if tcd::opj_tcd_update_tile_data(p_j2k.m_tcd_storage.as_deref().unwrap(), p_data)
                .is_err()
            {
                return false;
            }

            (*l_tcp).m_data_storage.clear();
            (*l_tcp).m_data = core::ptr::null_mut();
            (*l_tcp).m_data_size = 0;
        }

        p_j2k.m_specific_param.m_decoder.m_can_decode = false;
        p_j2k.m_specific_param.m_decoder.m_state &= !J2K_STATE_DATA;

        if p_stream.remaining() == 0 && p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_NEOC {
            return true;
        }

        if p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_EOC {
            if p_stream.read(&mut l_data[..2], p_manager) != Ok(2) {
                p_manager.emit(
                    if p_j2k.m_cp.strict {
                        event::EventKind::Error
                    } else {
                        event::EventKind::Warning
                    },
                    c"Stream too short\n",
                );
                return !p_j2k.m_cp.strict;
            }
            l_current_marker = cio::opj_read_bytes_be_buf(&l_data, 2);

            if l_current_marker == J2K_MS_EOC {
                p_j2k.m_current_tile_number = 0;
                p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
            } else if l_current_marker != J2K_MS_SOT {
                if p_stream.remaining() == 0 {
                    p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                    p_manager.emit(event::EventKind::Warning, c"Stream does not end with EOC\n");
                    return true;
                }
                p_manager.emit(event::EventKind::Error, c"Stream too short, expected SOT\n");
                return false;
            }
        }
        true
    }
}

/// Original C function: `opj_j2k_update_image_data` (openjpeg/src/lib/openjp2/j2k.c:10213).
pub unsafe fn opj_j2k_update_image_data(
    p_tcd: &tcd::opj_tcd,
    p_output_image: &mut openjpeg::opj_image,
) -> bool {
    unsafe {
        let p_output_image = p_output_image as *mut openjpeg::opj_image;
        let mut l_tilec = (*(*p_tcd.tcd_image).tiles).comps.as_mut_ptr();
        let l_image_src = p_tcd.image;
        let mut l_img_comp_src = (*l_image_src).comps;
        let mut l_img_comp_dest = (*p_output_image).comps;

        for _i in 0..(*l_image_src).numcomps {
            (*l_img_comp_dest).resno_decoded = (*l_img_comp_src).resno_decoded;

            let l_res = (*l_tilec)
                .resolutions
                .add((*l_img_comp_src).resno_decoded as usize);
            let (res_x0, res_y0, res_x1, res_y1, src_data_stride, p_src_data) =
                if p_tcd.whole_tile_decoding {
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

            let dest_scale = 1u64 << (*l_img_comp_dest).factor;
            let l_x0_dest = u64::from((*l_img_comp_dest).x0).div_ceil(dest_scale) as u32;
            let l_y0_dest = u64::from((*l_img_comp_dest).y0).div_ceil(dest_scale) as u32;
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

            if l_offset_x0_src < 0
                || l_offset_y0_src < 0
                || l_offset_x1_src < 0
                || l_offset_y1_src < 0
            {
                return false;
            }
            if (l_width_dest as i32) < 0 || (l_height_dest as i32) < 0 {
                return false;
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
                let sample_count =
                    ((*l_img_comp_dest).w as usize).wrapping_mul((*l_img_comp_dest).h as usize);
                if p_tcd.whole_tile_decoding {
                    (*l_img_comp_dest).data_storage = core::mem::take(&mut (*l_tilec).data_storage);
                    if (*l_img_comp_dest).data_storage.is_empty() && !(*l_tilec).data.is_null() {
                        (*l_img_comp_dest).data_storage =
                            core::slice::from_raw_parts((*l_tilec).data, sample_count).to_vec();
                    }
                    (*l_img_comp_dest).data = if (*l_img_comp_dest).data_storage.is_empty() {
                        core::ptr::null_mut()
                    } else {
                        (*l_img_comp_dest).data_storage.as_mut_ptr()
                    };
                    (*l_tilec).data = core::ptr::null_mut();
                    (*l_tilec).owns_data = false;
                    (*l_tilec).data_size = 0;
                    (*l_tilec).data_size_needed = 0;
                } else {
                    (*l_img_comp_dest).data_storage =
                        core::mem::take(&mut (*l_tilec).data_win_storage);
                    if (*l_img_comp_dest).data_storage.is_empty() && !(*l_tilec).data_win.is_null()
                    {
                        (*l_img_comp_dest).data_storage =
                            core::slice::from_raw_parts((*l_tilec).data_win, sample_count).to_vec();
                    }
                    (*l_img_comp_dest).data = if (*l_img_comp_dest).data_storage.is_empty() {
                        core::ptr::null_mut()
                    } else {
                        (*l_img_comp_dest).data_storage.as_mut_ptr()
                    };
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
                    return false;
                }

                let l_data_len = l_width.wrapping_mul(l_height);
                (*l_img_comp_dest).data_storage = vec![0; l_data_len];
                (*l_img_comp_dest).data = if (*l_img_comp_dest).data_storage.is_empty() {
                    core::ptr::null_mut()
                } else {
                    (*l_img_comp_dest).data_storage.as_mut_ptr()
                };
                if (*l_img_comp_dest).data.is_null() {
                    return false;
                }
            }

            let mut l_dest_ptr = (*l_img_comp_dest).data.add(l_start_offset_dest);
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

        true
    }
}

/// Original C function: `opj_j2k_update_image_dimensions` (openjpeg/src/lib/openjp2/j2k.c:10430).
pub unsafe fn opj_j2k_update_image_dimensions(
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let p_image = p_image as *mut openjpeg::opj_image;
        let mut l_img_comp = (*p_image).comps;

        for _it_comp in 0..(*p_image).numcomps {
            if (*p_image).x0 > i32::MAX as u32
                || (*p_image).y0 > i32::MAX as u32
                || (*p_image).x1 > i32::MAX as u32
                || (*p_image).y1 > i32::MAX as u32
            {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Image coordinates above INT_MAX are not supported\n",
                );
                return false;
            }

            (*l_img_comp).x0 = (*p_image).x0.div_ceil((*l_img_comp).dx);
            (*l_img_comp).y0 = (*p_image).y0.div_ceil((*l_img_comp).dy);
            let l_comp_x1 = ((i64::from((*p_image).x1) + i64::from((*l_img_comp).dx) - 1)
                / i64::from((*l_img_comp).dx)) as i32;
            let l_comp_y1 = ((i64::from((*p_image).y1) + i64::from((*l_img_comp).dy) - 1)
                / i64::from((*l_img_comp).dy)) as i32;

            let scale = 1i64 << (*l_img_comp).factor;
            let l_w = ((i64::from(l_comp_x1) + scale - 1) / scale) as i32
                - ((i64::from((*l_img_comp).x0) + scale - 1) / scale) as i32;
            if l_w < 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Size x of the decoded component image is incorrect.\n",
                );
                return false;
            }
            (*l_img_comp).w = l_w as u32;

            let l_h = ((i64::from(l_comp_y1) + scale - 1) / scale) as i32
                - ((i64::from((*l_img_comp).y0) + scale - 1) / scale) as i32;
            if l_h < 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Size y of the decoded component image is incorrect.\n",
                );
                return false;
            }
            (*l_img_comp).h = l_h as u32;

            l_img_comp = l_img_comp.add(1);
        }

        true
    }
}

/// Original C function: `opj_j2k_set_decoded_components` (openjpeg/src/lib/openjp2/j2k.c:10480).
pub unsafe fn opj_j2k_set_decoded_components(
    p_j2k: &mut opj_j2k,
    comps_indices: &[u32],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    if p_j2k.m_private_image_storage.is_none() {
        p_manager.emit(
            event::EventKind::Error,
            c"opj_read_header() should be called before opj_set_decoded_components().\n",
        );
        return false;
    }

    let private_image = p_j2k.m_private_image_storage.as_deref().unwrap();
    let mut already_mapped_storage = vec![false; private_image.numcomps as usize];

    for &comp_index in comps_indices {
        if comp_index >= private_image.numcomps {
            p_manager.emit(event::EventKind::Error, c"Invalid component index\n");
            return false;
        }
        if already_mapped_storage[comp_index as usize] {
            p_manager.emit(
                event::EventKind::Error,
                c"Component index used several times\n",
            );
            return false;
        }
        already_mapped_storage[comp_index as usize] = true;
    }

    let decoder = &mut p_j2k.m_specific_param.m_decoder;
    decoder.m_comps_indices_to_decode_storage.clear();
    if !comps_indices.is_empty() {
        decoder
            .m_comps_indices_to_decode_storage
            .extend_from_slice(comps_indices);
        decoder.m_comps_indices_to_decode = decoder.m_comps_indices_to_decode_storage.as_mut_ptr();
    } else {
        decoder.m_comps_indices_to_decode = core::ptr::null_mut();
    }
    decoder.m_numcomps_to_decode = comps_indices.len() as u32;

    true
}

/// Original C function: `opj_j2k_set_decode_area` (openjpeg/src/lib/openjp2/j2k.c:10540).
pub unsafe fn opj_j2k_set_decode_area(
    p_j2k: &mut opj_j2k,
    p_image: &mut openjpeg::opj_image,
    p_start_x: i32,
    p_start_y: i32,
    p_end_x: i32,
    p_end_y: i32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_cp = &mut p_j2k.m_cp as *mut opj_cp;
        let l_image =
            p_j2k.m_private_image_storage.as_deref().unwrap() as *const openjpeg::opj_image;
        let p_image = p_image as *mut openjpeg::opj_image;

        if p_j2k.m_cp.tw == 1
            && p_j2k.m_cp.th == 1
            && !((*p_j2k.m_cp.tcps.cast::<opj_tcp>()).m_data).is_null()
        {
        } else if p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_TPHSOT {
            p_manager.emit(
            event::EventKind::Error,
            c"Need to decode the main header before begin to decode the remaining codestream.\n",
        );
            return false;
        }

        let mut it_comp = 0;
        while it_comp < (*p_image).numcomps {
            (*(*p_image).comps.add(it_comp as usize)).factor =
                p_j2k.m_cp.m_specific_param.m_dec.m_reduce;
            it_comp += 1;
        }

        let decoder = &mut p_j2k.m_specific_param.m_decoder;

        if p_start_x == 0 && p_start_y == 0 && p_end_x == 0 && p_end_y == 0 {
            p_manager.emit(
                event::EventKind::Info,
                c"No decoded area parameters, set the decoded area to the whole image\n",
            );

            decoder.m_start_tile_x = 0;
            decoder.m_start_tile_y = 0;
            decoder.m_end_tile_x = (*l_cp).tw;
            decoder.m_end_tile_y = (*l_cp).th;

            (*p_image).x0 = (*l_image).x0;
            (*p_image).y0 = (*l_image).y0;
            (*p_image).x1 = (*l_image).x1;
            (*p_image).y1 = (*l_image).y1;

            return opj_j2k_update_image_dimensions(&mut *p_image, p_manager);
        }

        if p_start_x < 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Left position of the decoded area should be >= 0.\n",
            );
            return false;
        } else if p_start_x as u32 > (*l_image).x1 {
            p_manager.emit(
                event::EventKind::Error,
                c"Left position of the decoded area is outside the image area.\n",
            );
            return false;
        } else if (p_start_x as u32) < (*l_image).x0 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Left position of the decoded area is outside the image area.\n",
            );
            decoder.m_start_tile_x = 0;
            (*p_image).x0 = (*l_image).x0;
        } else {
            decoder.m_start_tile_x = ((p_start_x as u32).wrapping_sub((*l_cp).tx0)) / (*l_cp).tdx;
            (*p_image).x0 = p_start_x as u32;
        }

        if p_start_y < 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Up position of the decoded area should be >= 0.\n",
            );
            return false;
        } else if p_start_y as u32 > (*l_image).y1 {
            p_manager.emit(
                event::EventKind::Error,
                c"Up position of the decoded area is outside the image area.\n",
            );
            return false;
        } else if (p_start_y as u32) < (*l_image).y0 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Up position of the decoded area is outside the image area.\n",
            );
            decoder.m_start_tile_y = 0;
            (*p_image).y0 = (*l_image).y0;
        } else {
            decoder.m_start_tile_y = ((p_start_y as u32).wrapping_sub((*l_cp).ty0)) / (*l_cp).tdy;
            (*p_image).y0 = p_start_y as u32;
        }

        if p_end_x <= 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Right position of the decoded area should be > 0.\n",
            );
            return false;
        } else if (p_end_x as u32) < (*l_image).x0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Right position of the decoded area is outside the image area.\n",
            );
            return false;
        } else if p_end_x as u32 > (*l_image).x1 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Right position of the decoded area is outside the image area.\n",
            );
            decoder.m_end_tile_x = (*l_cp).tw;
            (*p_image).x1 = (*l_image).x1;
        } else {
            decoder.m_end_tile_x = (p_end_x as u32)
                .wrapping_sub((*l_cp).tx0)
                .div_ceil((*l_cp).tdx);
            (*p_image).x1 = p_end_x as u32;
        }

        if p_end_y <= 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Bottom position of the decoded area should be > 0.\n",
            );
            return false;
        } else if (p_end_y as u32) < (*l_image).y0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Bottom position of the decoded area is outside the image area.\n",
            );
            return false;
        }

        if p_end_y as u32 > (*l_image).y1 {
            p_manager.emit(
                event::EventKind::Warning,
                c"Bottom position of the decoded area is outside the image area.\n",
            );
            decoder.m_end_tile_y = (*l_cp).th;
            (*p_image).y1 = (*l_image).y1;
        } else {
            decoder.m_end_tile_y = (p_end_y as u32)
                .wrapping_sub((*l_cp).ty0)
                .div_ceil((*l_cp).tdy);
            (*p_image).y1 = p_end_y as u32;
        }

        decoder.m_discard_tiles = true;

        let ret = opj_j2k_update_image_dimensions(&mut *p_image, p_manager);
        if ret {
            p_manager.emit(event::EventKind::Info, c"Setting decoding area\n");
        }

        ret
    }
}

/// Original C function: `opj_j2k_create_decompress` (openjpeg/src/lib/openjp2/j2k.c:10695).
pub unsafe fn opj_j2k_create_decompress() -> Option<Box<opj_j2k>> {
    unsafe {
        let mut j2k = Box::new(opj_j2k::default());
        let l_j2k = j2k.as_mut() as *mut opj_j2k;

        (*l_j2k).m_is_decoder = true;
        (*l_j2k).m_cp.m_is_decoder = true;
        (*l_j2k).m_cp.allow_different_bit_depth_sign = true;
        (*l_j2k).m_cp.strict = true;

        (*l_j2k).m_specific_param.m_decoder.m_default_tcp_storage =
            Some(Box::new(opj_tcp::default()));

        (*l_j2k)
            .m_specific_param
            .m_decoder
            .m_header_data_storage
            .resize(OPJ_J2K_DEFAULT_HEADER_SIZE, 0);
        (*l_j2k).m_specific_param.m_decoder.m_header_data = (*l_j2k)
            .m_specific_param
            .m_decoder
            .m_header_data_storage
            .as_mut_ptr();

        (*l_j2k).m_specific_param.m_decoder.m_header_data_size = OPJ_J2K_DEFAULT_HEADER_SIZE as u32;
        (*l_j2k).m_specific_param.m_decoder.m_tile_ind_to_dec = -1;
        (*l_j2k).m_specific_param.m_decoder.m_last_sot_read_pos = 0;

        (*l_j2k).cstr_index_storage = Some(opj_j2k_create_cstr_index());
        (*l_j2k).cstr_index = (*l_j2k)
            .cstr_index_storage
            .as_deref_mut()
            .map_or(core::ptr::null_mut(), |cstr_index| {
                cstr_index as *mut openjpeg::opj_codestream_index
            });

        (*l_j2k).m_validation_list = Some(function_list::ProcedureList::default());
        (*l_j2k).m_procedure_list = Some(function_list::ProcedureList::default());

        (*l_j2k).m_tp = Some(
            thread::opj_thread_pool_create(opj_j2k_get_default_thread_count()).unwrap_or_else(
                |_| {
                    thread::opj_thread_pool_create(0)
                        .expect("single-thread fallback pool creation is infallible")
                },
            ),
        );

        Some(j2k)
    }
}

/// Original C function: `opj_j2k_create_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:10769).
pub fn opj_j2k_create_cstr_index() -> Box<openjpeg::opj_codestream_index> {
    let mut cstr_index = Box::new(openjpeg::opj_codestream_index::default());

    cstr_index.maxmarknum = 100;
    cstr_index.marknum = 0;
    cstr_index.marker_storage.resize(
        cstr_index.maxmarknum as usize,
        openjpeg::opj_marker_info::default(),
    );
    cstr_index.marker = cstr_index.marker_storage.as_mut_ptr();

    cstr_index.tile_index = core::ptr::null_mut();
    cstr_index
}

/// Original C function: `opj_j2k_get_SPCod_SPCoc_size` (openjpeg/src/lib/openjp2/j2k.c:10791).
pub fn opj_j2k_get_sp_cod_sp_coc_size(p_j2k: &opj_j2k, p_tile_no: u32, p_comp_no: u32) -> u32 {
    let l_cp = &p_j2k.m_cp;
    let l_tcp = &l_cp.tcps_storage[p_tile_no as usize];
    let l_tccp = &l_tcp.tccps_storage[p_comp_no as usize];

    if l_tccp.csty & J2K_CCP_CSTY_PRT != 0 {
        5 + l_tccp.numresolutions
    } else {
        5
    }
}

/// Original C function: `opj_j2k_compare_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10817).
pub fn opj_j2k_compare_sp_cod_sp_coc(
    p_j2k: &opj_j2k,
    p_tile_no: u32,
    p_first_comp_no: u32,
    p_second_comp_no: u32,
) -> bool {
    let l_cp = &p_j2k.m_cp;
    let l_tcp = &l_cp.tcps_storage[p_tile_no as usize];
    let l_tccp0 = &l_tcp.tccps_storage[p_first_comp_no as usize];
    let l_tccp1 = &l_tcp.tccps_storage[p_second_comp_no as usize];

    if l_tccp0.numresolutions != l_tccp1.numresolutions {
        return false;
    }
    if l_tccp0.cblkw != l_tccp1.cblkw {
        return false;
    }
    if l_tccp0.cblkh != l_tccp1.cblkh {
        return false;
    }
    if l_tccp0.cblksty != l_tccp1.cblksty {
        return false;
    }
    if l_tccp0.qmfbid != l_tccp1.qmfbid {
        return false;
    }
    if (l_tccp0.csty & J2K_CCP_CSTY_PRT) != (l_tccp1.csty & J2K_CCP_CSTY_PRT) {
        return false;
    }

    for i in 0..l_tccp0.numresolutions as usize {
        if l_tccp0.prcw_storage[i] != l_tccp1.prcw_storage[i] {
            return false;
        }
        if l_tccp0.prch_storage[i] != l_tccp1.prch_storage[i] {
            return false;
        }
    }
    true
}

/// Original C function: `opj_j2k_write_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10864).
pub unsafe fn opj_j2k_write_sp_cod_sp_coc(
    p_j2k: &mut opj_j2k,
    p_tile_no: u32,
    p_comp_no: u32,
    p_data: &mut [u8],
    p_header_size: &mut u32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_cp = &mut p_j2k.m_cp;
        let l_tcp = l_cp.tcps.add(p_tile_no as usize);
        let l_tcp = &*l_tcp;
        let l_tccp = &l_tcp.tccps_storage[p_comp_no as usize];
        let mut offset = 0usize;

        if *p_header_size < 5 || p_data.len() < 5 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error writing SPCod SPCoc element\n",
            );
            return false;
        }

        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_tccp.numresolutions - 1, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_tccp.cblkw - 2, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_tccp.cblkh - 2, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_tccp.cblksty, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_tccp.qmfbid, 1);
        offset += 1;

        *p_header_size -= 5;

        if l_tccp.csty & J2K_CCP_CSTY_PRT != 0 {
            if *p_header_size < l_tccp.numresolutions
                || p_data[offset..].len() < l_tccp.numresolutions as usize
            {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Error writing SPCod SPCoc element\n",
                );
                return false;
            }

            for i in 0..l_tccp.numresolutions as usize {
                cio::opj_write_bytes_be_buf(
                    &mut p_data[offset..],
                    l_tccp.prcw_storage[i] + (l_tccp.prch_storage[i] << 4),
                    1,
                );
                offset += 1;
            }

            *p_header_size -= l_tccp.numresolutions;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10933).
pub unsafe fn opj_j2k_read_sp_cod_sp_coc(
    p_j2k: &mut opj_j2k,
    compno: u32,
    p_header_data: &[u8],
    p_header_size: &mut u32,
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let reduce = p_j2k.m_cp.m_specific_param.m_dec.m_reduce;
        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap() as *mut opj_tcp
        };
        let l_tcp = &mut *l_tcp;
        let l_tccp = &mut l_tcp.tccps_storage[compno as usize];
        let mut offset = 0usize;

        if *p_header_size < 5 || p_header_data.len() < 5 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error reading SPCod SPCoc element\n",
            );
            return 0;
        }

        l_tccp.numresolutions = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1) + 1;
        offset += 1;
        if l_tccp.numresolutions > OPJ_J2K_MAXRLVLS {
            p_manager.emit(
                event::EventKind::Error,
                c"Invalid value for numresolutions\n",
            );
            return 0;
        }

        if reduce >= l_tccp.numresolutions {
            p_manager.emit(
            event::EventKind::Error,
            c"Error decoding component: reduce is greater or equal than component resolutions\n",
        );
            p_j2k.m_specific_param.m_decoder.m_state |= J2K_DEC_STATE_ERR;
            return 0;
        }

        l_tccp.cblkw = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1) + 2;
        offset += 1;

        l_tccp.cblkh = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1) + 2;
        offset += 1;

        if l_tccp.cblkw > 10 || l_tccp.cblkh > 10 || (l_tccp.cblkw + l_tccp.cblkh) > 12 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error reading SPCod SPCoc element, Invalid cblkw/cblkh combination\n",
            );
            return 0;
        }

        l_tccp.cblksty = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        if l_tccp.cblksty & J2K_CCP_CBLKSTY_HTMIXED != 0 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error reading SPCod SPCoc element. Unsupported Mixed HT code-block style found\n",
            );
            return 0;
        }

        l_tccp.qmfbid = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;

        if l_tccp.qmfbid > 1 {
            p_manager.emit(
                event::EventKind::Error,
                c"Error reading SPCod SPCoc element, Invalid transformation found\n",
            );
            return 0;
        }

        *p_header_size -= 5;

        if l_tccp.csty & J2K_CCP_CSTY_PRT != 0 {
            if *p_header_size < l_tccp.numresolutions
                || p_header_data[offset..].len() < l_tccp.numresolutions as usize
            {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Error reading SPCod SPCoc element\n",
                );
                return 0;
            }

            for i in 0..l_tccp.numresolutions as usize {
                let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
                offset += 1;
                if i != 0 && ((l_tmp & 0xf) == 0 || (l_tmp >> 4) == 0) {
                    p_manager.emit(event::EventKind::Error, c"Invalid precinct size\n");
                    return 0;
                }
                l_tccp.prcw_storage[i] = l_tmp & 0xf;
                l_tccp.prch_storage[i] = l_tmp >> 4;
            }

            *p_header_size -= l_tccp.numresolutions;
        } else {
            for i in 0..l_tccp.numresolutions as usize {
                l_tccp.prcw_storage[i] = 15;
                l_tccp.prch_storage[i] = 15;
            }
        }

        1
    }
}

/// Original C function: `opj_j2k_copy_tile_component_parameters` (openjpeg/src/lib/openjp2/j2k.c:11085).
pub unsafe fn opj_j2k_copy_tile_component_parameters(p_j2k: &mut opj_j2k) {
    unsafe {
        let l_cp = &mut p_j2k.m_cp;
        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            l_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref()
                .unwrap() as *const opj_tcp as *mut opj_tcp
        };
        let l_tcp = &mut *l_tcp;
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_ref_tccp = l_tcp.tccps_storage[0].clone();

        for compno in 1..l_numcomps as usize {
            let l_copied_tccp = &mut l_tcp.tccps_storage[compno];
            l_copied_tccp.numresolutions = l_ref_tccp.numresolutions;
            l_copied_tccp.cblkw = l_ref_tccp.cblkw;
            l_copied_tccp.cblkh = l_ref_tccp.cblkh;
            l_copied_tccp.cblksty = l_ref_tccp.cblksty;
            l_copied_tccp.qmfbid = l_ref_tccp.qmfbid;
            let numresolutions = l_ref_tccp.numresolutions as usize;
            l_copied_tccp.prcw_storage[..numresolutions]
                .copy_from_slice(&l_ref_tccp.prcw_storage[..numresolutions]);
            l_copied_tccp.prch_storage[..numresolutions]
                .copy_from_slice(&l_ref_tccp.prch_storage[..numresolutions]);
        }
    }
}

/// Original C function: `opj_j2k_get_SQcd_SQcc_size` (openjpeg/src/lib/openjp2/j2k.c:11119).
pub fn opj_j2k_get_s_qcd_s_qcc_size(p_j2k: &opj_j2k, p_tile_no: u32, p_comp_no: u32) -> u32 {
    let l_cp = &p_j2k.m_cp;
    let l_tcp = &l_cp.tcps_storage[p_tile_no as usize];
    let l_tccp = &l_tcp.tccps_storage[p_comp_no as usize];
    let l_num_bands = if l_tccp.qntsty == J2K_CCP_QNTSTY_SIQNT {
        1
    } else {
        l_tccp.numresolutions * 3 - 2
    };

    if l_tccp.qntsty == J2K_CCP_QNTSTY_NOQNT {
        1 + l_num_bands
    } else {
        1 + 2 * l_num_bands
    }
}

/// Original C function: `opj_j2k_compare_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11150).
pub fn opj_j2k_compare_s_qcd_s_qcc(
    p_j2k: &opj_j2k,
    p_tile_no: u32,
    p_first_comp_no: u32,
    p_second_comp_no: u32,
) -> bool {
    let l_cp = &p_j2k.m_cp;
    let l_tcp = &l_cp.tcps_storage[p_tile_no as usize];
    let l_tccp0 = &l_tcp.tccps_storage[p_first_comp_no as usize];
    let l_tccp1 = &l_tcp.tccps_storage[p_second_comp_no as usize];

    if l_tccp0.qntsty != l_tccp1.qntsty {
        return false;
    }
    if l_tccp0.numgbits != l_tccp1.numgbits {
        return false;
    }

    let l_num_bands = if l_tccp0.qntsty == J2K_CCP_QNTSTY_SIQNT {
        1
    } else {
        let l_num_bands = l_tccp0.numresolutions * 3 - 2;
        if l_num_bands != (l_tccp1.numresolutions * 3 - 2) {
            return false;
        }
        l_num_bands
    };

    for l_band_no in 0..l_num_bands as usize {
        if l_tccp0.stepsizes_storage[l_band_no].expn != l_tccp1.stepsizes_storage[l_band_no].expn {
            return false;
        }
    }
    if l_tccp0.qntsty != J2K_CCP_QNTSTY_NOQNT {
        for l_band_no in 0..l_num_bands as usize {
            if l_tccp0.stepsizes_storage[l_band_no].mant
                != l_tccp1.stepsizes_storage[l_band_no].mant
            {
                return false;
            }
        }
    }
    true
}

/// Original C function: `opj_j2k_write_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11198).
pub unsafe fn opj_j2k_write_s_qcd_s_qcc(
    p_j2k: &mut opj_j2k,
    p_tile_no: u32,
    p_comp_no: u32,
    p_data: &mut [u8],
    p_header_size: &mut u32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_cp = &mut p_j2k.m_cp;
        let l_tcp = l_cp.tcps.add(p_tile_no as usize);
        let l_tcp = &*l_tcp;
        let l_tccp = &l_tcp.tccps_storage[p_comp_no as usize];
        let mut offset = 0usize;
        let l_num_bands = if l_tccp.qntsty == J2K_CCP_QNTSTY_SIQNT {
            1
        } else {
            l_tccp.numresolutions * 3 - 2
        };

        if l_tccp.qntsty == J2K_CCP_QNTSTY_NOQNT {
            let l_header_size = 1 + l_num_bands;
            if *p_header_size < l_header_size || p_data.len() < l_header_size as usize {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Error writing SQcd SQcc element\n",
                );
                return false;
            }

            cio::opj_write_bytes_be_buf(
                &mut p_data[offset..],
                l_tccp.qntsty + (l_tccp.numgbits << 5),
                1,
            );
            offset += 1;

            for l_band_no in 0..l_num_bands as usize {
                let l_expn = l_tccp.stepsizes_storage[l_band_no].expn as u32;
                cio::opj_write_bytes_be_buf(&mut p_data[offset..], l_expn << 3, 1);
                offset += 1;
            }

            *p_header_size -= l_header_size;
        } else {
            let l_header_size = 1 + 2 * l_num_bands;
            if *p_header_size < l_header_size || p_data.len() < l_header_size as usize {
                p_manager.emit(
                    event::EventKind::Error,
                    c"Error writing SQcd SQcc element\n",
                );
                return false;
            }

            cio::opj_write_bytes_be_buf(
                &mut p_data[offset..],
                l_tccp.qntsty + (l_tccp.numgbits << 5),
                1,
            );
            offset += 1;

            for l_band_no in 0..l_num_bands as usize {
                let l_expn = l_tccp.stepsizes_storage[l_band_no].expn as u32;
                let l_mant = l_tccp.stepsizes_storage[l_band_no].mant as u32;
                cio::opj_write_bytes_be_buf(&mut p_data[offset..], (l_expn << 11) + l_mant, 2);
                offset += 2;
            }

            *p_header_size -= l_header_size;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11273).
pub unsafe fn opj_j2k_read_s_qcd_s_qcc(
    p_j2k: &mut opj_j2k,
    p_comp_no: u32,
    p_header_data: &[u8],
    p_header_size: &mut u32,
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    unsafe {
        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap() as *mut opj_tcp
        };
        let l_tcp = &mut *l_tcp;
        let l_tccp = &mut l_tcp.tccps_storage[p_comp_no as usize];
        let mut offset = 0usize;

        if *p_header_size < 1 || p_header_data.is_empty() {
            p_manager.emit(
                event::EventKind::Error,
                c"Error reading SQcd or SQcc element\n",
            );
            return 0;
        }
        *p_header_size -= 1;

        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;

        l_tccp.qntsty = l_tmp & 0x1f;
        l_tccp.numgbits = l_tmp >> 5;
        let l_num_band = if l_tccp.qntsty == J2K_CCP_QNTSTY_SIQNT {
            1
        } else {
            let l_num_band = if l_tccp.qntsty == J2K_CCP_QNTSTY_NOQNT {
                *p_header_size
            } else {
                *p_header_size / 2
            };
            if l_num_band > OPJ_J2K_MAXBANDS {
                p_manager.emit(event::EventKind::Warning, c"While reading CCP_QNTSTY element inside QCD or QCC marker segment, number of subbands is greater than OPJ_J2K_MAXBANDS; skipping the rest.\n");
            }
            l_num_band
        };

        if l_tccp.qntsty == J2K_CCP_QNTSTY_NOQNT {
            for l_band_no in 0..l_num_band {
                let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
                offset += 1;
                if l_band_no < OPJ_J2K_MAXBANDS {
                    l_tccp.stepsizes_storage[l_band_no as usize].expn = (l_tmp >> 3) as i32;
                    l_tccp.stepsizes_storage[l_band_no as usize].mant = 0;
                }
            }

            if *p_header_size < l_num_band {
                return 0;
            }
            *p_header_size -= l_num_band;
        } else {
            for l_band_no in 0..l_num_band {
                let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
                offset += 2;
                if l_band_no < OPJ_J2K_MAXBANDS {
                    l_tccp.stepsizes_storage[l_band_no as usize].expn = (l_tmp >> 11) as i32;
                    l_tccp.stepsizes_storage[l_band_no as usize].mant = (l_tmp & 0x7ff) as i32;
                }
            }

            if *p_header_size < 2 * l_num_band {
                return 0;
            }
            *p_header_size -= 2 * l_num_band;
        }

        if l_tccp.qntsty == J2K_CCP_QNTSTY_SIQNT {
            for l_band_no in 1..OPJ_J2K_MAXBANDS {
                let l_expn = l_tccp.stepsizes_storage[0].expn - ((l_band_no - 1) / 3) as i32;
                l_tccp.stepsizes_storage[l_band_no as usize].expn =
                    if l_expn > 0 { l_expn } else { 0 };
                l_tccp.stepsizes_storage[l_band_no as usize].mant =
                    l_tccp.stepsizes_storage[0].mant;
            }
        }

        1
    }
}

/// Original C function: `opj_j2k_copy_tile_quantization_parameters` (openjpeg/src/lib/openjp2/j2k.c:11400).
pub unsafe fn opj_j2k_copy_tile_quantization_parameters(p_j2k: &mut opj_j2k) {
    unsafe {
        let l_cp = &mut p_j2k.m_cp;
        let l_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            l_cp.tcps.add(p_j2k.m_current_tile_number as usize)
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref()
                .unwrap() as *const opj_tcp as *mut opj_tcp
        };
        let l_tcp = &mut *l_tcp;
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_ref_tccp = l_tcp.tccps_storage[0].clone();

        for compno in 1..l_numcomps as usize {
            let l_copied_tccp = &mut l_tcp.tccps_storage[compno];
            l_copied_tccp.qntsty = l_ref_tccp.qntsty;
            l_copied_tccp.numgbits = l_ref_tccp.numgbits;
            l_copied_tccp.stepsizes_storage[..OPJ_J2K_MAXBANDS as usize]
                .copy_from_slice(&l_ref_tccp.stepsizes_storage[..OPJ_J2K_MAXBANDS as usize]);
        }
    }
}

/// Original C function: `opj_j2k_dump_tile_info` (openjpeg/src/lib/openjp2/j2k.c:11429).
pub unsafe fn opj_j2k_dump_tile_info(
    l_default_tile: *mut opj_tcp,
    numcomps: i32,
    out_stream: &mut dyn Write,
) {
    unsafe {
        if !l_default_tile.is_null() {
            let _ = writeln!(out_stream, "\t default tile {{");
            let _ = writeln!(out_stream, "\t\t csty={:#x}", (*l_default_tile).csty);
            let _ = writeln!(out_stream, "\t\t prg={:#x}", (*l_default_tile).prg as u32);
            let _ = writeln!(
                out_stream,
                "\t\t numlayers={}",
                (*l_default_tile).numlayers as i32
            );
            let _ = writeln!(out_stream, "\t\t mct={:x}", (*l_default_tile).mct);

            for compno in 0..numcomps {
                let l_tccp = (*l_default_tile).tccps.add(compno as usize);

                let _ = writeln!(out_stream, "\t\t comp {} {{", compno);
                let _ = writeln!(out_stream, "\t\t\t csty={:#x}", (*l_tccp).csty);
                let _ = writeln!(
                    out_stream,
                    "\t\t\t numresolutions={}",
                    (*l_tccp).numresolutions as i32
                );
                let _ = writeln!(out_stream, "\t\t\t cblkw=2^{}", (*l_tccp).cblkw as i32);
                let _ = writeln!(out_stream, "\t\t\t cblkh=2^{}", (*l_tccp).cblkh as i32);
                let _ = writeln!(out_stream, "\t\t\t cblksty={:#x}", (*l_tccp).cblksty);
                let _ = writeln!(out_stream, "\t\t\t qmfbid={}", (*l_tccp).qmfbid as i32);

                let _ = write!(out_stream, "\t\t\t preccintsize (w,h)=");
                for resno in 0..(*l_tccp).numresolutions {
                    let _ = write!(
                        out_stream,
                        "({},{}) ",
                        *((*l_tccp).prcw).add(resno as usize) as i32,
                        *((*l_tccp).prch).add(resno as usize) as i32,
                    );
                }
                let _ = writeln!(out_stream);

                let _ = writeln!(out_stream, "\t\t\t qntsty={}", (*l_tccp).qntsty as i32);
                let _ = writeln!(out_stream, "\t\t\t numgbits={}", (*l_tccp).numgbits as i32);
                let _ = write!(out_stream, "\t\t\t stepsizes (m,e)=");
                let numbands = if (*l_tccp).qntsty == J2K_CCP_QNTSTY_SIQNT {
                    1
                } else {
                    (*l_tccp).numresolutions as i32 * 3 - 2
                };
                for bandno in 0..numbands {
                    let l_stepsize = ((*l_tccp).stepsizes).add(bandno as usize);
                    let _ = write!(
                        out_stream,
                        "({},{}) ",
                        (*l_stepsize).mant,
                        (*l_stepsize).expn,
                    );
                }
                let _ = writeln!(out_stream);

                let _ = writeln!(out_stream, "\t\t\t roishift={}", (*l_tccp).roishift);

                let _ = writeln!(out_stream, "\t\t }}");
            }
            let _ = writeln!(out_stream, "\t }}");
        }
    }
}

/// Original C function: `j2k_dump` (openjpeg/src/lib/openjp2/j2k.c:11482).
pub unsafe fn j2k_dump(p_j2k: &mut opj_j2k, flag: i32, out_stream: &mut dyn Write) {
    unsafe {
        if (flag & OPJ_JP2_INFO) != 0 || (flag & OPJ_JP2_IND) != 0 {
            let _ = writeln!(out_stream, "Wrong flag");
            return;
        }

        if (flag & OPJ_IMG_INFO) != 0 {
            if let Some(private_image) = p_j2k.m_private_image_storage.as_deref() {
                j2k_dump_image_header(private_image, 0, out_stream);
            }
        }

        if (flag & OPJ_J2K_MH_INFO) != 0 && p_j2k.m_private_image_storage.is_some() {
            opj_j2k_dump_mh_info(p_j2k, out_stream);
        }

        if (flag & OPJ_J2K_TCH_INFO) != 0 {
            let l_nb_tiles = p_j2k.m_cp.th * p_j2k.m_cp.tw;
            let mut l_tcp = p_j2k.m_cp.tcps;
            if let Some(private_image) = p_j2k.m_private_image_storage.as_deref() {
                for _i in 0..l_nb_tiles {
                    opj_j2k_dump_tile_info(l_tcp, private_image.numcomps as i32, out_stream);
                    l_tcp = l_tcp.add(1);
                }
            }
        }

        if (flag & OPJ_J2K_TH_INFO) != 0 {}

        if (flag & OPJ_J2K_MH_IND) != 0 {
            opj_j2k_dump_mh_index(p_j2k, out_stream);
        }

        if (flag & OPJ_J2K_TH_IND) != 0 {}
    }
}

/// Original C function: `opj_j2k_dump_MH_index` (openjpeg/src/lib/openjp2/j2k.c:11534).
pub unsafe fn opj_j2k_dump_mh_index(p_j2k: &opj_j2k, out_stream: &mut dyn Write) {
    unsafe {
        let cstr_index = p_j2k.cstr_index;

        let _ = writeln!(out_stream, "Codestream index from main header: {{");

        let _ = writeln!(
            out_stream,
            "\t Main header start position={}\n\t Main header end position={}",
            (*cstr_index).main_head_start,
            (*cstr_index).main_head_end,
        );

        let _ = writeln!(out_stream, "\t Marker list: {{");

        if !(*cstr_index).marker.is_null() {
            for it_marker in 0..(*cstr_index).marknum {
                let marker = (*cstr_index).marker.add(it_marker as usize);
                let _ = writeln!(
                    out_stream,
                    "\t\t type={:#x}, pos={}, len={}",
                    (*marker).type_ as u32,
                    (*marker).pos,
                    (*marker).len,
                );
            }
        }

        let _ = writeln!(out_stream, "\t }}");

        if !(*cstr_index).tile_index.is_null() {
            let mut l_acc_nb_of_tile_part = 0u32;
            for it_tile in 0..(*cstr_index).nb_of_tiles {
                let tile_index = (*cstr_index).tile_index.add(it_tile as usize);
                l_acc_nb_of_tile_part = l_acc_nb_of_tile_part.wrapping_add((*tile_index).nb_tps);
                if (*tile_index).nb_tps != 0
                    && !(*tile_index).tp_index.is_null()
                    && (*(*tile_index).tp_index).start_pos > 0
                    && (*(*tile_index).tp_index).end_header == 0
                    && std::env::var_os("OJP_DO_NOT_DISPLAY_TILE_INDEX_IF_TLM").is_some()
                {
                    l_acc_nb_of_tile_part = 0;
                    break;
                }
            }

            if l_acc_nb_of_tile_part != 0 {
                let _ = writeln!(out_stream, "\t Tile index: {{");

                for it_tile in 0..(*cstr_index).nb_of_tiles {
                    let tile_index = (*cstr_index).tile_index.add(it_tile as usize);
                    let nb_of_tile_part = (*tile_index).nb_tps;

                    let _ = writeln!(
                        out_stream,
                        "\t\t nb of tile-part in tile [{}]={}",
                        it_tile as i32, nb_of_tile_part as i32,
                    );

                    if !(*tile_index).tp_index.is_null() {
                        for it_tile_part in 0..nb_of_tile_part {
                            let tp_index = (*tile_index).tp_index.add(it_tile_part as usize);
                            let _ = writeln!(
                                out_stream,
                                "\t\t\t tile-part[{}]: star_pos={}, end_header={}, end_pos={}.",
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
                            let _ = writeln!(
                                out_stream,
                                "\t\t type={:#x}, pos={}, len={}",
                                (*marker).type_ as u32,
                                (*marker).pos,
                                (*marker).len,
                            );
                        }
                    }
                }
                let _ = writeln!(out_stream, "\t }}");
            }
        }

        let _ = writeln!(out_stream, "}}");
    }
}

/// Original C function: `opj_j2k_dump_MH_info` (openjpeg/src/lib/openjp2/j2k.c:11616).
pub unsafe fn opj_j2k_dump_mh_info(p_j2k: &opj_j2k, out_stream: &mut dyn Write) {
    unsafe {
        let _ = writeln!(out_stream, "Codestream info from main header: {{");

        let _ = writeln!(
            out_stream,
            "\t tx0={}, ty0={}",
            p_j2k.m_cp.tx0, p_j2k.m_cp.ty0,
        );
        let _ = writeln!(
            out_stream,
            "\t tdx={}, tdy={}",
            p_j2k.m_cp.tdx, p_j2k.m_cp.tdy,
        );
        let _ = writeln!(out_stream, "\t tw={}, th={}", p_j2k.m_cp.tw, p_j2k.m_cp.th,);
        opj_j2k_dump_tile_info(
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref()
                .unwrap() as *const opj_tcp as *mut opj_tcp,
            p_j2k.m_private_image_storage.as_deref().unwrap().numcomps as i32,
            out_stream,
        );
        let _ = writeln!(out_stream, "}}");
    }
}

/// Original C function: `j2k_dump_image_header` (openjpeg/src/lib/openjp2/j2k.c:11632).
pub unsafe fn j2k_dump_image_header(
    img_header: &openjpeg::opj_image,
    dev_dump_flag: i32,
    out_stream: &mut dyn Write,
) {
    unsafe {
        let tab = if dev_dump_flag != 0 {
            let _ = writeln!(std::io::stdout(), "[DEV] Dump an image_header struct {{");
            ""
        } else {
            let _ = writeln!(out_stream, "Image info {{");
            "\t"
        };

        let _ = writeln!(
            out_stream,
            "{} x0={}, y0={}",
            tab, img_header.x0 as i32, img_header.y0 as i32
        );
        let _ = writeln!(
            out_stream,
            "{} x1={}, y1={}",
            tab, img_header.x1 as i32, img_header.y1 as i32
        );
        let _ = writeln!(
            out_stream,
            "{} numcomps={}",
            tab, img_header.numcomps as i32
        );

        if !img_header.comps_storage.is_empty() {
            for (compno, comp_header) in img_header.comps_storage.iter().enumerate() {
                let _ = writeln!(out_stream, "{}\t component {} {{", tab, compno as i32);
                j2k_dump_image_comp_header(comp_header, dev_dump_flag, out_stream);
                let _ = writeln!(out_stream, "{}}}", tab);
            }
        }

        let _ = writeln!(out_stream, "}}");
    }
}

/// Original C function: `j2k_dump_image_comp_header` (openjpeg/src/lib/openjp2/j2k.c:11664).
pub unsafe fn j2k_dump_image_comp_header(
    comp_header: &openjpeg::opj_image_comp,
    dev_dump_flag: i32,
    out_stream: &mut dyn Write,
) {
    let tab = if dev_dump_flag != 0 {
        let _ = writeln!(
            std::io::stdout(),
            "[DEV] Dump an image_comp_header struct {{"
        );
        ""
    } else {
        "\t\t"
    };

    let _ = writeln!(
        out_stream,
        "{} dx={}, dy={}",
        tab, comp_header.dx as i32, comp_header.dy as i32
    );
    let _ = writeln!(out_stream, "{} prec={}", tab, comp_header.prec as i32);
    let _ = writeln!(out_stream, "{} sgnd={}", tab, comp_header.sgnd as i32);

    if dev_dump_flag != 0 {
        let _ = writeln!(out_stream, "}}");
    }
}

/// Original C function: `j2k_get_cstr_info` (openjpeg/src/lib/openjp2/j2k.c:11687).
pub unsafe fn j2k_get_cstr_info(p_j2k: &mut opj_j2k) -> Box<openjpeg::opj_codestream_info_v2> {
    unsafe {
        let numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let mut cstr_info = Box::new(openjpeg::opj_codestream_info_v2::default());
        let cstr_info_ptr = &mut *cstr_info as *mut openjpeg::opj_codestream_info_v2;

        (*cstr_info_ptr).nbcomps = numcomps;
        (*cstr_info_ptr).tx0 = p_j2k.m_cp.tx0;
        (*cstr_info_ptr).ty0 = p_j2k.m_cp.ty0;
        (*cstr_info_ptr).tdx = p_j2k.m_cp.tdx;
        (*cstr_info_ptr).tdy = p_j2k.m_cp.tdy;
        (*cstr_info_ptr).tw = p_j2k.m_cp.tw;
        (*cstr_info_ptr).th = p_j2k.m_cp.th;
        (*cstr_info_ptr).tile_info = core::ptr::null_mut();

        let l_default_tile = p_j2k
            .m_specific_param
            .m_decoder
            .m_default_tcp_storage
            .as_deref()
            .unwrap() as *const opj_tcp as *mut opj_tcp;
        (*cstr_info_ptr).m_default_tile_info.csty = (*l_default_tile).csty;
        (*cstr_info_ptr).m_default_tile_info.prg = (*l_default_tile).prg;
        (*cstr_info_ptr).m_default_tile_info.numlayers = (*l_default_tile).numlayers;
        (*cstr_info_ptr).m_default_tile_info.mct = (*l_default_tile).mct;

        (*cstr_info_ptr)
            .m_default_tile_info
            .tccp_info_storage
            .resize(
                (*cstr_info_ptr).nbcomps as usize,
                openjpeg::opj_tccp_info::default(),
            );
        (*cstr_info_ptr).m_default_tile_info.tccp_info = (*cstr_info_ptr)
            .m_default_tile_info
            .tccp_info_storage
            .as_mut_ptr();

        for compno in 0..numcomps {
            let l_tccp = (*l_default_tile).tccps.add(compno as usize);
            let l_tccp_info = (*cstr_info_ptr)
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
                    let l_stepsize = ((*l_tccp).stepsizes).add(bandno as usize);
                    (*l_tccp_info).stepsizes_mant[bandno as usize] = (*l_stepsize).mant as u32;
                    (*l_tccp_info).stepsizes_expn[bandno as usize] = (*l_stepsize).expn as u32;
                }
            }

            (*l_tccp_info).roishift = (*l_tccp).roishift;
        }

        cstr_info
    }
}

/// Original C function: `j2k_get_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:11763).
pub unsafe fn j2k_get_cstr_index(p_j2k: &mut opj_j2k) -> Box<openjpeg::opj_codestream_index> {
    unsafe {
        let src_cstr_index = p_j2k.cstr_index;
        let mut l_cstr_index = Box::new(openjpeg::opj_codestream_index::default());
        let l_cstr_index_ptr = &mut *l_cstr_index as *mut openjpeg::opj_codestream_index;

        (*l_cstr_index_ptr).main_head_start = (*src_cstr_index).main_head_start;
        (*l_cstr_index_ptr).main_head_end = (*src_cstr_index).main_head_end;
        (*l_cstr_index_ptr).codestream_size = (*src_cstr_index).codestream_size;

        (*l_cstr_index_ptr).marknum = (*src_cstr_index).marknum;
        (*l_cstr_index_ptr).maxmarknum = (*src_cstr_index).maxmarknum;

        if !(*src_cstr_index).marker.is_null() {
            (*l_cstr_index_ptr).marker_storage.resize(
                (*l_cstr_index_ptr).marknum as usize,
                openjpeg::opj_marker_info::default(),
            );
            (*l_cstr_index_ptr).marker = (*l_cstr_index_ptr).marker_storage.as_mut_ptr();
            core::ptr::copy_nonoverlapping(
                (*src_cstr_index).marker,
                (*l_cstr_index_ptr).marker,
                (*l_cstr_index_ptr).marknum as usize,
            );
        } else {
            (*l_cstr_index_ptr).marker = core::ptr::null_mut();
        }

        (*l_cstr_index_ptr).nb_of_tiles = (*src_cstr_index).nb_of_tiles;

        if (*src_cstr_index).tile_index.is_null() {
            (*l_cstr_index_ptr).tile_index = core::ptr::null_mut();
        } else {
            (*l_cstr_index_ptr).tile_index_storage.resize(
                (*l_cstr_index_ptr).nb_of_tiles as usize,
                openjpeg::opj_tile_index::default(),
            );
            (*l_cstr_index_ptr).tile_index = (*l_cstr_index_ptr).tile_index_storage.as_mut_ptr();
            for it_tile in 0..(*l_cstr_index_ptr).nb_of_tiles {
                let dst_tile = (*l_cstr_index_ptr).tile_index.add(it_tile as usize);
                let src_tile = (*src_cstr_index).tile_index.add(it_tile as usize);

                (*dst_tile).marknum = (*src_tile).marknum;
                if !(*src_tile).marker.is_null() {
                    (*dst_tile).marker_storage.resize(
                        (*dst_tile).marknum as usize,
                        openjpeg::opj_marker_info::default(),
                    );
                    (*dst_tile).marker = (*dst_tile).marker_storage.as_mut_ptr();
                    core::ptr::copy_nonoverlapping(
                        (*src_tile).marker,
                        (*dst_tile).marker,
                        (*dst_tile).marknum as usize,
                    );
                } else {
                    (*dst_tile).marker = core::ptr::null_mut();
                }

                (*dst_tile).nb_tps = (*src_tile).nb_tps;
                if !(*src_tile).tp_index.is_null() {
                    (*dst_tile).tp_index_storage.resize(
                        (*dst_tile).nb_tps as usize,
                        openjpeg::opj_tp_index::default(),
                    );
                    (*dst_tile).tp_index = (*dst_tile).tp_index_storage.as_mut_ptr();
                    core::ptr::copy_nonoverlapping(
                        (*src_tile).tp_index,
                        (*dst_tile).tp_index,
                        (*dst_tile).nb_tps as usize,
                    );
                } else {
                    (*dst_tile).tp_index = core::ptr::null_mut();
                }

                (*dst_tile).nb_packet = 0;
                (*dst_tile).packet_index = core::ptr::null_mut();
            }
        }

        l_cstr_index
    }
}

/// Original C function: `opj_j2k_allocate_tile_element_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:11878).
pub unsafe fn opj_j2k_allocate_tile_element_cstr_index(p_j2k: &mut opj_j2k) {
    unsafe {
        let cstr_index = p_j2k.cstr_index;
        let mut it_tile = 0;

        (*cstr_index).nb_of_tiles = p_j2k.m_cp.tw * p_j2k.m_cp.th;
        (*cstr_index).tile_index_storage.resize(
            (*cstr_index).nb_of_tiles as usize,
            openjpeg::opj_tile_index::default(),
        );
        (*cstr_index).tile_index = (*cstr_index).tile_index_storage.as_mut_ptr();

        while it_tile < (*cstr_index).nb_of_tiles {
            let tile_index = (*cstr_index).tile_index.add(it_tile as usize);
            (*tile_index).maxmarknum = 100;
            (*tile_index).marknum = 0;
            (*tile_index).marker_storage.resize(
                (*tile_index).maxmarknum as usize,
                openjpeg::opj_marker_info::default(),
            );
            (*tile_index).marker = (*tile_index).marker_storage.as_mut_ptr();
            it_tile += 1;
        }
    }
}

/// Original C function: `opj_j2k_are_all_used_components_decoded` (openjpeg/src/lib/openjp2/j2k.c:11903).
pub unsafe fn opj_j2k_are_all_used_components_decoded(
    p_j2k: &mut opj_j2k,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let mut decoded_all_used_components = true;

        let output_image =
            p_j2k.m_output_image_storage.as_deref_mut().unwrap() as *mut openjpeg::opj_image;
        if p_j2k.m_specific_param.m_decoder.m_numcomps_to_decode != 0 {
            let comps_indices = p_j2k.m_specific_param.m_decoder.m_comps_indices_to_decode;
            for compno in 0..p_j2k.m_specific_param.m_decoder.m_numcomps_to_decode {
                let dec_compno = *comps_indices.add(compno as usize);
                let comp = (*output_image).comps.add(dec_compno as usize);
                if (*comp).data.is_null() {
                    p_manager.emit(event::EventKind::Warning, c"Failed to decode component\n");
                    decoded_all_used_components = false;
                }
            }
        } else {
            for compno in 0..(*output_image).numcomps {
                let comp = (*output_image).comps.add(compno as usize);
                if (*comp).data.is_null() {
                    p_manager.emit(event::EventKind::Warning, c"Failed to decode component\n");
                    decoded_all_used_components = false;
                }
            }
        }

        if !decoded_all_used_components {
            p_manager.emit(
                event::EventKind::Error,
                c"Failed to decode all used components\n",
            );
            return false;
        }

        true
    }
}

/// Original C function: `CompareOffT` (openjpeg/src/lib/openjp2/j2k.c:11938).
pub fn compare_off_t(a: &i64, b: &i64) -> i32 {
    if a < b {
        -1
    } else if a == b {
        0
    } else {
        1
    }
}

/// Original C function: `opj_j2k_decode_tiles` (openjpeg/src/lib/openjp2/j2k.c:11951).
pub unsafe fn opj_j2k_decode_tiles(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let mut nr_tiles = 0u32;
        let mut end_pos = 0i64;

        let l_output_image =
            p_j2k.m_output_image_storage.as_deref_mut().unwrap() as *mut openjpeg::opj_image;
        if p_j2k.m_cp.tw == 1
            && p_j2k.m_cp.th == 1
            && p_j2k.m_cp.tx0 == 0
            && p_j2k.m_cp.ty0 == 0
            && (*l_output_image).x0 == 0
            && (*l_output_image).y0 == 0
            && (*l_output_image).x1 == p_j2k.m_cp.tdx
            && (*l_output_image).y1 == p_j2k.m_cp.tdy
        {
            let tile_header = match opj_j2k_read_tile_header(p_j2k, false, p_stream, p_manager) {
                Ok(tile_header) => tile_header,
                Err(()) => return false,
            };
            let l_current_tile_no = tile_header.tile_index;

            if !tile_header.should_go_on
                || !opj_j2k_decode_tile(p_j2k, l_current_tile_no, None, p_stream, p_manager)
            {
                p_manager.emit(event::EventKind::Error, c"Failed to decode tile 1/1\n");
                return false;
            }

            let l_tcd = p_j2k.m_tcd_storage.as_deref_mut().unwrap();
            let mut i = 0u32;
            while i < (*l_output_image).numcomps {
                let l_output_comp = (*l_output_image).comps.add(i as usize);
                let l_tile_comp = (*(*l_tcd.tcd_image).tiles)
                    .comps
                    .as_mut_ptr()
                    .add(i as usize);
                let l_tcd_comp = (*l_tcd.image).comps.add(i as usize);

                (*l_output_comp).data_storage.clear();
                (*l_output_comp).data_storage = core::mem::take(&mut (*l_tile_comp).data_storage);
                if (*l_output_comp).data_storage.is_empty() && !(*l_tile_comp).data.is_null() {
                    let sample_count =
                        ((*l_output_comp).w as usize).wrapping_mul((*l_output_comp).h as usize);
                    (*l_output_comp).data_storage =
                        core::slice::from_raw_parts((*l_tile_comp).data, sample_count).to_vec();
                }
                (*l_output_comp).data = if (*l_output_comp).data_storage.is_empty() {
                    core::ptr::null_mut()
                } else {
                    (*l_output_comp).data_storage.as_mut_ptr()
                };
                (*l_output_comp).resno_decoded = (*l_tcd_comp).resno_decoded;
                (*l_tile_comp).data = core::ptr::null_mut();
                (*l_tile_comp).owns_data = false;
                (*l_tile_comp).data_size = 0;
                (*l_tile_comp).data_size_needed = 0;
                i += 1;
            }

            return true;
        }

        p_j2k
            .m_specific_param
            .m_decoder
            .m_num_intersecting_tile_parts = 0;
        p_j2k
            .m_specific_param
            .m_decoder
            .m_idx_intersecting_tile_parts = 0;
        p_j2k
            .m_specific_param
            .m_decoder
            .m_intersecting_tile_parts_offset_storage
            .clear();
        p_j2k
            .m_specific_param
            .m_decoder
            .m_intersecting_tile_parts_offset = core::ptr::null_mut();

        if !(p_j2k.m_specific_param.m_decoder.m_start_tile_x == 0
            && p_j2k.m_specific_param.m_decoder.m_start_tile_y == 0
            && p_j2k.m_specific_param.m_decoder.m_end_tile_x == p_j2k.m_cp.tw
            && p_j2k.m_specific_param.m_decoder.m_end_tile_y == p_j2k.m_cp.th)
            && !p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid
            && p_stream.has_seek()
        {
            let mut m_num_intersecting_tile_parts = 0u32;
            let cstr_index = p_j2k.cstr_index;

            let mut j = 0u32;
            while j < p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th) {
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

            j = p_j2k.m_specific_param.m_decoder.m_start_tile_y;
            while j < p_j2k.m_specific_param.m_decoder.m_end_tile_y {
                let mut i = p_j2k.m_specific_param.m_decoder.m_start_tile_x;
                while i < p_j2k.m_specific_param.m_decoder.m_end_tile_x {
                    let tile_number = j.wrapping_mul(p_j2k.m_cp.tw).wrapping_add(i);
                    m_num_intersecting_tile_parts = m_num_intersecting_tile_parts
                        .wrapping_add((*(*cstr_index).tile_index.add(tile_number as usize)).nb_tps);
                    i += 1;
                }
                j += 1;
            }

            if m_num_intersecting_tile_parts > 0 {
                p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_intersecting_tile_parts_offset_storage
                    .resize(m_num_intersecting_tile_parts as usize, 0);
                p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_intersecting_tile_parts_offset = p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_intersecting_tile_parts_offset_storage
                    .as_mut_ptr();
                let mut idx = 0u32;
                j = p_j2k.m_specific_param.m_decoder.m_start_tile_y;
                while j < p_j2k.m_specific_param.m_decoder.m_end_tile_y {
                    let mut i = p_j2k.m_specific_param.m_decoder.m_start_tile_x;
                    while i < p_j2k.m_specific_param.m_decoder.m_end_tile_x {
                        let tile_number = j.wrapping_mul(p_j2k.m_cp.tw).wrapping_add(i);
                        let tile_index = (*cstr_index).tile_index.add(tile_number as usize);
                        let mut k = 0u32;
                        while k < (*tile_index).nb_tps {
                            let next_tp_sot_pos =
                                (*(*tile_index).tp_index.add(k as usize)).start_pos;
                            *p_j2k
                                .m_specific_param
                                .m_decoder
                                .m_intersecting_tile_parts_offset
                                .add(idx as usize) = next_tp_sot_pos;
                            idx += 1;
                            k += 1;
                        }
                        i += 1;
                    }
                    j += 1;
                }

                p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_num_intersecting_tile_parts = idx;

                let offsets = core::slice::from_raw_parts_mut(
                    p_j2k
                        .m_specific_param
                        .m_decoder
                        .m_intersecting_tile_parts_offset,
                    p_j2k
                        .m_specific_param
                        .m_decoder
                        .m_num_intersecting_tile_parts as usize,
                );
                offsets.sort_by(|a, b| match compare_off_t(a, b) {
                    x if x < 0 => core::cmp::Ordering::Less,
                    0 => core::cmp::Ordering::Equal,
                    _ => core::cmp::Ordering::Greater,
                });
            }
        }

        loop {
            let l_current_tile_no =
                if p_j2k.m_cp.tw == 1 && p_j2k.m_cp.th == 1 && !(*p_j2k.m_cp.tcps).m_data.is_null()
                {
                    p_j2k.m_current_tile_number = 0;
                    p_j2k.m_specific_param.m_decoder.m_state |= J2K_STATE_DATA;
                    0
                } else {
                    let tile_header =
                        match opj_j2k_read_tile_header(p_j2k, false, p_stream, p_manager) {
                            Ok(tile_header) => tile_header,
                            Err(()) => return false,
                        };

                    if !tile_header.should_go_on {
                        break;
                    }
                    tile_header.tile_index
                };

            if !opj_j2k_decode_tile(p_j2k, l_current_tile_no, None, p_stream, p_manager) {
                p_manager.emit(event::EventKind::Error, c"Failed to decode tile\n");
                return false;
            }

            p_manager.emit(event::EventKind::Info, c"Tile has been decoded.\n");

            if !opj_j2k_update_image_data(
                p_j2k.m_tcd_storage.as_deref().unwrap(),
                p_j2k.m_output_image_storage.as_deref_mut().unwrap(),
            ) {
                return false;
            }

            let l_private_image =
                p_j2k.m_private_image_storage.as_deref().unwrap() as *const openjpeg::opj_image;
            if p_j2k.m_cp.tw == 1
                && p_j2k.m_cp.th == 1
                && !((*l_output_image).x0 == (*l_private_image).x0
                    && (*l_output_image).y0 == (*l_private_image).y0
                    && (*l_output_image).x1 == (*l_private_image).x1
                    && (*l_output_image).y1 == (*l_private_image).y1)
            {
            } else {
                let l_tcp = p_j2k.m_cp.tcps.add(l_current_tile_no as usize);
                (*l_tcp).m_data_storage.clear();
                (*l_tcp).m_data = core::ptr::null_mut();
                (*l_tcp).m_data_size = 0;
            }

            p_manager.emit(
                event::EventKind::Info,
                c"Image data has been updated with tile.\n\n",
            );

            if p_stream.remaining() == 0
                && p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_NEOC
            {
                break;
            }
            nr_tiles += 1;
            if nr_tiles == p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw) {
                break;
            }
            if p_j2k
                .m_specific_param
                .m_decoder
                .m_num_intersecting_tile_parts
                > 0
                && p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_idx_intersecting_tile_parts
                    == p_j2k
                        .m_specific_param
                        .m_decoder
                        .m_num_intersecting_tile_parts
            {
                let _ = p_stream.seek(end_pos + 2, p_manager);
                break;
            }
        }

        if !opj_j2k_are_all_used_components_decoded(p_j2k, p_manager) {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_setup_decoding` (openjpeg/src/lib/openjp2/j2k.c:12151).
pub fn opj_j2k_setup_decoding(p_j2k: &mut opj_j2k) {
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kDecodeTiles);
}

/// Original C function: `opj_j2k_decode_one_tile` (openjpeg/src/lib/openjp2/j2k.c:12170).
pub unsafe fn opj_j2k_decode_one_tile(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let l_tile_no_to_dec = p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec as u32;

        let cstr_index = p_j2k.cstr_index;
        if !(*cstr_index).tile_index.is_null() && !(*(*cstr_index).tile_index).tp_index.is_null() {
            let tile_index = (*cstr_index).tile_index.add(l_tile_no_to_dec as usize);
            if (*tile_index).nb_tps == 0 {
                if p_stream
                    .seek((*cstr_index).main_head_end + 2, p_manager)
                    .is_err()
                {
                    p_manager.emit(event::EventKind::Error, c"Problem with seek function\n");
                    return false;
                }
            } else {
                let sot_pos = (*(*tile_index).tp_index).start_pos;
                let l_marker;
                if p_stream.seek(sot_pos, p_manager).is_err() {
                    p_manager.emit(event::EventKind::Error, c"Problem with seek function\n");
                    return false;
                }
                if p_stream.read(
                    core::slice::from_raw_parts_mut(
                        p_j2k.m_specific_param.m_decoder.m_header_data,
                        2,
                    ),
                    p_manager,
                ) != Ok(2)
                {
                    p_manager.emit(event::EventKind::Error, c"Stream too short\n");
                    return false;
                }
                l_marker = cio::opj_read_bytes_be_buf(
                    core::slice::from_raw_parts(
                        p_j2k.m_specific_param.m_decoder.m_header_data as *const u8,
                        2,
                    ),
                    2,
                );
                if l_marker != J2K_MS_SOT {
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Did not get expected SOT marker\n",
                    );
                    return false;
                }
            }

            if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_EOC {
                p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
            }
        }

        let l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);
        let mut i = 0u32;
        while i < l_nb_tiles {
            (*p_j2k.m_cp.tcps.add(i as usize)).m_current_tile_part_number = -1;
            i += 1;
        }

        loop {
            let tile_header = match opj_j2k_read_tile_header(p_j2k, false, p_stream, p_manager) {
                Ok(tile_header) => tile_header,
                Err(()) => return false,
            };
            let l_current_tile_no = tile_header.tile_index;

            if !tile_header.should_go_on {
                break;
            }

            if !opj_j2k_decode_tile(p_j2k, l_current_tile_no, None, p_stream, p_manager) {
                return false;
            }
            p_manager.emit(event::EventKind::Info, c"Tile has been decoded.\n");

            if !opj_j2k_update_image_data(
                p_j2k.m_tcd_storage.as_deref().unwrap(),
                p_j2k.m_output_image_storage.as_deref_mut().unwrap(),
            ) {
                return false;
            }
            let l_tcp = p_j2k.m_cp.tcps.add(l_current_tile_no as usize);
            (*l_tcp).m_data_storage.clear();
            (*l_tcp).m_data = core::ptr::null_mut();
            (*l_tcp).m_data_size = 0;

            p_manager.emit(
                event::EventKind::Info,
                c"Image data has been updated with tile.\n\n",
            );

            if l_current_tile_no == l_tile_no_to_dec {
                if p_stream
                    .seek((*cstr_index).main_head_end + 2, p_manager)
                    .is_err()
                {
                    p_manager.emit(event::EventKind::Error, c"Problem with seek function\n");
                    return false;
                }
                break;
            } else {
                p_manager.emit(
                    event::EventKind::Warning,
                    c"Tile read, decoded and updated is not the desired one.\n",
                );
            }
        }

        if !opj_j2k_are_all_used_components_decoded(p_j2k, p_manager) {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_setup_decoding_tile` (openjpeg/src/lib/openjp2/j2k.c:12310).
pub fn opj_j2k_setup_decoding_tile(p_j2k: &mut opj_j2k) {
    p_j2k
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(J2kDecodeOneTile);
}

/// Original C function: `opj_j2k_move_data_from_codec_to_output_image` (openjpeg/src/lib/openjp2/j2k.c:12326).
pub unsafe fn opj_j2k_move_data_from_codec_to_output_image(
    p_j2k: &mut opj_j2k,
    p_image: &mut openjpeg::opj_image,
) -> bool {
    unsafe {
        let p_output_image =
            p_j2k.m_output_image_storage.as_deref_mut().unwrap() as *mut openjpeg::opj_image;
        let p_image = p_image as *mut openjpeg::opj_image;
        let numcomps_to_decode = p_j2k.m_specific_param.m_decoder.m_numcomps_to_decode;
        let comps_indices_to_decode = p_j2k.m_specific_param.m_decoder.m_comps_indices_to_decode;

        if numcomps_to_decode > 0 {
            let p_image_comps = (*p_image).comps;
            let output_comps = (*p_output_image).comps;
            let mut new_components = Vec::with_capacity(numcomps_to_decode as usize);

            let mut compno = 0;
            while compno < (*p_image).numcomps {
                let comp = p_image_comps.add(compno as usize);
                (*comp).data = core::ptr::null_mut();
                (*comp).data_storage.clear();
                compno += 1;
            }

            compno = 0;
            while compno < numcomps_to_decode {
                let src_compno = *comps_indices_to_decode.add(compno as usize);
                let src_comp = output_comps.add(src_compno as usize);
                let mut dst_comp = (*src_comp).clone();
                dst_comp.resno_decoded = (*src_comp).resno_decoded;
                dst_comp.data_storage = core::mem::take(&mut (*src_comp).data_storage);
                dst_comp.data = if dst_comp.data_storage.is_empty() {
                    (*src_comp).data
                } else {
                    dst_comp.data_storage.as_mut_ptr()
                };
                (*src_comp).data = core::ptr::null_mut();
                new_components.push(dst_comp);
                compno += 1;
            }

            compno = 0;
            while compno < (*p_image).numcomps {
                let comp = output_comps.add(compno as usize);
                debug_assert!((*comp).data.is_null());
                (*comp).data = core::ptr::null_mut();
                (*comp).data_storage.clear();
                compno += 1;
            }

            (*p_image).numcomps = numcomps_to_decode;
            (*p_image).comps_storage = new_components;
            (*p_image).comps = (*p_image).comps_storage.as_mut_ptr();
        } else {
            let p_image_comps = (*p_image).comps;
            let output_comps = (*p_output_image).comps;
            let mut compno = 0;
            while compno < (*p_image).numcomps {
                let dst_comp = p_image_comps.add(compno as usize);
                let src_comp = output_comps.add(compno as usize);
                (*dst_comp).resno_decoded = (*src_comp).resno_decoded;
                (*dst_comp).data_storage.clear();
                (*dst_comp).data_storage = core::mem::take(&mut (*src_comp).data_storage);
                (*dst_comp).data = if (*dst_comp).data_storage.is_empty() {
                    (*src_comp).data
                } else {
                    (*dst_comp).data_storage.as_mut_ptr()
                };
                (*src_comp).data = core::ptr::null_mut();
                compno += 1;
            }
        }

        true
    }
}

/// Original C function: `opj_j2k_decode` (openjpeg/src/lib/openjp2/j2k.c:12386).
pub unsafe fn opj_j2k_decode(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let p_image = p_image as *mut openjpeg::opj_image;

        if p_j2k.m_cp.m_specific_param.m_dec.m_reduce > 0
            && p_j2k.m_private_image_storage.is_some()
            && p_j2k.m_private_image_storage.as_deref().unwrap().numcomps > 0
            && !p_j2k
                .m_private_image_storage
                .as_deref()
                .unwrap()
                .comps
                .is_null()
            && (*p_j2k.m_private_image_storage.as_deref().unwrap().comps).factor
                == p_j2k.m_cp.m_specific_param.m_dec.m_reduce
            && (*p_image).numcomps > 0
            && !(*p_image).comps.is_null()
            && (*(*p_image).comps).factor == 0
            && (*(*p_image).comps).data.is_null()
        {
            let mut it_comp = 0;
            while it_comp < (*p_image).numcomps {
                (*(*p_image).comps.add(it_comp as usize)).factor =
                    p_j2k.m_cp.m_specific_param.m_dec.m_reduce;
                it_comp += 1;
            }
            if !opj_j2k_update_image_dimensions(&mut *p_image, p_manager) {
                return false;
            }
        }

        if p_j2k.m_output_image_storage.is_none() {
            p_j2k.m_output_image_storage = Some(image::opj_image_create0());
        }
        image::opj_copy_image_header(
            &*p_image,
            p_j2k.m_output_image_storage.as_deref_mut().unwrap(),
        );

        opj_j2k_setup_decoding(p_j2k);

        let mut procedure_list = p_j2k.m_procedure_list.take().unwrap();
        let procedure_result = opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        opj_j2k_move_data_from_codec_to_output_image(p_j2k, &mut *p_image)
    }
}

/// Original C function: `opj_j2k_get_tile` (openjpeg/src/lib/openjp2/j2k.c:12444).
pub unsafe fn opj_j2k_get_tile(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
    tile_index: u32,
) -> bool {
    unsafe {
        let private_image =
            p_j2k.m_private_image_storage.as_deref().unwrap() as *const openjpeg::opj_image;
        let p_image = p_image as *mut openjpeg::opj_image;

        if (*p_image).numcomps < (*private_image).numcomps {
            p_manager.emit(
                event::EventKind::Error,
                c"Image has less components than codestream.\n",
            );
            return false;
        }

        if tile_index >= p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th) {
            p_manager.emit(
                event::EventKind::Error,
                c"Tile index provided by the user is incorrect.\n",
            );
            return false;
        }

        let l_tile_x = tile_index % p_j2k.m_cp.tw;
        let l_tile_y = tile_index / p_j2k.m_cp.tw;

        (*p_image).x0 = l_tile_x
            .wrapping_mul(p_j2k.m_cp.tdx)
            .wrapping_add(p_j2k.m_cp.tx0);
        if (*p_image).x0 < (*private_image).x0 {
            (*p_image).x0 = (*private_image).x0;
        }
        (*p_image).x1 = l_tile_x
            .wrapping_add(1)
            .wrapping_mul(p_j2k.m_cp.tdx)
            .wrapping_add(p_j2k.m_cp.tx0);
        if (*p_image).x1 > (*private_image).x1 {
            (*p_image).x1 = (*private_image).x1;
        }

        (*p_image).y0 = l_tile_y
            .wrapping_mul(p_j2k.m_cp.tdy)
            .wrapping_add(p_j2k.m_cp.ty0);
        if (*p_image).y0 < (*private_image).y0 {
            (*p_image).y0 = (*private_image).y0;
        }
        (*p_image).y1 = l_tile_y
            .wrapping_add(1)
            .wrapping_mul(p_j2k.m_cp.tdy)
            .wrapping_add(p_j2k.m_cp.ty0);
        if (*p_image).y1 > (*private_image).y1 {
            (*p_image).y1 = (*private_image).y1;
        }

        let mut l_img_comp = (*p_image).comps;
        let private_comps = (*private_image).comps;
        let mut compno = 0;
        while compno < (*private_image).numcomps {
            (*l_img_comp).factor = (*private_comps.add(compno as usize)).factor;

            (*l_img_comp).x0 = (*p_image).x0.div_ceil((*l_img_comp).dx);
            (*l_img_comp).y0 = (*p_image).y0.div_ceil((*l_img_comp).dy);
            let l_comp_x1 = ((i64::from((*p_image).x1) + i64::from((*l_img_comp).dx) - 1)
                / i64::from((*l_img_comp).dx)) as i32;
            let l_comp_y1 = ((i64::from((*p_image).y1) + i64::from((*l_img_comp).dy) - 1)
                / i64::from((*l_img_comp).dy)) as i32;

            let scale = 1i64 << (*l_img_comp).factor;
            (*l_img_comp).w = (((i64::from(l_comp_x1) + scale - 1) / scale) as i32
                - ((i64::from((*l_img_comp).x0) + scale - 1) / scale) as i32)
                as u32;
            (*l_img_comp).h = (((i64::from(l_comp_y1) + scale - 1) / scale) as i32
                - ((i64::from((*l_img_comp).y0) + scale - 1) / scale) as i32)
                as u32;

            l_img_comp = l_img_comp.add(1);
            compno += 1;
        }

        if (*p_image).numcomps > (*private_image).numcomps {
            compno = (*private_image).numcomps;
            while compno < (*p_image).numcomps {
                let comp = (*p_image).comps.add(compno as usize);
                (*comp).data = core::ptr::null_mut();
                (*comp).data_storage.clear();
                compno += 1;
            }
            (*p_image).numcomps = (*private_image).numcomps;
        }

        p_j2k.m_output_image_storage = Some(image::opj_image_create0());
        image::opj_copy_image_header(
            &*p_image,
            p_j2k.m_output_image_storage.as_deref_mut().unwrap(),
        );

        p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec = tile_index as i32;

        opj_j2k_setup_decoding_tile(p_j2k);

        let mut procedure_list = p_j2k.m_procedure_list.take().unwrap();
        let procedure_result = opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        opj_j2k_move_data_from_codec_to_output_image(p_j2k, &mut *p_image)
    }
}

/// Original C function: `opj_j2k_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/j2k.c:12557).
pub unsafe fn opj_j2k_set_decoded_resolution_factor(
    p_j2k: &mut opj_j2k,
    res_factor: u32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        p_j2k.m_cp.m_specific_param.m_dec.m_reduce = res_factor;

        if p_j2k.m_private_image_storage.is_some()
            && !p_j2k
                .m_private_image_storage
                .as_deref()
                .unwrap()
                .comps
                .is_null()
            && p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref()
                .is_some_and(|tcp| !tcp.tccps.is_null())
        {
            let l_image =
                p_j2k.m_private_image_storage.as_deref_mut().unwrap() as *mut openjpeg::opj_image;
            let l_default_tcp = p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref()
                .unwrap() as *const opj_tcp as *mut opj_tcp;
            let l_tccps = (*l_default_tcp).tccps;
            let l_comps = (*l_image).comps;

            for it_comp in 0..(*l_image).numcomps {
                let max_res = (*l_tccps.add(it_comp as usize)).numresolutions;
                if res_factor >= max_res {
                    p_manager.emit(
                    event::EventKind::Error,
                    c"Resolution factor is greater than the maximum resolution in the component.\n",
                );
                    return false;
                }
                (*l_comps.add(it_comp as usize)).factor = res_factor;
            }
            return true;
        }

        false
    }
}

/// Original C function: `opj_j2k_encoder_set_extra_options` (openjpeg/src/lib/openjp2/j2k.c:12590).
pub unsafe fn opj_j2k_encoder_set_extra_options(
    p_j2k: &mut opj_j2k,
    p_options: &[&CStr],
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        if p_options.is_empty() {
            return true;
        }

        for option in p_options {
            let option_bytes = option.to_bytes();

            if option_bytes.starts_with(b"PLT=") {
                if option_bytes == b"PLT=YES" {
                    p_j2k.m_specific_param.m_encoder.m_plt = true;
                } else if option_bytes == b"PLT=NO" {
                    p_j2k.m_specific_param.m_encoder.m_plt = false;
                } else {
                    p_manager.emit(event::EventKind::Error, c"Invalid value for option.\n");
                    return false;
                }
            } else if option_bytes.starts_with(b"TLM=") {
                if option_bytes == b"TLM=YES" {
                    p_j2k.m_specific_param.m_encoder.m_tlm = true;
                } else if option_bytes == b"TLM=NO" {
                    p_j2k.m_specific_param.m_encoder.m_tlm = false;
                } else {
                    p_manager.emit(event::EventKind::Error, c"Invalid value for option.\n");
                    return false;
                }
            } else if option_bytes.starts_with(b"GUARD_BITS=") {
                let mut idx = b"GUARD_BITS=".len();
                while idx < option_bytes.len() && option_bytes[idx].is_ascii_whitespace() {
                    idx += 1;
                }
                let mut sign = 1i32;
                if idx < option_bytes.len()
                    && (option_bytes[idx] == b'+' || option_bytes[idx] == b'-')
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
                    p_manager.emit(
                        event::EventKind::Error,
                        c"Invalid value for option. Should be in [0,7]\n",
                    );
                    return false;
                }

                let cp = &mut p_j2k.m_cp as *mut opj_cp;
                for tileno in 0..((*cp).tw * (*cp).th) {
                    let tcp = (*cp).tcps.add(tileno as usize);
                    for i in 0..p_j2k.m_specific_param.m_encoder.m_nb_comps {
                        let tccp = (*tcp).tccps.add(i as usize);
                        (*tccp).numgbits = numgbits as u32;
                    }
                }
            } else {
                p_manager.emit(event::EventKind::Error, c"Invalid option.\n");
                return false;
            }
        }

        true
    }
}

/// Original C function: `opj_j2k_encode` (openjpeg/src/lib/openjp2/j2k.c:12653).
pub unsafe fn opj_j2k_encode(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let mut l_max_tile_size = 0usize;
        let mut l_current_data_storage = Vec::<u8>::new();
        let mut l_reuse_data = 0;

        let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
        if l_nb_tiles == 1 {
            l_reuse_data = 1;
        }

        let mut i = 0;
        while i < l_nb_tiles {
            if !opj_j2k_pre_write_tile(p_j2k, i, p_stream, p_manager) {
                return false;
            }

            {
                let p_tcd = p_j2k.m_tcd_storage.as_deref_mut().unwrap();
                let mut j = 0;
                while j < (*p_tcd.image).numcomps {
                    let l_tilec = (*(*p_tcd.tcd_image).tiles)
                        .comps
                        .as_mut_ptr()
                        .add(j as usize);
                    if l_reuse_data != 0 {
                        let l_img_comp = (*p_tcd.image).comps.add(j as usize);
                        (*l_tilec).data = (*l_img_comp).data;
                        (*l_tilec).owns_data = false;
                    } else {
                        tcd::opj_alloc_tile_component_data(&mut *l_tilec);
                    }
                    j += 1;
                }

                let l_current_tile_size = tcd::opj_tcd_get_encoder_input_buffer_size(p_tcd);
                if l_reuse_data == 0 {
                    if l_current_tile_size > l_max_tile_size {
                        l_current_data_storage.resize(l_current_tile_size, 0);
                        l_max_tile_size = l_current_tile_size;
                    }
                    if l_current_data_storage.is_empty() && l_current_tile_size != 0 {
                        debug_assert!(false);
                        return false;
                    }

                    opj_j2k_get_tile_data(
                        p_tcd,
                        &mut l_current_data_storage[..l_current_tile_size],
                    );

                    if tcd::opj_tcd_copy_tile_data(
                        p_tcd,
                        &l_current_data_storage[..l_current_tile_size],
                    )
                    .is_err()
                    {
                        p_manager.emit(
                            event::EventKind::Error,
                            c"Size mismatch between tile data and sent data.",
                        );
                        return false;
                    }
                }
            }

            if !opj_j2k_post_write_tile(p_j2k, p_stream, p_manager) {
                return false;
            }
            i += 1;
        }

        true
    }
}

/// Original C function: `opj_j2k_end_compress` (openjpeg/src/lib/openjp2/j2k.c:12761).
pub unsafe fn opj_j2k_end_compress(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        opj_j2k_setup_end_compress(p_j2k);

        let mut procedure_list = p_j2k.m_procedure_list.take().unwrap();
        let procedure_result = opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_start_compress` (openjpeg/src/lib/openjp2/j2k.c:12777).
pub unsafe fn opj_j2k_start_compress(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let p_image = p_image as *mut openjpeg::opj_image;

        p_j2k.m_private_image_storage = Some(image::opj_image_create0());
        image::opj_copy_image_header(
            &*p_image,
            p_j2k.m_private_image_storage.as_deref_mut().unwrap(),
        );

        if !(*p_image).comps.is_null() {
            let image_comps = (*p_image).comps;
            let private_comps = p_j2k.m_private_image_storage.as_deref_mut().unwrap().comps;
            for it_comp in 0..(*p_image).numcomps {
                let image_comp = image_comps.add(it_comp as usize);
                if !(*image_comp).data.is_null() {
                    (*private_comps.add(it_comp as usize)).data = (*image_comp).data;
                    (*image_comp).data = core::ptr::null_mut();
                }
            }
        }

        opj_j2k_setup_encoding_validation(p_j2k);

        // Leave an empty placeholder (not None) so validators that inspect the list
        // fields during execution still see `Some` (see opj_j2k_read_header).
        let mut validation_list = core::mem::replace(
            &mut p_j2k.m_validation_list,
            Some(function_list::ProcedureList::default()),
        )
        .unwrap();
        let validation_result = opj_j2k_exec(p_j2k, &mut validation_list, p_stream, p_manager);
        p_j2k.m_validation_list = Some(validation_list);
        if validation_result.is_err() {
            return false;
        }

        opj_j2k_setup_header_writing(p_j2k);

        let mut procedure_list = core::mem::replace(
            &mut p_j2k.m_procedure_list,
            Some(function_list::ProcedureList::default()),
        )
        .unwrap();
        let procedure_result = opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_pre_write_tile` (openjpeg/src/lib/openjp2/j2k.c:12829).
pub unsafe fn opj_j2k_pre_write_tile(
    p_j2k: &mut opj_j2k,
    p_tile_index: u32,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let _ = p_stream;

        if p_tile_index != p_j2k.m_current_tile_number {
            p_manager.emit(
                event::EventKind::Error,
                c"The given tile index does not match.",
            );
            return false;
        }

        p_manager.emit(event::EventKind::Info, c"tile number\n");

        p_j2k.m_specific_param.m_encoder.m_current_tile_part_number = 0;
        let p_tcd = p_j2k.m_tcd_storage.as_deref_mut().unwrap();
        p_tcd.cur_totnum_tp = (*p_j2k.m_cp.tcps.add(p_tile_index as usize)).m_nb_tile_parts;
        p_j2k
            .m_specific_param
            .m_encoder
            .m_current_poc_tile_part_number = 0;

        if !tcd::opj_tcd_init_encode_tile(p_tcd, p_j2k.m_current_tile_number, p_manager) {
            return false;
        }

        true
    }
}

/// Original C function: `opj_get_tile_dimensions` (openjpeg/src/lib/openjp2/j2k.c:12856).
pub unsafe fn opj_get_tile_dimensions(
    l_image: &openjpeg::opj_image,
    l_tilec: &tcd::opj_tcd_tilecomp,
    l_img_comp: &openjpeg::opj_image_comp,
) -> TileDimensions {
    let mut size_comp = l_img_comp.prec >> 3;
    let l_remaining = l_img_comp.prec & 7;
    if l_remaining != 0 {
        size_comp = size_comp.wrapping_add(1);
    }

    if size_comp == 3 {
        size_comp = 4;
    }

    let width = (l_tilec.x1 - l_tilec.x0) as u32;
    let height = (l_tilec.y1 - l_tilec.y0) as u32;
    let offset_x = l_image.x0.div_ceil(l_img_comp.dx);
    let offset_y = l_image.y0.div_ceil(l_img_comp.dy);
    let image_width = (l_image.x1 - l_image.x0).div_ceil(l_img_comp.dx);
    let stride = image_width.wrapping_sub(width);
    let tile_offset = (l_tilec.x0 as u32).wrapping_sub(offset_x).wrapping_add(
        (l_tilec.y0 as u32)
            .wrapping_sub(offset_y)
            .wrapping_mul(image_width),
    );

    TileDimensions {
        size_comp,
        width,
        height,
        offset_x,
        offset_y,
        image_width,
        stride,
        tile_offset,
    }
}

/// Original C function: `opj_j2k_get_tile_data` (openjpeg/src/lib/openjp2/j2k.c:12889).
pub unsafe fn opj_j2k_get_tile_data(p_tcd: &mut tcd::opj_tcd, p_data: &mut [u8]) {
    unsafe {
        let mut p_data = p_data.as_mut_ptr();
        let mut i = 0;

        while i < (*p_tcd.image).numcomps {
            let l_image = p_tcd.image;
            let l_tilec = (*(*(p_tcd.tcd_image)).tiles)
                .comps
                .as_mut_ptr()
                .add(i as usize);
            let l_img_comp = (*l_image).comps.add(i as usize);

            let dimensions = opj_get_tile_dimensions(&*l_image, &*l_tilec, &*l_img_comp);

            let mut l_src_ptr = (*l_img_comp).data.add(dimensions.tile_offset as usize);

            match dimensions.size_comp {
                1 => {
                    let mut l_dest_ptr = p_data as *mut i8;
                    let mut j = 0;
                    if (*l_img_comp).sgnd != 0 {
                        while j < dimensions.height {
                            let mut k = 0;
                            while k < dimensions.width {
                                *l_dest_ptr = *l_src_ptr as i8;
                                l_dest_ptr = l_dest_ptr.add(1);
                                l_src_ptr = l_src_ptr.add(1);
                                k += 1;
                            }
                            l_src_ptr = l_src_ptr.add(dimensions.stride as usize);
                            j += 1;
                        }
                    } else {
                        while j < dimensions.height {
                            let mut k = 0;
                            while k < dimensions.width {
                                *l_dest_ptr = (*l_src_ptr & 0xff) as i8;
                                l_dest_ptr = l_dest_ptr.add(1);
                                l_src_ptr = l_src_ptr.add(1);
                                k += 1;
                            }
                            l_src_ptr = l_src_ptr.add(dimensions.stride as usize);
                            j += 1;
                        }
                    }
                    p_data = l_dest_ptr as *mut u8;
                }
                2 => {
                    let mut l_dest_ptr = p_data as *mut i16;
                    let mut j = 0;
                    if (*l_img_comp).sgnd != 0 {
                        while j < dimensions.height {
                            let mut k = 0;
                            while k < dimensions.width {
                                *l_dest_ptr = *l_src_ptr as i16;
                                l_dest_ptr = l_dest_ptr.add(1);
                                l_src_ptr = l_src_ptr.add(1);
                                k += 1;
                            }
                            l_src_ptr = l_src_ptr.add(dimensions.stride as usize);
                            j += 1;
                        }
                    } else {
                        while j < dimensions.height {
                            let mut k = 0;
                            while k < dimensions.width {
                                *l_dest_ptr = (*l_src_ptr & 0xffff) as i16;
                                l_dest_ptr = l_dest_ptr.add(1);
                                l_src_ptr = l_src_ptr.add(1);
                                k += 1;
                            }
                            l_src_ptr = l_src_ptr.add(dimensions.stride as usize);
                            j += 1;
                        }
                    }
                    p_data = l_dest_ptr as *mut u8;
                }
                4 => {
                    let mut l_dest_ptr = p_data as *mut i32;
                    let mut j = 0;
                    while j < dimensions.height {
                        let mut k = 0;
                        while k < dimensions.width {
                            *l_dest_ptr = *l_src_ptr;
                            l_dest_ptr = l_dest_ptr.add(1);
                            l_src_ptr = l_src_ptr.add(1);
                            k += 1;
                        }
                        l_src_ptr = l_src_ptr.add(dimensions.stride as usize);
                        j += 1;
                    }
                    p_data = l_dest_ptr as *mut u8;
                }
                _ => {}
            }

            i += 1;
        }
    }
}

/// Original C function: `opj_j2k_post_write_tile` (openjpeg/src/lib/openjp2/j2k.c:12978).
pub unsafe fn opj_j2k_post_write_tile(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        debug_assert!(!p_j2k
            .m_specific_param
            .m_encoder
            .m_encoded_tile_data
            .is_null());

        let l_tile_size = p_j2k.m_specific_param.m_encoder.m_encoded_tile_size;
        let encoded_tile = core::slice::from_raw_parts_mut(
            p_j2k.m_specific_param.m_encoder.m_encoded_tile_data,
            l_tile_size as usize,
        );
        let mut l_available_data = l_tile_size as usize;

        let mut l_nb_bytes_written =
            match opj_j2k_write_first_tile_part(p_j2k, encoded_tile, p_stream, p_manager) {
                Ok(bytes_written) => bytes_written,
                Err(_) => return false,
            } as usize;
        l_available_data = l_available_data.wrapping_sub(l_nb_bytes_written);

        l_nb_bytes_written = match opj_j2k_write_all_tile_parts(
            p_j2k,
            &mut encoded_tile[l_nb_bytes_written..],
            p_stream,
            p_manager,
        ) {
            Ok(bytes_written) => bytes_written,
            Err(_) => return false,
        } as usize;

        l_available_data = l_available_data.wrapping_sub(l_nb_bytes_written);
        l_nb_bytes_written = l_tile_size as usize - l_available_data;

        if p_stream.write(&encoded_tile[..l_nb_bytes_written], p_manager) != Ok(l_nb_bytes_written)
        {
            return false;
        }

        p_j2k.m_current_tile_number = p_j2k.m_current_tile_number.wrapping_add(1);

        true
    }
}

/// Original C function: `opj_j2k_setup_end_compress` (openjpeg/src/lib/openjp2/j2k.c:13022).
pub fn opj_j2k_setup_end_compress(p_j2k: &mut opj_j2k) {
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteEoc);

    if p_j2k.m_specific_param.m_encoder.m_tlm {
        p_j2k
            .m_procedure_list
            .as_mut()
            .unwrap()
            .add(J2kWriteUpdatedTlm);
    }

    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteEpc);
}

/// Original C function: `opj_j2k_setup_encoding_validation` (openjpeg/src/lib/openjp2/j2k.c:13057).
pub fn opj_j2k_setup_encoding_validation(p_j2k: &mut opj_j2k) {
    p_j2k
        .m_validation_list
        .as_mut()
        .unwrap()
        .add(J2kBuildEncoder);
    p_j2k
        .m_validation_list
        .as_mut()
        .unwrap()
        .add(J2kEncodingValidation);
    p_j2k
        .m_validation_list
        .as_mut()
        .unwrap()
        .add(J2kMctValidation);
}

/// Original C function: `opj_j2k_setup_header_writing` (openjpeg/src/lib/openjp2/j2k.c:13082).
pub fn opj_j2k_setup_header_writing(p_j2k: &mut opj_j2k) {
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kInitInfo);
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteSoc);
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteSiz);
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteCod);
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteQcd);
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteAllCoc);
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteAllQcc);

    if p_j2k.m_specific_param.m_encoder.m_tlm {
        p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteTlm);

        if p_j2k.m_cp.rsiz == OPJ_PROFILE_CINEMA_4K {
            p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWritePoc);
        }
    }

    p_j2k
        .m_procedure_list
        .as_mut()
        .unwrap()
        .add(J2kWriteRegions);

    if !p_j2k.m_cp.comment.is_null() {
        p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteCom);
    }

    if (p_j2k.m_cp.rsiz & (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT))
        == (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT)
    {
        p_j2k
            .m_procedure_list
            .as_mut()
            .unwrap()
            .add(J2kWriteMctDataGroup);
    }

    if !p_j2k.cstr_index.is_null() {
        p_j2k
            .m_procedure_list
            .as_mut()
            .unwrap()
            .add(J2kGetEndHeader);
    }

    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kCreateTcd);
    p_j2k.m_procedure_list.as_mut().unwrap().add(J2kUpdateRates);
}

/// Original C function: `opj_j2k_write_first_tile_part` (openjpeg/src/lib/openjp2/j2k.c:13173).
pub unsafe fn opj_j2k_write_first_tile_part(
    p_j2k: &mut opj_j2k,
    p_data: &mut [u8],
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Result<u32, J2kTilePartError> {
    unsafe {
        let mut l_nb_bytes_written = 0u32;
        let mut data_offset = 0usize;

        p_j2k.m_tcd_storage.as_deref_mut().unwrap().cur_pino = 0;
        p_j2k
            .m_specific_param
            .m_encoder
            .m_current_poc_tile_part_number = 0;

        let mut l_current_nb_bytes_written = 0u32;
        if !opj_j2k_write_sot(
            p_j2k,
            &mut p_data[data_offset..],
            &mut l_current_nb_bytes_written,
            p_stream,
            p_manager,
        ) {
            return Err(J2kTilePartError::SotWriteFailed);
        }

        l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
        data_offset += l_current_nb_bytes_written as usize;

        if !(u32::from(p_j2k.m_cp.rsiz) >= u32::from(OPJ_PROFILE_CINEMA_2K)
            && u32::from(p_j2k.m_cp.rsiz) <= u32::from(OPJ_PROFILE_CINEMA_S4K))
        {
            let l_tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
            if (*l_tcp).poc {
                l_current_nb_bytes_written =
                    opj_j2k_write_poc_in_memory(p_j2k, &mut p_data[data_offset..]);
                l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
                data_offset += l_current_nb_bytes_written as usize;
            }
        }

        let mut tcd_storage = p_j2k.m_tcd_storage.take().unwrap();
        let write_sod_result = opj_j2k_write_sod(
            p_j2k,
            tcd_storage.as_mut(),
            &mut p_data[data_offset..],
            p_stream,
            p_manager,
        );
        p_j2k.m_tcd_storage = Some(tcd_storage);
        let l_current_nb_bytes_written = match write_sod_result {
            Ok(bytes_written) => bytes_written,
            Err(_) => return Err(J2kTilePartError::SodWriteFailed),
        };

        l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);

        cio::opj_write_bytes_be_buf(&mut p_data[6..], l_nb_bytes_written, 4);

        if p_j2k.m_specific_param.m_encoder.m_tlm {
            opj_j2k_update_tlm(p_j2k, l_nb_bytes_written);
        }

        Ok(l_nb_bytes_written)
    }
}

/// Original C function: `opj_j2k_write_all_tile_parts` (openjpeg/src/lib/openjp2/j2k.c:13258).
pub unsafe fn opj_j2k_write_all_tile_parts(
    p_j2k: &mut opj_j2k,
    p_data: &mut [u8],
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> Result<u32, J2kTilePartError> {
    unsafe {
        let l_tcp = p_j2k.m_cp.tcps.add(p_j2k.m_current_tile_number as usize);
        let mut l_nb_bytes_written = 0u32;
        let mut data_offset = 0usize;

        let mut tot_num_tp = opj_j2k_get_num_tp(&mut p_j2k.m_cp, 0, p_j2k.m_current_tile_number);

        p_j2k.m_specific_param.m_encoder.m_current_tile_part_number = p_j2k
            .m_specific_param
            .m_encoder
            .m_current_tile_part_number
            .wrapping_add(1);

        let mut tilepartno = 1u32;
        while tilepartno < tot_num_tp {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_current_poc_tile_part_number = tilepartno;
            let mut l_current_nb_bytes_written = 0u32;
            let mut l_part_tile_size = 0u32;
            let l_begin_data = data_offset;

            if !opj_j2k_write_sot(
                p_j2k,
                &mut p_data[data_offset..],
                &mut l_current_nb_bytes_written,
                p_stream,
                p_manager,
            ) {
                return Err(J2kTilePartError::SotWriteFailed);
            }

            l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
            data_offset += l_current_nb_bytes_written as usize;
            l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

            let mut tcd_storage = p_j2k.m_tcd_storage.take().unwrap();
            let write_sod_result = opj_j2k_write_sod(
                p_j2k,
                tcd_storage.as_mut(),
                &mut p_data[data_offset..],
                p_stream,
                p_manager,
            );
            p_j2k.m_tcd_storage = Some(tcd_storage);
            let l_current_nb_bytes_written = match write_sod_result {
                Ok(bytes_written) => bytes_written,
                Err(_) => return Err(J2kTilePartError::SodWriteFailed),
            };

            data_offset += l_current_nb_bytes_written as usize;
            l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
            l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

            cio::opj_write_bytes_be_buf(&mut p_data[l_begin_data + 6..], l_part_tile_size, 4);

            if p_j2k.m_specific_param.m_encoder.m_tlm {
                opj_j2k_update_tlm(p_j2k, l_part_tile_size);
            }

            p_j2k.m_specific_param.m_encoder.m_current_tile_part_number = p_j2k
                .m_specific_param
                .m_encoder
                .m_current_tile_part_number
                .wrapping_add(1);
            tilepartno = tilepartno.wrapping_add(1);
        }

        let mut pino = 1u32;
        while pino <= (*l_tcp).numpocs {
            p_j2k.m_tcd_storage.as_deref_mut().unwrap().cur_pino = pino;

            tot_num_tp = opj_j2k_get_num_tp(&mut p_j2k.m_cp, pino, p_j2k.m_current_tile_number);
            tilepartno = 0;
            while tilepartno < tot_num_tp {
                p_j2k
                    .m_specific_param
                    .m_encoder
                    .m_current_poc_tile_part_number = tilepartno;
                let mut l_current_nb_bytes_written = 0u32;
                let mut l_part_tile_size = 0u32;
                let l_begin_data = data_offset;

                if !opj_j2k_write_sot(
                    p_j2k,
                    &mut p_data[data_offset..],
                    &mut l_current_nb_bytes_written,
                    p_stream,
                    p_manager,
                ) {
                    return Err(J2kTilePartError::SotWriteFailed);
                }

                l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
                data_offset += l_current_nb_bytes_written as usize;
                l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

                let mut tcd_storage = p_j2k.m_tcd_storage.take().unwrap();
                let write_sod_result = opj_j2k_write_sod(
                    p_j2k,
                    tcd_storage.as_mut(),
                    &mut p_data[data_offset..],
                    p_stream,
                    p_manager,
                );
                p_j2k.m_tcd_storage = Some(tcd_storage);
                let l_current_nb_bytes_written = match write_sod_result {
                    Ok(bytes_written) => bytes_written,
                    Err(_) => return Err(J2kTilePartError::SodWriteFailed),
                };

                l_nb_bytes_written = l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
                data_offset += l_current_nb_bytes_written as usize;
                l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

                cio::opj_write_bytes_be_buf(&mut p_data[l_begin_data + 6..], l_part_tile_size, 4);

                if p_j2k.m_specific_param.m_encoder.m_tlm {
                    opj_j2k_update_tlm(p_j2k, l_part_tile_size);
                }

                p_j2k.m_specific_param.m_encoder.m_current_tile_part_number = p_j2k
                    .m_specific_param
                    .m_encoder
                    .m_current_tile_part_number
                    .wrapping_add(1);
                tilepartno = tilepartno.wrapping_add(1);
            }

            pino = pino.wrapping_add(1);
        }

        Ok(l_nb_bytes_written)
    }
}

/// Original C function: `opj_j2k_write_updated_tlm` (openjpeg/src/lib/openjp2/j2k.c:13380).
pub unsafe fn opj_j2k_write_updated_tlm(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let size_per_tile_part = if p_j2k.m_specific_param.m_encoder.m_ttlmi_is_byte {
        5usize
    } else {
        6usize
    };
    let l_tlm_size =
        size_per_tile_part * p_j2k.m_specific_param.m_encoder.m_total_tile_parts as usize;
    let l_tlm_position = 6 + p_j2k.m_specific_param.m_encoder.m_tlm_start;
    let l_current_position = p_stream.tell();

    if p_stream.seek(l_tlm_position, p_manager).is_err() {
        return false;
    }

    if p_stream.write(
        &p_j2k.m_specific_param.m_encoder.m_tlm_sot_offsets_storage[..l_tlm_size],
        p_manager,
    ) != Ok(l_tlm_size)
    {
        return false;
    }

    if p_stream.seek(l_current_position, p_manager).is_err() {
        return false;
    }

    true
}

/// Original C function: `opj_j2k_init_info` (openjpeg/src/lib/openjp2/j2k.c:13473).
pub unsafe fn opj_j2k_init_info(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let _ = p_stream;

        opj_j2k_calculate_tp(
            &mut p_j2k.m_cp,
            &mut p_j2k.m_specific_param.m_encoder.m_total_tile_parts,
            p_j2k.m_private_image_storage.as_deref().unwrap(),
        )
    }
}

/// Original C function: `opj_j2k_create_tcd` (openjpeg/src/lib/openjp2/j2k.c:13538).
pub unsafe fn opj_j2k_create_tcd(
    p_j2k: &mut opj_j2k,
    p_stream: &mut dyn cio::CodecStream,
    _p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        let _ = p_stream;
        let opj_j2k {
            m_tcd_storage,
            m_private_image_storage,
            m_cp,
            m_tp,
            ..
        } = p_j2k;

        *m_tcd_storage = Some(tcd::opj_tcd_create(false));

        tcd::opj_tcd_init(
            m_tcd_storage.as_deref_mut().unwrap(),
            m_private_image_storage.as_deref_mut().unwrap(),
            m_cp,
            m_tp.as_deref_mut(),
        );

        true
    }
}

/// Original C function: `opj_j2k_write_tile` (openjpeg/src/lib/openjp2/j2k.c:13567).
pub unsafe fn opj_j2k_write_tile(
    p_j2k: &mut opj_j2k,
    p_tile_index: u32,
    p_data: &[u8],
    p_stream: &mut dyn cio::CodecStream,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    unsafe {
        if !opj_j2k_pre_write_tile(p_j2k, p_tile_index, p_stream, p_manager) {
            p_manager.emit(
                event::EventKind::Error,
                c"Error while opj_j2k_pre_write_tile with tile index\n",
            );
            return false;
        }

        let p_tcd = p_j2k.m_tcd_storage.as_deref_mut().unwrap();
        let mut j = 0;
        while j < (*p_tcd.image).numcomps {
            let l_tilec = (*(*p_tcd.tcd_image).tiles)
                .comps
                .as_mut_ptr()
                .add(j as usize);
            tcd::opj_alloc_tile_component_data(&mut *l_tilec);
            j += 1;
        }

        if tcd::opj_tcd_copy_tile_data(p_tcd, p_data).is_err() {
            p_manager.emit(
                event::EventKind::Error,
                c"Size mismatch between tile data and sent data.",
            );
            return false;
        }

        if !opj_j2k_post_write_tile(p_j2k, p_stream, p_manager) {
            p_manager.emit(
                event::EventKind::Error,
                c"Error while opj_j2k_post_write_tile with tile index\n",
            );
            return false;
        }

        true
    }
}
