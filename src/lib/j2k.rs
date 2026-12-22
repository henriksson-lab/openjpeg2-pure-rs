//! JPEG 2000 codestream (`.j2k`) marker reader/writer and decode/encode orchestration.
//!
//! Translated from the OpenJPEG core module `j2k`.

use super::{cio, dwt, event, function_list, image, invert, mct, openjpeg, p2wave, part2, pi, tcd, thread};
use openjpeg::opj_prog_order::{Cprl, Lrcp, Pcrl, Rlcp, Rpcl, Unknown};
use std::io::{Read, Seek, SeekFrom, Write};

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
const J2K_MS_DCO: u32 = 0xff70;
const J2K_MS_VMS: u32 = 0xff71;
const J2K_MS_NLT: u32 = 0xff76;
const J2K_MS_QPD: u32 = 0xff5a;
const J2K_MS_QPC: u32 = 0xff5b;
const J2K_MS_CAP: u32 = 0xff50;
// T.801 (Part 2) wavelet markers, A.3.3 to A.3.5.
const J2K_MS_DFS: u32 = 0xff72;
const J2K_MS_ADS: u32 = 0xff73;
const J2K_MS_ATK: u32 = 0xff79;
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
const J2K_CCP_CBLKSTY_HT: u32 = 0x40;
const J2K_CCP_CBLKSTY_HTMIXED: u32 = 0x80;
/// Rsiz bit 14: HTJ2K codestream (ITU-T T.814 A.2).
const OPJ_PROFILE_PART15: u16 = 0x4000;
const J2K_CCP_QNTSTY_NOQNT: u32 = 0;
const J2K_CCP_QNTSTY_SIQNT: u32 = 1;
const OPJ_J2K_MAXRLVLS: u32 = 33;
const OPJ_J2K_MAXBANDS: u32 = 97;
const OPJ_J2K_DEFAULT_HEADER_SIZE: usize = 1000;
const J2K_MAX_POCS: u32 = 32;
/// Decoder bound on a tile's progression order changes (main header or the
/// tile's own tile-part headers): 65,535, about seven maximal POC segments.
/// Each change costs one packet iterator, counted in the `max_memory`
/// estimate.
const OPJ_J2K_MAX_POCS_PER_TILE: u32 = 65_535;
/// Upper bound on (number of tiles x number of components) accepted from a
/// SIZ marker; see `opj_j2k_read_siz`.
const OPJ_J2K_MAX_TILE_COMPONENTS: u64 = 1 << 22;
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
    pub enum_prog: openjpeg::opj_prog_order,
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

/// Reader callback for a bounded marker payload (`None` for delimiter/unknown
/// markers that carry no in-header segment to parse).
type MarkerReaderFn = fn(&mut opj_j2k, &mut [u8], &mut dyn event::EventReporter) -> i32;
type MarkerReader = Option<MarkerReaderFn>;

#[derive(Clone, Copy, Debug, Default)]
/// Decoder marker dispatch entry: the marker id, the decoder states in which it
/// is valid, and its reader callback. Produced by [`opj_j2k_get_marker_handler`].
struct MarkerHandler {
    id: u32,
    states: u32,
    handler: MarkerReader,
}

#[derive(Clone, Copy, Debug, Default)]
/// Quantization exponent/mantissa pair for one subband.
pub struct opj_stepsize {
    pub expn: i32,
    pub mant: i32,
}

/// The progression-order records of a tile, allocated on first write. C
/// embeds a fixed 32-entry array (4.5 KB) in every tile's parameters and
/// rejects more than 31 changes; most tiles never use it, a header may declare
/// 65,535 tiles, and ISO/IEC 15444-1 A.6.6 bounds the count only by the
/// marker length (and allows a POC in every tile-part header). The table
/// reports at least `J2K_MAX_POCS` entries (the encoder's limit); reads past
/// the stored records see default records, and writes grow it (callers
/// reserve with [`PocTable::try_reserve_total`] first).
#[derive(Clone, Debug, Default)]
pub struct PocTable(Vec<openjpeg::opj_poc>);

static DEFAULT_POC: openjpeg::opj_poc = openjpeg::opj_poc {
    resno0: 0,
    compno0: 0,
    layno1: 0,
    resno1: 0,
    compno1: 0,
    layno0: 0,
    precno0: 0,
    precno1: 0,
    prg1: openjpeg::opj_prog_order::Lrcp,
    prg: openjpeg::opj_prog_order::Lrcp,
    progorder: [0; 5],
    tile: 0,
    tx0: 0,
    tx1: 0,
    ty0: 0,
    ty1: 0,
    lay_s: 0,
    res_s: 0,
    comp_s: 0,
    prc_s: 0,
    lay_e: 0,
    res_e: 0,
    comp_e: 0,
    prc_e: 0,
    tx_s: 0,
    tx_e: 0,
    ty_s: 0,
    ty_e: 0,
    dx: 0,
    dy: 0,
    lay_t: 0,
    res_t: 0,
    comp_t: 0,
    prc_t: 0,
    tx0_t: 0,
    ty0_t: 0,
};

impl PocTable {
    pub fn len(&self) -> usize {
        self.0.len().max(J2K_MAX_POCS as usize)
    }
    pub fn get(&self, i: usize) -> Option<&openjpeg::opj_poc> {
        (i < self.len()).then(|| &self[i])
    }
    /// Make room for `total` records without aborting on allocation
    /// failure (the count comes from the codestream).
    pub fn try_reserve_total(&mut self, total: usize) -> bool {
        total <= self.0.len() || self.0.try_reserve_exact(total - self.0.len()).is_ok()
    }
}

impl core::ops::Index<usize> for PocTable {
    type Output = openjpeg::opj_poc;
    fn index(&self, i: usize) -> &openjpeg::opj_poc {
        match self.0.get(i) {
            Some(p) => p,
            None => {
                assert!(i < self.len(), "POC index {i} out of range");
                &DEFAULT_POC
            }
        }
    }
}

impl core::ops::IndexMut<usize> for PocTable {
    fn index_mut(&mut self, i: usize) -> &mut openjpeg::opj_poc {
        if i >= self.0.len() {
            // The first write creates the C table size at once, as the fixed
            // array did; larger tables grow to exactly what is written.
            let n = (i + 1).max(J2K_MAX_POCS as usize);
            self.0.resize(n, openjpeg::opj_poc::default());
        }
        &mut self.0[i]
    }
}

#[derive(Debug)]
/// Tile-component coding parameters for one component of one tile.
pub struct opj_tccp {
    pub csty: u32,
    pub numresolutions: u32,
    pub cblkw: u32,
    pub cblkh: u32,
    pub cblksty: u32,
    pub qmfbid: u32,
    pub qntsty: u32,
    // KEPT: aliases stepsizes_storage, but is read cross-module (tcd.rs, dwt.rs)
    // via the raw pointer; removing it would need changes outside j2k.rs.
    pub stepsizes: *mut opj_stepsize,
    pub stepsizes_storage: Vec<opj_stepsize>,
    pub numgbits: u32,
    pub roishift: i32,
    // KEPT: read cross-module (tcd.rs) via the raw pointer.
    pub prcw: *mut u32,
    pub prcw_storage: Vec<u32>,
    // KEPT: read cross-module (tcd.rs) via the raw pointer.
    pub prch: *mut u32,
    pub prch_storage: Vec<u32>,
    pub m_dc_level_shift: i32,
    /// Part 2 decomposition (DFS) and transformation kernel (ATK).
    pub p2: p2wave::Part2Tccp,
    /// T.801 extended quantization (deadzone, TCQ), None for Part 1 styles.
    pub p2q: Option<Box<part2::QuantExt>>,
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
            p2: p2wave::Part2Tccp::default(),
            p2q: None,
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
            p2: self.p2.clone(),
            p2q: self.p2q.clone(),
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
    pub m_element_type: u8,
    pub m_array_type: u8,
    pub m_index: u32,
    // KEPT: MCT payload pointer; referenced through raw pointers held in
    // mcc-record decorrelation/offset arrays and read during encode.
    pub m_data: *mut u8,
    pub m_data_storage: Vec<u8>,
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
    pub m_index: u32,
    pub m_nb_comps: u32,
    /// Index into the owning tcp's `m_mct_records_storage` (was a raw pointer
    /// into that array in C).
    pub m_decorrelation_array: Option<u32>,
    /// Index into the owning tcp's `m_mct_records_storage`.
    pub m_offset_array: Option<u32>,
    pub m_is_irreversible: bool,
}

#[derive(Clone, Copy, Debug, Default)]
/// Packed packet-header marker data for PPM/PPT marker handling.
pub struct opj_ppx_struct {
    // KEPT: points INTO the parent's ppm/ppt_marker_data_storage (Vec<Vec<u8>>);
    // it has no _storage sibling of its own.
    pub m_data: *mut u8,
    pub m_data_size: u32,
}

#[derive(Debug)]
/// Tile coding parameters shared by encoder and decoder paths.
pub struct opj_tcp {
    pub csty: u32,
    pub prg: openjpeg::opj_prog_order,
    pub numlayers: u32,
    pub num_layers_to_decode: u32,
    pub mct: u32,
    pub rates: [f32; 100],
    pub numpocs: u32,
    pub pocs: PocTable,
    pub ppt_markers_count: u32,
    pub ppt_markers_storage: Vec<opj_ppx_struct>,
    pub ppt_marker_data_storage: Vec<Vec<u8>>,
    /// Read cursor (byte offset) into `ppt_buffer_storage`, advanced during
    /// decode (C: `ppt_data`).
    pub ppt_data_off: usize,
    /// Whether `opj_j2k_merge_ppt` already ran (C: `ppt_buffer != NULL`, even
    /// for an empty buffer) — a distinction an is_empty() check on the
    /// storage Vec cannot make.
    pub ppt_merged: bool,
    pub ppt_buffer_storage: Vec<u8>,
    pub ppt_data_size: u32,
    pub ppt_len: u32,
    pub distoratio: [f32; 100],
    // KEPT: read cross-module (t2.rs, pi.rs, tcd.rs, t1.rs) via the raw pointer.
    pub tccps: *mut opj_tccp,
    pub tccps_storage: Vec<opj_tccp>,
    pub m_current_tile_part_number: i32,
    pub m_nb_tile_parts: u32,
    // KEPT: decoded tile-data buffer; aliases m_data_storage but is handed off
    // by raw pointer to the tile decoder across module boundaries.
    pub m_data: *mut u8,
    pub m_data_storage: Vec<u8>,
    pub m_data_size: u32,
    // KEPT: read cross-module (tcd.rs, t1.rs) via the raw pointer.
    pub mct_norms: *mut f64,
    pub mct_norms_storage: Vec<f64>,
    // KEPT: read cross-module (tcd.rs) via the raw pointer.
    pub m_mct_decoding_matrix: *mut f32,
    pub m_mct_decoding_matrix_storage: Vec<f32>,
    // KEPT: read cross-module (tcd.rs) via the raw pointer.
    pub m_mct_coding_matrix: *mut f32,
    pub m_mct_coding_matrix_storage: Vec<f32>,
    pub m_mct_records_storage: Vec<opj_mct_data>,
    pub m_nb_mct_records: u32,
    pub m_nb_max_mct_records: u32,
    pub m_mcc_records_storage: Vec<opj_simple_mcc_decorrelation_data>,
    pub m_nb_mcc_records: u32,
    pub m_nb_max_mcc_records: u32,
    pub cod: bool,
    pub ppt: bool,
    pub poc: bool,
    /// Part 2: the tile's ATK markers, the COD level count.
    pub p2: p2wave::Part2Tcp,
    /// T.801 component/sample extension parameters (decoder), None when the
    /// headers carry none.
    pub p2c: Option<Box<part2::Part2Tcp>>,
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
            pocs: PocTable::default(),
            ppt_markers_count: 0,
            ppt_markers_storage: Vec::new(),
            ppt_marker_data_storage: Vec::new(),
            ppt_data_off: 0,
            ppt_merged: false,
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
            m_mct_records_storage: Vec::new(),
            m_nb_mct_records: 0,
            m_nb_max_mct_records: 0,
            m_mcc_records_storage: Vec::new(),
            m_nb_mcc_records: 0,
            m_nb_max_mcc_records: 0,
            cod: false,
            ppt: false,
            poc: false,
            p2: p2wave::Part2Tcp::default(),
            p2c: None,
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
            pocs: self.pocs.clone(),
            ppt_markers_count: self.ppt_markers_count,
            ppt_markers_storage: self.ppt_markers_storage.clone(),
            ppt_marker_data_storage: self.ppt_marker_data_storage.clone(),
            ppt_data_off: self.ppt_data_off,
            ppt_merged: self.ppt_merged,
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
            m_mct_records_storage: self.m_mct_records_storage.clone(),
            m_nb_mct_records: self.m_nb_mct_records,
            m_nb_max_mct_records: self.m_nb_max_mct_records,
            m_mcc_records_storage: self.m_mcc_records_storage.clone(),
            m_nb_mcc_records: self.m_nb_mcc_records,
            m_nb_max_mcc_records: self.m_nb_max_mcc_records,
            cod: self.cod,
            ppt: self.ppt,
            poc: self.poc,
            p2: self.p2.clone(),
            p2c: self.p2c.clone(),
        };
        if !cloned.tccps_storage.is_empty() {
            cloned.tccps = cloned.tccps_storage.as_mut_ptr();
        }
        if !cloned.ppt_markers_storage.is_empty() {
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
        cloned
    }
}

#[derive(Clone, Debug, Default)]
/// Encoder-only coding parameters stored in the coding-parameter union.
pub struct opj_encoding_param {
    pub m_max_comp_size: u32,
    pub m_tp_pos: i32,
    // KEPT: read cross-module (tcd.rs) via the raw pointer.
    pub m_matrice: *mut i32,
    pub m_matrice_storage: Vec<i32>,
    pub m_tp_flag: u8,
    pub m_quality_layer_alloc_strategy: QualityLayerAllocationStrategy,
    pub m_tp_on: bool,
}

#[derive(Clone, Copy, Debug, Default)]
/// Decoder-only reduction and layer selection parameters.
pub struct opj_decoding_param {
    pub m_reduce: u32,
    pub m_layer: u32,
    /// Approximate bound on decoder working memory in bytes (0 = none),
    /// checked before each tile's structures are built. Not in C.
    pub m_max_memory: u64,
    /// Set when a decode stopped because of `m_max_memory`.
    pub m_memory_limit_hit: bool,
}

/// Bytes of the sample planes of `image` (allocated or not), from the
/// component sizes. Saturating.
pub fn opj_image_sample_bytes(image: &openjpeg::opj_image) -> u64 {
    image
        .comps_storage
        .iter()
        .take(image.numcomps as usize)
        .fold(0u64, |acc, c| {
            acc.saturating_add((c.w as u64).saturating_mul(c.h as u64).saturating_mul(4))
        })
}

/// Upper-bound estimate, in bytes, of what decoding tile `tileno` allocates
/// on top of the output image: the tile's resolution / band / precinct /
/// code-block structures and tag trees (built for every component and
/// resolution, as `opj_tcd_init_tile` does) plus the decoded sample buffers
/// of the components being decoded at the decoded resolution. Uses the
/// tile's final coding parameters. Saturating: absurd geometry yields
/// `u64::MAX`. Returns `(total, sample_buffer_part)`.
fn estimate_tile_decode_memory(
    cp: &opj_cp,
    image: &openjpeg::opj_image,
    tileno: u32,
    reduce: u32,
    decoded_comps: &[u32],
) -> (u64, u64) {
    use core::mem::size_of;
    let Some(tcp) = cp.tcps_storage.get(tileno as usize) else {
        return (0, 0);
    };
    if cp.tw == 0 {
        return (0, 0);
    }
    let (p, q) = ((tileno % cp.tw) as u64, (tileno / cp.tw) as u64);
    let tx0 = (cp.tx0 as u64 + p * cp.tdx as u64).max(image.x0 as u64);
    let ty0 = (cp.ty0 as u64 + q * cp.tdy as u64).max(image.y0 as u64);
    let tx1 = (cp.tx0 as u64 + (p + 1) * cp.tdx as u64).min(image.x1 as u64);
    let ty1 = (cp.ty0 as u64 + (q + 1) * cp.tdy as u64).min(image.y1 as u64);
    // T.801 TSSO tiles are one sample larger (I-46 to I-49).
    let (tx1, ty1) = if cp.p2.tsso.is_some() {
        ((tx1 + 1).min(image.x1 as u64), (ty1 + 1).min(image.y1 as u64))
    } else {
        (tx1, ty1)
    };
    let ceil_shr = |v: u64, s: u32| if s >= 64 { (v > 0) as u64 } else { v.div_ceil(1u64 << s) };
    let floor_shr = |v: u64, s: u32| if s >= 64 { 0 } else { v >> s };
    let res_sz = size_of::<tcd::opj_tcd_resolution>() as u64;
    let band_sz = size_of::<tcd::opj_tcd_band>() as u64;
    let prc_sz = size_of::<tcd::opj_tcd_precinct>() as u64;
    let cblk_sz = size_of::<tcd::opj_tcd_cblk_dec>() as u64;
    let node_sz = size_of::<crate::tgt::TgtNode>() as u64;
    // The tile's compressed data (copied out of the stream) stays live while
    // the tile decodes.
    let mut total: u64 = tcp.m_data_storage.capacity() as u64;
    let mut samples: u64 = 0;
    // One packet iterator per progression (order change), each with its own
    // per-component resolution table (`pi::opj_pi_create`).
    let pi_per_poc = size_of::<pi::PiIterator<'static>>() as u64
        + tcp
            .tccps_storage
            .iter()
            .take(image.numcomps as usize)
            .map(|t| {
                size_of::<pi::PiComp>() as u64
                    + u64::from(t.numresolutions.min(33)) * size_of::<pi::PiResolution>() as u64
            })
            .sum::<u64>();
    total = total.saturating_add(pi_per_poc.saturating_mul(u64::from(tcp.numpocs) + 1));
    // Part 2 component processing (T.801 Annexes J, K): every component is
    // decoded and held as f64 while the transform runs.
    let p2_mode = part2::tile_mode(cp.rsiz, tcp.p2c.as_deref());
    let p2_output = p2_mode == part2::TileMode::Output;
    let decoded_comps = if p2_output { &[][..] } else { decoded_comps };
    let mut largest_comp: u64 = 0;
    for (compno, (comp, tccp)) in image
        .comps_storage
        .iter()
        .zip(tcp.tccps_storage.iter())
        .enumerate()
    {
        if comp.dx == 0 || comp.dy == 0 {
            continue;
        }
        let (cx0, cy0) = (tx0.div_ceil(comp.dx as u64), ty0.div_ceil(comp.dy as u64));
        let (cx1, cy1) = (tx1.div_ceil(comp.dx as u64), ty1.div_ceil(comp.dy as u64));
        let numres = tccp.numresolutions.min(33);
        for resno in 0..numres {
            let level = numres - 1 - resno;
            // T.801 F-1: per-axis shifts of a DFS decomposition.
            let (lx, ly) = p2wave::res_shifts(&tccp.p2, level);
            let (rx0, ry0) = (ceil_shr(cx0, lx), ceil_shr(cy0, ly));
            let (rx1, ry1) = (ceil_shr(cx1, lx), ceil_shr(cy1, ly));
            let pdx = tccp.prcw_storage.get(resno as usize).copied().unwrap_or(15).min(31);
            let pdy = tccp.prch_storage.get(resno as usize).copied().unwrap_or(15).min(31);
            let (pw, ph) = if rx0 >= rx1 || ry0 >= ry1 {
                (0, 0)
            } else {
                (
                    ceil_shr(rx1, pdx) - floor_shr(rx0, pdx),
                    ceil_shr(ry1, pdy) - floor_shr(ry0, pdy),
                )
            };
            let nbands: u64 = if resno == 0 {
                1
            } else if tccp.p2.trees.is_some() {
                // T.801 Annex F: sub-bands of an ADS level.
                p2wave::level_band_count(&tccp.p2, level + 1) as u64
            } else {
                3
            };
            let (cbgw, cbgh) = if resno == 0 {
                (pdx, pdy)
            } else {
                (pdx.saturating_sub(1), pdy.saturating_sub(1))
            };
            let cbw = tccp.cblkw.min(cbgw);
            let cbh = tccp.cblkh.min(cbgh);
            // Band size is at most the resolution size; every precinct holds
            // at least one code-block per band.
            let (bw, bh) = (rx1.saturating_sub(rx0), ry1.saturating_sub(ry0));
            let precincts = pw.saturating_mul(ph).saturating_mul(nbands);
            let cblks = (ceil_shr(bw, cbw).saturating_add(pw))
                .saturating_mul(ceil_shr(bh, cbh).saturating_add(ph))
                .saturating_mul(nbands);
            total = total
                .saturating_add(res_sz + nbands * band_sz)
                .saturating_add(precincts.saturating_mul(prc_sz))
                .saturating_add(cblks.saturating_mul(cblk_sz))
                // Two tag trees per precinct: ~4/3 nodes per leaf plus levels.
                .saturating_add(
                    cblks
                        .saturating_mul(3)
                        .saturating_add(precincts.saturating_mul(32))
                        .saturating_mul(node_sz),
                );
        }
        if !tccp.p2.rois.is_empty() {
            // T.801 Annex L: the i32 ROI scaling map of the full component.
            total = total.saturating_add(
                cx1.saturating_sub(cx0).saturating_mul(cy1.saturating_sub(cy0)).saturating_mul(4),
            );
        }
        let decoded = decoded_comps.is_empty() || decoded_comps.contains(&(compno as u32));
        if decoded && numres > 0 {
            let level = reduce.min(numres - 1);
            let (lx, ly) = p2wave::res_shifts(&tccp.p2, level);
            let w = ceil_shr(cx1, lx).saturating_sub(ceil_shr(cx0, lx));
            let h = ceil_shr(cy1, ly).saturating_sub(ceil_shr(cy0, ly));
            // Wide components (`tcd_wide`): an i64 / f64 tile-component
            // buffer and the i64 output, instead of i32 samples.
            let bytes = if comp.prec > 31 { 16 } else { 4 };
            samples = samples.saturating_add(w.saturating_mul(h).saturating_mul(bytes));
            largest_comp = largest_comp.max(w.saturating_mul(h));
        }
    }
    match p2_mode {
        part2::TileMode::Part1 => {}
        // One component at a time as f64.
        part2::TileMode::InPlace => total = total.saturating_add(largest_comp.saturating_mul(8)),
        part2::TileMode::Output => {
            // f64 copies of the codestream components, f64 stage outputs and
            // the i32 reconstructed components (at most the largest
            // component's size each).
            let ncbd = tcp
                .p2c
                .as_deref()
                .and_then(|p| p.cbd.as_ref())
                .map_or(0, |c| c.len() as u64);
            total = total
                .saturating_add(samples.saturating_mul(2))
                .saturating_add(ncbd.saturating_mul(largest_comp).saturating_mul(8 + 4));
        }
    }
    (total.saturating_add(samples), samples)
}

#[derive(Clone, Debug, Default)]
/// Rust representation of the coding-parameter encoder/decoder union.
pub struct opj_cp_specific_param {
    pub m_dec: opj_decoding_param,
    pub m_enc: opj_encoding_param,
}

#[derive(Clone, Debug, Default)]
/// Codestream coding parameters and tile coding parameter table.
pub struct opj_cp {
    pub rsiz: u16,
    pub tx0: u32,
    pub ty0: u32,
    pub tdx: u32,
    pub tdy: u32,
    /// Comment bytes (NUL-terminated, C convention). Owned directly; the COM
    /// marker writer reads from this Vec.
    pub comment_storage: Vec<u8>,
    pub tw: u32,
    pub th: u32,
    pub ppm_markers_count: u32,
    pub ppm_markers_storage: Vec<opj_ppx_struct>,
    pub ppm_marker_data_storage: Vec<Vec<u8>>,
    /// Read cursor (byte offset) into `ppm_buffer_storage`, advanced through
    /// the merged buffer during decode (C: `ppm_data`).
    pub ppm_data_off: usize,
    pub ppm_len: u32,
    pub ppm_data_read: u32,
    pub ppm_buffer_storage: Vec<u8>,
    pub ppm_data_size: u32,
    pub ppm_store: i32,
    pub ppm_previous: i32,
    // KEPT: read cross-module (t2.rs, pi.rs, tcd.rs) via the raw pointer.
    pub tcps: *mut opj_tcp,
    pub tcps_storage: Vec<opj_tcp>,
    pub m_specific_param: opj_cp_specific_param,
    pub strict: bool,
    pub ppm: bool,
    pub m_is_decoder: bool,
    pub allow_different_bit_depth_sign: bool,
    /// Part 2 main-header DFS and ATK markers.
    pub p2: p2wave::Part2Cp,
    /// Encoder: Part 2 options (T.801), see `p2enc`.
    pub p2enc: Option<Box<crate::p2enc::EncState>>,
}

#[derive(Clone, Copy, Debug, Default)]
/// One TLM marker tile-part length entry.
pub struct opj_j2k_tlm_tile_part_info {
    pub m_tile_index: u16,
    pub m_length: u32,
}

#[derive(Clone, Debug, Default)]
/// Parsed TLM marker table for tile-part indexing.
pub struct opj_j2k_tlm_info {
    pub m_entries_count: u32,
    pub m_tile_part_infos_storage: Vec<opj_j2k_tlm_tile_part_info>,
    pub m_is_invalid: bool,
}

#[derive(Clone, Debug, Default)]
/// Decoder-specific mutable J2K state.
pub struct opj_j2k_dec {
    pub m_state: u32,
    /// Default tile-coding parameters owned by the decoder.
    m_default_tcp_storage: Option<Box<opj_tcp>>,
    /// Marker-segment payload scratch buffer. Moved out (mem::take) around each
    /// marker handler call so the handler can take `&mut opj_j2k` without
    /// aliasing it.
    pub m_header_data_storage: Vec<u8>,
    pub m_header_data_size: u32,
    pub m_sot_length: u32,
    pub m_start_tile_x: u32,
    pub m_start_tile_y: u32,
    pub m_end_tile_x: u32,
    pub m_end_tile_y: u32,
    pub m_tile_ind_to_dec: i32,
    pub m_last_sot_read_pos: i64,
    pub m_last_tile_part: bool,
    pub m_numcomps_to_decode: u32,
    pub m_comps_indices_to_decode_storage: Vec<u32>,
    pub m_tlm: opj_j2k_tlm_info,
    pub m_idx_intersecting_tile_parts: u32,
    pub m_num_intersecting_tile_parts: u32,
    /// Sorted tile-part SOT offsets. Owned directly; indexed/sliced in place.
    pub m_intersecting_tile_parts_offset_storage: Vec<i64>,
    pub m_can_decode: bool,
    pub m_discard_tiles: bool,
    pub m_skip_data: bool,
    pub m_nb_tile_parts_correction_checked: bool,
    pub m_nb_tile_parts_correction: bool,
    /// PPM: the merged packed packet headers of the main header. C decodes
    /// every tile from one running cursor into them, which only works when the
    /// tiles are decoded in codestream order, each from contiguous tile-parts;
    /// here each tile gets its own tile-parts' headers (`select_ppm_tile_data`).
    pub m_ppm_merged: Vec<u8>,
    /// PPM: `(offset, length)` in `m_ppm_merged` of each `Nppm` chunk, one per
    /// tile-part in codestream order.
    pub m_ppm_chunks: Vec<(usize, usize)>,
    /// PPM: sorted codestream offsets of the SOT markers known so far (from
    /// TLM, else as read); the index of a tile-part's SOT is its PPM chunk.
    pub m_ppm_sot_positions: Vec<i64>,
    /// PPM: per tile, the chunk indices of the tile-parts read for it.
    pub m_ppm_tile_parts: Vec<Vec<u32>>,
    /// Components that received a COC (bit `COMP_MARKER_COC`) or QCC
    /// (`COMP_MARKER_QCC`) in the main header (key `u32::MAX`) or in a tile's
    /// headers (key = tile index). A COD / QCD read later in the same header
    /// must not override them (ISO 15444-1 A.6: COC/QCC take precedence over
    /// COD/QCD whatever the marker order; C lets the later marker win).
    pub m_comp_markers_seen: std::collections::BTreeMap<u32, Vec<u8>>,
    /// Tiles that had a POC in their own tile-part headers. The first one
    /// replaces the main-header POCs the tile inherited (ISO 15444-1 A.6.6);
    /// C appends to them, decoding the tile in the wrong packet order.
    pub m_tiles_with_poc: std::collections::BTreeSet<u32>,
    /// Set while a COC (not a COD) is read: a Part 2 levels byte naming a
    /// DFS marker takes the level count from the COD (T.801 Table A.9).
    pub m_p2_in_coc: bool,
}

const COMP_MARKER_COC: u8 = 1;
const COMP_MARKER_QCC: u8 = 2;
/// A QCD was read in the header (set for every component).
const COMP_MARKER_QCD: u8 = 4;

impl opj_j2k {
    /// Key of the header (main or current tile) a marker read now belongs to.
    fn comp_marker_scope(&self) -> u32 {
        if self.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            self.m_current_tile_number
        } else {
            u32::MAX
        }
    }

    /// Note a COC / QCC for `compno` in the current header.
    fn mark_comp_marker(&mut self, compno: u32, kind: u8) {
        let numcomps = self
            .m_private_image_storage
            .as_deref()
            .map_or(0, |image| image.numcomps as usize);
        let scope = self.comp_marker_scope();
        let flags = self
            .m_specific_param
            .m_decoder
            .m_comp_markers_seen
            .entry(scope)
            .or_insert_with(|| vec![0; numcomps]);
        if let Some(flag) = flags.get_mut(compno as usize) {
            *flag |= kind;
        }
    }

    /// Per component: whether a `kind` marker was read in the current header.
    fn comp_markers_seen(&self, kind: u8) -> Vec<bool> {
        self.m_specific_param
            .m_decoder
            .m_comp_markers_seen
            .get(&self.comp_marker_scope())
            .map_or_else(Vec::new, |flags| {
                flags.iter().map(|&f| f & kind != 0).collect()
            })
    }
}

#[derive(Clone, Debug, Default)]
/// Encoder-specific mutable J2K state.
pub struct opj_j2k_enc {
    pub m_current_poc_tile_part_number: u32,
    pub m_current_tile_part_number: u32,
    pub m_tlm: bool,
    pub m_ttlmi_is_byte: bool,
    pub m_tlm_start: i64,
    pub m_tlm_sot_offsets_storage: Vec<u8>,
    /// Byte offset of the write cursor into `m_tlm_sot_offsets_storage`
    /// (was `u8 *` in C; the base pointer + `offset_from` collapse to this index).
    pub m_tlm_sot_offsets_current: usize,
    pub m_total_tile_parts: u32,
    /// Scratch buffer holding the current encoded tile before it is streamed
    /// out. Owned directly (no aliasing raw pointer).
    pub m_encoded_tile_data_storage: Vec<u8>,
    pub m_encoded_tile_size: u32,
    /// Encoder header-marker scratch buffer. Owned directly; writers slice this
    /// Vec (or move it out with mem::take when they also need `&mut p_j2k`).
    pub m_header_tile_data_storage: Vec<u8>,
    pub m_header_tile_data_size: u32,
    pub m_plt: bool,
    pub m_reserved_bytes_for_plt: u32,
    pub m_nb_comps: u32,
    /// Geometry of the image given to a successful `setup_encoder`; the image
    /// later passed to `start_compress` must match it (the coding parameters,
    /// tile grid and per-component arrays were sized from it). `None` until
    /// `setup_encoder` succeeds.
    pub m_setup_geometry: Option<EncoderImageGeometry>,
    /// Where the codec is in the compression sequence (defense in depth:
    /// out-of-order calls are rejected instead of running on stale state).
    pub m_phase: EncoderPhase,
    /// Set while a tile is re-written into a grown output buffer: its
    /// samples are already transformed and code-blocks coded, so the first
    /// tile-part only re-runs rate allocation and packet writing.
    pub m_tile_t2_only: bool,
    /// Set when writing the current tile failed only because the output
    /// buffer was too small (after the tile was transformed and coded).
    pub m_tile_out_of_space: bool,
}

/// Compression sequence state: `setup_encoder` -> `start_compress` ->
/// `encode` (or one or more `write_tile`) -> `end_compress`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EncoderPhase {
    /// No successful `setup_encoder` yet.
    #[default]
    Idle,
    /// `setup_encoder` succeeded.
    Setup,
    /// `start_compress` succeeded (main header written).
    Started,
    /// At least one `write_tile` succeeded.
    TilesWritten,
    /// `encode` succeeded.
    Encoded,
    /// `end_compress` succeeded.
    Ended,
    /// A step failed; only a new `setup_encoder` can recover.
    Failed,
}

impl opj_j2k {
    /// Checks that the encoder is in one of `allowed` phases; reports an error
    /// naming `step` otherwise. On success the phase is set to `Failed` until
    /// the caller records the outcome of the step.
    pub(crate) fn enter_encoder_phase(
        &mut self,
        allowed: &[EncoderPhase],
        step: &str,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let phase = self.m_specific_param.m_encoder.m_phase;
        if !allowed.contains(&phase) {
            p_manager.emit(
                event::EventKind::Error,
                &format!("{step} called out of order (encoder state: {phase:?})"),
            );
            return false;
        }
        self.m_specific_param.m_encoder.m_phase = EncoderPhase::Failed;
        true
    }

    /// Whether the encoder is in one of `allowed` phases (no state change).
    pub(crate) fn encoder_phase_is(&self, allowed: &[EncoderPhase]) -> bool {
        allowed.contains(&self.m_specific_param.m_encoder.m_phase)
    }
}

/// Image geometry the encoder parameters were derived from (see
/// [`opj_j2k_enc::m_setup_geometry`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EncoderImageGeometry {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    /// Per component: (dx, dy, prec, sgnd).
    pub comps: Vec<(u32, u32, u32, u32)>,
}

impl EncoderImageGeometry {
    fn of(image: &openjpeg::opj_image) -> Option<Self> {
        let comps = image.comps_storage.get(..image.numcomps as usize)?;
        Some(Self {
            x0: image.x0,
            y0: image.y0,
            x1: image.x1,
            y1: image.y1,
            comps: comps
                .iter()
                .map(|c| (c.dx, c.dy, c.prec, c.sgnd))
                .collect(),
        })
    }
}

#[derive(Clone, Debug, Default)]
/// Rust representation of the J2K encoder/decoder state union.
pub struct opj_j2k_specific_param {
    pub m_decoder: opj_j2k_dec,
    pub m_encoder: opj_j2k_enc,
}

#[derive(Default)]
/// Top-level J2K codec state for raw codestream encode/decode.
pub struct opj_j2k {
    pub m_is_decoder: bool,
    pub m_specific_param: opj_j2k_specific_param,
    /// Private image metadata and component storage owned by the codec.
    m_private_image_storage: Option<Box<openjpeg::opj_image>>,
    /// Output image assembled during decode before moving data to the caller image.
    m_output_image_storage: Option<Box<openjpeg::opj_image>>,
    pub m_cp: opj_cp,
    pub m_procedure_list: Option<function_list::ProcedureList<opj_j2k>>,
    pub m_validation_list: Option<function_list::ProcedureList<opj_j2k>>,
    /// Codestream index (main-header and per-tile markers / tile-parts).
    cstr_index_storage: Option<Box<openjpeg::opj_codestream_index>>,
    pub m_current_tile_number: u32,
    /// Worker pool. Declared BEFORE `m_tcd_storage` on purpose: fields drop in
    /// declaration order, and dropping the pool joins its workers, so no
    /// queued T1/DWT job (which holds raw pointers into tile buffers owned by
    /// the tile coder) can still be running when those buffers are freed.
    pub m_tp: Option<Box<thread::RustThreadPool>>,
    /// Tile coder owned by the codec while encoding or decoding.
    m_tcd_storage: Option<Box<tcd::opj_tcd>>,
    pub ihdr_w: u32,
    pub ihdr_h: u32,
    pub dump_state: u32,
}

/// Re-point the tile coder's raw `cp` / `image` / `thread_pool` views at the
/// codec's current `m_cp`, private image and thread pool.
///
/// Those views are raw pointers into the owning `opj_j2k` (`m_cp` inline, the
/// image and pool inside Boxes). Every later `&mut opj_j2k` reborrow (each
/// `&mut self` method call) or `&mut` reborrow of the Boxes invalidates them
/// under Stacked/Tree Borrows, so they are refreshed immediately before each
/// tcd entry call, with no use of the codec in between. Call it as
/// `opj_j2k_refresh_tcd_views(tcd, &raw mut p_j2k.m_cp,
/// &mut p_j2k.m_private_image_storage, &mut p_j2k.m_tp)`: `&raw mut` and
/// `&raw mut **box` derive the pointers without an intermediate `&mut` to the
/// pointee that would itself be retagged.
fn opj_j2k_refresh_tcd_views(
    tcd: &mut tcd::opj_tcd,
    cp: *mut opj_cp,
    image: &mut Option<Box<openjpeg::opj_image>>,
    thread_pool: &mut Option<Box<thread::RustThreadPool>>,
) {
    tcd.cp = cp;
    tcd.image = match image {
        Some(image) => &raw mut **image,
        None => core::ptr::null_mut(),
    };
    tcd.thread_pool = match thread_pool {
        Some(pool) => core::ptr::NonNull::new(&raw mut **pool),
        None => None,
    };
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
    ($procedure:ident, method $method:ident) => {
        /// Zero-sized J2K procedure command used in the codec procedure pipeline.
        struct $procedure;

        impl function_list::Procedure<opj_j2k> for $procedure {
            fn run(
                &mut self,
                codec: &mut opj_j2k,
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
        /// Zero-sized J2K procedure command used in the codec procedure pipeline.
        struct $procedure;

        impl function_list::Procedure<opj_j2k> for $procedure {
            fn run(
                &mut self,
                codec: &mut opj_j2k,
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

j2k_procedure!(J2kReadHeaderProcedure, method read_header_procedure);
j2k_procedure!(
    J2kCopyDefaultTcpAndCreateTcd,
    method copy_default_tcp_and_create_tcd
);
j2k_procedure!(J2kDecodingValidation, method decoding_validation);
j2k_procedure!(J2kDecodeTiles, method decode_tiles);
j2k_procedure!(J2kDecodeOneTile, method decode_one_tile);
j2k_procedure!(J2kWriteEoc, method write_eoc);
j2k_procedure!(J2kWriteUpdatedTlm, method write_updated_tlm);
j2k_procedure!(J2kEncodingValidation, method encoding_validation);
j2k_procedure!(J2kInitInfo, method init_info);
j2k_procedure!(J2kWriteSoc, method write_soc);
j2k_procedure!(J2kWriteSiz, method write_siz);
j2k_procedure!(J2kWriteCap, method write_cap);
j2k_procedure!(J2kWriteCod, method write_cod);
j2k_procedure!(J2kWriteQcd, method write_qcd);
j2k_procedure!(J2kWriteAllCoc, method write_all_coc);
j2k_procedure!(J2kWriteAllQcc, method write_all_qcc);
j2k_procedure!(J2kWriteTlm, method write_tlm);
j2k_procedure!(J2kWritePoc, method write_poc);
j2k_procedure!(J2kWriteRegions, method write_regions);
j2k_procedure!(J2kWriteCom, method write_com);
j2k_procedure!(J2kWriteMctDataGroup, method write_mct_data_group);
j2k_procedure!(J2kWritePart2Main, method write_part2_main);
j2k_procedure!(J2kCreateTcd, method create_tcd);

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
        if codec.write_epc(stream) {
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
        if codec.mct_validation() {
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
        if codec.get_end_header(stream) {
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
        if codec.update_rates(stream) {
            Ok(())
        } else {
            Err(function_list::ProcedureError)
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_update_tlm` (openjpeg/src/lib/openjp2/j2k.c:911).
    pub fn update_tlm(&mut self, p_tile_part_size: u32) {
        let p_j2k = self;
        let tile_number = p_j2k.m_current_tile_number;
        let encoder = &mut p_j2k.m_specific_param.m_encoder;
        let tile_index_bytes = if encoder.m_ttlmi_is_byte { 1 } else { 2 };
        let mut offset = encoder.m_tlm_sot_offsets_current;

        cio::opj_write_bytes_be_buf(
            &mut encoder.m_tlm_sot_offsets_storage[offset..],
            tile_number,
            tile_index_bytes,
        );
        offset += tile_index_bytes as usize;

        cio::opj_write_bytes_be_buf(
            &mut encoder.m_tlm_sot_offsets_storage[offset..],
            p_tile_part_size,
            4,
        );
        offset += 4;

        encoder.m_tlm_sot_offsets_current = offset;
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
        *dest = f32::from_be_bytes(src.try_into().unwrap());
    }
}

/// Original C function: `opj_j2k_read_float64_to_float` (openjpeg/src/lib/openjp2/j2k.c:1498).
pub fn opj_j2k_read_float64_to_float(p_src_data: &[u8], p_dest_data: &mut [f32]) {
    assert!(p_src_data.len() >= p_dest_data.len() * core::mem::size_of::<f64>());
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<f64>())
        .zip(p_dest_data)
    {
        *dest = f64::from_be_bytes(src.try_into().unwrap()) as f32;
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
        *dest = f32::from_be_bytes(src.try_into().unwrap()) as i32;
    }
}

/// Original C function: `opj_j2k_read_float64_to_int32` (openjpeg/src/lib/openjp2/j2k.c:1566).
pub fn opj_j2k_read_float64_to_int32(p_src_data: &[u8], p_dest_data: &mut [i32]) {
    assert!(p_src_data.len() >= p_dest_data.len() * core::mem::size_of::<f64>());
    for (src, dest) in p_src_data
        .chunks_exact(core::mem::size_of::<f64>())
        .zip(p_dest_data)
    {
        *dest = f64::from_be_bytes(src.try_into().unwrap()) as i32;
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
        dest.copy_from_slice(&src.to_be_bytes());
    }
}

/// Original C function: `opj_j2k_write_float_to_float64` (openjpeg/src/lib/openjp2/j2k.c:1634).
pub fn opj_j2k_write_float_to_float64(p_src_data: &[f32], p_dest_data: &mut [u8]) {
    assert!(p_dest_data.len() >= p_src_data.len() * core::mem::size_of::<f64>());
    for (src, dest) in p_src_data
        .iter()
        .zip(p_dest_data.chunks_exact_mut(core::mem::size_of::<f64>()))
    {
        dest.copy_from_slice(&(*src as f64).to_be_bytes());
    }
}

/// Original C function: `opj_j2k_convert_progression_order` (openjpeg/src/lib/openjp2/j2k.c:1651).
pub fn opj_j2k_convert_progression_order(prg_order: openjpeg::opj_prog_order) -> &'static str {
    match prg_order {
        Cprl => "CPRL",
        Lrcp => "LRCP",
        Pcrl => "PCRL",
        Rlcp => "RLCP",
        Rpcl => "RPCL",
        _ => "",
    }
}

/// Original C function: `opj_j2k_check_poc_val` (openjpeg/src/lib/openjp2/j2k.c:1662).
pub fn opj_j2k_check_poc_val(
    p_pocs: &[openjpeg::opj_poc],
    tileno: u32,
    p_nb_pocs: u32,
    p_nb_resolutions: u32,
    p_num_comps: u32,
    p_num_layers: u32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    debug_assert!(p_nb_pocs > 0);

    let step_c = 1u32;
    let step_r = p_num_comps * step_c;
    let step_l = p_nb_resolutions * step_r;
    let packet_array_size = (step_l as usize).saturating_mul(p_num_layers as usize);
    let mut packet_array_storage = vec![0u32; packet_array_size];

    for i in 0..p_nb_pocs {
        let poc = &p_pocs[i as usize];
        if tileno + 1 == poc.tile {
            let mut index = step_r.wrapping_mul(poc.resno0);
            let res_end = poc.resno1.min(p_nb_resolutions);
            let comp_end = poc.compno1.min(p_num_comps);
            let lay_end = poc.layno1.min(p_num_layers);

            for _resno in poc.resno0..res_end {
                let mut res_index = index + poc.compno0 * step_c;
                for _compno in poc.compno0..comp_end {
                    let layno0 = 0u32;
                    let mut comp_index = res_index + layno0 * step_l;
                    for _layno in layno0..lay_end {
                        packet_array_storage[comp_index as usize] = 1;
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
                loss |= packet_array_storage[index as usize] != 1;
                index += step_c;
            }
        }
    }

    if loss {
        p_manager.emit(
            event::EventKind::Error,
            "Missing packets possible loss of data",
        );
    }

    !loss
}

/// Original C function: `opj_j2k_get_num_tp` (openjpeg/src/lib/openjp2/j2k.c:1749).
pub fn opj_j2k_get_num_tp(cp: &mut opj_cp, pino: u32, tileno: u32) -> u32 {
    let mut tpnum = 1u32;
    let Some(tcp) = cp.tcps_storage.get(tileno as usize) else {
        return 0;
    };
    let Some(l_current_poc) = tcp.pocs.get(pino as usize) else {
        return 0;
    };

    if cp.m_specific_param.m_enc.m_tp_on {
        // As in C, the split position is that of the tile-part flag in the
        // tile's progression (an unknown order maps to "").
        let tile_prog = opj_j2k_convert_progression_order(tcp.prg).as_bytes();
        let flag = cp.m_specific_param.m_enc.m_tp_flag;
        if let Some(pos) = tile_prog.iter().take(4).position(|&c| c == flag) {
            cp.m_specific_param.m_enc.m_tp_pos = pos as i32;
        }
        // Counted as in C: the tile's progression letters up to tp_pos, each
        // by the POC's end index. This can exceed what the POC needs; the
        // packet iterator leaves such spare tile-parts empty.
        let tp_pos = cp.m_specific_param.m_enc.m_tp_pos.clamp(0, 3) as usize;
        for &prog_ch in tile_prog.iter().take(tp_pos + 1) {
            let n = match prog_ch {
                b'C' => l_current_poc.comp_e,
                b'R' => l_current_poc.res_e,
                b'P' => l_current_poc.prc_e,
                b'L' => l_current_poc.lay_e,
                _ => 1,
            };
            tpnum = tpnum.saturating_mul(n);
        }
    }

    tpnum
}

/// Original C function: `opj_j2k_calculate_tp` (openjpeg/src/lib/openjp2/j2k.c:1806).
pub fn opj_j2k_calculate_tp(
    cp: &mut opj_cp,
    p_nb_tiles: &mut u32,
    image: &openjpeg::opj_image,
) -> bool {
    let l_nb_tiles = cp.tw * cp.th;

    *p_nb_tiles = 0;

    if cp.tcps_storage.len() < l_nb_tiles as usize {
        return false;
    }
    for tileno in 0..l_nb_tiles {
        let mut cur_totnum_tp = 0u64;

        pi::opj_pi_update_encoding_parameters(image, cp, tileno);

        let numpocs = cp.tcps_storage[tileno as usize].numpocs;
        for pino in 0..=numpocs {
            let tp_num = opj_j2k_get_num_tp(cp, pino, tileno);
            cur_totnum_tp += u64::from(tp_num);
        }
        // TNsot is one byte and TPsot counts from 0, so a tile has between 1
        // and 255 tile-parts. C does not check: 0 (an empty POC range) makes
        // the tile-part stride wrap, and more than 255 writes truncated
        // TPsot/TNsot values (and overruns the per-tile scratch estimate).
        if cur_totnum_tp == 0 || cur_totnum_tp > 255 {
            return false;
        }
        *p_nb_tiles += cur_totnum_tp as u32;
        cp.tcps_storage[tileno as usize].m_nb_tile_parts = cur_totnum_tp as u32;
    }

    true
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_soc` (openjpeg/src/lib/openjp2/j2k.c:1887).
    pub fn write_soc(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let encoder = &mut p_j2k.m_specific_param.m_encoder;

        cio::opj_write_bytes_be_buf(&mut encoder.m_header_tile_data_storage[..2], J2K_MS_SOC, 2);

        if p_stream
            .write_all(&encoder.m_header_tile_data_storage[..2])
            .is_err()
        {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_read_soc` (openjpeg/src/lib/openjp2/j2k.c:1927).
    pub fn read_soc(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let mut l_data = [0u8; 2];

        if p_stream.read_exact(&mut l_data[..2]).is_err() {
            return false;
        }

        let l_marker = cio::opj_read_bytes_be_buf(&l_data, 2);
        if l_marker != J2K_MS_SOC {
            return false;
        }

        p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_MHSIZ;
        let main_head_start = p_stream.stream_position().unwrap_or(0) as i64 - 2;
        let cstr_index = p_j2k.cstr_index_storage.as_mut().unwrap();
        cstr_index.main_head_start = main_head_start;

        p_manager.emit(event::EventKind::Info, "Start to read j2k main header.");

        opj_j2k_add_mhmarker(cstr_index, J2K_MS_SOC, main_head_start, 2);

        true
    }
}

impl opj_j2k {
    /// The Ccap15 field of the CAP marker (ITU-T T.814 Table A.2) for the
    /// coding parameters of all tiles.
    fn ccap15(&self) -> u16 {
        let cp = &self.m_cp;
        let numcomps = self.m_private_image_storage.as_deref().map_or(0, |i| i.numcomps) as usize;
        let ntiles = (cp.tw as usize).saturating_mul(cp.th as usize);
        let (mut all_ht, mut mixed, mut multi, mut rgn, mut hetero, mut irrev) =
            (true, false, false, false, false, false);
        // Bound B on the HT cleanup magnitudes (8.7.3).
        let mut b_needed = 0i64;
        for tcp in cp.tcps_storage.iter().take(ntiles) {
            hetero |= tcp.poc;
            for tccp in tcp.tccps_storage.iter().take(numcomps) {
                rgn |= tccp.roishift != 0;
                if (tccp.cblksty & J2K_CCP_CBLKSTY_HT) == 0 {
                    all_ht = false;
                    continue;
                }
                mixed |= (tccp.cblksty & J2K_CCP_CBLKSTY_HTMIXED) != 0;
                multi |= tcp.numlayers > 1;
                irrev |= tccp.qmfbid == 0;
                let numres = tccp.numresolutions.max(1) as usize;
                for (bandno, ss) in tccp.stepsizes_storage.iter().take(3 * numres - 2).enumerate() {
                    // Decomposition level of the sub-band.
                    let nb = if bandno == 0 {
                        numres as i64 - 1
                    } else {
                        numres as i64 - 1 - (bandno as i64 - 1) / 3
                    };
                    let mb = i64::from(ss.expn) + i64::from(tccp.numgbits) - 1
                        + i64::from(tccp.roishift.max(0));
                    let b = if tccp.qmfbid == 0 { mb - nb + 1 } else { mb };
                    b_needed = b_needed.max(b);
                }
            }
        }
        let p = if b_needed <= 8 {
            0
        } else if b_needed <= 27 {
            b_needed - 8
        } else if b_needed <= 71 {
            19 + (b_needed - 27 + 3) / 4
        } else {
            31
        } as u16;
        let mut ccap = p;
        if mixed {
            ccap |= 0xC000;
        } else if !all_ht {
            ccap |= 0x8000;
        }
        if multi {
            ccap |= 0x2000;
        }
        if rgn {
            ccap |= 0x1000;
        }
        if hetero {
            ccap |= 0x0800;
        }
        if irrev {
            ccap |= 0x0020;
        }
        ccap
    }

    /// Writes the CAP marker segment of an HTJ2K codestream (ITU-T T.800
    /// A.5.2 as extended by T.814 A.3): Pcap15 = 1 and the Ccap15 field.
    pub fn write_cap(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        _p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let ccap15 = self.ccap15();
        let mut seg = [0u8; 10];
        cio::opj_write_bytes_be_buf(&mut seg[0..], J2K_MS_CAP, 2);
        cio::opj_write_bytes_be_buf(&mut seg[2..], 8, 2);
        // Pcap: bit 15 counted from the MSB of the 32-bit field.
        cio::opj_write_bytes_be_buf(&mut seg[4..], 1 << (32 - 15), 4);
        cio::opj_write_bytes_be_buf(&mut seg[8..], u32::from(ccap15), 2);
        p_stream.write_all(&seg).is_ok()
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_siz` (openjpeg/src/lib/openjp2/j2k.c:1968).
    pub fn write_siz(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let image = p_j2k.m_private_image_storage.as_deref().unwrap();
        let cp = &p_j2k.m_cp;
        let l_size_len = 40u32 + 3u32.wrapping_mul(image.numcomps);

        let mut l_header_data = vec![0u8; l_size_len as usize];
        let mut offset = 0usize;

        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_SIZ, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_size_len - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], cp.rsiz as u32, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], image.x1, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], image.y1, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], image.x0, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], image.y0, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], cp.tdx, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], cp.tdy, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], cp.tx0, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], cp.ty0, 4);
        offset += 4;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], image.numcomps, 2);
        offset += 2;

        for i in 0..image.numcomps as usize {
            let l_img_comp = &image.comps_storage[i];
            cio::opj_write_bytes_be_buf(
                &mut l_header_data[offset..],
                l_img_comp.prec - 1 + (l_img_comp.sgnd << 7),
                1,
            );
            offset += 1;
            cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_img_comp.dx, 1);
            offset += 1;
            cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_img_comp.dy, 1);
            offset += 1;
        }

        if p_stream
            .write_all(&l_header_data[..l_size_len as usize])
            .is_err()
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_siz` (openjpeg/src/lib/openjp2/j2k.c:2074).
pub fn opj_j2k_read_siz(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    let l_image = p_j2k.m_private_image_storage.as_deref_mut().unwrap();
    let l_cp = &mut p_j2k.m_cp;

    if p_header_size < 36 {
        p_manager.emit(event::EventKind::Error, "Error with SIZ marker size");
        return 0;
    }

    let l_remaining_size = p_header_size - 36;
    let l_nb_comp = l_remaining_size / 3;
    let l_nb_comp_remain = l_remaining_size % 3;
    if l_nb_comp_remain != 0 {
        p_manager.emit(event::EventKind::Error, "Error with SIZ marker size");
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

    // Csiz must be in 1..=16384 (ISO 15444-1 A.5.1). Zero components would
    // leave every per-component table empty and is rejected here.
    if l_tmp != 0 && l_tmp < 16385 {
        l_image.numcomps = l_tmp;
    } else {
        p_manager.emit(
            event::EventKind::Error,
            "Error with SIZ marker: number of component is illegal",
        );
        return 0;
    }

    if l_image.numcomps != l_nb_comp {
        p_manager.emit(event::EventKind::Error, "Error with SIZ marker: number of component is not compatible with the remaining number of parameters");
        return 0;
    }

    if l_image.x0 >= l_image.x1 || l_image.y0 >= l_image.y1 {
        p_manager.emit(
            event::EventKind::Error,
            "Error with SIZ marker: negative or zero image size",
        );
        return 0;
    }

    if l_cp.tdx == 0 || l_cp.tdy == 0 {
        p_manager.emit(
            event::EventKind::Error,
            "Error with SIZ marker: invalid tile size",
        );
        return 0;
    }

    let l_tx1 = l_cp.tx0.saturating_add(l_cp.tdx);
    let l_ty1 = l_cp.ty0.saturating_add(l_cp.tdy);
    if l_cp.tx0 > l_image.x0 || l_cp.ty0 > l_image.y0 || l_tx1 <= l_image.x0 || l_ty1 <= l_image.y0
    {
        p_manager.emit(
            event::EventKind::Error,
            "Error with SIZ marker: illegal tile offset",
        );
        return 0;
    }

    if p_j2k.dump_state == 0 {
        let siz_w = l_image.x1 - l_image.x0;
        let siz_h = l_image.y1 - l_image.y0;
        if p_j2k.ihdr_w > 0 && p_j2k.ihdr_h > 0 && (p_j2k.ihdr_w != siz_w || p_j2k.ihdr_h != siz_h)
        {
            p_manager.emit(
                event::EventKind::Error,
                "Error with SIZ marker: IHDR dimensions do not match SIZ dimensions",
            );
            return 0;
        }
    }

    l_image.comps_storage = vec![openjpeg::opj_image_comp::default(); l_image.numcomps as usize];

    let mut l_prec0 = 0u32;
    let mut l_sgnd0 = 0u32;
    for i in 0..l_image.numcomps as usize {
        let l_img_comp = &mut l_image.comps_storage[i];
        let tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        l_img_comp.prec = (tmp & 0x7f) + 1;
        l_img_comp.sgnd = tmp >> 7;

        if p_j2k.dump_state == 0 {
            if i == 0 {
                l_prec0 = l_img_comp.prec;
                l_sgnd0 = l_img_comp.sgnd;
            } else if !l_cp.allow_different_bit_depth_sign
                && (l_img_comp.prec != l_prec0 || l_img_comp.sgnd != l_sgnd0)
            {
                p_manager.emit(
                    event::EventKind::Warning,
                    "Despite JP2 BPC!=255, precision and/or sgnd values differ between components",
                );
            }
        }

        let tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        l_img_comp.dx = tmp;
        let tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        l_img_comp.dy = tmp;

        if l_img_comp.dx < 1 || l_img_comp.dx > 255 || l_img_comp.dy < 1 || l_img_comp.dy > 255 {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid component dx/dy values in SIZ marker",
            );
            return 0;
        }

        // Table A.11: Ssiz signals 1 to 38 bits per sample.
        if l_img_comp.prec > 38 {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid component precision in SIZ marker",
            );
            return 0;
        }

        l_img_comp.resno_decoded = 0;
        l_img_comp.factor = l_cp.m_specific_param.m_dec.m_reduce;
    }

    if l_cp.tdx == 0 || l_cp.tdy == 0 {
        return 0;
    }

    l_cp.tw = (l_image.x1 - l_cp.tx0).div_ceil(l_cp.tdx);
    l_cp.th = (l_image.y1 - l_cp.ty0).div_ceil(l_cp.tdy);

    if l_cp.tw == 0 || l_cp.th == 0 || l_cp.tw > 65535 / l_cp.th {
        p_manager.emit(event::EventKind::Error, "Invalid number of tiles");
        return 0;
    }
    let l_nb_tiles = l_cp.tw * l_cp.th;

    // Every tile carries a full set of per-component coding parameters
    // (~1.2 KiB each). Bound tiles x components so a tiny SIZ cannot request
    // terabytes of parameter tables (C relies on lazily committed calloc).
    if u64::from(l_nb_tiles) * u64::from(l_image.numcomps) > OPJ_J2K_MAX_TILE_COMPONENTS {
        p_manager.emit(
            event::EventKind::Error,
            "Error with SIZ marker: number of tiles x number of components is too large",
        );
        return 0;
    }

    if p_j2k.m_specific_param.m_decoder.m_discard_tiles {
        // C unsigned arithmetic (wraps); clamp to the tile grid afterwards so a
        // stale decode area cannot index past the tile table.
        let decoder = &mut p_j2k.m_specific_param.m_decoder;
        decoder.m_start_tile_x =
            (decoder.m_start_tile_x.wrapping_sub(l_cp.tx0) / l_cp.tdx).min(l_cp.tw);
        decoder.m_start_tile_y =
            (decoder.m_start_tile_y.wrapping_sub(l_cp.ty0) / l_cp.tdy).min(l_cp.th);
        decoder.m_end_tile_x = decoder
            .m_end_tile_x
            .wrapping_sub(l_cp.tx0)
            .div_ceil(l_cp.tdx)
            .min(l_cp.tw);
        decoder.m_end_tile_y = decoder
            .m_end_tile_y
            .wrapping_sub(l_cp.ty0)
            .div_ceil(l_cp.tdy)
            .min(l_cp.th);
    } else {
        p_j2k.m_specific_param.m_decoder.m_start_tile_x = 0;
        p_j2k.m_specific_param.m_decoder.m_start_tile_y = 0;
        p_j2k.m_specific_param.m_decoder.m_end_tile_x = l_cp.tw;
        p_j2k.m_specific_param.m_decoder.m_end_tile_y = l_cp.th;
    }

    // The per-tile parameter array (C callocs it here) is only allocated
    // when the tile-parts are read (`opj_j2k::alloc_tile_tcps`), so a
    // header-only read does not pay for the tile count.
    l_cp.tcps_storage = Vec::new();
    l_cp.tcps = core::ptr::null_mut();

    let l_default_tcp = p_j2k
        .m_specific_param
        .m_decoder
        .m_default_tcp_storage
        .as_deref_mut()
        .unwrap();
    l_default_tcp
        .tccps_storage
        .resize(l_image.numcomps as usize, opj_tccp::default());
    l_default_tcp.tccps = l_default_tcp.tccps_storage.as_mut_ptr();
    for i in 0..l_image.numcomps as usize {
        let tccp = &mut l_default_tcp.tccps_storage[i];
        tccp.stepsizes_storage
            .resize(OPJ_J2K_MAXBANDS as usize, opj_stepsize::default());
        tccp.stepsizes = tccp.stepsizes_storage.as_mut_ptr();
        tccp.prcw_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
        tccp.prcw = tccp.prcw_storage.as_mut_ptr();
        tccp.prch_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
        tccp.prch = tccp.prch_storage.as_mut_ptr();
    }

    l_default_tcp.m_mct_records_storage.resize(
        OPJ_J2K_MCT_DEFAULT_NB_RECORDS as usize,
        opj_mct_data::default(),
    );
    l_default_tcp.m_nb_max_mct_records = OPJ_J2K_MCT_DEFAULT_NB_RECORDS;

    l_default_tcp.m_mcc_records_storage.resize(
        OPJ_J2K_MCC_DEFAULT_NB_RECORDS as usize,
        opj_simple_mcc_decorrelation_data::default(),
    );
    l_default_tcp.m_nb_max_mcc_records = OPJ_J2K_MCC_DEFAULT_NB_RECORDS;

    for i in 0..l_image.numcomps as usize {
        // Components wider than 31 bits are decoded by the wide pipeline,
        // which derives its (i64) DC level shift from the precision.
        if l_image.comps_storage[i].sgnd == 0 && l_image.comps_storage[i].prec <= 31 {
            l_default_tcp.tccps_storage[i].m_dc_level_shift =
                1i32 << (l_image.comps_storage[i].prec - 1);
        }
    }

    // The tiles' tile-component parameters are not allocated here (C
    // callocs them for every tile): they are only written from the tile's
    // own headers, after `opj_j2k::materialize_tile_tcp` copied the default
    // ones in at the tile's first SOT. Memory then follows the tiles present
    // in the stream, not tiles x components declared by a few SIZ bytes.

    image::opj_image_comp_header_update(l_image, l_cp);
    p_j2k.allocate_tile_element_cstr_index();

    p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_MH;

    1
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_com` (openjpeg/src/lib/openjp2/j2k.c:2498).
    pub fn write_com(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        // comment_storage holds the comment bytes including the trailing NUL
        // (both setup branches use to_bytes_with_nul), so the on-wire comment
        // length excludes that NUL.
        let l_comment_size = (p_j2k.m_cp.comment_storage.len() as u32).saturating_sub(1);
        let l_total_com_size = l_comment_size + 6;

        if l_total_com_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            let encoder = &mut p_j2k.m_specific_param.m_encoder;
            encoder
                .m_header_tile_data_storage
                .resize(l_total_com_size as usize, 0);
            encoder.m_header_tile_data_size = l_total_com_size;
        }

        let l_header_data = &mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage
            [..l_total_com_size as usize];
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_COM, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_total_com_size - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], 1, 2);
        offset += 2;
        l_header_data[offset..offset + l_comment_size as usize]
            .copy_from_slice(&p_j2k.m_cp.comment_storage[..l_comment_size as usize]);

        if p_stream
            .write_all(&l_header_data[..l_total_com_size as usize])
            .is_err()
        {
            return false;
        }

        true
    }
}

/// Read (and intentionally discard) a COM comment-marker segment.
///
/// This is a deliberate no-op, faithful to the C reference (`opj_j2k_read_com`
/// `OPJ_UNUSED`s all inputs and returns true): on decode the comment payload is
/// consumed by the generic marker-length skip and its content is ignored. The
/// function still has to exist because the marker dispatcher requires a
/// `Some(handler)` for COM — a `None` handler is treated as an error
/// ("Marker handler function is missing"). Returns `1` (success).
///
/// Original C function: `opj_j2k_read_com` (openjpeg/src/lib/openjp2/j2k.c:2563).
pub fn opj_j2k_read_com(
    _p_j2k: &mut opj_j2k,
    _p_header_data: &mut [u8],
    _p_manager: &mut dyn event::EventReporter,
) -> i32 {
    1
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_cod` (openjpeg/src/lib/openjp2/j2k.c:2582).
    pub fn write_cod(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let tile = p_j2k.m_current_tile_number as usize;
        let l_code_size = 9 + p_j2k.get_sp_cod_sp_coc_size(p_j2k.m_current_tile_number, 0);
        let mut l_remaining_size = l_code_size;

        // Copy the tcp scalars before the write_sp_cod_sp_coc call re-borrows p_j2k.
        let (csty, prg, numlayers, mct) = {
            let l_tcp = &p_j2k.m_cp.tcps_storage[tile];
            (l_tcp.csty, l_tcp.prg, l_tcp.numlayers, l_tcp.mct)
        };

        let mut l_header_data = vec![0u8; l_code_size as usize];
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_COD, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_code_size - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], csty, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], prg as u32, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], numlayers, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], mct, 1);
        offset += 1;

        l_remaining_size -= 9;
        let ok = p_j2k.write_sp_cod_sp_coc(
            p_j2k.m_current_tile_number,
            0,
            &mut l_header_data[offset..],
            &mut l_remaining_size,
            p_manager,
        );
        if !ok {
            p_manager.emit(event::EventKind::Error, "Error writing COD marker");
            return false;
        }

        if l_remaining_size != 0 {
            p_manager.emit(event::EventKind::Error, "Error writing COD marker");
            return false;
        }

        if p_stream
            .write_all(&l_header_data[..l_code_size as usize])
            .is_err()
        {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_cod` (openjpeg/src/lib/openjp2/j2k.c:2665).
pub fn opj_j2k_read_cod(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let m_layer = p_j2k.m_cp.m_specific_param.m_dec.m_layer;
    let is_tph = p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH;
    // T.801 Table A.8: array- (2) and wavelet-based (4) multiple component
    // transforms, alone or together (6), with the MCT capability.
    let l_part2_mct =
        p_j2k.m_cp.rsiz & (part2::RSIZ_PART2 | part2::RSIZ_MCT) == part2::RSIZ_PART2 | part2::RSIZ_MCT;
    let mut p_header_size = p_header_data.len() as u32;
    let mut offset = 0usize;
    // Components with their own COC in this header keep it.
    let l_has_coc = p_j2k.comp_markers_seen(COMP_MARKER_COC);
    let mut l_saved_tccp0 = None;

    // Write the COD scalars into the in-use tcp, scoped so p_j2k is free again for
    // the read_sp_cod_sp_coc delegation below.
    {
        let l_tcp: &mut opj_tcp = if is_tph {
            let tile = p_j2k.m_current_tile_number as usize;
            &mut p_j2k.m_cp.tcps_storage[tile]
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap()
        };

        l_tcp.cod = true;

        if p_header_size < 5 {
            p_manager.emit(event::EventKind::Error, "Error reading COD marker");
            return 0;
        }

        l_tcp.csty = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        if (l_tcp.csty & !(J2K_CP_CSTY_PRT | J2K_CP_CSTY_SOP | J2K_CP_CSTY_EPH)) != 0 {
            // T.801 Table A.5: bits 3 / 4 are the code-block anchor point
            // offsets zx / zy (I.2), defined only for Part 2 codestreams.
            let cbap_only = l_tcp.csty
                & !(J2K_CP_CSTY_PRT | J2K_CP_CSTY_SOP | J2K_CP_CSTY_EPH | 0x18)
                == 0;
            if !(cbap_only && p_j2k.m_cp.rsiz & 0x8000 != 0) {
                p_manager.emit(event::EventKind::Error, "Unknown Scod value in COD marker");
                return 0;
            }
        }

        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        if l_tcp.csty & 0x18 != 0 && l_tmp >= 2 {
            p_manager.emit(
                event::EventKind::Error,
                "Code-block anchor points (T.801 I.2) are supported with the LRCP and RLCP progressions only",
            );
            return 0;
        }
        l_tcp.prg = match l_tmp {
            0 => Lrcp,
            1 => Rlcp,
            2 => Rpcl,
            3 => Pcrl,
            4 => Cprl,
            _ => Unknown,
        };
        if l_tcp.prg == Unknown {
            p_manager.emit(
                event::EventKind::Error,
                "Unknown progression order in COD marker",
            );
            l_tcp.prg = Unknown;
        }

        l_tcp.numlayers = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        offset += 2;
        if l_tcp.numlayers < 1 || l_tcp.numlayers > 65535 {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid number of layers in COD marker",
            );
            return 0;
        }

        l_tcp.num_layers_to_decode = if m_layer != 0 {
            m_layer
        } else {
            l_tcp.numlayers
        };

        l_tcp.mct = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        if l_tcp.mct > 1 && !(l_part2_mct && matches!(l_tcp.mct, 2 | 4 | 6)) {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid multiple component transformation",
            );
            return 0;
        }

        p_header_size -= 5;
        if l_has_coc.first() == Some(&true) {
            l_saved_tccp0 = Some(l_tcp.tccps_storage[0].clone());
        }
        let csty = l_tcp.csty;
        for i in 0..l_nb_comp as usize {
            if i == 0 || l_has_coc.get(i) != Some(&true) {
                l_tcp.tccps_storage[i].csty = csty & J2K_CCP_CSTY_PRT;
            }
        }
    }

    p_j2k.m_specific_param.m_decoder.m_p2_in_coc = false;
    let ok = p_j2k.read_sp_cod_sp_coc(0, &p_header_data[offset..], &mut p_header_size, p_manager);
    if ok == 0 {
        p_manager.emit(event::EventKind::Error, "Error reading COD marker");
        return 0;
    }
    {
        let numres = if is_tph {
            p_j2k.m_cp.tcps_storage[p_j2k.m_current_tile_number as usize].tccps_storage[0].numresolutions
        } else {
            p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref().unwrap().tccps_storage[0]
                .numresolutions
        };
        let l_tcp: &mut opj_tcp = if is_tph {
            &mut p_j2k.m_cp.tcps_storage[p_j2k.m_current_tile_number as usize]
        } else {
            p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref_mut().unwrap()
        };
        // A COD naming a DFS without precinct sizes takes NL from that DFS
        // marker at the end of the main header (`read_sp_cod_sp_coc`).
        let pending = l_tcp.tccps_storage[0].p2.nl_from_dfs;
        l_tcp.p2.cod_nl_from_dfs = pending;
        l_tcp.p2.cod_numres = if pending != 0 { 0 } else { numres };
    }

    if p_header_size != 0 {
        p_manager.emit(event::EventKind::Error, "Error reading COD marker");
        return 0;
    }

    p_j2k.copy_tile_component_parameters(&l_has_coc);
    if let Some(l_tccp0) = l_saved_tccp0 {
        let is_tph = p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH;
        let tile = p_j2k.m_current_tile_number as usize;
        let l_tcp: &mut opj_tcp = if is_tph {
            &mut p_j2k.m_cp.tcps_storage[tile]
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap()
        };
        l_tcp.tccps_storage[0] = l_tccp0;
    }
    1
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_coc` (openjpeg/src/lib/openjp2/j2k.c:2792).
    pub fn write_coc(
        &mut self,
        p_comp_no: u32,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_nb_comps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_comp_room = if l_nb_comps <= 256 { 1 } else { 2 };
        let l_coc_size =
            5 + l_comp_room + p_j2k.get_sp_cod_sp_coc_size(p_j2k.m_current_tile_number, p_comp_no);
        if l_coc_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_coc_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_coc_size;
        }

        // Move the header scratch out so write_coc_in_memory can take &mut p_j2k
        // without aliasing it; restored after streaming (heap buffer preserved).
        let mut buf =
            core::mem::take(&mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage);
        let result =
            p_j2k.write_coc_in_memory(p_comp_no, &mut buf[..l_coc_size as usize], p_manager);
        let ok = match result {
            Ok(l_written_size) => p_stream.write_all(&buf[..l_written_size as usize]).is_ok(),
            Err(_) => false,
        };
        p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage = buf;

        ok
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_compare_coc` (openjpeg/src/lib/openjp2/j2k.c:2843).
    pub fn compare_coc(&self, p_first_comp_no: u32, p_second_comp_no: u32) -> bool {
        let p_j2k = self;
        let l_cp = &p_j2k.m_cp;
        let l_tcp = &l_cp.tcps_storage[p_j2k.m_current_tile_number as usize];

        if l_tcp.tccps_storage[p_first_comp_no as usize].csty
            != l_tcp.tccps_storage[p_second_comp_no as usize].csty
        {
            return false;
        }

        p_j2k.compare_sp_cod_sp_coc(
            p_j2k.m_current_tile_number,
            p_first_comp_no,
            p_second_comp_no,
        )
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_coc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:2864).
    pub fn write_coc_in_memory(
        &mut self,
        p_comp_no: u32,
        p_data: &mut [u8],
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, J2kMarkerWriteError> {
        let p_j2k = self;
        let tile = p_j2k.m_current_tile_number as usize;
        let l_nb_comps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_comp_room = if l_nb_comps <= 256 { 1 } else { 2 };
        let l_coc_size =
            5 + l_comp_room + p_j2k.get_sp_cod_sp_coc_size(p_j2k.m_current_tile_number, p_comp_no);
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
        let ok = p_j2k.write_sp_cod_sp_coc(
            p_j2k.m_current_tile_number,
            0,
            &mut p_data[offset..],
            &mut l_remaining_size,
            p_manager,
        );
        if !ok {
            return Err(J2kMarkerWriteError::CocBodyWriteFailed);
        }
        Ok(l_coc_size)
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_max_coc_size` (openjpeg/src/lib/openjp2/j2k.c:2914).
    pub fn get_max_coc_size(&self) -> u32 {
        let p_j2k = self;
        let l_nb_tiles = p_j2k.m_cp.tw * p_j2k.m_cp.th;
        let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let mut l_max = 0u32;

        for i in 0..l_nb_tiles {
            for j in 0..l_nb_comp {
                l_max = l_max.max(p_j2k.get_sp_cod_sp_coc_size(i, j));
            }
        }

        6 + l_max
    }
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
        p_manager.emit(event::EventKind::Error, "Error reading COC marker");
        return 0;
    }
    let mut offset = 0usize;
    let l_comp_no = cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_comp_room);
    offset += l_comp_room as usize;
    p_header_size -= l_comp_room + 1;
    if l_comp_no >= l_nb_comp {
        p_manager.emit(
            event::EventKind::Error,
            "Error reading COC marker (bad number of components)",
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

    p_j2k.m_specific_param.m_decoder.m_p2_in_coc = true;
    let sp_ok = p_j2k.read_sp_cod_sp_coc(
        l_comp_no,
        &p_header_data[offset..],
        &mut p_header_size,
        p_manager,
    );
    p_j2k.m_specific_param.m_decoder.m_p2_in_coc = false;
    if sp_ok == 0 {
        p_manager.emit(event::EventKind::Error, "Error reading COC marker");
        return 0;
    }

    if p_header_size != 0 {
        p_manager.emit(event::EventKind::Error, "Error reading COC marker");
        return 0;
    }

    p_j2k.mark_comp_marker(l_comp_no, COMP_MARKER_COC);
    1
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_qcd` (openjpeg/src/lib/openjp2/j2k.c:3001).
    pub fn write_qcd(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_qcd_size = 4 + p_j2k.get_s_qcd_s_qcc_size(p_j2k.m_current_tile_number, 0);
        let mut l_remaining_size = l_qcd_size;

        let mut l_header_data = vec![0u8; l_qcd_size as usize];
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_QCD, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_qcd_size - 2, 2);
        offset += 2;
        l_remaining_size -= 4;

        let ok = p_j2k.write_s_qcd_s_qcc(
            p_j2k.m_current_tile_number,
            0,
            &mut l_header_data[offset..],
            &mut l_remaining_size,
            p_manager,
        );
        if !ok {
            p_manager.emit(event::EventKind::Error, "Error writing QCD marker");
            return false;
        }

        if l_remaining_size != 0 {
            p_manager.emit(event::EventKind::Error, "Error writing QCD marker");
            return false;
        }

        if p_stream.write_all(&l_header_data).is_err() {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_qcd` (openjpeg/src/lib/openjp2/j2k.c:3069).
pub fn opj_j2k_read_qcd(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let mut p_header_size = p_header_data.len() as u32;
    // Components with their own QCC in this header keep it.
    let l_has_qcc = p_j2k.comp_markers_seen(COMP_MARKER_QCC);
    let l_saved_tccp0 = if l_has_qcc.first() == Some(&true) {
        let tile = p_j2k.m_current_tile_number as usize;
        if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            p_j2k.m_cp.tcps_storage[tile].tccps_storage.first().cloned()
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref()
                .and_then(|tcp| tcp.tccps_storage.first().cloned())
        }
    } else {
        None
    };
    let ok = p_j2k.read_s_qcd_s_qcc(0, p_header_data, &mut p_header_size, p_manager);
    if ok == 0 {
        p_manager.emit(event::EventKind::Error, "Error reading QCD marker");
        return 0;
    }
    let numcomps = p_j2k.m_private_image_storage.as_deref().map_or(0, |i| i.numcomps);
    for compno in 0..numcomps {
        p_j2k.mark_comp_marker(compno, COMP_MARKER_QCD);
    }

    if p_header_size != 0 {
        p_manager.emit(event::EventKind::Error, "Error reading QCD marker");
        return 0;
    }

    p_j2k.copy_tile_quantization_parameters(&l_has_qcc);
    if let Some(l_tccp0) = l_saved_tccp0 {
        let tile = p_j2k.m_current_tile_number as usize;
        let l_tcp: &mut opj_tcp = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            &mut p_j2k.m_cp.tcps_storage[tile]
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap()
        };
        l_tcp.tccps_storage[0] = l_tccp0;
    }
    1
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_qcc` (openjpeg/src/lib/openjp2/j2k.c:3097).
    pub fn write_qcc(
        &mut self,
        p_comp_no: u32,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_qcc_size = 5
            + p_j2k.get_s_qcd_s_qcc_size(p_j2k.m_current_tile_number, p_comp_no)
            + if l_numcomps <= 256 { 0 } else { 1 };
        if l_qcc_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_qcc_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_qcc_size;
        }

        // Move the header scratch out so write_qcc_in_memory can take &mut p_j2k
        // without aliasing it; restored after streaming (heap buffer preserved).
        let mut buf =
            core::mem::take(&mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage);
        let result =
            p_j2k.write_qcc_in_memory(p_comp_no, &mut buf[..l_qcc_size as usize], p_manager);
        let ok = match result {
            Ok(l_written_size) => p_stream.write_all(&buf[..l_written_size as usize]).is_ok(),
            Err(_) => false,
        };
        p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage = buf;

        ok
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_compare_qcc` (openjpeg/src/lib/openjp2/j2k.c:3142).
    pub fn compare_qcc(&self, p_first_comp_no: u32, p_second_comp_no: u32) -> bool {
        let p_j2k = self;
        p_j2k.compare_s_qcd_s_qcc(
            p_j2k.m_current_tile_number,
            p_first_comp_no,
            p_second_comp_no,
        )
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_qcc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:3149).
    pub fn write_qcc_in_memory(
        &mut self,
        p_comp_no: u32,
        p_data: &mut [u8],
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, J2kMarkerWriteError> {
        let p_j2k = self;
        let numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let comp_room = if numcomps <= 256 { 1 } else { 2 };
        let quantization_payload_size =
            p_j2k.get_s_qcd_s_qcc_size(p_j2k.m_current_tile_number, p_comp_no);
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

        let ok = p_j2k.write_s_qcd_s_qcc(
            p_j2k.m_current_tile_number,
            p_comp_no,
            &mut p_data[offset..],
            &mut l_remaining_size,
            p_manager,
        );
        if !ok {
            return Err(J2kMarkerWriteError::QccBodyWriteFailed);
        }

        Ok(l_qcc_size)
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_max_qcc_size` (openjpeg/src/lib/openjp2/j2k.c:3199).
    pub fn get_max_qcc_size(&mut self) -> u32 {
        let p_j2k = self;
        p_j2k.get_max_coc_size()
    }
}

/// Original C function: `opj_j2k_read_qcc` (openjpeg/src/lib/openjp2/j2k.c:3211).
pub fn opj_j2k_read_qcc(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let l_num_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let mut p_header_size = p_header_data.len() as u32;
    let mut offset = 0usize;
    let comp_room = if l_num_comp <= 256 { 1 } else { 2 };

    if p_header_size < comp_room {
        p_manager.emit(event::EventKind::Error, "Error reading QCC marker");
        return 0;
    }
    let l_comp_no = cio::opj_read_bytes_be_buf(&p_header_data[offset..], comp_room);
    offset += comp_room as usize;
    p_header_size -= comp_room;
    if l_comp_no >= l_num_comp {
        p_manager.emit(
            event::EventKind::Error,
            "Invalid component number regarding the number of components",
        );
        return 0;
    }

    let ok = p_j2k.read_s_qcd_s_qcc(
        l_comp_no,
        &p_header_data[offset..],
        &mut p_header_size,
        p_manager,
    );
    if ok == 0 {
        p_manager.emit(event::EventKind::Error, "Error reading QCC marker");
        return 0;
    }

    if p_header_size != 0 {
        p_manager.emit(event::EventKind::Error, "Error reading QCC marker");
        return 0;
    }

    p_j2k.mark_comp_marker(l_comp_no, COMP_MARKER_QCC);
    1
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_poc` (openjpeg/src/lib/openjp2/j2k.c:3291).
    pub fn write_poc(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let tile = p_j2k.m_current_tile_number as usize;
        let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_nb_poc = 1u32.wrapping_add(p_j2k.m_cp.tcps_storage[tile].numpocs);
        let l_poc_room = if l_nb_comp <= 256 { 1 } else { 2 };
        let l_poc_size = 4u32.wrapping_add(
            (5u32.wrapping_add(2u32.wrapping_mul(l_poc_room))).wrapping_mul(l_nb_poc),
        );
        if l_poc_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_poc_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_poc_size;
        }

        // Move the header scratch out so write_poc_in_memory can take &mut p_j2k
        // without aliasing it; the heap buffer (and m_header_tile_data) is preserved
        // across the move and restored below.
        let mut buf =
            core::mem::take(&mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage);
        let _l_written_size = p_j2k.write_poc_in_memory(&mut buf[..l_poc_size as usize]);
        let write_ok = p_stream.write_all(&buf[..l_poc_size as usize]).is_ok();
        p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage = buf;

        write_ok
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_poc_in_memory` (openjpeg/src/lib/openjp2/j2k.c:3346).
    pub fn write_poc_in_memory(&mut self, p_data: &mut [u8]) -> u32 {
        let p_j2k = self;
        let tile = p_j2k.m_current_tile_number as usize;
        let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        // Copy the scalar clamps before taking the mutable poc borrow below.
        let l_numresolutions = p_j2k.m_cp.tcps_storage[tile].tccps_storage[0].numresolutions;
        let l_tcp = &mut p_j2k.m_cp.tcps_storage[tile];
        let l_numlayers = l_tcp.numlayers;
        let l_nb_poc = 1u32.wrapping_add(l_tcp.numpocs);
        let l_poc_room = if l_nb_comp <= 256 { 1 } else { 2 };
        let l_poc_size = 4u32.wrapping_add(
            (5u32.wrapping_add(2u32.wrapping_mul(l_poc_room))).wrapping_mul(l_nb_poc),
        );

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
            l_current_poc.resno1 =
                (l_current_poc.resno1 as i32).min(l_numresolutions as i32) as u32;
            l_current_poc.compno1 = (l_current_poc.compno1 as i32).min(l_nb_comp as i32) as u32;
        }

        l_poc_size
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_max_poc_size` (openjpeg/src/lib/openjp2/j2k.c:3433).
    pub fn get_max_poc_size(&self) -> u32 {
        let p_j2k = self;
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_max_toc_size` (openjpeg/src/lib/openjp2/j2k.c:3453).
    pub fn get_max_toc_size(&self) -> u32 {
        let p_j2k = self;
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_specific_header_sizes` (openjpeg/src/lib/openjp2/j2k.c:3472).
    pub fn get_specific_header_sizes(&mut self) -> u32 {
        let p_j2k = self;
        let mut l_nb_bytes = 0u32;
        let l_nb_comps = p_j2k
            .m_private_image_storage
            .as_deref()
            .unwrap()
            .numcomps
            .wrapping_sub(1);

        l_nb_bytes = l_nb_bytes.wrapping_add(p_j2k.get_max_toc_size());

        if !(u32::from(p_j2k.m_cp.rsiz) >= u32::from(OPJ_PROFILE_CINEMA_2K)
            && u32::from(p_j2k.m_cp.rsiz) <= u32::from(OPJ_PROFILE_CINEMA_S4K))
        {
            let l_coc_bytes = p_j2k.get_max_coc_size();
            l_nb_bytes = l_nb_bytes.wrapping_add(l_nb_comps.wrapping_mul(l_coc_bytes));

            let l_qcc_bytes = p_j2k.get_max_qcc_size();
            l_nb_bytes = l_nb_bytes.wrapping_add(l_nb_comps.wrapping_mul(l_qcc_bytes));
        }

        l_nb_bytes = l_nb_bytes.wrapping_add(p_j2k.get_max_poc_size());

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
}

/// Original C function: `opj_j2k_read_poc` (openjpeg/src/lib/openjp2/j2k.c:3526).
pub fn opj_j2k_read_poc(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let l_comp_room = if l_nb_comp <= 256 { 1 } else { 2 };
    let l_chunk_size = 5u32.wrapping_add(2u32.wrapping_mul(l_comp_room));
    let mut l_current_poc_nb = p_header_size / l_chunk_size;
    let l_current_poc_remaining = p_header_size % l_chunk_size;

    if l_current_poc_nb == 0 || l_current_poc_remaining != 0 {
        p_manager.emit(event::EventKind::Error, "Error reading POC marker");
        return 0;
    }

    let is_tph = p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH;
    // First POC of this tile's own headers: drop the inherited main-header ones.
    let l_replace_main_pocs = is_tph
        && p_j2k
            .m_specific_param
            .m_decoder
            .m_tiles_with_poc
            .insert(p_j2k.m_current_tile_number);
    let l_tcp: &mut opj_tcp = if is_tph {
        let tile = p_j2k.m_current_tile_number as usize;
        &mut p_j2k.m_cp.tcps_storage[tile]
    } else {
        p_j2k
            .m_specific_param
            .m_decoder
            .m_default_tcp_storage
            .as_deref_mut()
            .unwrap()
    };
    let l_old_poc_nb = if l_tcp.poc && !l_replace_main_pocs {
        l_tcp.numpocs.wrapping_add(1)
    } else {
        0
    };
    l_current_poc_nb = l_current_poc_nb.wrapping_add(l_old_poc_nb);

    // ISO/IEC 15444-1 A.6.6 limits the number of progression order changes
    // only through Lpoc (up to 9,361 per marker), and the tile-part headers
    // of a tile may each add more; C stops at 31. Bound the total so the
    // packet iterators (one per change) stay reasonable; reserve fallibly.
    if l_current_poc_nb > OPJ_J2K_MAX_POCS_PER_TILE
        || !l_tcp.pocs.try_reserve_total(l_current_poc_nb as usize)
    {
        p_manager.emit(event::EventKind::Error, "Too many POCs");
        return 0;
    }

    l_tcp.poc = true;
    let l_numlayers = l_tcp.numlayers;

    let mut offset = 0usize;
    for pocno in l_old_poc_nb..l_current_poc_nb {
        let l_current_poc = &mut l_tcp.pocs[pocno as usize];
        l_current_poc.resno0 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        l_current_poc.compno0 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_comp_room);
        offset += l_comp_room as usize;
        l_current_poc.layno1 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
        l_current_poc.layno1 = l_current_poc.layno1.min(l_numlayers);
        offset += 2;
        l_current_poc.resno1 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        l_current_poc.compno1 = cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_comp_room);
        offset += l_comp_room as usize;
        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        l_current_poc.prg = match l_tmp {
            0 => Lrcp,
            1 => Rlcp,
            2 => Rpcl,
            3 => Pcrl,
            4 => Cprl,
            _ => Unknown,
        };
        l_current_poc.compno1 = l_current_poc.compno1.min(l_nb_comp);
    }

    l_tcp.numpocs = l_current_poc_nb.wrapping_sub(1);
    1
}

/// Original C function: `opj_j2k_read_crg` (openjpeg/src/lib/openjp2/j2k.c:3617).
pub fn opj_j2k_read_crg(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;

    if p_header_size != l_nb_comp.wrapping_mul(4) {
        p_manager.emit(event::EventKind::Error, "Error reading CRG marker");
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_tlm` (openjpeg/src/lib/openjp2/j2k.c:3659).
pub fn opj_j2k_read_tlm(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let mut p_header_size = p_header_data.len() as u32;
    let l_tlm = &mut p_j2k.m_specific_param.m_decoder.m_tlm;

    if p_header_size < 2 {
        p_manager.emit(event::EventKind::Error, "Error reading TLM marker.");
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
            "opj_j2k_read_tlm(): ST = 3 is invalid.",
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
            "opj_j2k_read_tlm(): TLM marker not of expected size.",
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
            "opj_j2k_read_tlm(): too many TLM markers.",
        );
        return 1;
    }

    let l_new_count = l_tlm.m_entries_count.wrapping_add(l_num_tileparts) as usize;
    l_tlm
        .m_tile_part_infos_storage
        .resize(l_new_count, opj_j2k_tlm_tile_part_info::default());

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
                "opj_j2k_read_tlm(): invalid tile number",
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
pub fn opj_j2k_read_plm(
    _p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;

    if p_header_size < 1 {
        p_manager.emit(event::EventKind::Error, "Error reading PLM marker");
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_plt` (openjpeg/src/lib/openjp2/j2k.c:3857).
pub fn opj_j2k_read_plt(
    _p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    let mut l_packet_len = 0u32;

    if p_header_size < 1 {
        p_manager.emit(event::EventKind::Error, "Error reading PLT marker");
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
        p_manager.emit(event::EventKind::Error, "Error reading PLT marker");
        return 0;
    }

    1
}

/// Original C function: `opj_j2k_read_ppm` (openjpeg/src/lib/openjp2/j2k.c:3911).
pub fn opj_j2k_read_ppm(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    {
        let p_header_size = p_header_data.len() as u32;
        if p_header_size < 2 {
            p_manager.emit(event::EventKind::Error, "Error reading PPM marker");
            return 0;
        }

        let l_cp = &mut p_j2k.m_cp;
        l_cp.ppm = true;

        let mut offset = 0usize;
        let l_z_ppm = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        let marker_payload_size = p_header_size.wrapping_sub(1);

        if l_cp.ppm_markers_storage.is_empty() {
            let l_new_count = l_z_ppm.wrapping_add(1);
            l_cp.ppm_markers_storage
                .resize(l_new_count as usize, opj_ppx_struct::default());
            l_cp.ppm_marker_data_storage
                .resize(l_new_count as usize, Vec::new());
            l_cp.ppm_markers_count = l_new_count;
        } else if l_cp.ppm_markers_count <= l_z_ppm {
            let l_new_count = l_z_ppm.wrapping_add(1);
            l_cp.ppm_markers_storage
                .resize(l_new_count as usize, opj_ppx_struct::default());
            l_cp.ppm_marker_data_storage
                .resize(l_new_count as usize, Vec::new());
            l_cp.ppm_markers_count = l_new_count;
        }

        if !l_cp.ppm_markers_storage[l_z_ppm as usize].m_data.is_null() {
            p_manager.emit(event::EventKind::Error, "Zppm already read");
            return 0;
        }

        l_cp.ppm_marker_data_storage[l_z_ppm as usize] = p_header_data[offset..].to_vec();
        let data_ptr = l_cp.ppm_marker_data_storage[l_z_ppm as usize].as_mut_ptr();
        let marker = &mut l_cp.ppm_markers_storage[l_z_ppm as usize];
        marker.m_data = data_ptr;
        marker.m_data_size = marker_payload_size;

        1
    }
}

/// Original C function: `opj_j2k_merge_ppm` (openjpeg/src/lib/openjp2/j2k.c:3989).
///
/// `chunks` receives one `(offset, length)` range into the merged buffer per
/// `Nppm` field, i.e. per tile-part in codestream order (see
/// [`opj_j2k::select_ppm_tile_data`]).
pub fn opj_j2k_merge_ppm(
    cp: &mut opj_cp,
    chunks: &mut Vec<(usize, usize)>,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    chunks.clear();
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
                    p_manager.emit(event::EventKind::Error, "Not enough bytes to read Nppm");
                    return false;
                }
                let l_n_ppm = cio::opj_read_bytes_be_buf(&marker_data[offset..], 4);
                offset += 4;
                if ppm_buffer_storage.len() > (u32::MAX.wrapping_sub(l_n_ppm)) as usize {
                    p_manager.emit(event::EventKind::Error, "Too large value for Nppm");
                    return false;
                }
                chunks.push((ppm_buffer_storage.len(), l_n_ppm as usize));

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
        p_manager.emit(event::EventKind::Error, "Corrupted PPM markers");
        return false;
    }

    cp.ppm_buffer_storage = ppm_buffer_storage;
    cp.ppm_len = cp.ppm_buffer_storage.len() as u32;
    cp.ppm_data_off = 0;
    cp.ppm_data_size = cp.ppm_len;
    cp.ppm_markers_count = 0;
    cp.ppm_markers_storage.clear();
    cp.ppm_marker_data_storage.clear();

    true
}

/// Original C function: `opj_j2k_read_ppt` (openjpeg/src/lib/openjp2/j2k.c:4132).
pub fn opj_j2k_read_ppt(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    if p_header_size < 2 {
        p_manager.emit(event::EventKind::Error, "Error reading PPT marker");
        return 0;
    }

    if p_j2k.m_cp.ppm {
        p_manager.emit(event::EventKind::Error, "Error reading PPT marker: packet header have been previously found in the main header (PPM marker).");
        return 0;
    }

    let tile = p_j2k.m_current_tile_number as usize;
    let l_tcp = &mut p_j2k.m_cp.tcps_storage[tile];
    l_tcp.ppt = true;

    let mut offset = 0usize;
    let l_z_ppt = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    offset += 1;
    let marker_payload_size = p_header_size.wrapping_sub(1);

    if l_tcp.ppt_markers_storage.is_empty() || l_tcp.ppt_markers_count <= l_z_ppt {
        let l_new_count = l_z_ppt.wrapping_add(1);
        l_tcp
            .ppt_markers_storage
            .resize(l_new_count as usize, opj_ppx_struct::default());
        l_tcp
            .ppt_marker_data_storage
            .resize(l_new_count as usize, Vec::new());
        l_tcp.ppt_markers_count = l_new_count;
    }

    if !l_tcp.ppt_markers_storage[l_z_ppt as usize].m_data.is_null() {
        p_manager.emit(event::EventKind::Error, "Zppt already read");
        return 0;
    }

    l_tcp.ppt_marker_data_storage[l_z_ppt as usize] = p_header_data[offset..].to_vec();
    let data_ptr = l_tcp.ppt_marker_data_storage[l_z_ppt as usize].as_mut_ptr();
    let l_current_ppt_marker = &mut l_tcp.ppt_markers_storage[l_z_ppt as usize];
    l_current_ppt_marker.m_data = data_ptr;
    l_current_ppt_marker.m_data_size = marker_payload_size;

    1
}

/// Original C function: `opj_j2k_merge_ppt` (openjpeg/src/lib/openjp2/j2k.c:4217).
pub fn opj_j2k_merge_ppt(tcp: &mut opj_tcp, p_manager: &mut dyn event::EventReporter) -> bool {
    if tcp.ppt_merged {
        p_manager.emit(
            event::EventKind::Error,
            "opj_j2k_merge_ppt() has already been called",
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
    tcp.ppt_merged = true;
    tcp.ppt_len = tcp.ppt_buffer_storage.len() as u32;
    tcp.ppt_markers_count = 0;
    tcp.ppt_markers_storage.clear();
    tcp.ppt_marker_data_storage.clear();

    tcp.ppt_data_off = 0;
    tcp.ppt_data_size = tcp.ppt_len;
    true
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_tlm` (openjpeg/src/lib/openjp2/j2k.c:4270).
    pub fn write_tlm(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let size_per_tile_part;
        let encoder = &mut p_j2k.m_specific_param.m_encoder;

        if encoder.m_total_tile_parts > 10921 {
            p_manager.emit(
                event::EventKind::Error,
                "A maximum of 10921 tile-parts are supported currently when writing TLM marker",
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
            encoder.m_header_tile_data_size = l_tlm_size;
        }

        encoder.m_tlm_start = p_stream.stream_position().unwrap_or(0) as i64;
        let l_header_data = &mut encoder.m_header_tile_data_storage[..l_tlm_size as usize];
        l_header_data.fill(0);
        let mut offset = 0usize;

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

        if p_stream
            .write_all(&l_header_data[..l_tlm_size as usize])
            .is_err()
        {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_sot` (openjpeg/src/lib/openjp2/j2k.c:4355).
    pub fn write_sot(
        &mut self,
        p_data: &mut [u8],
        p_data_written: &mut u32,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let _ = p_stream;

        if p_data.len() < 12 {
            p_j2k.note_out_of_space();
            p_manager.emit(
                event::EventKind::Error,
                "Not enough bytes in output buffer to write SOT marker",
            );
            return false;
        }
        let Some(m_nb_tile_parts) = p_j2k
            .m_cp
            .tcps_storage
            .get(p_j2k.m_current_tile_number as usize)
            .map(|tcp| tcp.m_nb_tile_parts)
        else {
            return false;
        };
        // The tile-part count (TNsot) and the TLM table were sized by
        // opj_j2k_calculate_tp. Some POC / tile-part combinations make the
        // writer emit more parts than were counted (C then overruns its TLM
        // buffer and writes inconsistent TPsot/TNsot); refuse instead.
        if p_j2k.m_specific_param.m_encoder.m_current_tile_part_number >= m_nb_tile_parts {
            p_manager.emit(
                event::EventKind::Error,
                "More tile-parts generated than announced; unsupported POC / tile-part combination",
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

        cio::opj_write_bytes_be_buf(&mut p_data[offset..], m_nb_tile_parts, 1);

        *p_data_written = 12;
        true
    }
}

/// Original C function: `opj_j2k_get_sot_values` (openjpeg/src/lib/openjp2/j2k.c:4415).
pub fn opj_j2k_get_sot_values(
    p_header_data: &[u8],
    p_manager: &mut dyn event::EventReporter,
) -> Option<(u32, u32, u32, u32)> {
    if p_header_data.len() != 8 {
        p_manager.emit(event::EventKind::Error, "Error reading SOT marker");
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
pub fn opj_j2k_read_sot(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let Some((current_tile_number, l_tot_len, l_current_part, mut l_num_parts)) =
        opj_j2k_get_sot_values(p_header_data, p_manager)
    else {
        p_manager.emit(event::EventKind::Error, "Error reading SOT marker");
        return 0;
    };
    p_j2k.m_current_tile_number = current_tile_number;
    let tile = current_tile_number as usize;

    if p_j2k.m_current_tile_number >= p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th) {
        p_manager.emit(event::EventKind::Error, "Invalid tile number");
        return 0;
    }

    if !p_j2k.materialize_tile_tcp(p_j2k.m_current_tile_number) {
        p_manager.emit(event::EventKind::Error, "Invalid tile number");
        return 0;
    }

    let l_tile_x = p_j2k.m_current_tile_number % p_j2k.m_cp.tw;
    let l_tile_y = p_j2k.m_current_tile_number / p_j2k.m_cp.tw;

    if (p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec < 0
        || p_j2k.m_current_tile_number == p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec as u32)
        && p_j2k.m_cp.tcps_storage[tile].m_current_tile_part_number + 1 != l_current_part as i32
    {
        p_manager.emit(
            event::EventKind::Error,
            "Invalid tile part index for tile number",
        );
        return 0;
    }

    p_j2k.m_cp.tcps_storage[tile].m_current_tile_part_number = l_current_part as i32;

    if l_tot_len != 0 && l_tot_len < 14 {
        if l_tot_len == 12 {
            p_manager.emit(
                event::EventKind::Warning,
                "Empty SOT marker detected: Psot=12.",
            );
        } else {
            p_manager.emit(
                event::EventKind::Error,
                "Psot value is not correct regards to the JPEG2000 norm.",
            );
            return 0;
        }
    }

    if l_tot_len == 0 {
        p_manager.emit(event::EventKind::Info, "Psot value of the current tile-part is equal to zero, we assuming it is the last tile-part of the codestream.");
        p_j2k.m_specific_param.m_decoder.m_last_tile_part = true;
    }

    if p_j2k.m_cp.tcps_storage[tile].m_nb_tile_parts != 0
        && l_current_part >= p_j2k.m_cp.tcps_storage[tile].m_nb_tile_parts
    {
        p_manager.emit(event::EventKind::Error, "In SOT marker, TPSot is not valid regards to the previous number of tile-part, giving up");
        p_j2k.m_specific_param.m_decoder.m_last_tile_part = true;
        return 0;
    }

    if l_num_parts != 0 {
        l_num_parts = l_num_parts.wrapping_add(u32::from(
            p_j2k.m_specific_param.m_decoder.m_nb_tile_parts_correction,
        ));
        if p_j2k.m_cp.tcps_storage[tile].m_nb_tile_parts != 0
            && l_current_part >= p_j2k.m_cp.tcps_storage[tile].m_nb_tile_parts
        {
            p_manager.emit(event::EventKind::Error, "In SOT marker, TPSot is not valid regards to the current number of tile-part, giving up");
            p_j2k.m_specific_param.m_decoder.m_last_tile_part = true;
            return 0;
        }
        if l_current_part >= l_num_parts {
            p_manager.emit(event::EventKind::Error, "In SOT marker, TPSot is not valid regards to the current number of tile-part (header), giving up");
            p_j2k.m_specific_param.m_decoder.m_last_tile_part = true;
            return 0;
        }
        p_j2k.m_cp.tcps_storage[tile].m_nb_tile_parts = l_num_parts;
    }

    if p_j2k.m_cp.tcps_storage[tile].m_nb_tile_parts != 0
        && p_j2k.m_cp.tcps_storage[tile].m_nb_tile_parts == l_current_part + 1
    {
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

    let tile_index = &mut p_j2k
        .cstr_index_storage
        .as_mut()
        .unwrap()
        .tile_index_storage[tile];
    tile_index.tileno = p_j2k.m_current_tile_number;
    tile_index.current_tpsno = l_current_part;

    if !p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid && l_num_parts > tile_index.nb_tps {
        p_manager.emit(
            event::EventKind::Warning,
            "SOT marker for tile declares more tile-parts than found in TLM marker.",
        );
        p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid = true;
    }

    if !p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid {
    } else if l_num_parts != 0 {
        tile_index.nb_tps = l_num_parts;
        tile_index.current_nb_tps = l_num_parts;
        tile_index
            .tp_index_storage
            .resize(l_num_parts as usize, openjpeg::opj_tp_index::default());
    } else {
        if tile_index.tp_index_storage.is_empty() {
            tile_index.current_nb_tps = 10;
            tile_index.tp_index_storage.resize(
                tile_index.current_nb_tps as usize,
                openjpeg::opj_tp_index::default(),
            );
        }

        if l_current_part >= tile_index.current_nb_tps {
            tile_index.current_nb_tps = l_current_part + 1;
            tile_index.tp_index_storage.resize(
                tile_index.current_nb_tps as usize,
                openjpeg::opj_tp_index::default(),
            );
        }
    }

    1
}

/// Original C function: `opj_j2k_write_plt_in_memory` (openjpeg/src/lib/openjp2/j2k.c:4751).
///
/// # Invariants
/// `p_manager` must be null or a valid event manager for the duration of the
/// call; it is only used when reporting marker-size errors.
pub fn opj_j2k_write_plt_in_memory(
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
                    "More than 255 PLT markers would be needed for current tile-part !",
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

impl opj_j2k {
    /// Original C function: `opj_j2k_write_sod` (openjpeg/src/lib/openjp2/j2k.c:4835).
    pub fn write_sod(
        &mut self,
        p_tile_coder: &mut tcd::opj_tcd,
        p_data: &mut [u8],
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, J2kSodError> {
        let p_j2k = self;
        {
            let _ = p_stream;
            let mut marker_info: Option<Box<tcd::opj_tcd_marker_info>> = None;

            if p_data.len() < 4 {
                p_j2k.note_out_of_space();
                p_manager.emit(
                    event::EventKind::Error,
                    "Not enough bytes in output buffer to write SOD marker",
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
                if let Some(tile) = p_tile_coder
                    .tcd_image_storage
                    .as_deref_mut()
                    .and_then(|tcd_image| tcd_image.tile_storage.as_deref_mut())
                {
                    tile.packno = 0;
                }
            }

            if write_plt {
                marker_info = Some(tcd::opj_tcd_marker_info_create(write_plt));
            }

            if l_remaining_data < reserved_bytes_for_plt {
                p_j2k.note_out_of_space();
                p_manager.emit(
                    event::EventKind::Error,
                    "Not enough bytes in output buffer to write SOD marker",
                );
                return Err(J2kSodError::OutputBufferTooSmall);
            }
            l_remaining_data = l_remaining_data.wrapping_sub(reserved_bytes_for_plt);

            let current_tile_number = p_j2k.m_current_tile_number;
            opj_j2k_refresh_tcd_views(
                p_tile_coder,
                &raw mut p_j2k.m_cp,
                &mut p_j2k.m_private_image_storage,
                &mut p_j2k.m_tp,
            );
            let t2_only = p_j2k.m_specific_param.m_encoder.m_tile_t2_only;
            let dest = &mut p_data[2..2 + l_remaining_data as usize];
            let encoded = if t2_only && current_tile_part_number == 0 {
                // Re-write into a grown buffer: the tile is already
                // transformed and T1-coded (see post_write_tile).
                p_tile_coder.rate_allocate_encode(dest, None, p_manager);
                p_tile_coder.t2_encode(dest, None, marker_info.as_deref_mut(), p_manager)
            } else {
                p_tile_coder.encode_tile(
                    current_tile_number,
                    dest,
                    None,
                    marker_info.as_deref_mut(),
                    p_manager,
                )
            };
            // Checks on the coded code-blocks, once T1 has run (first
            // tile-part; the t2-only re-write reuses the same blocks).
            let t1_done = matches!(encoded, Ok(_) | Err(tcd::TcdError::T2EncodeFailed));
            if current_tile_part_number == 0 && !t2_only && t1_done {
                let tcp = &p_j2k.m_cp.tcps_storage[current_tile_number as usize];
                if let Some(tile) = p_tile_coder
                    .tcd_image_storage
                    .as_deref()
                    .and_then(|img| img.tile_storage.as_deref())
                {
                    for (tilec, tccp) in tile.comps.iter().zip(&tcp.tccps_storage) {
                        let roishift = i64::from(tccp.roishift.max(0));
                        let ht = (tccp.cblksty & J2K_CCP_CBLKSTY_HT) != 0;
                        let mut too_deep = false;
                        let mut too_deep_ht = false;
                        let mut too_few_guard_bits = false;
                        let nres = tilec.numresolutions as usize;
                        for res in tilec.resolutions_storage.iter().take(nres) {
                            for band in res.bands.iter().take(res.numbands as usize) {
                                for cblk in band
                                    .precincts_storage
                                    .iter()
                                    .flat_map(|prc| prc.cblks_enc_storage.iter())
                                {
                                    // 9/7 blocks below one bit-plane hold a
                                    // "negative" numbps.
                                    let numbps = cblk.numbps as i32;
                                    // ROI (max-shift): a decoder places the
                                    // bit-planes at roishift + numbps (H.1);
                                    // ours decodes the top 62 of them (the
                                    // ROI exactly), C at most 30.
                                    too_deep |= roishift > 0 && numbps > 0 && i64::from(numbps) > 62;
                                    // More bit-planes than the band's Mb (too
                                    // few guard bits): the zero bit-plane count
                                    // would be negative.
                                    too_few_guard_bits |= numbps > band.numbps;
                                    // HT decoders (C's, ours) handle at most
                                    // 30 bit-planes in a sub-band (Mb, plus
                                    // the ROI shift), whatever the block holds.
                                    too_deep_ht |= ht
                                        && numbps > 0
                                        && i64::from(band.numbps) + roishift > 30;
                                }
                            }
                        }
                        let msg = if too_deep {
                            "ROI shift too large: bit-planes + shift exceed 62"
                        } else if too_few_guard_bits {
                            "Not enough guard bits: coefficients exceed the signalled bit-planes"
                        } else if too_deep_ht {
                            "HT code-blocks: a sub-band has more than 30 bit-planes (too high precision for the 9/7 wavelet)"
                        } else {
                            continue;
                        };
                        // C writes such streams (or fails on its buffer);
                        // neither decoder reconstructs them.
                        p_manager.emit(event::EventKind::Error, msg);
                        return Err(J2kSodError::TileEncodeFailed);
                    }
                }
            }
            let encoded_tile_bytes = match encoded {
                Ok(bytes_written) => bytes_written,
                Err(e) => {
                    // T2 runs after the transforms and T1; its only data-
                    // dependent failure is running out of output buffer.
                    if e == tcd::TcdError::T2EncodeFailed {
                        p_j2k.m_specific_param.m_encoder.m_tile_out_of_space = true;
                    }
                    p_manager.emit(event::EventKind::Error, "Cannot encode tile");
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_read_sod` (openjpeg/src/lib/openjp2/j2k.c:4978).
    pub fn read_sod(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> i32 {
        let p_j2k = self;
        let mut l_sot_length_pb_detected = false;
        let tileno = p_j2k.m_current_tile_number as usize;
        if tileno >= p_j2k.m_cp.tcps_storage.len() {
            return 0;
        }

        let l_remaining = opj_j2k_stream_remaining(p_stream);
        if p_j2k.m_specific_param.m_decoder.m_last_tile_part {
            // C: (OPJ_UINT32)(bytes_left - 2). With < 2 bytes left that wraps
            // to a huge value that C then rejects; reject explicitly here.
            if l_remaining < 2 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Tile part length size inconsistent with stream length",
                );
                return 0;
            }
            p_j2k.m_specific_param.m_decoder.m_sot_length =
                u32::try_from(l_remaining - 2).unwrap_or(u32::MAX);
        } else if p_j2k.m_specific_param.m_decoder.m_sot_length >= 2 {
            p_j2k.m_specific_param.m_decoder.m_sot_length -= 2;
        }
        let l_sot_length = p_j2k.m_specific_param.m_decoder.m_sot_length;

        // Number of bytes actually readable for this tile-part: a Psot larger
        // than the remaining stream (tolerated in non-strict mode) must not
        // drive the allocation size.
        let mut l_read_len = 0usize;
        if l_sot_length != 0 {
            if u64::from(l_sot_length) > l_remaining {
                if p_j2k.m_cp.strict {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Tile part length size inconsistent with stream length",
                    );
                    return 0;
                } else {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "Tile part length size inconsistent with stream length",
                    );
                }
            }

            if l_sot_length > u32::MAX - OPJ_COMMON_CBLK_DATA_EXTRA {
                p_manager.emit(
                    event::EventKind::Error,
                    "m_sot_length > UINT_MAX - OPJ_COMMON_CBLK_DATA_EXTRA",
                );
                return 0;
            }

            let l_tcp = &mut p_j2k.m_cp.tcps_storage[tileno];
            if l_tcp.m_data_size > u32::MAX - OPJ_COMMON_CBLK_DATA_EXTRA - l_sot_length {
                p_manager.emit(
                    event::EventKind::Error,
                    "*l_tile_len > UINT_MAX - OPJ_COMMON_CBLK_DATA_EXTRA - m_sot_length",
                );
                return 0;
            }

            l_read_len = (u64::from(l_sot_length).min(l_remaining)) as usize;
            l_tcp.m_data_storage.resize(
                l_tcp.m_data_size as usize + l_read_len + OPJ_COMMON_CBLK_DATA_EXTRA as usize,
                0,
            );
            l_tcp.m_data = l_tcp.m_data_storage.as_mut_ptr();
        } else {
            l_sot_length_pb_detected = true;
        }

        let l_current_pos = p_stream.stream_position().unwrap_or(0) as i64 - 2;
        if let Some(l_cstr_index) = p_j2k.cstr_index_storage.as_deref_mut() {
            if let Some(l_tile_index) = l_cstr_index.tile_index_storage.get_mut(tileno) {
                let l_current_tile_part = l_tile_index.current_tpsno;
                if l_current_tile_part < l_tile_index.nb_tps {
                    if let Some(l_tp_index) = l_tile_index
                        .tp_index_storage
                        .get_mut(l_current_tile_part as usize)
                    {
                        l_tp_index.end_header = l_current_pos;
                        l_tp_index.end_pos = l_current_pos + l_sot_length as i64 + 2;
                    }
                }
            }

            opj_j2k_add_tlmarker(
                p_j2k.m_current_tile_number,
                l_cstr_index,
                J2K_MS_SOD,
                l_current_pos,
                l_sot_length.wrapping_add(2),
            );
        }

        let l_tcp = &mut p_j2k.m_cp.tcps_storage[tileno];
        let l_current_read_size = if !l_sot_length_pb_detected {
            let start = l_tcp.m_data_size as usize;
            match cio::read_available(p_stream, &mut l_tcp.m_data_storage[start..start + l_read_len])
            {
                Ok(size) => size,
                Err(_) => {
                    p_manager.emit(event::EventKind::Error, "Stream too short");
                    return 0;
                }
            }
        } else {
            0
        };

        if l_current_read_size != l_sot_length as usize {
            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
        } else {
            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
        }

        l_tcp.m_data_size += l_current_read_size as u32;
        1
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_rgn` (openjpeg/src/lib/openjp2/j2k.c:5133).
    pub fn write_rgn(
        &mut self,
        p_tile_no: u32,
        p_comp_no: u32,
        nb_comps: u32,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let roishift = p_j2k.m_cp.tcps_storage[p_tile_no as usize].tccps_storage[p_comp_no as usize]
            .roishift as u32;
        let l_comp_room = if nb_comps <= 256 { 1 } else { 2 };
        let l_rgn_size = 6u32.wrapping_add(l_comp_room);

        let l_header_data =
            &mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage[..l_rgn_size as usize];
        let mut offset = 0usize;

        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], J2K_MS_RGN, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], l_rgn_size.wrapping_sub(2), 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], p_comp_no, l_comp_room);
        offset += l_comp_room as usize;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], 0, 1);
        offset += 1;
        cio::opj_write_bytes_be_buf(&mut l_header_data[offset..], roishift, 1);

        if p_stream
            .write_all(&l_header_data[..l_rgn_size as usize])
            .is_err()
        {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_eoc` (openjpeg/src/lib/openjp2/j2k.c:5196).
    pub fn write_eoc(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        // The encoder header scratch always holds >= 2 bytes (SOC wrote into it first).
        let buf = &mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage;
        cio::opj_write_bytes_be_buf(&mut buf[..2], J2K_MS_EOC, 2);

        if p_stream.write_all(&buf[..2]).is_err() {
            return false;
        }

        if p_stream.flush().is_err() {
            return false;
        }

        true
    }
}

/// Original C function: `opj_j2k_read_rgn` (openjpeg/src/lib/openjp2/j2k.c:5237).
pub fn opj_j2k_read_rgn(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let p_header_size = p_header_data.len() as u32;
    let l_nb_comp = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
    let l_comp_room = if l_nb_comp <= 256 { 1 } else { 2 };

    // T.801 A.2.5, Table A.16: Srgn 1 (rectangle) and 2 (ellipse) are the
    // arbitrary regions of interest of Annex L. Table A.17 gives Crgn 16
    // bits (65535: all components); an 8-bit Crgn (Csiz < 257, as in Part 1)
    // is accepted too, told apart by the segment length.
    if p_j2k.m_cp.rsiz & part2::RSIZ_PART2 != 0 && p_header_data.len() >= 19 {
        let room = p_header_data.len() - 18;
        let srgn = p_header_data.get(room).copied();
        if !(1..=2).contains(&room) || (room == 1 && l_nb_comp > 256) || !matches!(srgn, Some(1 | 2)) {
            p_manager.emit(event::EventKind::Error, "Error reading RGN marker");
            return 0;
        }
        if p_j2k.m_cp.rsiz & part2::RSIZ_ROI == 0 {
            p_manager.emit(
                event::EventKind::Error,
                "RGN marker with an arbitrary region of interest without the ROI capability (T.801 Table A.2)",
            );
            return 0;
        }
        let c = cio::opj_read_bytes_be_buf(p_header_data, room as u32);
        let comp = if room == 2 && c == 65535 {
            None
        } else if c < l_nb_comp {
            Some(c as u16)
        } else {
            p_manager.emit(event::EventKind::Error, "bad component number in RGN");
            return 0;
        };
        let Some(shape) = p2wave::parse_roi(srgn == Some(2), &p_header_data[room + 1..]) else {
            p_manager.emit(event::EventKind::Error, "Error reading RGN marker");
            return 0;
        };
        let list = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
            match p_j2k.m_cp.tcps_storage.get_mut(p_j2k.m_current_tile_number as usize) {
                Some(tcp) => &mut tcp.p2.rgn,
                None => return 0,
            }
        } else {
            &mut p_j2k.m_cp.p2.rgn
        };
        list.push((comp, shape));
        return 1;
    }
    if p_header_size != 2u32.wrapping_add(l_comp_room) {
        p_manager.emit(event::EventKind::Error, "Error reading RGN marker");
        return 0;
    }

    let is_tph = p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH;
    let mut offset = 0usize;
    let l_comp_no = cio::opj_read_bytes_be_buf(&p_header_data[offset..], l_comp_room);
    offset += l_comp_room as usize;
    let l_roi_sty = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    offset += 1;

    if l_comp_no >= l_nb_comp {
        p_manager.emit(event::EventKind::Error, "bad component number in RGN");
        return 0;
    }
    // ISO/IEC 15444-1 A.6.3: Srgn 0 (implicit, max-shift) is the only
    // Part 1 style; other values are reserved and the max-shift decoding
    // would misinterpret them (C ignores Srgn).
    if l_roi_sty != 0 {
        p_manager.emit(event::EventKind::Error, "Unsupported ROI style in RGN marker");
        return 0;
    }

    let l_roishift = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
    let l_tccp = if is_tph {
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
    l_tccp.roishift = l_roishift as i32;

    1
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

impl opj_j2k {
    /// Original C function: `opj_j2k_update_rates` (openjpeg/src/lib/openjp2/j2k.c:5322).
    pub fn update_rates(&mut self, p_stream: &mut dyn cio::CodecStream) -> bool {
        let p_j2k = self;
        // Copy the codestream/image scalars up front so the rate loops below can
        // mutate m_cp.tcps_storage without holding a borrow of the rest of m_cp.
        let (tx0, ty0, tdx, tdy, th, tw, tp_on) = {
            let cp = &p_j2k.m_cp;
            (
                cp.tx0,
                cp.ty0,
                cp.tdx,
                cp.tdy,
                cp.th,
                cp.tw,
                cp.m_specific_param.m_enc.m_tp_on,
            )
        };
        let (img_x0, img_y0, img_x1, img_y1, numcomps, l_bits_empty, l_size_pixel) = {
            let image = p_j2k.m_private_image_storage.as_deref().unwrap();
            let first_comp = &image.comps_storage[0];
            (
                image.x0,
                image.y0,
                image.x1,
                image.y1,
                image.numcomps,
                8u32.wrapping_mul(first_comp.dx).wrapping_mul(first_comp.dy),
                image.numcomps.wrapping_mul(first_comp.prec),
            )
        };

        let l_sot_remove =
            p_stream.stream_position().unwrap_or(0) as i64 as f32 / (th.wrapping_mul(tw)) as f32;

        let l_tp_stride_func: fn(&opj_tcp) -> f32 = if tp_on {
            opj_j2k_get_tp_stride
        } else {
            opj_j2k_get_default_stride
        };

        for i in 0..th {
            for j in 0..tw {
                let l_tcp = &mut p_j2k.m_cp.tcps_storage[(i * tw + j) as usize];
                let l_offset = l_tp_stride_func(l_tcp) / l_tcp.numlayers as f32;

                let l_x0 = (tx0.wrapping_add(j.wrapping_mul(tdx)) as i32).max(img_x0 as i32);
                let l_y0 = (ty0.wrapping_add(i.wrapping_mul(tdy)) as i32).max(img_y0 as i32);
                let l_x1 = (tx0.wrapping_add(j.wrapping_add(1).wrapping_mul(tdx)) as i32)
                    .min(img_x1 as i32);
                let l_y1 = (ty0.wrapping_add(i.wrapping_add(1).wrapping_mul(tdy)) as i32)
                    .min(img_y1 as i32);

                for k in 0..l_tcp.numlayers as usize {
                    let l_rate = l_tcp.rates[k];
                    if l_rate > 0.0 {
                        l_tcp.rates[k] = ((l_size_pixel as f64
                            * (l_x1 - l_x0) as u32 as f64
                            * (l_y1 - l_y0) as u32 as f64)
                            // C: `(*l_rates) * (OPJ_FLOAT32)l_bits_empty` is a
                            // float product, widened only for the division.
                            / f64::from(l_rate * l_bits_empty as f32))
                            as f32
                            - l_offset;
                    }
                }
            }
        }

        for i in 0..th {
            for j in 0..tw {
                let l_tcp = &mut p_j2k.m_cp.tcps_storage[(i * tw + j) as usize];
                if l_tcp.rates[0] > 0.0 {
                    l_tcp.rates[0] -= l_sot_remove;
                    if l_tcp.rates[0] < 30.0 {
                        l_tcp.rates[0] = 30.0;
                    }
                }

                let l_last_res = l_tcp.numlayers - 1;
                let mut k = 1u32;
                while k < l_last_res {
                    if l_tcp.rates[k as usize] > 0.0 {
                        l_tcp.rates[k as usize] -= l_sot_remove;
                        if l_tcp.rates[k as usize] < l_tcp.rates[(k - 1) as usize] + 10.0 {
                            l_tcp.rates[k as usize] = l_tcp.rates[(k - 1) as usize] + 20.0;
                        }
                    }
                    k += 1;
                }

                if l_tcp.rates[k as usize] > 0.0 {
                    l_tcp.rates[k as usize] -= l_sot_remove + 2.0;
                    if l_tcp.rates[k as usize] < l_tcp.rates[(k - 1) as usize] + 10.0 {
                        l_tcp.rates[k as usize] = l_tcp.rates[(k - 1) as usize] + 20.0;
                    }
                }
            }
        }

        let mut l_tile_size = {
            let image = p_j2k.m_private_image_storage.as_deref().unwrap();
            let Some(comps) = image.comps_storage.get(..numcomps as usize) else {
                return false;
            };
            // C sizes this from the nominal tdx x tdy tile (`nominal`). The
            // size is also the byte budget of the tile (t2 fails beyond it,
            // and rate allocation caps a layer at it), so keep C's value
            // whenever it is moderate: a tile larger than the image, or an
            // image origin away from the tile origin, is common, and a
            // smaller budget fails encodes (e.g. TERMALL, ROI) that C
            // completes. Only a nominal tile far larger than the image
            // (huge tdx/tdy around a small image: up to 4 GiB) falls back
            // to the tile∩image size (`clamped`), which a tile never exceeds.
            const NOMINAL_CAP_BITS: u64 = 8 * (64 << 20);
            let mut nominal = 0u64;
            let mut clamped = 0u64;
            for l_img_comp in comps {
                if l_img_comp.dx == 0 || l_img_comp.dy == 0 {
                    return false;
                }
                let comp_w = u64::from(img_x1.div_ceil(l_img_comp.dx))
                    - u64::from(img_x0.div_ceil(l_img_comp.dx));
                let comp_h = u64::from(img_y1.div_ceil(l_img_comp.dy))
                    - u64::from(img_y0.div_ceil(l_img_comp.dy));
                let (tw, th) = (
                    u64::from(tdx.div_ceil(l_img_comp.dx)),
                    u64::from(tdy.div_ceil(l_img_comp.dy)),
                );
                let prec = u64::from(l_img_comp.prec);
                nominal = nominal.saturating_add(tw.saturating_mul(th).saturating_mul(prec));
                clamped = clamped.saturating_add(tw.min(comp_w) * th.min(comp_h) * prec);
            }
            nominal.min(clamped.max(NOMINAL_CAP_BITS))
        };

        l_tile_size = (l_tile_size as f64 * 1.4 / 8.0) as u64;
        l_tile_size = l_tile_size.wrapping_add(500);
        l_tile_size = l_tile_size.wrapping_add(p_j2k.get_specific_header_sizes() as u64);

        if l_tile_size > u32::MAX as u64 {
            l_tile_size = u32::MAX as u64;
        }

        p_j2k.m_specific_param.m_encoder.m_encoded_tile_size = l_tile_size as u32;
        let encoded_tile = &mut p_j2k.m_specific_param.m_encoder.m_encoded_tile_data_storage;
        let wanted = l_tile_size as usize;
        if wanted > encoded_tile.len()
            && encoded_tile
                .try_reserve_exact(wanted - encoded_tile.len())
                .is_err()
        {
            p_j2k.m_specific_param.m_encoder.m_encoded_tile_size = 0;
            return false;
        }
        encoded_tile.resize(wanted, 0);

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
            p_j2k.m_specific_param.m_encoder.m_tlm_sot_offsets_current = 0;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_read_eoc` (openjpeg/src/lib/openjp2/j2k.c:5498).
    pub fn read_eoc(
        &mut self,
        _p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> i32 {
        let _p_j2k = self;
        1
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_end_header` (openjpeg/src/lib/openjp2/j2k.c:5549).
    pub fn get_end_header(&mut self, p_stream: &mut dyn cio::CodecStream) -> bool {
        let p_j2k = self;
        if let Some(idx) = p_j2k.cstr_index_storage.as_mut() {
            idx.main_head_end = p_stream.stream_position().unwrap_or(0) as i64;
        }
        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_mct_data_group` (openjpeg/src/lib/openjp2/j2k.c:5565).
    pub fn write_mct_data_group(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        if !p_j2k.write_cbd(p_stream, p_manager) {
            return false;
        }

        let tileno = p_j2k.m_current_tile_number as usize;
        let Some(l_tcp) = p_j2k.m_cp.tcps_storage.get(tileno) else {
            return false;
        };
        let l_mct_records: Vec<opj_mct_data> = l_tcp
            .m_mct_records_storage
            .iter()
            .take(l_tcp.m_nb_mct_records as usize)
            .cloned()
            .collect();
        let l_mcc_records: Vec<opj_simple_mcc_decorrelation_data> = l_tcp
            .m_mcc_records_storage
            .iter()
            .take(l_tcp.m_nb_mcc_records as usize)
            .copied()
            .collect();

        for l_mct_record in &l_mct_records {
            if !p_j2k.write_mct_record(l_mct_record, p_stream, p_manager) {
                return false;
            }
        }

        for l_mcc_record in &l_mcc_records {
            if !p_j2k.write_mcc_record(l_mcc_record, p_stream, p_manager) {
                return false;
            }
        }

        if !p_j2k.write_mco(p_stream, p_manager) {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Part 2 main-header coding marker segments (`p2enc::main_header`).
    pub fn write_part2_main(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let numcomps = self.m_private_image_storage.as_deref().map_or(0, |i| i.numcomps as usize);
        match crate::p2enc::main_header(&self.m_cp, numcomps) {
            Ok(bytes) => p_stream.write_all(&bytes).is_ok(),
            Err(e) => {
                p_manager.emit(event::EventKind::Error, &format!("Part 2: {e}"));
                false
            }
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_all_coc` (openjpeg/src/lib/openjp2/j2k.c:5613).
    pub fn write_all_coc(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        for compno in 1..l_numcomps {
            if !p_j2k.compare_coc(0, compno) && !p_j2k.write_coc(compno, p_stream, p_manager) {
                return false;
            }
        }
        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_all_qcc` (openjpeg/src/lib/openjp2/j2k.c:5637).
    pub fn write_all_qcc(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        for compno in 1..l_numcomps {
            if !p_j2k.compare_qcc(0, compno) && !p_j2k.write_qcc(compno, p_stream, p_manager) {
                return false;
            }
        }
        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_regions` (openjpeg/src/lib/openjp2/j2k.c:5660).
    pub fn write_regions(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        for compno in 0..l_numcomps {
            let roishift = p_j2k.m_cp.tcps_storage[0].tccps_storage[compno as usize].roishift;
            if roishift != 0 {
                let ok = p_j2k.write_rgn(0, compno, l_numcomps, p_stream, p_manager);
                if !ok {
                    return false;
                }
            }
        }
        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_epc` (openjpeg/src/lib/openjp2/j2k.c:5689).
    pub fn write_epc(&mut self, p_stream: &mut dyn cio::CodecStream) -> bool {
        let p_j2k = self;
        if let Some(l_cstr_index) = p_j2k.cstr_index_storage.as_mut() {
            l_cstr_index.codestream_size = p_stream.stream_position().unwrap_or(0) as i64 as u64;
            l_cstr_index.codestream_size = l_cstr_index
                .codestream_size
                .wrapping_sub(l_cstr_index.main_head_start as u64);
        }
        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_read_unk` (openjpeg/src/lib/openjp2/j2k.c:5729).
    fn read_unk(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, ()> {
        let p_j2k = self;
        let mut l_size_unk = 2u32;

        p_manager.emit(event::EventKind::Warning, "Unknown marker");

        let mut l_marker_handler: MarkerHandler;
        loop {
            if p_stream
                .read_exact(&mut p_j2k.m_specific_param.m_decoder.m_header_data_storage[..2])
                .is_err()
            {
                p_manager.emit(event::EventKind::Error, "Stream too short");
                return Err(());
            }

            let l_unknown_marker = cio::opj_read_bytes_be_buf(
                &p_j2k.m_specific_param.m_decoder.m_header_data_storage[..2],
                2,
            );

            if l_unknown_marker >= 0xff00 {
                l_marker_handler = opj_j2k_get_marker_handler(l_unknown_marker);

                if (p_j2k.m_specific_param.m_decoder.m_state & l_marker_handler.states) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Marker is not compliant with its position",
                    );
                    return Err(());
                } else if l_marker_handler.id != J2K_MS_UNK {
                    if l_marker_handler.id != J2K_MS_SOT {
                        opj_j2k_add_mhmarker(
                            p_j2k.cstr_index_storage.as_mut().unwrap(),
                            J2K_MS_UNK,
                            (p_stream.stream_position().unwrap_or(0) as i64 as u32)
                                .wrapping_sub(l_size_unk) as i64,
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

impl opj_j2k {
    /// Original C function: `opj_j2k_write_mct_record` (openjpeg/src/lib/openjp2/j2k.c:5792).
    pub fn write_mct_record(
        &mut self,
        p_mct_record: &opj_mct_data,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let Some(mct_data) = p_mct_record
            .m_data_storage
            .get(..p_mct_record.m_data_size as usize)
        else {
            return false;
        };
        let Some(l_mct_size) = 10u32.checked_add(p_mct_record.m_data_size) else {
            return false;
        };

        if l_mct_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_mct_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_mct_size;
        }

        let l_current_data =
            &mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage[..l_mct_size as usize];
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], J2K_MS_MCT, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_mct_size - 2, 2);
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

        l_current_data[offset..offset + mct_data.len()].copy_from_slice(mct_data);

        p_stream.write_all(&l_current_data[..]).is_ok()
    }
}

/// Select the tcp a decoder marker applies to: the current tile's tcp inside a
/// tile-part header, otherwise the decoder's default tcp.
fn opj_j2k_decoding_tcp<'a>(
    cp: &'a mut opj_cp,
    decoder: &'a mut opj_j2k_dec,
    current_tile_number: u32,
) -> Option<&'a mut opj_tcp> {
    if decoder.m_state == J2K_STATE_TPH {
        cp.tcps_storage.get_mut(current_tile_number as usize)
    } else {
        decoder.m_default_tcp_storage.as_deref_mut()
    }
}

/// Original C function: `opj_j2k_read_mct` (openjpeg/src/lib/openjp2/j2k.c:5866).
pub fn opj_j2k_read_mct(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_part2(p_j2k, p_header_data, p_manager, "MCT", |p2, d, tag, _| {
        part2::parse_mct(p2, d, tag)
    })
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_mcc_record` (openjpeg/src/lib/openjp2/j2k.c:5999).
    pub fn write_mcc_record(
        &mut self,
        p_mcc_record: &opj_simple_mcc_decorrelation_data,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let (l_nb_bytes_for_comp, l_mask) = if p_mcc_record.m_nb_comps > 255 {
            (2u32, 0x8000u32)
        } else {
            (1u32, 0u32)
        };

        // Indices of the referenced MCT records of the current tile.
        let (l_deco_index, l_offset_index) = {
            let Some(l_tcp) = p_j2k
                .m_cp
                .tcps_storage
                .get(p_j2k.m_current_tile_number as usize)
            else {
                return false;
            };
            let lookup = |idx: Option<u32>| -> Result<Option<u32>, ()> {
                match idx {
                    None => Ok(None),
                    Some(i) => l_tcp
                        .m_mct_records_storage
                        .get(i as usize)
                        .map(|record| Some(record.m_index))
                        .ok_or(()),
                }
            };
            match (
                lookup(p_mcc_record.m_decorrelation_array),
                lookup(p_mcc_record.m_offset_array),
            ) {
                (Ok(d), Ok(o)) => (d, o),
                _ => return false,
            }
        };

        let Some(l_mcc_size) = p_mcc_record
            .m_nb_comps
            .checked_mul(2 * l_nb_bytes_for_comp)
            .and_then(|v| v.checked_add(19))
        else {
            return false;
        };
        if l_mcc_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
            p_j2k
                .m_specific_param
                .m_encoder
                .m_header_tile_data_storage
                .resize(l_mcc_size as usize, 0);
            p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_mcc_size;
        }

        let l_current_data =
            &mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage[..l_mcc_size as usize];
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], J2K_MS_MCC, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_mcc_size - 2, 2);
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
        if let Some(index) = l_deco_index {
            l_tmcc |= index;
        }
        if let Some(index) = l_offset_index {
            l_tmcc |= index << 8;
        }

        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_tmcc, 3);

        p_stream.write_all(&l_current_data[..]).is_ok()
    }
}

/// Original C function: `opj_j2k_read_mcc` (openjpeg/src/lib/openjp2/j2k.c:6114).
pub fn opj_j2k_read_mcc(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_part2(p_j2k, p_header_data, p_manager, "MCC", |p2, d, tag, _| {
        part2::parse_mcc(p2, d, tag)
    })
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_mco` (openjpeg/src/lib/openjp2/j2k.c:6347).
    pub fn write_mco(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let Some(l_tcp) = p_j2k
            .m_cp
            .tcps_storage
            .get(p_j2k.m_current_tile_number as usize)
        else {
            return false;
        };
        let l_nb_mcc_records = l_tcp.m_nb_mcc_records;
        if l_nb_mcc_records as usize > l_tcp.m_mcc_records_storage.len() {
            return false;
        }
        let l_mco_size = 5u32.saturating_add(l_nb_mcc_records);

        let encoder = &mut p_j2k.m_specific_param.m_encoder;
        if l_mco_size > encoder.m_header_tile_data_size {
            encoder
                .m_header_tile_data_storage
                .resize(l_mco_size as usize, 0);
            encoder.m_header_tile_data_size = l_mco_size;
        }

        let l_current_data = &mut encoder.m_header_tile_data_storage[..l_mco_size as usize];
        let mut offset = 0usize;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], J2K_MS_MCO, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_mco_size - 2, 2);
        offset += 2;
        cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_nb_mcc_records, 1);
        offset += 1;

        for l_mcc_record in &l_tcp.m_mcc_records_storage[..l_nb_mcc_records as usize] {
            cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_mcc_record.m_index, 1);
            offset += 1;
        }

        p_stream.write_all(&l_current_data[..]).is_ok()
    }
}

/// Original C function: `opj_j2k_read_mco` (openjpeg/src/lib/openjp2/j2k.c:6418).
pub fn opj_j2k_read_mco(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_part2(p_j2k, p_header_data, p_manager, "MCO", |p2, d, _, _| {
        part2::parse_mco(p2, d)
    })
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_cbd` (openjpeg/src/lib/openjp2/j2k.c:6571).
    pub fn write_cbd(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        {
            let l_image = p_j2k.m_private_image_storage.as_deref().unwrap();
            let l_cbd_size = 6u32.wrapping_add(l_image.numcomps);

            if l_cbd_size > p_j2k.m_specific_param.m_encoder.m_header_tile_data_size {
                p_j2k
                    .m_specific_param
                    .m_encoder
                    .m_header_tile_data_storage
                    .resize(l_cbd_size as usize, 0);
                p_j2k.m_specific_param.m_encoder.m_header_tile_data_size = l_cbd_size;
            }

            let l_current_data = &mut p_j2k.m_specific_param.m_encoder.m_header_tile_data_storage
                [..l_cbd_size as usize];
            let mut offset = 0usize;
            cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], J2K_MS_CBD, 2);
            offset += 2;
            cio::opj_write_bytes_be_buf(
                &mut l_current_data[offset..],
                l_cbd_size.wrapping_sub(2),
                2,
            );
            offset += 2;
            cio::opj_write_bytes_be_buf(&mut l_current_data[offset..], l_image.numcomps, 2);
            offset += 2;

            if l_image.comps_storage.len() < l_image.numcomps as usize {
                return false;
            }
            for l_comp in &l_image.comps_storage[..l_image.numcomps as usize] {
                cio::opj_write_bytes_be_buf(
                    &mut l_current_data[offset..],
                    (l_comp.sgnd << 7) | (l_comp.prec.wrapping_sub(1)),
                    1,
                );
                offset += 1;
            }

            if p_stream
                .write_all(&l_current_data[..l_cbd_size as usize])
                .is_err()
            {
                return false;
            }

            true
        }
    }
}

/// Original C function: `opj_j2k_read_cbd` (openjpeg/src/lib/openjp2/j2k.c:6640).
pub fn opj_j2k_read_cbd(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_part2(p_j2k, p_header_data, p_manager, "CBD", |p2, d, _, _| {
        if p2.cbd.is_some() {
            return Err("more than one CBD marker segment".into());
        }
        part2::parse_cbd(p2, d)
    })
}

/// DCO marker segment (T.801 A.3.1).
pub fn opj_j2k_read_dco(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_part2(p_j2k, p_header_data, p_manager, "DCO", |p2, d, _, nc| {
        part2::parse_dco(p2, d, nc)
    })
}

/// VMS marker segment (T.801 A.3.2).
pub fn opj_j2k_read_vms(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_part2(p_j2k, p_header_data, p_manager, "VMS", |p2, d, tag, _| {
        part2::parse_vms(p2, d, tag)
    })
}

/// NLT marker segment (T.801 A.3.10).
pub fn opj_j2k_read_nlt(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_part2(p_j2k, p_header_data, p_manager, "NLT", |p2, d, tag, nc| {
        part2::parse_nlt(p2, d, tag, nc)
    })
}

/// QPD / QPC marker segments (T.801 A.3.11, A.3.12): precinct-dependent
/// quantization, stored for the header they appear in. Without the
/// capability signalled in Rsiz they are ignored.
pub fn opj_j2k_read_qpx(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
    is_qpc: bool,
) -> i32 {
    if p_j2k.m_cp.rsiz & part2::RSIZ_PART2 == 0 || p_j2k.m_cp.rsiz & part2::RSIZ_PPQ == 0 {
        p_manager.emit(
            event::EventKind::Warning,
            "QPD/QPC marker segment without the precinct-dependent quantization capability: ignored",
        );
        return 1;
    }
    let numcomps = p_j2k.m_private_image_storage.as_deref().map_or(0, |i| i.numcomps);
    let qp = match p2wave::parse_qp(p_header_data, is_qpc.then_some(numcomps)) {
        Ok(q) => q,
        Err(e) => {
            p_manager.emit(event::EventKind::Error, &e);
            return 0;
        }
    };
    let list = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        match p_j2k.m_cp.tcps_storage.get_mut(p_j2k.m_current_tile_number as usize) {
            Some(tcp) => &mut tcp.p2.qp,
            None => return 0,
        }
    } else {
        &mut p_j2k.m_cp.p2.qp
    };
    // A later marker segment for the same scope replaces an earlier one.
    list.retain(|q| (q.comp, q.lev, q.prec) != (qp.comp, qp.lev, qp.prec));
    list.push(qp);
    1
}

pub fn opj_j2k_read_qpd(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_qpx(p_j2k, p_header_data, p_manager, false)
}

pub fn opj_j2k_read_qpc(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    opj_j2k_read_qpx(p_j2k, p_header_data, p_manager, true)
}

/// Shared body of the Part 2 marker segment readers: select the main header
/// or tile parameters, parse with `parse`, report errors. The segments are
/// validated in every codestream but applied only in a Part 2 codestream
/// (Rsiz bit 15, Table A.2; see `part2::tile_mode`).
fn opj_j2k_read_part2(
    p_j2k: &mut opj_j2k,
    p_header_data: &[u8],
    p_manager: &mut dyn event::EventReporter,
    name: &str,
    parse: impl FnOnce(&mut part2::Part2Tcp, &[u8], u8, u32) -> Result<(), String>,
) -> i32 {
    let numcomps = p_j2k
        .m_private_image_storage
        .as_deref()
        .map_or(0, |i| i.numcomps);
    let tag = u8::from(p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH);
    let Some(l_tcp) = opj_j2k_decoding_tcp(
        &mut p_j2k.m_cp,
        &mut p_j2k.m_specific_param.m_decoder,
        p_j2k.m_current_tile_number,
    ) else {
        return 0;
    };
    let p2 = l_tcp.p2c.get_or_insert_with(Default::default);
    match parse(p2, p_header_data, tag, numcomps) {
        Ok(()) => 1,
        Err(e) => {
            p_manager.emit(event::EventKind::Error, &format!("Error reading {name} marker: {e}"));
            0
        }
    }
}

/// Original C function: `opj_j2k_read_cap` (openjpeg/src/lib/openjp2/j2k.c:6701).
///
/// CAP (T.800 A.5.2): Pcap (32 bits, bit `32 - i` set when Part `i`
/// capabilities are used) followed by one 16-bit Ccap per set bit. C skips
/// the segment; here its layout is checked and the Part 2 entry kept (a set
/// Pcap2 enables the T.801 COD/COC extensions like Rsiz bit 15 does).
pub fn opj_j2k_read_cap(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    if p_header_data.len() < 4 {
        p_manager.emit(event::EventKind::Error, "Error reading CAP marker");
        return 0;
    }
    let pcap = cio::opj_read_bytes_be_buf(p_header_data, 4);
    if p_header_data.len() != 4 + 2 * pcap.count_ones() as usize {
        p_manager.emit(
            event::EventKind::Error,
            "CAP marker length does not match its Pcap field",
        );
        return 0;
    }
    p_j2k.m_cp.p2.pcap = pcap;
    if pcap & p2wave::PCAP_PART2 != 0 {
        // Ccap entries follow in Pcap bit order, Part 2 being the first
        // part a Ccap can belong to after Part 1 (bit 31, never set).
        let before = (pcap & !(p2wave::PCAP_PART2 | (p2wave::PCAP_PART2 - 1))).count_ones() as usize;
        p_j2k.m_cp.p2.ccap2 = cio::opj_read_bytes_be_buf(&p_header_data[4 + 2 * before..], 2) as u16;
    }
    1
}

/// DFS marker (T.801 A.3.3), main header.
pub fn opj_j2k_read_dfs(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    match p2wave::parse_dfs(p_header_data) {
        Ok((index, splits)) => {
            let dfs = &mut p_j2k.m_cp.p2.dfs;
            dfs.retain(|(i, _)| *i != index);
            dfs.push((index, splits));
            1
        }
        Err(e) => {
            p_manager.emit(event::EventKind::Error, e);
            0
        }
    }
}

/// ADS marker (T.801 A.3.4), main or first tile-part header. A tile-part
/// ADS overrides a main-header one with the same index for that tile.
pub fn opj_j2k_read_ads(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let ads = match p2wave::parse_ads(p_header_data) {
        Ok(a) => a,
        Err(e) => {
            p_manager.emit(event::EventKind::Error, e);
            return 0;
        }
    };
    let list = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        match p_j2k.m_cp.tcps_storage.get_mut(p_j2k.m_current_tile_number as usize) {
            Some(tcp) => &mut tcp.p2.ads,
            None => return 0,
        }
    } else {
        &mut p_j2k.m_cp.p2.ads
    };
    list.retain(|a| a.index != ads.index);
    list.push(ads);
    1
}

/// ATK marker (T.801 A.3.5), main or tile-part header. A tile-part ATK
/// overrides a main-header one with the same index for that tile.
pub fn opj_j2k_read_atk(
    p_j2k: &mut opj_j2k,
    p_header_data: &mut [u8],
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let kernel = match p2wave::parse_atk(p_header_data) {
        Ok(k) => std::sync::Arc::new(k),
        Err(e) => {
            p_manager.emit(event::EventKind::Error, e);
            return 0;
        }
    };
    let atks = if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH {
        match p_j2k.m_cp.tcps_storage.get_mut(p_j2k.m_current_tile_number as usize) {
            Some(tcp) => &mut tcp.p2.atks,
            None => return 0,
        }
    } else {
        &mut p_j2k.m_cp.p2.atks
    };
    atks.retain(|k| k.index != kernel.index);
    atks.push(kernel);
    1
}

/// Resolves the DFS (`resolve_dfs`, main header) and ATK references of
/// `tccps` (T.801 Tables A.9 / A.10). An ATK index is looked up in
/// `tile_atks` first, then in the main header's.
fn opj_j2k_resolve_part2(
    tccps: &mut [opj_tccp],
    p2: &p2wave::Part2Cp,
    tile_atks: &[std::sync::Arc<p2wave::AtkKernel>],
    tile_ads: &[p2wave::Ads],
    resolve_dfs: bool,
    reduce: u32,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    for (compno, tccp) in tccps.iter_mut().enumerate() {
        if resolve_dfs && tccp.p2.nl_from_dfs != 0 {
            let index = tccp.p2.nl_from_dfs;
            let Some((_, splits)) = p2.dfs.iter().find(|(i, _)| *i == index) else {
                p_manager.emit(
                    event::EventKind::Error,
                    &format!("Component {compno} names DFS marker {index}, which is not in the main header"),
                );
                return false;
            };
            let numres = splits.len() as u32 + 1;
            if numres > OPJ_J2K_MAXRLVLS || reduce >= numres {
                p_manager.emit(
                    event::EventKind::Error,
                    "Error decoding component: reduce is greater or equal than component resolutions",
                );
                return false;
            }
            tccp.numresolutions = numres;
            for i in 0..numres as usize {
                tccp.prcw_storage[i] = 15;
                tccp.prch_storage[i] = 15;
            }
            tccp.p2.nl_from_dfs = 0;
        }
        if resolve_dfs && tccp.p2.dfs_index != 0 {
            let index = tccp.p2.dfs_index;
            let Some((_, splits)) = p2.dfs.iter().find(|(i, _)| *i == index) else {
                p_manager.emit(
                    event::EventKind::Error,
                    &format!("Component {compno} names DFS marker {index}, which is not in the main header"),
                );
                return false;
            };
            match p2wave::dfs_masks(splits) {
                Ok((no_h, no_v)) => {
                    tccp.p2.no_hsplit = no_h;
                    tccp.p2.no_vsplit = no_v;
                }
                Err(level) => {
                    p_manager.emit(
                        event::EventKind::Error,
                        &format!(
                            "DFS marker {index} splits neither way at decomposition level {level}"
                        ),
                    );
                    return false;
                }
            }
        }
        tccp.p2.trees = None;
        if tccp.p2.ads_index != 0 {
            let index = tccp.p2.ads_index;
            let Some(ads) = tile_ads.iter().chain(p2.ads.iter()).find(|a| a.index == index) else {
                p_manager.emit(
                    event::EventKind::Error,
                    &format!("Component {compno} names ADS marker {index}, which is not present"),
                );
                return false;
            };
            let dr: &[u8] = if tccp.p2.dfs_index != 0 {
                p2.dfs
                    .iter()
                    .find(|(i, _)| *i == tccp.p2.dfs_index)
                    .map_or(&[], |(_, d)| &d[..])
            } else {
                &[]
            };
            match p2wave::build_trees(tccp.numresolutions - 1, dr, &ads.theta, &ads.ds) {
                Ok(trees) => tccp.p2.trees = Some(std::sync::Arc::new(trees)),
                Err(e) => {
                    p_manager.emit(event::EventKind::Error, &format!("ADS marker {index}: {e}"));
                    return false;
                }
            }
        }
        if tccp.p2.atk_index != 0 {
            let index = tccp.p2.atk_index;
            let Some(kernel) = tile_atks
                .iter()
                .chain(p2.atks.iter())
                .find(|k| k.index == index)
            else {
                p_manager.emit(
                    event::EventKind::Error,
                    &format!("Component {compno} names ATK marker {index}, which is not present"),
                );
                return false;
            };
            tccp.qmfbid = u32::from(kernel.reversible);
            tccp.p2.kernel = Some(kernel.clone());
        }
        // T.801 I.3: SSO uses whole-sample symmetric (WS) kernels only.
        if tccp.p2.sso.is_some() {
            let ok = match tccp.p2.kernel.as_deref() {
                None => true,
                Some(k) => {
                    crate::p2enc::ws_form(k).is_some()
                        && (k.reversible || p2wave::sso_ratios(k).is_some())
                }
            };
            if !ok {
                p_manager.emit(
                    event::EventKind::Error,
                    &format!("Component {compno}: single sample overlap needs a whole-sample symmetric kernel"),
                );
                return false;
            }
        }
    }
    true
}

/// Original C function: `opj_j2k_read_cpf` (openjpeg/src/lib/openjp2/j2k.c:6727).
pub fn opj_j2k_read_cpf(
    _p_j2k: &mut opj_j2k,
    _p_header_data: &mut [u8],
    _p_manager: &mut dyn event::EventReporter,
) -> i32 {
    1
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_decoder` (openjpeg/src/lib/openjp2/j2k.c:6750).
    pub fn setup_decoder(&mut self, parameters: &openjpeg::opj_dparameters) {
        let j2k = self;
        j2k.m_cp.m_specific_param.m_dec.m_layer = parameters.cp_layer;
        j2k.m_cp.m_specific_param.m_dec.m_reduce = parameters.cp_reduce;
        j2k.dump_state = parameters.flags & 0x0002;
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_decoder_set_strict_mode` (openjpeg/src/lib/openjp2/j2k.c:6765).
    pub fn decoder_set_strict_mode(&mut self, strict: bool) {
        let j2k = self;
        j2k.m_cp.strict = strict;
        if strict {
            j2k.m_specific_param
                .m_decoder
                .m_nb_tile_parts_correction_checked = true;
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_set_threads` (openjpeg/src/lib/openjp2/j2k.c:6775).
    ///
    pub fn set_threads(&mut self, num_threads: u32) -> Result<(), J2kThreadError> {
        let j2k = self;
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
}

/// Original C function: `opj_j2k_get_default_thread_count` (openjpeg/src/lib/openjp2/j2k.c:6794).
///
/// Deliberate difference: C reads the `OPJ_NUM_THREADS` environment variable
/// here, so every codec spawned worker threads at creation and a caller's
/// "single-threaded" request was silently overridden. In this crate the
/// thread count set through the public API is authoritative: codecs start
/// single-threaded and the environment is ignored.
pub fn opj_j2k_get_default_thread_count() -> usize {
    0
}

impl opj_j2k {
    /// Original C function: `opj_j2k_create_compress` (openjpeg/src/lib/openjp2/j2k.c:6823).
    pub fn create_compress() -> Box<opj_j2k> {
        let mut j2k = Box::new(opj_j2k::default());

        j2k.m_is_decoder = false;
        j2k.m_cp.m_is_decoder = false;

        let encoder = &mut j2k.m_specific_param.m_encoder;
        encoder
            .m_header_tile_data_storage
            .resize(OPJ_J2K_DEFAULT_HEADER_SIZE, 0);
        encoder.m_header_tile_data_size = OPJ_J2K_DEFAULT_HEADER_SIZE as u32;

        j2k.m_validation_list = Some(function_list::ProcedureList::default());
        j2k.m_procedure_list = Some(function_list::ProcedureList::default());

        j2k.m_tp = Some(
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
///
/// The POCs span `numcomps` components; C hard-codes 3, which drops every
/// packet of further components when a non-compliant 4-component image is
/// encoded with the 4K parameters (the profile is then cleared but the POCs
/// stay).
pub fn opj_j2k_initialise_4_k_poc(
    poc: &mut [openjpeg::opj_poc],
    numres: i32,
    numcomps: u32,
) -> u32 {
    assert!(poc.len() >= 2);
    poc[0].tile = 1;
    poc[0].resno0 = 0;
    poc[0].compno0 = 0;
    poc[0].layno1 = 1;
    poc[0].resno1 = (numres - 1) as u32;
    poc[0].compno1 = numcomps;
    poc[0].prg1 = Cprl;

    poc[1].tile = 1;
    poc[1].resno0 = (numres - 1) as u32;
    poc[1].compno0 = 0;
    poc[1].layno1 = 1;
    poc[1].resno1 = numres as u32;
    poc[1].compno1 = numcomps;
    poc[1].prg1 = Cprl;

    2
}

/// Original C function: `opj_j2k_set_cinema_parameters` (openjpeg/src/lib/openjp2/j2k.c:6889).
pub fn opj_j2k_set_cinema_parameters(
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
            "JPEG 2000 cinema profile requires one quality layer.",
        );
        parameters.tcp_rates[0] = parameters.tcp_rates[(parameters.tcp_numlayers - 1) as usize];
        parameters.tcp_numlayers = 1;
    }

    match parameters.rsiz {
        OPJ_PROFILE_CINEMA_2K => {
            if parameters.numresolution > 6 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "JPEG 2000 cinema 2K profile requires <= 5 decomposition levels.",
                );
                parameters.numresolution = 6;
            }
        }
        OPJ_PROFILE_CINEMA_4K => {
            if parameters.numresolution < 2 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "JPEG 2000 cinema 4K profile requires at least one decomposition level.",
                );
                parameters.numresolution = 1;
            } else if parameters.numresolution > 7 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "JPEG 2000 cinema 4K profile requires <= 6 decomposition levels.",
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
        parameters.numpocs = opj_j2k_initialise_4_k_poc(
            &mut parameters.poc,
            parameters.numresolution,
            image.numcomps,
        );
    } else {
        parameters.numpocs = 0;
    }

    parameters.cp_disto_alloc = true;
    if parameters.max_cs_size <= 0 {
        parameters.max_cs_size = OPJ_CINEMA_24_CS;
        p_manager.emit(
            event::EventKind::Warning,
            "JPEG 2000 cinema profile codestream size limit will be used.",
        );
    } else if parameters.max_cs_size > OPJ_CINEMA_24_CS {
        p_manager.emit(
            event::EventKind::Warning,
            "JPEG 2000 cinema profile codestream size exceeds the limit.",
        );
        parameters.max_cs_size = OPJ_CINEMA_24_CS;
    }

    if parameters.max_comp_size <= 0 {
        parameters.max_comp_size = OPJ_CINEMA_24_COMP;
        p_manager.emit(
            event::EventKind::Warning,
            "JPEG 2000 cinema profile component size limit will be used.",
        );
    } else if parameters.max_comp_size > OPJ_CINEMA_24_COMP {
        p_manager.emit(
            event::EventKind::Warning,
            "JPEG 2000 cinema profile component size exceeds the limit.",
        );
        parameters.max_comp_size = OPJ_CINEMA_24_COMP;
    }

    let comps = &image.comps_storage;
    let Some(first_comp) = comps.first() else {
        return;
    };
    parameters.tcp_rates[0] =
        opj_j2k_profile_rate(image.numcomps, first_comp, parameters.max_cs_size);
}

/// Rate implied by a codestream size limit, as C computes it for the cinema
/// and IMF profiles: `(float)(numcomps * w * h * prec) /
/// (float)((OPJ_UINT32)max_cs_size * 8 * dx * dy)`. C evaluates both products
/// in `OPJ_UINT32` and rounds each to `float` once; the products are taken in
/// `u64` here so that they match C exactly whenever C does not wrap (and stay
/// meaningful when it would).
fn opj_j2k_profile_rate(numcomps: u32, comp: &openjpeg::opj_image_comp, max_cs_size: i32) -> f32 {
    let num = u64::from(numcomps)
        .wrapping_mul(u64::from(comp.w))
        .wrapping_mul(u64::from(comp.h))
        .wrapping_mul(u64::from(comp.prec));
    let den = u64::from(max_cs_size as u32)
        .wrapping_mul(8)
        .wrapping_mul(u64::from(comp.dx))
        .wrapping_mul(u64::from(comp.dy));
    num as f32 / den as f32
}

/// Original C function: `opj_j2k_is_cinema_compliant` (openjpeg/src/lib/openjp2/j2k.c:7037).
pub fn opj_j2k_is_cinema_compliant(
    image: &openjpeg::opj_image,
    rsiz: u16,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    if image.numcomps != 3 {
        p_manager.emit(
            event::EventKind::Warning,
            "JPEG 2000 cinema profile requires 3 components.",
        );
        return false;
    }

    let comps = &image.comps_storage;
    for comp in comps.iter().take(image.numcomps as usize) {
        if (comp.prec != 12) | (comp.sgnd != 0) {
            p_manager.emit(
                event::EventKind::Warning,
                "JPEG 2000 cinema profile requires 12-bit unsigned components.",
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
                    "JPEG 2000 cinema 2K profile requires width <= 2048 and height <= 1080.",
                );
                return false;
            }
        }
        OPJ_PROFILE_CINEMA_4K => {
            if (first_comp.w > 4096) | (first_comp.h > 2160) {
                p_manager.emit(
                    event::EventKind::Warning,
                    "JPEG 2000 cinema 4K profile requires width <= 4096 and height <= 2160.",
                );
                return false;
            }
        }
        _ => {}
    }

    true
}

/// Original C function: `opj_j2k_get_imf_max_NL` (openjpeg/src/lib/openjp2/j2k.c:7100).
pub fn opj_j2k_get_imf_max_nl(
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
pub fn opj_j2k_set_imf_parameters(
    parameters: &mut openjpeg::opj_cparameters,
    image: &openjpeg::opj_image,
) {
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

/// Original C function: `opj_j2k_is_imf_compliant` (openjpeg/src/lib/openjp2/j2k.c:7240).
pub fn opj_j2k_is_imf_compliant(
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
            "IMF profile requires mainlevel <= 11.",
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
                "IMF profile sublevel is not compliant with mainlevel.",
            );
            ret = false;
        }
    }

    if image.numcomps > 3 {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF profiles require at most 3 components.",
        );
        ret = false;
    }

    if image.x0 != 0 || image.y0 != 0 {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF profiles require image origin to be at 0,0.",
        );
        ret = false;
    }

    if parameters.cp_tx0 != 0 || parameters.cp_ty0 != 0 {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF profiles require tile origin to be at 0,0.",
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
                    "IMF 2K/4K/8K single tile profiles require tile size >= image size.",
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
                "IMF reversible profile tile size is not conformant.",
            );
            ret = false;
        }
    }

    let comps = &image.comps_storage;
    for comp in comps.iter().take(image.numcomps as usize) {
        if !(comp.prec >= 8 && comp.prec <= 16) || comp.sgnd != 0 {
            p_manager.emit(
                event::EventKind::Warning,
                "IMF profiles require 8-16 bit unsigned components.",
            );
            ret = false;
        }
    }

    for (i, comp) in comps.iter().take(image.numcomps as usize).enumerate() {
        if i == 0 && comp.dx != 1 {
            p_manager.emit(
                event::EventKind::Warning,
                "IMF profiles require XRSiz1 == 1.",
            );
            ret = false;
        }
        if i == 1 && comp.dx != 1 && comp.dx != 2 {
            p_manager.emit(
                event::EventKind::Warning,
                "IMF profiles require XRSiz2 == 1 or 2.",
            );
            ret = false;
        }
        if i > 1 && comp.dx != comps[i - 1].dx {
            p_manager.emit(
                event::EventKind::Warning,
                "IMF profiles require XRSiz values after component 2 to match XRSiz2.",
            );
            ret = false;
        }
        if comp.dy != 1 {
            p_manager.emit(
                event::EventKind::Warning,
                "IMF profiles require YRsiz == 1.",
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
                    "IMF 2K/2K_R profile requires width <= 2048 and height <= 1556.",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_4K | OPJ_PROFILE_IMF_4K_R => {
            if first_comp.w > 4096 || first_comp.h > 3112 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "IMF 4K/4K_R profile requires width <= 4096 and height <= 3112.",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_8K | OPJ_PROFILE_IMF_8K_R => {
            if first_comp.w > 8192 || first_comp.h > 6224 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "IMF 8K/8K_R profile requires width <= 8192 and height <= 6224.",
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
            "IMF profile forbids RGN / region of interest marker.",
        );
        ret = false;
    }

    if parameters.cblockw_init != 32 || parameters.cblockh_init != 32 {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF profile requires code block size 32x32.",
        );
        ret = false;
    }

    if parameters.prog_order != Cprl {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF profile requires CPRL progression order.",
        );
        ret = false;
    }

    if parameters.numpocs != 0 {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF profile forbids POC markers.",
        );
        ret = false;
    }

    if parameters.mode != 0 {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF profile forbids mode switch in code block style.",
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
                "IMF 2K/4K/8K profiles require 9-7 irreversible transform.",
            );
            ret = false;
        }
    } else if parameters.irreversible {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF reversible profiles require 5-3 reversible transform.",
        );
        ret = false;
    }

    if parameters.tcp_numlayers != 1 {
        p_manager.emit(
            event::EventKind::Warning,
            "IMF profiles require one quality layer.",
        );
        ret = false;
    }

    match profile {
        OPJ_PROFILE_IMF_2K => {
            if !(1..=5).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    "IMF 2K profile requires 1 <= NL <= 5.",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_4K => {
            if !(1..=6).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    "IMF 4K profile requires 1 <= NL <= 6.",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_8K => {
            if !(1..=7).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    "IMF 8K profile requires 1 <= NL <= 7.",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_2K_R => {
            if xtsiz >= 2048 {
                if !(1..=5).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "IMF 2K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.",
                    );
                    ret = false;
                }
            } else if xtsiz >= 1024 && !(1..=4).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    "IMF 2K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_4K_R => {
            if xtsiz >= 4096 {
                if !(1..=6).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "IMF 4K_R profile requires 1 <= NL <= 6 for XTsiz >= 4096.",
                    );
                    ret = false;
                }
            } else if xtsiz >= 2048 {
                if !(1..=5).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "IMF 4K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.",
                    );
                    ret = false;
                }
            } else if xtsiz >= 1024 && !(1..=4).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    "IMF 4K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.",
                );
                ret = false;
            }
        }
        OPJ_PROFILE_IMF_8K_R => {
            if xtsiz >= 8192 {
                if !(1..=7).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "IMF 8K_R profile requires 1 <= NL <= 7 for XTsiz >= 8192.",
                    );
                    ret = false;
                }
            } else if xtsiz >= 4096 {
                if !(1..=6).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "IMF 8K_R profile requires 1 <= NL <= 6 for XTsiz >= 4096.",
                    );
                    ret = false;
                }
            } else if xtsiz >= 2048 {
                if !(1..=5).contains(&nl) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "IMF 8K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048.",
                    );
                    ret = false;
                }
            } else if xtsiz >= 1024 && !(1..=4).contains(&nl) {
                p_manager.emit(
                    event::EventKind::Warning,
                    "IMF 8K_R profile requires 1 <= NL <= 4 for XTsiz >= 1024.",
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
                "IMF profiles require PPx = PPy = 7 for NLLL band, else 8.",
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
                    "IMF profiles require PPx = PPy = 7 for NLLL band, else 8.",
                );
                ret = false;
            }
            prec_i += 1;
        }
    }

    ret
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_encoder` (openjpeg/src/lib/openjp2/j2k.c:7681).
    pub fn setup_encoder(
        &mut self,
        parameters: &mut openjpeg::opj_cparameters,
        image: &openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        // Forget any earlier successful setup: a failure below may leave the
        // coding parameters half-written, and start_compress must then refuse.
        p_j2k.m_specific_param.m_encoder.m_setup_geometry = None;
        p_j2k.m_specific_param.m_encoder.m_phase = EncoderPhase::Idle;
        {
            if parameters.numresolution <= 0 || parameters.numresolution > OPJ_J2K_MAXRLVLS as i32 {
                p_manager.emit(event::EventKind::Error, "Invalid number of resolutions");
                return false;
            }
            if parameters.cblockw_init < 4 || parameters.cblockw_init > 1024 {
                p_manager.emit(event::EventKind::Error, "Invalid value for cblockw_init");
                return false;
            }
            if parameters.cblockh_init < 4 || parameters.cblockh_init > 1024 {
                p_manager.emit(event::EventKind::Error, "Invalid value for cblockh_init");
                return false;
            }
            if parameters.cblockw_init * parameters.cblockh_init > 4096 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Invalid value for cblockw_init * cblockh_init",
                );
                return false;
            }

            // Code-block style. Bit 6 selects HT code-blocks (ITU-T T.814
            // A.4), coded by `t1::encode_cblk_ht` (C writes Part 1 MQ data
            // flagged as HT instead); bit 7 (HT|MIXED) needs bit 6. For HT
            // code-blocks only bit 3 (vertically causal context) has a
            // meaning; the others are reserved (Table A.3) or concern Part 1
            // code-blocks, which this encoder does not produce in HT mode
            // (Table A.4), and are cleared.
            if !(0..=0xFF).contains(&parameters.mode)
                || (parameters.mode as u32 & (J2K_CCP_CBLKSTY_HT | J2K_CCP_CBLKSTY_HTMIXED))
                    == J2K_CCP_CBLKSTY_HTMIXED
            {
                p_manager.emit(event::EventKind::Error, "Invalid code-block style (mode)");
                return false;
            }
            if (parameters.mode as u32 & J2K_CCP_CBLKSTY_HT) != 0 {
                let kept = parameters.mode as u32 & (J2K_CCP_CBLKSTY_HT | J2K_CCP_CBLKSTY_HTMIXED | 0x08);
                if kept != parameters.mode as u32 {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "HT code-blocks: code-block style bits other than 3, 6 and 7 are ignored",
                    );
                }
                parameters.mode = kept as i32;
            }

            let cblkw = parameters.cblockw_init.checked_ilog2().unwrap_or(0);
            let cblkh = parameters.cblockh_init.checked_ilog2().unwrap_or(0);
            if parameters.cblockw_init != (1 << cblkw) {
                p_manager.emit(event::EventKind::Error, "Invalid value for cblockw_init");
                return false;
            }
            if parameters.cblockh_init != (1 << cblkh) {
                p_manager.emit(event::EventKind::Error, "Invalid value for cblockh_init");
                return false;
            }

            // Parameter / image sanity checks the C library leaves to the caller
            // (out-of-range values there are UB; here they would panic or wrap).
            if parameters.tcp_numlayers < 0
                || parameters.tcp_numlayers as usize > parameters.tcp_rates.len()
            {
                p_manager.emit(event::EventKind::Error, "Invalid number of layers");
                return false;
            }
            if parameters.numpocs as usize > parameters.poc.len() {
                p_manager.emit(event::EventKind::Error, "Invalid number of progression order changes");
                return false;
            }
            if parameters.res_spec < 0
                || parameters.res_spec > OPJ_J2K_MAXRLVLS as i32
                || ((parameters.csty as u32 & J2K_CCP_CSTY_PRT) != 0 && parameters.res_spec == 0)
            {
                p_manager.emit(event::EventKind::Error, "Invalid number of precinct sizes");
                return false;
            }
            if image.numcomps == 0 || image.comps_storage.len() < image.numcomps as usize {
                p_manager.emit(event::EventKind::Error, "Invalid number of image components");
                return false;
            }
            if image.comps_storage[..image.numcomps as usize]
                .iter()
                .any(|comp| comp.prec == 0 || comp.prec > 38 || comp.dx == 0 || comp.dy == 0)
            {
                p_manager.emit(
                    event::EventKind::Error,
                    "Invalid image component precision or sub-sampling",
                );
                return false;
            }
            // Beyond 24 bits (25 without a wavelet transform) the 32-bit
            // pipeline cannot hold the coefficients (6 fraction bits in an
            // i32): such tiles are encoded by the wide pipeline (`tcd_wide`),
            // which codes Part 1 code-blocks with the RCT / ICT or no MCT.
            if image.comps_storage[..image.numcomps as usize].iter().any(|comp| {
                !crate::tcd_wide::narrow_encode_ok(
                    comp.prec,
                    parameters.numresolution.max(0) as u32,
                    !parameters.irreversible,
                )
            }) {
                if (parameters.mode as u32 & J2K_CCP_CBLKSTY_HT) != 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "HT block coding is not supported for components wider than the 32-bit pipeline holds (above 24 bits reversible, about 20 bits irreversible)",
                    );
                    return false;
                }
                if parameters.part2.is_some() {
                    p_manager.emit(
                        event::EventKind::Error,
                        "ISO/IEC 15444-2 coding options are not supported for components wider than the 32-bit pipeline holds",
                    );
                    return false;
                }
                if !parameters.mct_data_storage.is_empty() || parameters.tcp_mct == 2 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Custom multiple component transforms are not supported for components wider than the 32-bit pipeline holds",
                    );
                    return false;
                }
            }
            if image.x0 >= image.x1
                || image.y0 >= image.y1
                || parameters.cp_tx0 < 0
                || parameters.cp_ty0 < 0
                || parameters.cp_tx0 as u32 > image.x0
                || parameters.cp_ty0 as u32 > image.y0
                || (parameters.tile_size_on && (parameters.cp_tdx <= 0 || parameters.cp_tdy <= 0))
            {
                p_manager.emit(event::EventKind::Error, "Invalid image area or tile grid");
                return false;
            }
            if !parameters.mct_data_storage.is_empty() {
                let n = image.numcomps as usize;
                let needed = n
                    .checked_mul(n)
                    .and_then(|v| v.checked_add(n))
                    .and_then(|v| v.checked_mul(4));
                if needed.is_none_or(|needed| parameters.mct_data_storage.len() < needed) {
                    p_manager.emit(event::EventKind::Error, "MCT data is too short");
                    return false;
                }
            }

            if parameters.cp_fixed_alloc {
                if parameters.cp_matrice.is_none() {
                    p_manager.emit(
                        event::EventKind::Error,
                        "cp_fixed_alloc set, but cp_matrice missing",
                    );
                    return false;
                }
                if parameters.tcp_numlayers > J2K_TCD_MATRIX_MAX_LAYER_COUNT {
                    p_manager.emit(
                        event::EventKind::Error,
                        "tcp_numlayers is too large for fixed allocation",
                    );
                    return false;
                }
                if parameters.numresolution > J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT {
                    p_manager.emit(
                        event::EventKind::Error,
                        "numresolution is too large for fixed allocation",
                    );
                    return false;
                }
                let matrix_len =
                    parameters.tcp_numlayers as usize * parameters.numresolution as usize * 3;
                if parameters
                    .cp_matrice
                    .as_ref()
                    .is_some_and(|matrice| matrice.len() < matrix_len)
                {
                    p_manager.emit(event::EventKind::Error, "cp_matrice is too short");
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
                        "Deprecated fields cp_cinema or cp_rsiz are used",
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
                            "tcp_rates should be strictly decreasing",
                        );
                    }
                    i += 1;
                }
            } else if parameters.cp_fixed_quality {
                let mut i = 1u32;
                while i < parameters.tcp_numlayers as u32 {
                    if parameters.tcp_distoratio[i as usize]
                        < parameters.tcp_distoratio[i as usize - 1]
                        && !(i == parameters.tcp_numlayers as u32 - 1
                            && parameters.tcp_distoratio[i as usize] == 0.0)
                    {
                        p_manager.emit(
                            event::EventKind::Warning,
                            "tcp_distoratio should be strictly increasing",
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
                    // C rounds the quotient to `float` before flooring; keep
                    // that rounding so the derived size limit matches C.
                    let temp_size = ((image.numcomps as f64
                        * first_image_comp.w as f64
                        * first_image_comp.h as f64
                        * first_image_comp.prec as f64)
                        / (parameters.tcp_rates[(parameters.tcp_numlayers - 1) as usize] as f64
                            * 8.0
                            * first_image_comp.dx as f64
                            * first_image_comp.dy as f64)) as f32;
                    if temp_size > i32::MAX as f32 {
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
                    parameters.tcp_rates[0] = opj_j2k_profile_rate(
                        image.numcomps,
                        first_image_comp,
                        parameters.max_cs_size,
                    );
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
                    "The desired maximum codestream size has limited at least one quality layer",
                );
                }
            }

            if (parameters.rsiz >= OPJ_PROFILE_CINEMA_2K
                && parameters.rsiz <= OPJ_PROFILE_CINEMA_S4K)
                || (parameters.rsiz >= OPJ_PROFILE_IMF_2K
                    && parameters.rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b))
            {
                p_j2k.m_specific_param.m_encoder.m_tlm = true;
            }

            if parameters.rsiz >= OPJ_PROFILE_CINEMA_2K && parameters.rsiz <= OPJ_PROFILE_CINEMA_S4K
            {
                if parameters.rsiz == OPJ_PROFILE_CINEMA_S2K
                    || parameters.rsiz == OPJ_PROFILE_CINEMA_S4K
                {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "JPEG 2000 Scalable Digital Cinema profiles not yet supported",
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
                    "JPEG 2000 Long Term Storage profile not yet supported",
                );
                parameters.rsiz = OPJ_PROFILE_NONE;
            } else if parameters.rsiz >= OPJ_PROFILE_BC_SINGLE
                && parameters.rsiz <= (OPJ_PROFILE_BC_MULTI_R | 0x000b)
            {
                p_manager.emit(
                    event::EventKind::Warning,
                    "JPEG 2000 Broadcast profiles not yet supported",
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
                        "JPEG 2000 Part-2 profile defined but no Part-2 extension enabled",
                    );
                    parameters.rsiz = OPJ_PROFILE_NONE;
                } else if parameters.rsiz != (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT) {
                    p_manager.emit(
                        event::EventKind::Warning,
                        "Unsupported Part-2 extension enabled",
                    );
                    parameters.rsiz = OPJ_PROFILE_NONE;
                }
            }

            cp.m_specific_param.m_enc.m_max_comp_size = parameters.max_comp_size as u32;
            cp.rsiz = parameters.rsiz;
            // HTJ2K codestreams set Rsiz bit 14 (ITU-T T.814 A.2).
            if (parameters.mode as u32 & J2K_CCP_CBLKSTY_HT) != 0 {
                cp.rsiz |= OPJ_PROFILE_PART15;
            }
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
                    parameters.cp_matrice.as_ref().unwrap()[..matrix_len].to_vec();
                cp.m_specific_param.m_enc.m_matrice =
                    cp.m_specific_param.m_enc.m_matrice_storage.as_mut_ptr();
            }

            cp.tdx = parameters.cp_tdx as u32;
            cp.tdy = parameters.cp_tdy as u32;
            cp.tx0 = parameters.cp_tx0 as u32;
            cp.ty0 = parameters.cp_ty0 as u32;

            // comment_storage keeps the C convention of a NUL-terminated buffer.
            let comment = parameters
                .cp_comment
                .as_deref()
                .unwrap_or("Created by OpenJPEG version 2.5.4");
            cp.comment_storage = {
                let mut bytes = comment.as_bytes().to_vec();
                bytes.push(0);
                bytes
            };

            if parameters.tile_size_on {
                if cp.tdx == 0 {
                    p_manager.emit(event::EventKind::Error, "Invalid tile width");
                    return false;
                }
                if cp.tdy == 0 {
                    p_manager.emit(event::EventKind::Error, "Invalid tile height");
                    return false;
                }
                cp.tw = (image.x1 - cp.tx0).div_ceil(cp.tdx);
                cp.th = (image.y1 - cp.ty0).div_ceil(cp.tdy);
                if cp.tw > 65535 / cp.th {
                    p_manager.emit(event::EventKind::Error, "Invalid number of tiles");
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

            // Start from fresh tile parameters (C callocs them) so nothing from
            // an earlier setup_encoder call on this codec carries over.
            cp.tcps_storage.clear();
            cp.tcps_storage
                .resize(cp.tw.wrapping_mul(cp.th) as usize, opj_tcp::default());
            cp.tcps = cp.tcps_storage.as_mut_ptr();

            let mut tileno = 0u32;
            while tileno < cp.tw.wrapping_mul(cp.th) {
                let tcp = &mut cp.tcps_storage[tileno as usize];
                let fixed_distoratio = (cp.m_specific_param.m_enc.m_quality_layer_alloc_strategy
                    == QualityLayerAllocationStrategy::FixedDistortionRatio)
                    as i32;
                tcp.numlayers = parameters.tcp_numlayers as u32;

                let is_profile_cinema_or_imf = ((cp.rsiz >= OPJ_PROFILE_CINEMA_2K
                    && cp.rsiz <= OPJ_PROFILE_CINEMA_S4K)
                    || (cp.rsiz >= OPJ_PROFILE_IMF_2K
                        && cp.rsiz <= (OPJ_PROFILE_IMF_8K_R | 0x009b)))
                    as i32;

                let mut j = 0u32;
                while j < tcp.numlayers {
                    if is_profile_cinema_or_imf != 0 {
                        if fixed_distoratio != 0 {
                            tcp.distoratio[j as usize] = parameters.tcp_distoratio[j as usize];
                        }
                        tcp.rates[j as usize] = parameters.tcp_rates[j as usize];
                    } else if fixed_distoratio != 0 {
                        tcp.distoratio[j as usize] = parameters.tcp_distoratio[j as usize];
                    } else {
                        tcp.rates[j as usize] = parameters.tcp_rates[j as usize];
                    }
                    if fixed_distoratio == 0 && tcp.rates[j as usize] <= 1.0 {
                        tcp.rates[j as usize] = 0.0;
                    }
                    j += 1;
                }

                tcp.csty = parameters.csty as u32;
                tcp.prg = parameters.prog_order;
                tcp.mct = parameters.tcp_mct as u32;
                let mut numpocs_tile = 0u32;
                tcp.poc = false;

                if parameters.numpocs != 0 {
                    let mut i = 0u32;
                    while i < parameters.numpocs {
                        if tileno + 1 == parameters.poc[i as usize].tile {
                            // C reads POC[numpocs_tile] here, i.e. the k-th
                            // POC of the whole list instead of this tile's k-th
                            // one: POCs listed for other tiles first get applied
                            // to the wrong tile (duplicate / missing packets).
                            let src = &parameters.poc[i as usize];
                            let tcp_poc = &mut tcp.pocs[numpocs_tile as usize];
                            if src.compno0 >= image.numcomps {
                                p_manager.emit(event::EventKind::Error, "Invalid compno0 for POC");
                                return false;
                            }
                            tcp_poc.resno0 = src.resno0;
                            tcp_poc.compno0 = src.compno0;
                            tcp_poc.layno1 = src.layno1;
                            tcp_poc.resno1 = src.resno1;
                            tcp_poc.compno1 = src.compno1.min(image.numcomps);
                            tcp_poc.prg1 = src.prg1;
                            tcp_poc.tile = src.tile;
                            numpocs_tile += 1;
                        }
                        i += 1;
                    }
                    if numpocs_tile != 0 {
                        opj_j2k_check_poc_val(
                            &parameters.poc,
                            tileno,
                            parameters.numpocs,
                            parameters.numresolution as u32,
                            image.numcomps,
                            parameters.tcp_numlayers as u32,
                            p_manager,
                        );
                        tcp.poc = true;
                        tcp.numpocs = numpocs_tile - 1;
                    }
                } else {
                    tcp.numpocs = 0;
                }

                tcp
                    .tccps_storage
                    .resize(image.numcomps as usize, opj_tccp::default());
                tcp.tccps = tcp.tccps_storage.as_mut_ptr();

                let mut i = 0u32;
                while i < image.numcomps {
                    let tccp = &mut tcp.tccps_storage[i as usize];
                    tccp
                        .stepsizes_storage
                        .resize(OPJ_J2K_MAXBANDS as usize, opj_stepsize::default());
                    tccp.stepsizes = tccp.stepsizes_storage.as_mut_ptr();
                    tccp.prcw_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
                    tccp.prcw = tccp.prcw_storage.as_mut_ptr();
                    tccp.prch_storage.resize(OPJ_J2K_MAXRLVLS as usize, 0);
                    tccp.prch = tccp.prch_storage.as_mut_ptr();
                    i += 1;
                }

                if !parameters.mct_data_storage.is_empty() {
                    let l_mct_size = image
                        .numcomps
                        .wrapping_mul(image.numcomps)
                        .wrapping_mul(core::mem::size_of::<f32>() as u32);
                    let l_nb_mct_values = image.numcomps.wrapping_mul(image.numcomps) as usize;
                    // Matrix followed by one i32 DC shift per component.
                    if (parameters.mct_data_storage.len() as u64)
                        < l_mct_size as u64 + 4 * image.numcomps as u64
                    {
                        p_manager.emit(event::EventKind::Error, "Invalid MCT data size");
                        return false;
                    }
                    // The matrix is stored as native-endian f32 values (C: memcpy).
                    let l_mct_matrix: Vec<f32> = parameters.mct_data_storage
                        [..l_mct_size as usize]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|b| f32::from_ne_bytes(*b))
                        .collect();
                    let mut l_tmp_buf_storage = l_mct_matrix.clone();
                    // DC shifts follow the matrix as native-endian i32 values;
                    // the u8 buffer is not 4-byte aligned, so decode bytewise.
                    let l_dc_shift: Vec<i32> = parameters.mct_data_storage[l_mct_size as usize..]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .take(image.numcomps as usize)
                        .map(|b| i32::from_ne_bytes(*b))
                        .collect();
                    tcp.mct = 2;
                    debug_assert_eq!(l_mct_matrix.len(), l_nb_mct_values);
                    tcp.m_mct_coding_matrix_storage = l_mct_matrix;
                    tcp.m_mct_coding_matrix = tcp.m_mct_coding_matrix_storage.as_mut_ptr();

                    tcp
                        .m_mct_decoding_matrix_storage
                        .resize(l_nb_mct_values, 0.0);
                    tcp.m_mct_decoding_matrix =
                        tcp.m_mct_decoding_matrix_storage.as_mut_ptr();
                    if invert::opj_matrix_inversion_f(
                        &mut l_tmp_buf_storage,
                        &mut tcp.m_mct_decoding_matrix_storage,
                        image.numcomps as usize,
                    )
                    .is_err()
                    {
                        p_manager.emit(
                            event::EventKind::Error,
                            "Failed to inverse encoder MCT decoding matrix",
                        );
                        return false;
                    }

                    tcp
                        .mct_norms_storage
                        .resize(image.numcomps as usize, 0.0);
                    tcp.mct_norms = tcp.mct_norms_storage.as_mut_ptr();
                    // Use the owning Vecs directly: the raw `m_mct_decoding_matrix`
                    // view was taken before the inversion wrote through the Vec.
                    {
                        let l_tcp = &mut *tcp;
                        mct::opj_calculate_norms(
                            &mut l_tcp.mct_norms_storage,
                            image.numcomps,
                            &l_tcp.m_mct_decoding_matrix_storage,
                        );
                    }

                    i = 0;
                    while i < image.numcomps {
                        let tccp = &mut tcp.tccps_storage[i as usize];
                        tccp.m_dc_level_shift = l_dc_shift[i as usize];
                        i += 1;
                    }

                    if !opj_j2k_setup_mct_encoding(&mut *tcp, image) {
                        p_manager.emit(event::EventKind::Error, "Failed to setup j2k mct encoding");
                        return false;
                    }
                } else {
                    if tcp.mct == 1 && image.numcomps >= 3 {
                        let [c0, c1, c2, ..] = image_comps.as_slice() else {
                            return false;
                        };
                        if c0.dx != c1.dx || c0.dx != c2.dx || c0.dy != c1.dy || c0.dy != c2.dy {
                            p_manager.emit(
                        event::EventKind::Warning,
                        "Cannot perform MCT on components with different sizes. Disabling MCT.",
                    );
                            tcp.mct = 0;
                        }
                    }
                    i = 0;
                    while i < image.numcomps {
                        let tccp = &mut tcp.tccps_storage[i as usize];
                        let comp = &image_comps[i as usize];
                        // Components wider than 31 bits are encoded by the
                        // wide pipeline, which derives its own (i64) shift.
                        if comp.sgnd == 0 && comp.prec <= 31 {
                            tccp.m_dc_level_shift = 1 << (comp.prec - 1);
                        }
                        i += 1;
                    }
                }

                i = 0;
                while i < image.numcomps {
                    let tccp = &mut tcp.tccps_storage[i as usize];
                    tccp.csty = (parameters.csty as u32) & 0x01;
                    tccp.numresolutions = parameters.numresolution as u32;
                    tccp.cblkw = parameters.cblockw_init.checked_ilog2().unwrap_or(0);
                    tccp.cblkh = parameters.cblockh_init.checked_ilog2().unwrap_or(0);
                    tccp.cblksty = parameters.mode as u32;
                    tccp.qmfbid = if parameters.irreversible { 0 } else { 1 };
                    tccp.qntsty = if parameters.irreversible {
                        J2K_CCP_QNTSTY_SEQNT
                    } else {
                        J2K_CCP_QNTSTY_NOQNT
                    };
                    tccp.numgbits = if (parameters.rsiz >= OPJ_PROFILE_CINEMA_2K
                        && parameters.rsiz <= OPJ_PROFILE_CINEMA_S4K)
                        && parameters.rsiz == OPJ_PROFILE_CINEMA_2K
                    {
                        1
                    } else {
                        2
                    };
                    if i as i32 == parameters.roi_compno {
                        tccp.roishift = parameters.roi_shift;
                    } else {
                        tccp.roishift = 0;
                    }

                    let l_prcw = &mut tccp.prcw_storage;
                    let l_prch = &mut tccp.prch_storage;
                    if (parameters.csty as u32 & J2K_CCP_CSTY_PRT) != 0 {
                        let mut p = 0i32;
                        let mut it_res = tccp.numresolutions as i32 - 1;
                        while it_res >= 0 {
                            if p < parameters.res_spec {
                                if parameters.prcw_init[p as usize] < 1 {
                                    l_prcw[it_res as usize] = 1;
                                } else {
                                    l_prcw[it_res as usize] = parameters.prcw_init[p as usize]
                                        .checked_ilog2()
                                        .unwrap_or(0);
                                }
                                if parameters.prch_init[p as usize] < 1 {
                                    l_prch[it_res as usize] = 1;
                                } else {
                                    l_prch[it_res as usize] = parameters.prch_init[p as usize]
                                        .checked_ilog2()
                                        .unwrap_or(0);
                                }
                            } else {
                                let res_spec = parameters.res_spec;
                                debug_assert!(res_spec > 0);
                                // Shift can reach 32 (UB in C); treat as 0.
                                let shift = (p - (res_spec - 1)) as u32;
                                let size_prcw = parameters.prcw_init[(res_spec - 1) as usize]
                                    .checked_shr(shift)
                                    .unwrap_or(0);
                                let size_prch = parameters.prch_init[(res_spec - 1) as usize]
                                    .checked_shr(shift)
                                    .unwrap_or(0);
                                if size_prcw < 1 {
                                    l_prcw[it_res as usize] = 1;
                                } else {
                                    l_prcw[it_res as usize] =
                                        size_prcw.checked_ilog2().unwrap_or(0);
                                }
                                if size_prch < 1 {
                                    l_prch[it_res as usize] = 1;
                                } else {
                                    l_prch[it_res as usize] =
                                        size_prch.checked_ilog2().unwrap_or(0);
                                }
                            }
                            // A 1-sample precinct gives exponent 0, which only
                            // resolution 0 may signal (Table A.21); C writes
                            // it anyway and the stream cannot be decoded
                            // (not even by C). Use the smallest legal size.
                            if it_res > 0 {
                                l_prcw[it_res as usize] = l_prcw[it_res as usize].max(1);
                                l_prch[it_res as usize] = l_prch[it_res as usize].max(1);
                            }
                            p += 1;
                            it_res -= 1;
                        }
                    } else {
                        j = 0;
                        while j < tccp.numresolutions {
                            l_prcw[j as usize] = 15;
                            l_prch[j as usize] = 15;
                            j += 1;
                        }
                    }

                    dwt::opj_dwt_calc_explicit_stepsizes(&mut *tccp, image_comps[i as usize].prec);
                    opj_j2k_fit_exponents(tccp);
                    i += 1;
                }

                tileno += 1;
            }

            if !parameters.mct_data_storage.is_empty() {
                parameters.mct_data_storage.clear();
            }

            if let Some(p2) = parameters.part2.as_deref() {
                if !crate::p2enc::setup(&mut p_j2k.m_cp, image, p2, p_manager) {
                    return false;
                }
            }

            p_j2k.m_specific_param.m_encoder.m_setup_geometry = EncoderImageGeometry::of(image);
            p_j2k.m_specific_param.m_encoder.m_phase = EncoderPhase::Setup;
            true
        }
    }
}

/// Original C function: `opj_j2k_add_mhmarker` (openjpeg/src/lib/openjp2/j2k.c:8394).
pub fn opj_j2k_add_mhmarker(
    cstr_index: &mut openjpeg::opj_codestream_index,
    type_: u32,
    pos: i64,
    len: u32,
) {
    if (cstr_index.marknum + 1) > cstr_index.maxmarknum {
        cstr_index.maxmarknum += 100;
        cstr_index.marker_storage.resize(
            cstr_index.maxmarknum as usize,
            openjpeg::opj_marker_info::default(),
        );
    }

    let marknum = cstr_index.marknum as usize;
    let marker = &mut cstr_index.marker_storage[marknum];
    marker.type_ = type_ as u16;
    marker.pos = pos;
    marker.len = len as i32;
    cstr_index.marknum += 1;
}

/// Original C function: `opj_j2k_add_tlmarker` (openjpeg/src/lib/openjp2/j2k.c:8425).
pub fn opj_j2k_add_tlmarker(
    tileno: u32,
    cstr_index: &mut openjpeg::opj_codestream_index,
    type_: u32,
    pos: i64,
    len: u32,
) {
    let Some(tile_index) = cstr_index.tile_index_storage.get_mut(tileno as usize) else {
        return;
    };
    if (tile_index.marknum + 1) > tile_index.maxmarknum {
        tile_index.maxmarknum += 100;
        tile_index.marker_storage.resize(
            tile_index.maxmarknum as usize,
            openjpeg::opj_marker_info::default(),
        );
    }

    let marknum = tile_index.marknum as usize;
    let marker = &mut tile_index.marker_storage[marknum];
    marker.type_ = type_ as u16;
    marker.pos = pos;
    marker.len = len as i32;
    tile_index.marknum += 1;

    if type_ == J2K_MS_SOT {
        let l_current_tile_part = tile_index.current_tpsno;
        if l_current_tile_part < tile_index.nb_tps {
            if let Some(tp) = tile_index
                .tp_index_storage
                .get_mut(l_current_tile_part as usize)
            {
                tp.start_pos = pos;
            }
        }
    }
}

/// Original C function: `opj_j2k_end_decompress` (openjpeg/src/lib/openjp2/j2k.c:8479).
pub fn opj_j2k_end_decompress() -> bool {
    true
}

impl opj_j2k {
    /// Original C function: `opj_j2k_read_header` (openjpeg/src/lib/openjp2/j2k.c:8490).
    pub fn read_header(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Option<Box<openjpeg::opj_image>> {
        let p_j2k = self;
        p_j2k.m_private_image_storage = Some(image::opj_image_create0());

        p_j2k.setup_decoding_validation();

        // Leave an empty placeholder (not None) so validators that inspect
        // `m_validation_list`/`m_procedure_list` during execution still see `Some`,
        // matching the C where the list stays attached to the struct while running.
        let mut validation_list = p_j2k
            .m_validation_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let validation_result = p_j2k.exec(&mut validation_list, p_stream, p_manager);
        p_j2k.m_validation_list = Some(validation_list);
        if validation_result.is_err() {
            return None;
        }

        p_j2k.setup_header_reading();

        let mut procedure_list = p_j2k
            .m_procedure_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let procedure_result = p_j2k.exec(&mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return None;
        }

        let mut image = image::opj_image_create0();
        image::opj_copy_image_header(
            p_j2k.m_private_image_storage.as_deref().unwrap(),
            &mut image,
        );
        if !p_j2k.part2_output_header(&mut image, p_manager) {
            return None;
        }
        Some(image)
    }

    /// The main header's Part 2 component parameters and the decoding mode
    /// they select (T.801 Annexes J, K).
    fn part2_main(&self) -> (part2::TileMode, Option<&part2::Part2Tcp>) {
        let p2 = self
            .m_specific_param
            .m_decoder
            .m_default_tcp_storage
            .as_deref()
            .and_then(|t| t.p2c.as_deref());
        (part2::tile_mode(self.m_cp.rsiz, p2), p2)
    }

    /// Number of reconstructed image components the decode produces when a
    /// CBD marker segment defines them (T.801 J.2.1), else None.
    pub(crate) fn part2_output_numcomps(&self) -> Option<u32> {
        let (_, p2) = self.part2_main();
        part2::output_numcomps(self.m_cp.rsiz, p2).map(|n| n as u32)
    }

    /// Turn the image header returned by `read_header` into the header of
    /// the decoded image: with a CBD (T.801 A.3.6) the reconstructed image
    /// components (count and depths from the CBD, sample grid of the
    /// codestream component each derives from); with an NLT (A.3.10) the
    /// decoded bit depths.
    fn part2_output_header(
        &self,
        image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let (mode, p2) = self.part2_main();
        let Some(p2) = p2 else {
            return true;
        };
        let numcomps = (image.numcomps as usize).min(image.comps_storage.len());
        let siz: Vec<(u32, bool)> = image.comps_storage[..numcomps]
            .iter()
            .map(|c| (c.prec, c.sgnd != 0))
            .collect();
        match mode {
            part2::TileMode::Part1 => {}
            part2::TileMode::InPlace => {
                for (n, comp) in image.comps_storage[..numcomps].iter_mut().enumerate() {
                    let (prec, sgnd) = part2::final_depth(p2, n, &siz, mode);
                    comp.prec = prec;
                    comp.sgnd = u32::from(sgnd);
                }
            }
            part2::TileMode::Output => {
                let ncbd = p2.cbd.as_ref().map_or(0, |c| c.len());
                if numcomps == 0 {
                    return false;
                }
                let mut comps = Vec::new();
                if comps.try_reserve_exact(ncbd).is_err() {
                    p_manager.emit(event::EventKind::Error, "Not enough memory for the CBD components");
                    return false;
                }
                for n in 0..ncbd {
                    let src = part2::output_geometry_source(p2, n, numcomps);
                    let mut comp = image.comps_storage[src].clone();
                    let (prec, sgnd) = part2::final_depth(p2, n, &siz, mode);
                    comp.prec = prec;
                    comp.sgnd = u32::from(sgnd);
                    comp.alpha = 0;
                    comps.push(comp);
                }
                image.comps_storage = comps;
                image.numcomps = ncbd as u32;
            }
        }
        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_header_reading` (openjpeg/src/lib/openjp2/j2k.c:8545).
    pub fn setup_header_reading(&mut self) {
        let p_j2k = self;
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_decoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8566).
    pub fn setup_decoding_validation(&mut self) {
        let p_j2k = self;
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_mct_validation` (openjpeg/src/lib/openjp2/j2k.c:8586).
    pub fn mct_validation(&mut self) -> bool {
        let p_j2k = self;
        let mut l_is_valid = 1;

        if (p_j2k.m_cp.rsiz & 0x8200) == 0x8200 {
            let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
            let numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;

            for tileno in 0..l_nb_tiles as usize {
                let l_tcp = &p_j2k.m_cp.tcps_storage[tileno];
                if l_tcp.mct == 2 {
                    l_is_valid &= (!l_tcp.m_mct_coding_matrix.is_null()) as i32;
                    for compno in 0..numcomps as usize {
                        l_is_valid &= ((l_tcp.tccps_storage[compno].qmfbid & 1) == 0) as i32;
                    }
                }
            }
        }

        l_is_valid != 0
    }
}

/// Original C function: `opj_j2k_setup_mct_encoding` (openjpeg/src/lib/openjp2/j2k.c:8622).
pub fn opj_j2k_setup_mct_encoding(p_tcp: &mut opj_tcp, p_image: &openjpeg::opj_image) -> bool {
    let mut l_indix = 1u32;
    let mut l_mct_deco_idx: Option<u32> = None;

    if p_tcp.mct != 2 {
        return true;
    }

    // Make sure there is room for one more MCT record (C grows by
    // OPJ_J2K_MCT_DEFAULT_NB_RECORDS when full).
    fn reserve_mct_record(p_tcp: &mut opj_tcp) {
        if p_tcp.m_nb_mct_records == p_tcp.m_nb_max_mct_records {
            p_tcp.m_nb_max_mct_records = p_tcp
                .m_nb_max_mct_records
                .saturating_add(OPJ_J2K_MCT_DEFAULT_NB_RECORDS);
        }
        let needed =
            (p_tcp.m_nb_mct_records as usize + 1).max(p_tcp.m_nb_max_mct_records as usize);
        if p_tcp.m_mct_records_storage.len() < needed {
            p_tcp
                .m_mct_records_storage
                .resize(needed, opj_mct_data::default());
        }
    }

    let numcomps = p_image.numcomps as usize;

    if !p_tcp.m_mct_decoding_matrix.is_null() {
        let l_nb_elem = numcomps * numcomps;
        let Some(l_mct_decoding_matrix) = p_tcp.m_mct_decoding_matrix_storage.get(..l_nb_elem)
        else {
            return false;
        };
        let mut l_data = vec![0u8; l_nb_elem * core::mem::size_of::<f32>()];
        opj_j2k_write_float_to_float(l_mct_decoding_matrix, &mut l_data);

        reserve_mct_record(p_tcp);
        let idx = p_tcp.m_nb_mct_records as usize;
        let l_mct_deco_data = &mut p_tcp.m_mct_records_storage[idx];
        l_mct_deco_data.m_index = l_indix;
        l_indix += 1;
        l_mct_deco_data.m_array_type = MCT_TYPE_DECORRELATION;
        l_mct_deco_data.m_element_type = MCT_TYPE_FLOAT;
        l_mct_deco_data.m_data_size = l_data.len() as u32;
        l_mct_deco_data.m_data_storage = l_data;
        l_mct_deco_data.m_data = l_mct_deco_data.m_data_storage.as_mut_ptr();
        l_mct_deco_idx = Some(idx as u32);
        p_tcp.m_nb_mct_records += 1;
    }

    let mut l_offsets = vec![0f32; numcomps];
    for (dst, l_tccp) in l_offsets.iter_mut().zip(&p_tcp.tccps_storage) {
        *dst = l_tccp.m_dc_level_shift as f32;
    }
    let mut l_data = vec![0u8; numcomps * core::mem::size_of::<f32>()];
    opj_j2k_write_float_to_float(&l_offsets, &mut l_data);

    reserve_mct_record(p_tcp);
    let l_offset_idx = p_tcp.m_nb_mct_records as usize;
    let l_mct_offset_data = &mut p_tcp.m_mct_records_storage[l_offset_idx];
    l_mct_offset_data.m_index = l_indix;
    l_indix += 1;
    l_mct_offset_data.m_array_type = MCT_TYPE_OFFSET;
    l_mct_offset_data.m_element_type = MCT_TYPE_FLOAT;
    l_mct_offset_data.m_data_size = l_data.len() as u32;
    l_mct_offset_data.m_data_storage = l_data;
    l_mct_offset_data.m_data = l_mct_offset_data.m_data_storage.as_mut_ptr();
    p_tcp.m_nb_mct_records += 1;

    if p_tcp.m_nb_mcc_records == p_tcp.m_nb_max_mcc_records {
        p_tcp.m_nb_max_mcc_records = p_tcp
            .m_nb_max_mcc_records
            .saturating_add(OPJ_J2K_MCT_DEFAULT_NB_RECORDS);
    }
    let needed = (p_tcp.m_nb_mcc_records as usize + 1).max(p_tcp.m_nb_max_mcc_records as usize);
    if p_tcp.m_mcc_records_storage.len() < needed {
        p_tcp
            .m_mcc_records_storage
            .resize(needed, opj_simple_mcc_decorrelation_data::default());
    }

    let l_mcc_data = &mut p_tcp.m_mcc_records_storage[p_tcp.m_nb_mcc_records as usize];
    l_mcc_data.m_decorrelation_array = l_mct_deco_idx;
    l_mcc_data.m_is_irreversible = true;
    l_mcc_data.m_nb_comps = p_image.numcomps;
    l_mcc_data.m_index = l_indix;
    l_mcc_data.m_offset_array = Some(l_offset_idx as u32);
    p_tcp.m_nb_mcc_records += 1;

    true
}

impl opj_j2k {
    /// Original C function: `opj_j2k_encoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8809).
    pub fn encoding_validation(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let _ = p_stream;

        let mut l_is_valid = 1;

        l_is_valid &= (p_j2k.m_specific_param.m_decoder.m_state == 0) as i32;
        l_is_valid &= (p_j2k.m_procedure_list.is_some()) as i32;
        l_is_valid &= (p_j2k.m_validation_list.is_some()) as i32;

        let numresolutions = p_j2k.m_cp.tcps_storage[0].tccps_storage[0].numresolutions;
        if numresolutions == 0 || numresolutions > 32 {
            p_manager.emit(
                event::EventKind::Error,
                "Number of resolutions is too high in comparison to the size of tiles",
            );
            return false;
        }

        if p_j2k.m_cp.tdx < (1u32 << (numresolutions - 1)) {
            p_manager.emit(
                event::EventKind::Error,
                "Number of resolutions is too high in comparison to the size of tiles",
            );
            return false;
        }

        if p_j2k.m_cp.tdy < (1u32 << (numresolutions - 1)) {
            p_manager.emit(
                event::EventKind::Error,
                "Number of resolutions is too high in comparison to the size of tiles",
            );
            return false;
        }

        l_is_valid != 0
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_decoding_validation` (openjpeg/src/lib/openjp2/j2k.c:8860).
    pub fn decoding_validation(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let _ = p_stream;

        let mut l_is_valid = true;
        if p_j2k.m_specific_param.m_decoder.m_state != 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid J2K decoder state for validation",
            );
            l_is_valid = false;
        }
        if p_j2k.m_procedure_list.is_none() {
            p_manager.emit(event::EventKind::Error, "Missing J2K procedure list");
            l_is_valid = false;
        }
        if p_j2k.m_validation_list.is_none() {
            p_manager.emit(event::EventKind::Error, "Missing J2K validation list");
            l_is_valid = false;
        }
        l_is_valid
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_build_tp_index_from_tlm` (openjpeg/src/lib/openjp2/j2k.c:8894).
    pub fn build_tp_index_from_tlm(&mut self, p_manager: &mut dyn event::EventReporter) {
        let p_j2k = self;
        let entries_count = p_j2k.m_specific_param.m_decoder.m_tlm.m_entries_count;
        if entries_count == 0 {
            p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid = true;
            return;
        }
        if p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid {
            return;
        }

        // cstr_index and m_tlm are disjoint fields of p_j2k, so both can be held
        // mutably at once: tile-part infos are read from tlm, tile indexes written
        // into cstr_index.
        let cstr_index = p_j2k.cstr_index_storage.as_deref_mut().unwrap();
        debug_assert!(cstr_index.main_head_end > 0);
        debug_assert!(cstr_index.nb_of_tiles > 0);
        debug_assert!(!cstr_index.tile_index_storage.is_empty());
        let nb_of_tiles = cstr_index.nb_of_tiles;
        let main_head_end = cstr_index.main_head_end;
        let tlm = &mut p_j2k.m_specific_param.m_decoder.m_tlm;

        for i in 0..entries_count as usize {
            let l_tile_index_no = tlm.m_tile_part_infos_storage[i].m_tile_index as u32;
            debug_assert!(l_tile_index_no < nb_of_tiles);
            let l_tile_index = &mut cstr_index.tile_index_storage[l_tile_index_no as usize];
            l_tile_index.tileno = l_tile_index_no;
            l_tile_index.current_nb_tps = l_tile_index.current_nb_tps.wrapping_add(1);
        }

        for i in 0..nb_of_tiles as usize {
            if cstr_index.tile_index_storage[i].current_nb_tps == 0 {
                p_manager.emit(event::EventKind::Error, "opj_j2k_build_tp_index_from_tlm(): tile has no registered tile-part in TLM marker segments.");
                tlm.m_is_invalid = true;
                for j in 0..entries_count as usize {
                    let idx = tlm.m_tile_part_infos_storage[j].m_tile_index as usize;
                    let l_tile_index = &mut cstr_index.tile_index_storage[idx];
                    l_tile_index.current_nb_tps = 0;
                    l_tile_index.tp_index_storage.clear();
                }
                return;
            }
        }

        let mut l_cur_offset = main_head_end;
        for i in 0..entries_count as usize {
            let idx = tlm.m_tile_part_infos_storage[i].m_tile_index as usize;
            let length = tlm.m_tile_part_infos_storage[i].m_length as i64;
            let l_tile_index = &mut cstr_index.tile_index_storage[idx];
            if l_tile_index.tp_index_storage.is_empty() {
                l_tile_index.tp_index_storage.resize(
                    l_tile_index.current_nb_tps as usize,
                    openjpeg::opj_tp_index::default(),
                );
            }

            debug_assert!(l_tile_index.nb_tps < l_tile_index.current_nb_tps);
            let n = l_tile_index.nb_tps as usize;
            l_tile_index.tp_index_storage[n].start_pos = l_cur_offset;
            l_tile_index.tp_index_storage[n].end_pos = l_cur_offset + length;
            l_tile_index.nb_tps = l_tile_index.nb_tps.wrapping_add(1);

            l_cur_offset += length;
        }
    }
}

/// Bytes left between the current stream position and end-of-stream.
///
/// Unlike `CodecStream::remaining`, this never underflows when the stream has
/// been seeked past its end (a seek driven by an untrusted Psot/TLM value can
/// legally do that); it returns 0 in that case and on I/O errors.
fn opj_j2k_stream_remaining(p_stream: &mut dyn cio::CodecStream) -> u64 {
    let Ok(cur) = p_stream.stream_position() else {
        return 0;
    };
    let Ok(end) = p_stream.seek(SeekFrom::End(0)) else {
        return 0;
    };
    if p_stream.seek(SeekFrom::Start(cur)).is_err() {
        return 0;
    }
    end.saturating_sub(cur)
}

impl opj_j2k {
    /// Read a `size`-byte marker segment payload into the decoder header
    /// scratch buffer, growing it as needed. Returns false on a short read.
    fn read_marker_payload(&mut self, p_stream: &mut dyn cio::CodecStream, size: u32) -> bool {
        let decoder = &mut self.m_specific_param.m_decoder;
        if size as usize > decoder.m_header_data_storage.len() {
            decoder.m_header_data_storage.resize(size as usize, 0);
        }
        decoder.m_header_data_size = decoder.m_header_data_storage.len() as u32;
        p_stream
            .read_exact(&mut decoder.m_header_data_storage[..size as usize])
            .is_ok()
    }

    /// Run a marker handler on the first `size` bytes of the header scratch
    /// buffer. The buffer is moved out for the duration of the call so the
    /// handler can borrow `self` mutably without aliasing the payload.
    fn dispatch_marker(
        &mut self,
        handler: MarkerReaderFn,
        size: usize,
        p_manager: &mut dyn event::EventReporter,
    ) -> i32 {
        let mut buf = core::mem::take(&mut self.m_specific_param.m_decoder.m_header_data_storage);
        let ret = match buf.get_mut(..size) {
            Some(payload) => handler(self, payload, p_manager),
            None => 0,
        };
        self.m_specific_param.m_decoder.m_header_data_storage = buf;
        ret
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_read_header_procedure` (openjpeg/src/lib/openjp2/j2k.c:8974).
    pub fn read_header_procedure(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        {
            let mut l_marker_buf = [0u8; 2];
            let mut l_current_marker;
            let mut l_marker_size;
            let mut l_has_siz = 0;
            let mut l_has_cod = 0;
            let mut l_has_qcd = 0;

            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_MHSOC;
            p_j2k.m_specific_param.m_decoder.m_comp_markers_seen.clear();
            p_j2k.m_specific_param.m_decoder.m_tiles_with_poc.clear();

            if !p_j2k.read_soc(p_stream, p_manager) {
                p_manager.emit(event::EventKind::Error, "Expected a SOC marker ");
                return false;
            }

            if p_stream
                .read_exact(&mut l_marker_buf)
                .is_err()
            {
                p_manager.emit(event::EventKind::Error, "Stream too short");
                return false;
            }

            l_current_marker = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);

            while l_current_marker != J2K_MS_SOT {
                if l_current_marker < 0xff00 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "A marker ID was expected (0xff--) instead of %.8x",
                    );
                    return false;
                }

                let mut l_marker_handler = opj_j2k_get_marker_handler(l_current_marker);

                if l_marker_handler.id == J2K_MS_UNK {
                    l_current_marker = match p_j2k.read_unk(p_stream, p_manager) {
                        Ok(marker) => marker,
                        Err(()) => {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Unknown marker has been detected and generated error.",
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
                        "Marker is not compliant with its position",
                    );
                    return false;
                }

                if p_stream
                    .read_exact(&mut l_marker_buf)
                    .is_err()
                {
                    p_manager.emit(event::EventKind::Error, "Stream too short");
                    return false;
                }

                l_marker_size = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);
                if l_marker_size < 2 {
                    p_manager.emit(event::EventKind::Error, "Invalid marker size");
                    return false;
                }
                l_marker_size -= 2;

                if !p_j2k.read_marker_payload(p_stream, l_marker_size) {
                    p_manager.emit(event::EventKind::Error, "Stream too short");
                    return false;
                }

                let mut effective_marker_size = l_marker_size as usize;
                if l_marker_handler.id == J2K_MS_COD && effective_marker_size > 0 {
                    let marker_payload =
                        &p_j2k.m_specific_param.m_decoder.m_header_data_storage[..effective_marker_size];
                    if marker_payload[effective_marker_size - 1] == 0xff {
                        let payload_end = p_stream.stream_position().unwrap_or(0);
                        let mut next_marker_suffix = [0u8; 1];
                        if p_stream.read_exact(&mut next_marker_suffix).is_ok() {
                            let next_marker = 0xff00 | u32::from(next_marker_suffix[0]);
                            if opj_j2k_is_known_marker(next_marker) {
                                effective_marker_size -= 1;
                                if p_stream.seek(SeekFrom::Start(payload_end - 1)).is_err() {
                                    p_manager.emit(
                                        event::EventKind::Error,
                                        "Failed to rewind after malformed COD marker length",
                                    );
                                    return false;
                                }
                            } else if p_stream.seek(SeekFrom::Start(payload_end)).is_err() {
                                p_manager.emit(
                                    event::EventKind::Error,
                                    "Failed to restore stream after COD marker lookahead",
                                );
                                return false;
                            }
                        }
                    }
                }

                let Some(handler) = l_marker_handler.handler else {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Marker handler function is missing",
                    );
                    return false;
                };
                if p_j2k.dispatch_marker(handler, effective_marker_size, p_manager) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Marker handler function failed to read the marker segment",
                    );
                    return false;
                }

                opj_j2k_add_mhmarker(
                    p_j2k.cstr_index_storage.as_mut().unwrap(),
                    l_marker_handler.id,
                    p_stream.stream_position().unwrap_or(0) as i64
                        - effective_marker_size as i64
                        - 4,
                    effective_marker_size as u32 + 4,
                );

                if p_stream
                    .read_exact(&mut l_marker_buf)
                    .is_err()
                {
                    p_manager.emit(event::EventKind::Error, "Stream too short");
                    return false;
                }

                l_current_marker = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);
            }

            if l_has_siz == 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "required SIZ marker not found in main header",
                );
                return false;
            }
            if l_has_cod == 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "required COD marker not found in main header",
                );
                return false;
            }
            if l_has_qcd == 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "required QCD marker not found in main header",
                );
                return false;
            }

            if let Some(l_default_tcp) =
                p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref_mut()
            {
                if !opj_j2k_resolve_part2(
                    &mut l_default_tcp.tccps_storage,
                    &p_j2k.m_cp.p2,
                    &[],
                    &[],
                    true,
                    p_j2k.m_cp.m_specific_param.m_dec.m_reduce,
                    p_manager,
                ) {
                    return false;
                }
                if let Some(l_image) = p_j2k.m_private_image_storage.as_deref_mut() {
                    opj_j2k_p2_reduced_dims(l_image, Some(l_default_tcp));
                }
            }

            let mut ppm_chunks = Vec::new();
            if !opj_j2k_merge_ppm(&mut p_j2k.m_cp, &mut ppm_chunks, p_manager) {
                p_manager.emit(event::EventKind::Error, "Failed to merge PPM data");
                return false;
            }

            p_manager.emit(
                event::EventKind::Info,
                "Main header has been correctly decoded.",
            );

            let main_head_end = p_stream.stream_position().unwrap_or(0) as i64 - 2;
            if let Some(cstr_index) = p_j2k.cstr_index_storage.as_deref_mut() {
                cstr_index.main_head_end = main_head_end;
            }

            p_j2k.build_tp_index_from_tlm(p_manager);

            if p_j2k.m_cp.ppm {
                let decoder = &mut p_j2k.m_specific_param.m_decoder;
                decoder.m_ppm_merged = core::mem::take(&mut p_j2k.m_cp.ppm_buffer_storage);
                decoder.m_ppm_chunks = ppm_chunks;
                decoder.m_ppm_sot_positions.clear();
                decoder.m_ppm_tile_parts.clear();
                // With a usable TLM, tile-parts may be reached by seeking past
                // others: take all SOT offsets from it.
                if !decoder.m_tlm.m_is_invalid {
                    let mut l_pos = main_head_end;
                    for info in decoder
                        .m_tlm
                        .m_tile_part_infos_storage
                        .iter()
                        .take(decoder.m_tlm.m_entries_count as usize)
                    {
                        if decoder
                            .m_ppm_sot_positions
                            .last()
                            .is_some_and(|&p| p >= l_pos)
                        {
                            decoder.m_ppm_sot_positions.clear();
                            break;
                        }
                        decoder.m_ppm_sot_positions.push(l_pos);
                        l_pos += i64::from(info.m_length);
                    }
                }
                p_j2k.m_cp.ppm_len = 0;
                p_j2k.m_cp.ppm_data_off = 0;
                p_j2k.m_cp.ppm_data_size = 0;
            }

            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;

            true
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_exec` (openjpeg/src/lib/openjp2/j2k.c:9162).
    pub fn exec(
        &mut self,
        p_procedure_list: &mut function_list::ProcedureList<opj_j2k>,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<(), J2kProcedureError> {
        let p_j2k = self;
        let mut result = Ok(());

        for mut procedure in p_procedure_list.procedures.drain(..) {
            if result.is_ok() && procedure.run(p_j2k, p_stream, p_manager).is_err() {
                result = Err(J2kProcedureError::ProcedureFailed);
            }
        }

        result
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_copy_default_tcp_and_create_tcd` (openjpeg/src/lib/openjp2/j2k.c:9193).
    pub fn copy_default_tcp_and_create_tcd(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let _ = p_stream;

        let Some(l_default_tcp) = p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref()
        else {
            return false;
        };

        // C copies the default tcp into every tile here. The copy is made
        // lazily instead, at each tile's first SOT (`materialize_tile_tcp`):
        // the default tcp no longer changes after the main header, so the
        // result is the same, and tiles absent from the stream cost nothing.
        for l_tcp in p_j2k.m_cp.tcps_storage.iter_mut() {
            if l_tcp.tccps_storage.is_empty() {
                l_tcp.m_current_tile_part_number = -1;
            } else {
                *l_tcp = opj_j2k_tile_tcp_from_default(l_default_tcp);
            }
        }

        let mut l_tcd = tcd::opj_tcd::create(true);
        let Some(l_image) = p_j2k.m_private_image_storage.as_deref_mut() else {
            return false;
        };
        let thread_pool = p_j2k.m_tp.as_deref_mut();
        l_tcd.init(l_image, &mut p_j2k.m_cp, thread_pool);
        p_j2k.m_tcd_storage = Some(l_tcd);

        true
    }
}

/// A tile's coding parameters as C's `opj_j2k_copy_default_tcp_and_create_tcd`
/// makes them from the main header's (default) ones.
fn opj_j2k_tile_tcp_from_default(l_default_tcp: &opj_tcp) -> opj_tcp {
    // Clone copies the tile-component parameters, the MCT decoding matrix and
    // the MCT/MCC records (MCC records reference MCT records by index, so they
    // stay valid in the copy).
    let mut l_tcp = l_default_tcp.clone();

    l_tcp.cod = false;
    l_tcp.ppt = false;
    l_tcp.ppt_markers_count = 0;
    l_tcp.ppt_markers_storage.clear();
    l_tcp.ppt_marker_data_storage.clear();
    l_tcp.ppt_data_off = 0;
    l_tcp.ppt_buffer_storage.clear();
    l_tcp.ppt_merged = false;
    l_tcp.ppt_data_size = 0;
    l_tcp.ppt_len = 0;
    l_tcp.m_current_tile_part_number = -1;
    // C parity: opj_j2k_copy_default_tcp_and_create_tcd() leaves
    // m_nb_max_mct_records equal to the number of *used* records.
    l_tcp.m_nb_max_mct_records = l_default_tcp
        .m_nb_mct_records
        .min(l_default_tcp.m_nb_max_mct_records);
    l_tcp.m_nb_max_mcc_records = l_default_tcp.m_nb_max_mcc_records;
    l_tcp
}

impl opj_j2k {
    /// Allocate the per-tile parameter array (deferred from SIZ) before the
    /// first tile-part is read. Each tile starts without coding parameters
    /// and with no tile-part seen.
    fn alloc_tile_tcps(&mut self) -> bool {
        let l_nb_tiles = self.m_cp.tw.wrapping_mul(self.m_cp.th) as usize;
        if self.m_cp.tcps_storage.len() < l_nb_tiles {
            let mut l_empty = opj_tcp::default();
            l_empty.m_current_tile_part_number = -1;
            if self
                .m_cp
                .tcps_storage
                .try_reserve_exact(l_nb_tiles - self.m_cp.tcps_storage.len())
                .is_err()
            {
                return false;
            }
            self.m_cp.tcps_storage.resize(l_nb_tiles, l_empty);
        }
        self.m_cp.tcps = self.m_cp.tcps_storage.as_mut_ptr();
        true
    }

    /// Give tile `tileno` its coding parameters (a copy of the default ones)
    /// if it has none yet; called at each SOT before the tile is used.
    /// Tile-part bookkeeping already recorded on the tile is kept.
    fn materialize_tile_tcp(&mut self, tileno: u32) -> bool {
        let Some(l_default_tcp) = self.m_specific_param.m_decoder.m_default_tcp_storage.as_deref()
        else {
            return false;
        };
        let Some(l_tcp) = self.m_cp.tcps_storage.get_mut(tileno as usize) else {
            return false;
        };
        if !l_tcp.tccps_storage.is_empty() {
            return true;
        }
        if l_default_tcp.tccps_storage.is_empty() {
            return false;
        }
        let mut l_new = opj_j2k_tile_tcp_from_default(l_default_tcp);
        l_new.m_current_tile_part_number = l_tcp.m_current_tile_part_number;
        l_new.m_nb_tile_parts = l_tcp.m_nb_tile_parts;
        l_new.m_data_storage = core::mem::take(&mut l_tcp.m_data_storage);
        l_new.m_data = l_tcp.m_data;
        l_new.m_data_size = l_tcp.m_data_size;
        *l_tcp = l_new;
        true
    }
}

/// Original C function: `opj_j2k_get_marker_handler` (openjpeg/src/lib/openjp2/j2k.c:9343).
/// Return the decoder marker handler (valid states + reader callback) for a
/// codestream marker id, or the `J2K_MS_UNK` entry for any unrecognized marker.
///
/// Original C: the `j2k_memory_marker_handler_tab` table + linear scan in
/// `opj_j2k_get_marker_handler` (openjpeg/src/lib/openjp2/j2k.c). Expressed here
/// as a `match` so the compiler builds a jump table instead of a 23-entry scan.
fn opj_j2k_get_marker_handler(p_id: u32) -> MarkerHandler {
    const MH_TPH: u32 = J2K_STATE_MH | J2K_STATE_TPH;
    let (states, handler): (u32, MarkerReader) = match p_id {
        J2K_MS_SOT => (J2K_STATE_MH | J2K_STATE_TPHSOT, Some(opj_j2k_read_sot)),
        J2K_MS_COD => (MH_TPH, Some(opj_j2k_read_cod)),
        J2K_MS_COC => (MH_TPH, Some(opj_j2k_read_coc)),
        J2K_MS_RGN => (MH_TPH, Some(opj_j2k_read_rgn)),
        J2K_MS_QCD => (MH_TPH, Some(opj_j2k_read_qcd)),
        J2K_MS_QCC => (MH_TPH, Some(opj_j2k_read_qcc)),
        J2K_MS_POC => (MH_TPH, Some(opj_j2k_read_poc)),
        J2K_MS_SIZ => (J2K_STATE_MHSIZ, Some(opj_j2k_read_siz)),
        J2K_MS_TLM => (J2K_STATE_MH, Some(opj_j2k_read_tlm)),
        J2K_MS_PLM => (J2K_STATE_MH, Some(opj_j2k_read_plm)),
        J2K_MS_PLT => (J2K_STATE_TPH, Some(opj_j2k_read_plt)),
        J2K_MS_PPM => (J2K_STATE_MH, Some(opj_j2k_read_ppm)),
        J2K_MS_PPT => (J2K_STATE_TPH, Some(opj_j2k_read_ppt)),
        J2K_MS_SOP => (0, None),
        J2K_MS_CRG => (J2K_STATE_MH, Some(opj_j2k_read_crg)),
        J2K_MS_COM => (MH_TPH, Some(opj_j2k_read_com)),
        J2K_MS_MCT => (MH_TPH, Some(opj_j2k_read_mct)),
        J2K_MS_CBD => (J2K_STATE_MH, Some(opj_j2k_read_cbd)),
        J2K_MS_CAP => (J2K_STATE_MH, Some(opj_j2k_read_cap)),
        J2K_MS_DFS => (J2K_STATE_MH, Some(opj_j2k_read_dfs)),
        J2K_MS_ADS => (MH_TPH, Some(opj_j2k_read_ads)),
        J2K_MS_ATK => (MH_TPH, Some(opj_j2k_read_atk)),
        J2K_MS_CPF => (J2K_STATE_MH, Some(opj_j2k_read_cpf)),
        J2K_MS_MCC => (MH_TPH, Some(opj_j2k_read_mcc)),
        J2K_MS_MCO => (MH_TPH, Some(opj_j2k_read_mco)),
        J2K_MS_DCO => (MH_TPH, Some(opj_j2k_read_dco)),
        J2K_MS_VMS => (MH_TPH, Some(opj_j2k_read_vms)),
        J2K_MS_NLT => (MH_TPH, Some(opj_j2k_read_nlt)),
        J2K_MS_QPD => (MH_TPH, Some(opj_j2k_read_qpd)),
        J2K_MS_QPC => (MH_TPH, Some(opj_j2k_read_qpc)),
        // Unknown marker: the `J2K_MS_UNK` fallback entry.
        _ => {
            return MarkerHandler {
                id: J2K_MS_UNK,
                states: MH_TPH,
                handler: None,
            }
        }
    };
    MarkerHandler {
        id: p_id,
        states,
        handler,
    }
}

fn opj_j2k_is_known_marker(p_id: u32) -> bool {
    matches!(
        p_id,
        J2K_MS_SOC
            | J2K_MS_SIZ
            | J2K_MS_COD
            | J2K_MS_COC
            | J2K_MS_TLM
            | J2K_MS_PLM
            | J2K_MS_PLT
            | J2K_MS_CPF
            | J2K_MS_RGN
            | J2K_MS_POC
            | J2K_MS_PPM
            | J2K_MS_PPT
            | J2K_MS_CRG
            | J2K_MS_QCD
            | J2K_MS_QCC
            | J2K_MS_COM
            | J2K_MS_MCT
            | J2K_MS_MCC
            | J2K_MS_MCO
            | J2K_MS_CBD
            | J2K_MS_CAP
            | J2K_MS_DFS
            | J2K_MS_ADS
            | J2K_MS_ATK
            | J2K_MS_SOT
            | J2K_MS_SOP
            | J2K_MS_SOD
            | J2K_MS_EOC
    )
}

/// Original C function: `opj_j2k_need_nb_tile_parts_correction` (openjpeg/src/lib/openjp2/j2k.c:9593).
fn opj_j2k_need_nb_tile_parts_correction(
    p_stream: &mut dyn cio::CodecStream,
    tile_no: u32,
    p_manager: &mut dyn event::EventReporter,
) -> Result<bool, ()> {
    let mut l_header_data = [0u8; 10];
    let final_current_part;
    let final_num_parts;

    let l_stream_pos_backup = p_stream.stream_position().unwrap_or(0) as i64;
    if l_stream_pos_backup == -1 {
        return Ok(false);
    }

    loop {
        if p_stream.read_exact(&mut l_header_data[..2]).is_err() {
            if p_stream
                .seek(SeekFrom::Start((l_stream_pos_backup) as u64))
                .is_err()
            {
                return Err(());
            }
            return Ok(false);
        }

        let l_current_marker = cio::opj_read_bytes_be_buf(&l_header_data, 2);

        if l_current_marker != J2K_MS_SOT {
            if p_stream
                .seek(SeekFrom::Start((l_stream_pos_backup) as u64))
                .is_err()
            {
                return Err(());
            }
            return Ok(false);
        }

        if p_stream.read_exact(&mut l_header_data[..2]).is_err() {
            p_manager.emit(event::EventKind::Error, "Stream too short");
            return Err(());
        }

        let mut l_marker_size = cio::opj_read_bytes_be_buf(&l_header_data, 2);

        if l_marker_size != 10 {
            p_manager.emit(event::EventKind::Error, "Inconsistent marker size");
            return Err(());
        }
        l_marker_size = l_marker_size.wrapping_sub(2);

        if p_stream
            .read_exact(&mut l_header_data[..l_marker_size as usize])
            .is_err()
        {
            p_manager.emit(event::EventKind::Error, "Stream too short");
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
            if p_stream
                .seek(SeekFrom::Start((l_stream_pos_backup) as u64))
                .is_err()
            {
                return Err(());
            }
            return Ok(false);
        }
        let skip_len = tot_len.wrapping_sub(12);
        if p_stream.seek(SeekFrom::Current(skip_len as i64)).is_err() {
            if p_stream
                .seek(SeekFrom::Start((l_stream_pos_backup) as u64))
                .is_err()
            {
                return Err(());
            }
            return Ok(false);
        }
    }

    let correction_needed = final_current_part == final_num_parts;

    if p_stream
        .seek(SeekFrom::Start((l_stream_pos_backup) as u64))
        .is_err()
    {
        return Err(());
    }

    Ok(correction_needed)
}

impl opj_j2k {
    /// Original C function: `opj_j2k_read_tile_header` (openjpeg/src/lib/openjp2/j2k.c:9701).
    pub fn read_tile_header(
        &mut self,
        read_data_size: bool,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<openjpeg::TileHeader, ()> {
        let p_j2k = self;
        let mut l_marker_buf = [0u8; 2];
        let mut l_current_marker = J2K_MS_SOT;
        let mut l_marker_size;
        let l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);

        if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_EOC {
            l_current_marker = J2K_MS_EOC;
        } else if p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_TPHSOT {
            return Err(());
        }
        if !p_j2k.alloc_tile_tcps() {
            p_manager.emit(
                event::EventKind::Error,
                "Not enough memory to read the tile-parts",
            );
            return Err(());
        }

        while !p_j2k.m_specific_param.m_decoder.m_can_decode && l_current_marker != J2K_MS_EOC {
            {
                let decoder = &mut p_j2k.m_specific_param.m_decoder;
                if decoder.m_num_intersecting_tile_parts > 0
                    && decoder.m_idx_intersecting_tile_parts < decoder.m_num_intersecting_tile_parts
                {
                    let Some(&next_tp_sot_pos) = decoder
                        .m_intersecting_tile_parts_offset_storage
                        .get(decoder.m_idx_intersecting_tile_parts as usize)
                    else {
                        p_manager.emit(event::EventKind::Error, "Problem with seek function");
                        return Err(());
                    };
                    decoder.m_idx_intersecting_tile_parts += 1;
                    if next_tp_sot_pos < 0
                        || p_stream
                            .seek(SeekFrom::Start(next_tp_sot_pos as u64))
                            .is_err()
                    {
                        p_manager.emit(event::EventKind::Error, "Problem with seek function");
                        return Err(());
                    }
                    if p_stream.read_exact(&mut l_marker_buf).is_err() {
                        p_manager.emit(event::EventKind::Error, "Stream too short");
                        return Err(());
                    }
                    l_current_marker = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);
                    if l_current_marker != J2K_MS_SOT {
                        p_manager.emit(event::EventKind::Error, "Did not get expected SOT marker");
                        return Err(());
                    }
                }
            }

            while l_current_marker != J2K_MS_SOD {
                if opj_j2k_stream_remaining(p_stream) == 0 {
                    p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                    break;
                }

                if p_stream.read_exact(&mut l_marker_buf).is_err() {
                    p_manager.emit(event::EventKind::Error, "Stream too short");
                    return Err(());
                }
                l_marker_size = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);
                if l_marker_size < 2 {
                    p_manager.emit(event::EventKind::Error, "Inconsistent marker size");
                    return Err(());
                }

                if l_current_marker == 0x8080 && opj_j2k_stream_remaining(p_stream) == 0 {
                    p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                    break;
                }

                if (p_j2k.m_specific_param.m_decoder.m_state & J2K_STATE_TPH) != 0
                    && p_j2k.m_specific_param.m_decoder.m_sot_length != 0
                {
                    if p_j2k.m_specific_param.m_decoder.m_sot_length < l_marker_size + 2 {
                        p_manager.emit(
                            event::EventKind::Error,
                            "Sot length is less than marker size + marker ID",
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
                        "Marker is not compliant with its position",
                    );
                    return Err(());
                }

                if l_marker_size > p_j2k.m_specific_param.m_decoder.m_header_data_size
                    && u64::from(l_marker_size) > opj_j2k_stream_remaining(p_stream)
                {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Marker size inconsistent with stream length",
                    );
                    return Err(());
                }

                if !p_j2k.read_marker_payload(p_stream, l_marker_size) {
                    p_manager.emit(event::EventKind::Error, "Stream too short");
                    return Err(());
                }

                let Some(handler) = l_marker_handler.handler else {
                    p_manager.emit(event::EventKind::Error, "Not sure how that happened.");
                    return Err(());
                };
                if p_j2k.dispatch_marker(handler, l_marker_size as usize, p_manager) == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "Fail to read the current marker segment",
                    );
                    return Err(());
                }

                let l_marker_pos = p_stream.stream_position().unwrap_or(0) as i64
                    - l_marker_size as i64
                    - 4;
                if let Some(cstr_index) = p_j2k.cstr_index_storage.as_deref_mut() {
                    opj_j2k_add_tlmarker(
                        p_j2k.m_current_tile_number,
                        cstr_index,
                        l_marker_handler.id,
                        l_marker_pos,
                        l_marker_size + 4,
                    );
                }

                if l_marker_handler.id == J2K_MS_SOT
                    && l_marker_pos > p_j2k.m_specific_param.m_decoder.m_last_sot_read_pos
                {
                    p_j2k.m_specific_param.m_decoder.m_last_sot_read_pos = l_marker_pos;
                }

                if l_marker_handler.id == J2K_MS_SOT && p_j2k.m_cp.ppm {
                    p_j2k.record_ppm_tile_part(l_marker_pos);
                }

                if p_j2k.m_specific_param.m_decoder.m_skip_data {
                    // A skipped tile-part with Psot = 0 extends to the end of the
                    // codestream (m_sot_length is 0 then). Skip it like read_sod
                    // would read it, up to the trailing EOC. C skips 0 bytes and
                    // then reads the tile-part as data of a tile outside the
                    // decode area, failing region decodes of valid streams.
                    let l_skip = if p_j2k.m_specific_param.m_decoder.m_last_tile_part {
                        opj_j2k_stream_remaining(p_stream).saturating_sub(2)
                    } else {
                        u64::from(p_j2k.m_specific_param.m_decoder.m_sot_length)
                    };
                    if p_stream.seek(SeekFrom::Current(l_skip as i64)).is_err() {
                        p_manager.emit(event::EventKind::Error, "Stream too short");
                        return Err(());
                    }
                    l_current_marker = J2K_MS_SOD;
                } else {
                    if p_stream.read_exact(&mut l_marker_buf).is_err() {
                        p_manager.emit(event::EventKind::Error, "Stream too short");
                        return Err(());
                    }
                    l_current_marker = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);
                }
            }

            if opj_j2k_stream_remaining(p_stream) == 0
                && p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_NEOC
            {
                break;
            }

            if !p_j2k.m_specific_param.m_decoder.m_skip_data {
                if p_j2k.read_sod(p_stream, p_manager) == 0 {
                    return Err(());
                }

                if !p_j2k.m_specific_param.m_decoder.m_can_decode
                    && p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec >= 0
                    && p_j2k.m_current_tile_number
                        == p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec as u32
                    && !p_j2k.m_specific_param.m_decoder.m_tlm.m_is_invalid
                {
                    let tileno = p_j2k.m_current_tile_number as usize;
                    let Some(l_tcp) = p_j2k.m_cp.tcps_storage.get(tileno) else {
                        return Err(());
                    };
                    let next_tp_sot_pos = p_j2k
                        .cstr_index_storage
                        .as_deref()
                        .and_then(|cstr_index| cstr_index.tile_index_storage.get(tileno))
                        .and_then(|tile_index| {
                            if l_tcp.m_nb_tile_parts == tile_index.nb_tps
                                && (l_tcp.m_current_tile_part_number as u32).wrapping_add(1)
                                    < l_tcp.m_nb_tile_parts
                            {
                                tile_index
                                    .tp_index_storage
                                    .get((l_tcp.m_current_tile_part_number + 1) as usize)
                                    .map(|tp| tp.start_pos)
                            } else {
                                None
                            }
                        });
                    if let Some(next_tp_sot_pos) = next_tp_sot_pos {
                        if next_tp_sot_pos != p_stream.stream_position().unwrap_or(0) as i64
                            && (next_tp_sot_pos < 0
                                || p_stream
                                    .seek(SeekFrom::Start(next_tp_sot_pos as u64))
                                    .is_err())
                        {
                            p_manager.emit(event::EventKind::Error, "Problem with seek function");
                            return Err(());
                        }
                        if p_stream.read_exact(&mut l_marker_buf).is_err() {
                            p_manager.emit(event::EventKind::Error, "Stream too short");
                            return Err(());
                        }
                        l_current_marker = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);
                        if l_current_marker != J2K_MS_SOT {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Did not get expected SOT marker",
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
                    let Some(tcp) = p_j2k
                        .m_cp
                        .tcps_storage
                        .get(p_j2k.m_current_tile_number as usize)
                    else {
                        return Err(());
                    };
                    if tcp.m_nb_tile_parts != 1 {
                        l_correction_needed = match opj_j2k_need_nb_tile_parts_correction(
                            p_stream,
                            p_j2k.m_current_tile_number,
                            p_manager,
                        ) {
                            Ok(correction_needed) => correction_needed,
                            Err(()) => {
                                p_manager.emit(
                                    event::EventKind::Error,
                                    "opj_j2k_apply_nb_tile_parts_correction error",
                                );
                                return Err(());
                            }
                        };
                    }
                    if l_correction_needed {
                        p_j2k.m_specific_param.m_decoder.m_can_decode = false;
                        p_j2k.m_specific_param.m_decoder.m_nb_tile_parts_correction = true;
                        for tcp in p_j2k
                            .m_cp
                            .tcps_storage
                            .iter_mut()
                            .take(l_nb_tiles as usize)
                        {
                            if tcp.m_nb_tile_parts != 0 {
                                tcp.m_nb_tile_parts = tcp.m_nb_tile_parts.wrapping_add(1);
                            }
                        }
                        p_manager.emit(
                            event::EventKind::Warning,
                            "Non conformant codestream TPsot==TNsot.",
                        );
                    }
                }
            } else {
                p_j2k.m_specific_param.m_decoder.m_skip_data = false;
                p_j2k.m_specific_param.m_decoder.m_can_decode = false;
                p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
            }

            let decoder = &p_j2k.m_specific_param.m_decoder;
            if !decoder.m_can_decode
                && decoder.m_num_intersecting_tile_parts > 0
                && decoder.m_idx_intersecting_tile_parts >= decoder.m_num_intersecting_tile_parts
            {
                // Every tile-part of the decode area (per TLM) has been read
                // and a tile still waits for more (TNsot = 0). What follows
                // in the stream are tile-parts of other tiles whose earlier
                // parts were seeked past (C reads on and fails on their
                // TPsot): continue as at EOC, which decodes the read tiles.
                l_current_marker = J2K_MS_EOC;
                break;
            }

            if !p_j2k.m_specific_param.m_decoder.m_can_decode {
                if p_stream.read_exact(&mut l_marker_buf).is_err() {
                    if p_j2k.m_current_tile_number.wrapping_add(1) == l_nb_tiles {
                        let l_tile_no = p_j2k
                            .m_cp
                            .tcps_storage
                            .iter()
                            .take(l_nb_tiles as usize)
                            .position(|tcp| {
                                tcp.m_current_tile_part_number == 0 && tcp.m_nb_tile_parts == 0
                            });
                        if let Some(l_tile_no) = l_tile_no {
                            p_manager.emit(event::EventKind::Info, "Tile has TPsot == 0 and TNsot == 0, but no other tile-parts were found. EOC is also missing.");
                            p_j2k.m_current_tile_number = l_tile_no as u32;
                            l_current_marker = J2K_MS_EOC;
                            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
                            break;
                        }
                    }
                    p_manager.emit(event::EventKind::Error, "Stream too short");
                    return Err(());
                }
                l_current_marker = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);
            }
        }

        if l_current_marker == J2K_MS_EOC
            && p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_EOC
        {
            p_j2k.m_current_tile_number = 0;
            p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
        }

        if !p_j2k.m_specific_param.m_decoder.m_can_decode {
            while p_j2k.m_current_tile_number < l_nb_tiles
                && p_j2k
                    .m_cp
                    .tcps_storage
                    .get(p_j2k.m_current_tile_number as usize)
                    .is_some_and(|tcp| tcp.m_data.is_null())
            {
                p_j2k.m_current_tile_number += 1;
            }
            if p_j2k.m_current_tile_number >= l_nb_tiles {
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

        if p_j2k.m_cp.ppm {
            p_j2k.select_ppm_tile_data(p_j2k.m_current_tile_number);
        }

        let Some(current_tcp) = p_j2k
            .m_cp
            .tcps_storage
            .get_mut(p_j2k.m_current_tile_number as usize)
        else {
            p_manager.emit(event::EventKind::Error, "Invalid tile number");
            return Err(());
        };
        if !opj_j2k_merge_ppt(current_tcp, p_manager) {
            p_manager.emit(event::EventKind::Error, "Failed to merge PPT data");
            return Err(());
        }
        let tile_atks = core::mem::take(&mut current_tcp.p2.atks);
        let tile_ads = core::mem::take(&mut current_tcp.p2.ads);
        let resolved = opj_j2k_resolve_part2(
            &mut current_tcp.tccps_storage,
            &p_j2k.m_cp.p2,
            &tile_atks,
            &tile_ads,
            false,
            0,
            p_manager,
        );
        // Re-borrow: the resolution above needed `m_cp.p2` alongside the tcp.
        p_j2k.m_cp.tcps_storage[p_j2k.m_current_tile_number as usize].p2.atks = tile_atks;
        p_j2k.m_cp.tcps_storage[p_j2k.m_current_tile_number as usize].p2.ads = tile_ads;
        if !resolved {
            return Err(());
        }
        // T.801 A.3.11 / A.3.12 precedence: tile QPC > tile QPD > tile QCC /
        // QCD > main QPC > main QPD > main QCC / QCD.
        {
            let tile = p_j2k.m_current_tile_number as usize;
            let tile_q: Vec<bool> = p_j2k
                .m_specific_param
                .m_decoder
                .m_comp_markers_seen
                .get(&(tile as u32))
                .map_or_else(Vec::new, |f| f.iter().map(|&f| f & (COMP_MARKER_QCC | COMP_MARKER_QCD) != 0).collect());
            let numcomps = p_j2k.m_private_image_storage.as_deref().map_or(0, |i| i.numcomps as usize);
            let main_qp = &p_j2k.m_cp.p2.qp;
            let tcp = &mut p_j2k.m_cp.tcps_storage[tile];
            let mut eff = Vec::new();
            if !main_qp.is_empty() || !tcp.p2.qp.is_empty() {
                for compno in 0..numcomps {
                    let c = Some(compno as u16);
                    let mut list: Vec<p2wave::Qp> = Vec::new();
                    list.extend(tcp.p2.qp.iter().filter(|q| q.comp == c).cloned());
                    list.extend(tcp.p2.qp.iter().filter(|q| q.comp.is_none()).cloned());
                    if !tile_q.get(compno).copied().unwrap_or(false) {
                        list.extend(main_qp.iter().filter(|q| q.comp == c).cloned());
                        list.extend(main_qp.iter().filter(|q| q.comp.is_none()).cloned());
                    }
                    eff.push(list);
                }
            }
            tcp.p2.qp_eff = eff;
            // T.801 A.2.5: tile RGN (one component) > tile RGN (all) > main
            // RGN (one component) > main RGN (all), each scope a set of ROIs.
            let main_rgn = &p_j2k.m_cp.p2.rgn;
            if !main_rgn.is_empty() || !tcp.p2.rgn.is_empty() {
                for compno in 0..numcomps {
                    let c = Some(compno as u16);
                    let scopes = [
                        (&tcp.p2.rgn, c),
                        (&tcp.p2.rgn, None),
                        (main_rgn, c),
                        (main_rgn, None),
                    ];
                    let rois: Vec<p2wave::RoiShape> = scopes
                        .iter()
                        .map(|(l, sc)| l.iter().filter(|(k, _)| k == sc).map(|(_, r)| *r).collect::<Vec<_>>())
                        .find(|v| !v.is_empty())
                        .unwrap_or_default();
                    if let Some(tccp) = tcp.tccps_storage.get_mut(compno) {
                        if !rois.is_empty() && tccp.roishift != 0 {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Max-shift and arbitrary regions of interest in one component (T.801 L.4.1)",
                            );
                            return Err(());
                        }
                        tccp.p2.rois = rois;
                    }
                }
            }
        }

        let current_tile_number = p_j2k.m_current_tile_number;
        let limit = p_j2k.m_cp.m_specific_param.m_dec.m_max_memory;
        if limit != 0 {
            if let Some(image) = p_j2k.m_private_image_storage.as_deref() {
                let dec = &p_j2k.m_specific_param.m_decoder;
                let selected = &dec.m_comps_indices_to_decode_storage
                    [..(dec.m_numcomps_to_decode as usize).min(dec.m_comps_indices_to_decode_storage.len())];
                let (tile, tile_samples) = estimate_tile_decode_memory(
                    &p_j2k.m_cp,
                    image,
                    current_tile_number,
                    p_j2k.m_cp.m_specific_param.m_dec.m_reduce,
                    selected,
                );
                let output = p_j2k
                    .m_output_image_storage
                    .as_deref()
                    .map_or(0, opj_image_sample_bytes);
                // With a single tile, the decoded tile buffer becomes the
                // output plane (moved, or the output is the tile window), so
                // the two are not both live.
                let live = if p_j2k.m_cp.tw == 1 && p_j2k.m_cp.th == 1 {
                    tile.saturating_add(output.saturating_sub(tile_samples))
                } else {
                    tile.saturating_add(output)
                };
                // Margin for what the estimate leaves out: tier-1 and DWT
                // scratch buffers, segment lists, allocator overhead.
                let need = live.saturating_add(live / 8).saturating_add(256 << 10);
                if need > limit {
                    p_manager.emit(
                        event::EventKind::Error,
                        &format!(
                            "Decoding tile {current_tile_number} needs about {need} bytes, over the memory limit of {limit} bytes"
                        ),
                    );
                    p_j2k.m_cp.m_specific_param.m_dec.m_memory_limit_hit = true;
                    return Err(());
                }
            }
        }
        let Some(l_tcd) = p_j2k.m_tcd_storage.as_deref_mut() else {
            return Err(());
        };
        opj_j2k_refresh_tcd_views(
            l_tcd,
            &raw mut p_j2k.m_cp,
            &mut p_j2k.m_private_image_storage,
            &mut p_j2k.m_tp,
        );
        if !l_tcd.init_decode_tile(current_tile_number, p_manager) {
            p_manager.emit(event::EventKind::Error, "Cannot decode tile, memory error");
            return Err(());
        }

        p_manager.emit(event::EventKind::Info, "Header of tile has been read.");

        let data_size = if read_data_size {
            let Ok(data_size) = l_tcd.get_decoded_tile_size(false) else {
                return Err(());
            };
            data_size
        } else {
            0
        };

        // SAFETY: `tcd_image` and its `tiles` pointer are set up by
        // `opj_tcd::init`/`init_decode_tile` (which just succeeded) to point at
        // the tcd's own boxed storage, which outlives this read.
        let (tile_x0, tile_y0, tile_x1, tile_y1, nb_comps) = unsafe {
            if l_tcd.tcd_image.is_null() || (*l_tcd.tcd_image).tiles.is_null() {
                return Err(());
            }
            let l_tile = &*(*l_tcd.tcd_image).tiles;
            (l_tile.x0, l_tile.y0, l_tile.x1, l_tile.y1, l_tile.numcomps)
        };

        p_j2k.m_specific_param.m_decoder.m_state |= J2K_STATE_DATA;

        Ok(openjpeg::TileHeader {
            tile_index: p_j2k.m_current_tile_number,
            data_size,
            tile_x0: Some(tile_x0),
            tile_y0: Some(tile_y0),
            tile_x1: Some(tile_x1),
            tile_y1: Some(tile_y1),
            nb_comps: Some(nb_comps),
            should_go_on: true,
        })
    }
}

impl opj_j2k {
    /// PPM: note that the tile-part whose SOT marker starts at `sot_pos` was
    /// read for the current tile. Its index in codestream order selects its
    /// `Nppm` chunk.
    fn record_ppm_tile_part(&mut self, sot_pos: i64) {
        let tileno = self.m_current_tile_number as usize;
        let Some(tcp) = self.m_cp.tcps_storage.get(tileno) else {
            return;
        };
        let first_part = tcp.m_current_tile_part_number <= 0;
        let decoder = &mut self.m_specific_param.m_decoder;
        let ordinal = match decoder.m_ppm_sot_positions.binary_search(&sot_pos) {
            Ok(i) => i,
            Err(i) => {
                decoder.m_ppm_sot_positions.insert(i, sot_pos);
                i
            }
        };
        if decoder.m_ppm_tile_parts.len() <= tileno {
            decoder.m_ppm_tile_parts.resize(tileno + 1, Vec::new());
        }
        let parts = &mut decoder.m_ppm_tile_parts[tileno];
        if first_part {
            parts.clear();
        }
        parts.push(ordinal as u32);
    }

    /// PPM: make `cp.ppm_buffer_storage` hold the packed packet headers of the
    /// tile-parts read for `tileno` (the cursor t2 decodes the tile from).
    fn select_ppm_tile_data(&mut self, tileno: u32) {
        let decoder = &self.m_specific_param.m_decoder;
        let mut buf = core::mem::take(&mut self.m_cp.ppm_buffer_storage);
        buf.clear();
        if let Some(parts) = decoder.m_ppm_tile_parts.get(tileno as usize) {
            for &ordinal in parts {
                if let Some(&(start, len)) = decoder.m_ppm_chunks.get(ordinal as usize) {
                    if let Some(chunk) = decoder.m_ppm_merged.get(start..start.saturating_add(len))
                    {
                        buf.extend_from_slice(chunk);
                    }
                }
            }
        }
        let cp = &mut self.m_cp;
        cp.ppm_len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        cp.ppm_data_size = cp.ppm_len;
        cp.ppm_data_off = 0;
        cp.ppm_buffer_storage = buf;
    }

    /// Release the compressed tile-part data accumulated for `tileno`.
    fn release_tile_data(&mut self, tileno: u32) {
        if let Some(tcp) = self.m_cp.tcps_storage.get_mut(tileno as usize) {
            tcp.m_data_storage = Vec::new();
            tcp.m_data = core::ptr::null_mut();
            tcp.m_data_size = 0;
        }
    }

    /// Original C function: `opj_j2k_decode_tile` (openjpeg/src/lib/openjp2/j2k.c:10113).
    pub fn decode_tile(
        &mut self,
        p_tile_index: u32,
        p_data: Option<&mut [u8]>,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let mut l_data = [0u8; 2];

        if (p_j2k.m_specific_param.m_decoder.m_state & J2K_STATE_DATA) == 0
            || p_tile_index != p_j2k.m_current_tile_number
        {
            return false;
        }

        let Some(l_tcp) = p_j2k.m_cp.tcps_storage.get(p_tile_index as usize) else {
            return false;
        };
        if l_tcp.m_data.is_null() {
            p_j2k.release_tile_data(p_tile_index);
            return false;
        }
        if l_tcp.m_data_storage.len() < l_tcp.m_data_size as usize {
            p_j2k.release_tile_data(p_tile_index);
            return false;
        }

        let Some((bounds_x0, bounds_y0, bounds_x1, bounds_y1)) = p_j2k
            .m_output_image_storage
            .as_deref()
            .or(p_j2k.m_private_image_storage.as_deref())
            .map(|image| (image.x0, image.y0, image.x1, image.y1))
        else {
            return false;
        };
        // Reconstructed image components depend on every codestream
        // component (T.801 J.2): decode them all, select at the output.
        let numcomps_to_decode = if p_j2k.part2_output_numcomps().is_some() {
            0
        } else {
            p_j2k.m_specific_param.m_decoder.m_numcomps_to_decode
        };
        let Some(l_tcd) = p_j2k.m_tcd_storage.as_deref_mut() else {
            return false;
        };
        opj_j2k_refresh_tcd_views(
            l_tcd,
            &raw mut p_j2k.m_cp,
            &mut p_j2k.m_private_image_storage,
            &mut p_j2k.m_tp,
        );
        // Shared borrow of the compressed tile data (a separate heap buffer;
        // the tcd does not touch `m_data_storage`). Taken after the refresh:
        // reads through `p_j2k` do not invalidate the raw `cp` view.
        let l_tcp = &p_j2k.m_cp.tcps_storage[p_tile_index as usize];
        let l_src = &l_tcp.m_data_storage[..l_tcp.m_data_size as usize];

        if l_tcd
            .decode_tile(
                bounds_x0,
                bounds_y0,
                bounds_x1,
                bounds_y1,
                numcomps_to_decode,
                &p_j2k
                    .m_specific_param
                    .m_decoder
                    .m_comps_indices_to_decode_storage,
                l_src,
                p_tile_index,
                p_manager,
            )
            .is_err()
        {
            p_j2k.release_tile_data(p_tile_index);
            p_j2k.m_specific_param.m_decoder.m_state |= J2K_DEC_STATE_ERR;
            p_manager.emit(event::EventKind::Error, "Failed to decode.");
            return false;
        }

        if let Some(p_data) = p_data {
            if l_tcd.update_tile_data(p_data).is_err() {
                return false;
            }
            p_j2k.release_tile_data(p_tile_index);
        }

        p_j2k.m_specific_param.m_decoder.m_can_decode = false;
        p_j2k.m_specific_param.m_decoder.m_state &= !J2K_STATE_DATA;

        if opj_j2k_stream_remaining(p_stream) == 0
            && p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_NEOC
        {
            return true;
        }

        if p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_EOC {
            if p_stream.read_exact(&mut l_data[..2]).is_err() {
                p_manager.emit(
                    if p_j2k.m_cp.strict {
                        event::EventKind::Error
                    } else {
                        event::EventKind::Warning
                    },
                    "Stream too short",
                );
                return !p_j2k.m_cp.strict;
            }
            let l_current_marker = cio::opj_read_bytes_be_buf(&l_data, 2);

            if l_current_marker == J2K_MS_EOC {
                p_j2k.m_current_tile_number = 0;
                p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
            } else if l_current_marker != J2K_MS_SOT {
                if opj_j2k_stream_remaining(p_stream) == 0 {
                    p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_NEOC;
                    p_manager.emit(event::EventKind::Warning, "Stream does not end with EOC");
                    return true;
                }
                p_manager.emit(event::EventKind::Error, "Stream too short, expected SOT");
                return false;
            }
        }
        true
    }
}

/// Fallibly allocate a zero-initialised `Vec<i32>` of `len` elements.
///
/// Returns `None` instead of aborting the process when the allocation cannot
/// be satisfied (sizes here derive from untrusted header values). Uses
/// `alloc_zeroed` so large, mostly untouched buffers stay lazily committed,
/// like C's `calloc`.
fn opj_j2k_try_alloc_zeroed_i32(len: usize) -> Option<Vec<i32>> {
    if len == 0 {
        return Some(Vec::new());
    }
    let layout = std::alloc::Layout::array::<i32>(len).ok()?;
    // SAFETY: `layout` has non-zero size (len > 0). The returned pointer, if
    // non-null, is an allocation from the global allocator with exactly this
    // layout, so `Vec::from_raw_parts` with length == capacity == `len` is
    // valid; all-zero bytes are a valid `i32`, so every element is initialised.
    unsafe {
        let ptr = std::alloc::alloc_zeroed(layout) as *mut i32;
        if ptr.is_null() {
            return None;
        }
        Some(Vec::from_raw_parts(ptr, len, len))
    }
}

/// Copy the reconstructed image components of the last decoded tile
/// (`tcd.part2_out`, T.801 Annex J) into the output image components.
pub fn opj_j2k_update_image_data_part2(
    p_tcd: &mut tcd::opj_tcd,
    p_output_image: &mut openjpeg::opj_image,
) -> bool {
    let numcomps = (p_output_image.numcomps as usize).min(p_output_image.comps_storage.len());
    let owned = tsso_owned_fn(p_tcd);
    for (n, (src, dest)) in p_tcd
        .part2_out
        .iter()
        .zip(p_output_image.comps_storage[..numcomps].iter_mut())
        .enumerate()
    {
        dest.resno_decoded = src.resno_decoded;
        let Some(scale) = 1i64.checked_shl(dest.factor) else {
            return false;
        };
        let dx0 = (i64::from(dest.x0) + scale - 1) / scale;
        let dy0 = (i64::from(dest.y0) + scale - 1) / scale;
        let (dw, dh) = (i64::from(dest.w), i64::from(dest.h));
        let mut x0 = i64::from(src.x0).max(dx0);
        let mut y0 = i64::from(src.y0).max(dy0);
        let mut x1 = i64::from(src.x1).min(dx0 + dw);
        let mut y1 = i64::from(src.y1).min(dy0 + dh);
        if let Some(f) = &owned {
            // T.801 I.4.3: only the samples this tile supplies.
            let (ox0, oy0, ox1, oy1) = f(n, dest.dx, dest.dy, dest.factor, dest.factor);
            (x0, y0, x1, y1) = (x0.max(ox0), y0.max(oy0), x1.min(ox1), y1.min(oy1));
        }
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let sw = i64::from(src.x1 - src.x0);
        if src.data.len() as i64 != sw * i64::from(src.y1 - src.y0) {
            return false;
        }
        let len = (dw * dh) as usize;
        if dest.data_storage.len() != len {
            let Some(buf) = opj_j2k_try_alloc_zeroed_i32(len) else {
                return false;
            };
            dest.data_storage = buf;
        }
        let w = (x1 - x0) as usize;
        for y in y0..y1 {
            let s = ((y - i64::from(src.y0)) * sw + (x0 - i64::from(src.x0))) as usize;
            let d = ((y - dy0) * dw + (x0 - dx0)) as usize;
            dest.data_storage[d..d + w].copy_from_slice(&src.data[s..s + w]);
        }
    }
    p_tcd.part2_out.clear();
    true
}

/// TSSO (T.801 I.4.3): a function giving, for component `n` with
/// sub-sampling `(dx, dy)` reduced by `(lx, ly)` levels, the rectangle of
/// samples the current tile supplies to the image (None without TSSO).
#[allow(clippy::type_complexity)]
fn tsso_owned_fn(p_tcd: &tcd::opj_tcd) -> Option<Box<dyn Fn(usize, u32, u32, u32, u32) -> (i64, i64, i64, i64)>> {
    // SAFETY: cp / image are the codec's live coding parameters and
    // private image while the tcd decodes a tile.
    let (cp, img) = unsafe { (p_tcd.cp.as_ref()?, p_tcd.image.as_ref()?) };
    cp.p2.tsso?;
    let t = (cp.tx0, cp.ty0, cp.tdx, cp.tdy, cp.tw);
    let im = (img.x0, img.y0, img.x1, img.y1);
    let tileno = p_tcd.tcd_tileno;
    Some(Box::new(move |_n, dx, dy, lx, ly| p2wave::tsso_owned(t, im, tileno, dx, dy, lx, ly)))
}

/// Original C function: `opj_j2k_update_image_data` (openjpeg/src/lib/openjp2/j2k.c:10213).
pub fn opj_j2k_update_image_data(
    p_tcd: &mut tcd::opj_tcd,
    p_output_image: &mut openjpeg::opj_image,
) -> bool {
    let whole_tile_decoding = p_tcd.whole_tile_decoding;
    let tsso_owned = tsso_owned_fn(p_tcd);
    // SAFETY: `p_tcd.image` points at the codec's private image, which outlives
    // the tcd and is distinct from `p_output_image` (the codec output image).
    let Some(l_image_src) = (unsafe { p_tcd.image.as_ref() }) else {
        return false;
    };
    let Some(l_tile) = p_tcd
        .tcd_image_storage
        .as_deref_mut()
        .and_then(|tcd_image| tcd_image.tile_storage.as_deref_mut())
    else {
        return false;
    };

    let numcomps = l_image_src.numcomps as usize;
    if l_image_src.comps_storage.len() < numcomps
        || p_output_image.comps_storage.len() < numcomps
        || l_tile.comps.len() < numcomps
    {
        return false;
    }

    let p_tcd_tcp = p_tcd.tcp as *const opj_tcp;
    for (compno, ((l_img_comp_src, l_img_comp_dest), l_tilec)) in l_image_src.comps_storage
        [..numcomps]
        .iter()
        .zip(p_output_image.comps_storage.iter_mut())
        .zip(l_tile.comps.iter_mut())
        .enumerate()
    {
        l_img_comp_dest.resno_decoded = l_img_comp_src.resno_decoded;

        let Some(l_res) = l_tilec
            .resolutions_storage
            .get(l_img_comp_src.resno_decoded as usize)
        else {
            return false;
        };
        let Some(l_min_res) = l_tilec
            .minimum_num_resolutions
            .checked_sub(1)
            .and_then(|idx| l_tilec.resolutions_storage.get(idx as usize))
        else {
            return false;
        };
        // A sub-sampled tile-component can have no samples at the decoded
        // resolution: it then has no packets, so resno_decoded stays 0 and
        // the coordinates below would mix resolution levels. It contributes
        // nothing to the image; C fails the whole decode here.
        if l_min_res.x0 == l_min_res.x1 || l_min_res.y0 == l_min_res.y1 {
            continue;
        }
        let (res_x0, res_y0, res_x1, res_y1, src_data_stride, src_is_null) = if whole_tile_decoding
        {
            (
                l_res.x0,
                l_res.y0,
                l_res.x1,
                l_res.y1,
                l_min_res.x1.wrapping_sub(l_min_res.x0) as u32,
                l_tilec.data.is_null(),
            )
        } else {
            (
                l_res.win_x0 as i32,
                l_res.win_y0 as i32,
                l_res.win_x1 as i32,
                l_res.win_y1 as i32,
                l_res.win_x1.wrapping_sub(l_res.win_x0),
                l_tilec.data_win.is_null(),
            )
        };

        if src_is_null {
            continue;
        }
        // T.801 I.4.3 (TSSO): copy only the samples this tile supplies,
        // skipping `tsso_skip` source samples.
        let (mut res_x0, mut res_y0, mut res_x1, mut res_y1) = (res_x0, res_y0, res_x1, res_y1);
        let mut tsso_skip = 0usize;
        if let Some(f) = &tsso_owned {
            let lev = l_tilec.numresolutions.saturating_sub(1 + l_img_comp_src.resno_decoded);
            // SAFETY: `p_tcd.tcp` is the decoded tile's live coding parameters.
            let (lx, ly) = unsafe { p_tcd_tcp.as_ref() }
                .and_then(|tcp| tcp.tccps_storage.get(compno))
                .map_or((lev, lev), |tccp| p2wave::res_shifts(&tccp.p2, lev));
            let (ox0, oy0, ox1, oy1) = f(compno, l_img_comp_src.dx, l_img_comp_src.dy, lx, ly);
            let nx0 = i64::from(res_x0).max(ox0);
            let ny0 = i64::from(res_y0).max(oy0);
            let nx1 = i64::from(res_x1).min(ox1).max(nx0);
            let ny1 = i64::from(res_y1).min(oy1).max(ny0);
            if nx0 >= nx1 || ny0 >= ny1 {
                continue;
            }
            tsso_skip = (nx0 - i64::from(res_x0)) as usize + (ny0 - i64::from(res_y0)) as usize * src_data_stride as usize;
            (res_x0, res_y0, res_x1, res_y1) = (nx0 as i32, ny0 as i32, nx1 as i32, ny1 as i32);
        }

        let l_width_src = res_x1.wrapping_sub(res_x0) as u32;
        let l_height_src = res_y1.wrapping_sub(res_y0) as u32;

        // T.801 F-1: per-axis reduction of a DFS component.
        // SAFETY: `p_tcd.tcp` is the decoded tile's live coding parameters.
        let (fx, fy) = unsafe { p_tcd_tcp.as_ref() }
            .and_then(|tcp| tcp.tccps_storage.get(compno))
            .filter(|tccp| tccp.p2.no_hsplit != 0 || tccp.p2.no_vsplit != 0)
            .map_or((l_img_comp_dest.factor, l_img_comp_dest.factor), |tccp| {
                tccp.p2.depths(l_img_comp_dest.factor)
            });
        let (Some(dest_scale_x), Some(dest_scale_y)) =
            (1u64.checked_shl(fx), 1u64.checked_shl(fy))
        else {
            return false;
        };
        let l_x0_dest = u64::from(l_img_comp_dest.x0).div_ceil(dest_scale_x) as u32;
        let l_y0_dest = u64::from(l_img_comp_dest.y0).div_ceil(dest_scale_y) as u32;
        let l_x1_dest = l_x0_dest.wrapping_add(l_img_comp_dest.w);
        let l_y1_dest = l_y0_dest.wrapping_add(l_img_comp_dest.h);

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
                let l_offset_x0_src = (l_x0_dest as i32).wrapping_sub(res_x0);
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
                        l_img_comp_dest.w,
                        l_offset_x0_src,
                        res_x1.wrapping_sub(l_x1_dest as i32),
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
                let l_offset_y0_src = (l_y0_dest as i32).wrapping_sub(res_y0);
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
                        l_img_comp_dest.h,
                        l_offset_y0_src,
                        res_y1.wrapping_sub(l_y1_dest as i32),
                    )
                }
            };

        if l_offset_x0_src < 0 || l_offset_y0_src < 0 || l_offset_x1_src < 0 || l_offset_y1_src < 0
        {
            return false;
        }
        if (l_width_dest as i32) < 0 || (l_height_dest as i32) < 0 {
            return false;
        }

        let dest_w = l_img_comp_dest.w as usize;
        let l_start_offset_src = tsso_skip
            + l_offset_x0_src as usize
            + (l_offset_y0_src as usize) * (src_data_stride as usize);
        let l_start_offset_dest = l_start_x_dest as usize + (l_start_y_dest as usize) * dest_w;

        if l_img_comp_dest.data_storage.is_empty()
            && l_start_offset_src == 0
            && l_start_offset_dest == 0
            && src_data_stride == l_img_comp_dest.w
            && l_width_dest == l_img_comp_dest.w
            && l_height_dest == l_img_comp_dest.h
        {
            // Move the tile-component buffer straight into the image component's
            // owned storage (was: transfer of the raw `data` pointer).
            if whole_tile_decoding {
                l_img_comp_dest.data_storage = core::mem::take(&mut l_tilec.data_storage);
                l_tilec.data = core::ptr::null_mut();
                l_tilec.owns_data = false;
                l_tilec.data_size = 0;
                l_tilec.data_size_needed = 0;
            } else {
                l_img_comp_dest.data_storage = core::mem::take(&mut l_tilec.data_win_storage);
                l_tilec.data_win = core::ptr::null_mut();
            }
            let dest_len = dest_w * l_img_comp_dest.h as usize;
            if l_img_comp_dest.data_storage.len() < dest_len {
                return false;
            }
            // The moved buffer may carry extra rows below the area (whole-tile
            // decoding chosen for a region at a reduced resolution: the
            // condition above does not check the source's bottom margin). C
            // hands over the pointer and never notices; drop them here.
            l_img_comp_dest.data_storage.truncate(dest_len);
            continue;
        } else if l_img_comp_dest.data_storage.is_empty() {
            let l_height = l_img_comp_dest.h as usize;
            if l_height == 0
                || dest_w > usize::MAX / l_height
                || dest_w * l_height > usize::MAX / core::mem::size_of::<i32>()
            {
                return false;
            }
            // Sized from untrusted SIZ dimensions: allocate fallibly so an
            // absurd image size fails the decode instead of aborting.
            let Some(storage) = opj_j2k_try_alloc_zeroed_i32(dest_w * l_height) else {
                return false;
            };
            l_img_comp_dest.data_storage = storage;
        }

        if l_height_dest == 0 || l_width_dest == 0 {
            continue;
        }
        // Bounds-check the whole copy window once, then copy row by row safely.
        let width = l_width_dest as usize;
        let src_stride = src_data_stride as usize;
        let last_row = l_height_dest as usize - 1;
        let src: &[i32] = if whole_tile_decoding {
            &l_tilec.data_storage
        } else {
            &l_tilec.data_win_storage
        };
        let src_end = last_row
            .checked_mul(src_stride)
            .and_then(|v| v.checked_add(l_start_offset_src))
            .and_then(|v| v.checked_add(width));
        let dest_end = last_row
            .checked_mul(dest_w)
            .and_then(|v| v.checked_add(l_start_offset_dest))
            .and_then(|v| v.checked_add(width));
        match (src_end, dest_end) {
            (Some(se), Some(de)) if se <= src.len() && de <= l_img_comp_dest.data_storage.len() => {}
            _ => return false,
        }
        let dest = &mut l_img_comp_dest.data_storage;
        for row in 0..=last_row {
            let s = l_start_offset_src + row * src_stride;
            let d = l_start_offset_dest + row * dest_w;
            dest[d..d + width].copy_from_slice(&src[s..s + width]);
        }
    }

    true
}

#[cfg(test)]
mod tile_part_tests {
    //! Valid codestreams with unusual tile-part layouts, rebuilt from a small
    //! SOP/EPH-coded three-tile stream. Tiny, so they also run under Miri.
    use super::*;
    use crate::{Decoder, Format};

    struct TilePart {
        tile: u16,
        part: u8,
        nparts: u8,
        header: Vec<u8>,
        data: Vec<u8>,
    }

    fn be16(d: &[u8], at: usize) -> usize {
        usize::from(u16::from_be_bytes([d[at], d[at + 1]]))
    }

    fn segment(marker: u16, body: &[u8]) -> Vec<u8> {
        let mut v = marker.to_be_bytes().to_vec();
        v.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(body);
        v
    }

    /// 24x8 grey image, three 8x8 tiles of two tile-parts (one per
    /// resolution), SOP + EPH, lossless.
    fn source() -> Vec<u8> {
        source_with(|_| {})
    }

    fn source_with(tweak: impl FnOnce(&mut openjpeg::opj_cparameters)) -> Vec<u8> {
        let parm = openjpeg::opj_image_comptparm {
            dx: 1,
            dy: 1,
            w: 24,
            h: 8,
            x0: 0,
            y0: 0,
            prec: 8,
            bpp: 8,
            sgnd: 0,
        };
        let mut img = image::opj_image_create(&[parm], openjpeg::opj_color_space::Gray).unwrap();
        img.x1 = 24;
        img.y1 = 8;
        img.comps_storage[0].data_storage = (0..192).map(|i| (i * 37 + i / 24) % 256).collect();
        let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k).unwrap();
        let mut params = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut params);
        params.numresolution = 2;
        params.csty = (J2K_CP_CSTY_SOP | J2K_CP_CSTY_EPH) as i32;
        params.tile_size_on = true;
        params.cp_tdx = 8;
        params.cp_tdy = 8;
        params.tp_on = 1;
        params.tp_flag = b'R' as i8;
        tweak(&mut params);
        openjpeg::opj_setup_encoder(&mut codec, &mut params, &img).unwrap();
        let mut stream = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut stream).unwrap();
        openjpeg::opj_encode(&mut codec, &mut stream).unwrap();
        openjpeg::opj_end_compress(&mut codec, &mut stream).unwrap();
        stream.into_inner()
    }

    /// Split into main header (after SOC, without TLM) and tile-parts.
    fn parse(d: &[u8]) -> (Vec<u8>, Vec<TilePart>) {
        let mut p = 2;
        let mut main = Vec::new();
        while be16(d, p) != J2K_MS_SOT as usize {
            let len = be16(d, p + 2);
            if be16(d, p) != J2K_MS_TLM as usize {
                main.extend_from_slice(&d[p..p + 2 + len]);
            }
            p += 2 + len;
        }
        let mut tps = Vec::new();
        while be16(d, p) == J2K_MS_SOT as usize {
            let psot = u32::from_be_bytes([d[p + 6], d[p + 7], d[p + 8], d[p + 9]]) as usize;
            let mut q = p + 12;
            while be16(d, q) != J2K_MS_SOD as usize {
                q += 2 + be16(d, q + 2);
            }
            tps.push(TilePart {
                tile: be16(d, p + 4) as u16,
                part: d[p + 10],
                nparts: d[p + 11],
                header: d[p + 12..q].to_vec(),
                data: d[q + 2..p + psot].to_vec(),
            });
            p += psot;
        }
        (main, tps)
    }

    fn build(main: &[u8], tps: &[TilePart], last_psot_zero: bool) -> Vec<u8> {
        build_with(main, tps, last_psot_zero, false)
    }

    /// Rebuild a codestream; `tlm` adds a TLM segment listing the tile-parts.
    fn build_with(main: &[u8], tps: &[TilePart], last_psot_zero: bool, tlm: bool) -> Vec<u8> {
        let mut out = vec![0xff, 0x4f];
        out.extend_from_slice(main);
        let len = |tp: &TilePart| 12 + tp.header.len() + 2 + tp.data.len();
        if tlm {
            // Ztlm = 0, ST = 2 (16-bit tile index), SP = 1 (32-bit length).
            let mut body = vec![0, 0x60];
            for tp in tps {
                body.extend_from_slice(&tp.tile.to_be_bytes());
                body.extend_from_slice(&(len(tp) as u32).to_be_bytes());
            }
            out.extend_from_slice(&segment(J2K_MS_TLM as u16, &body));
        }
        for (i, tp) in tps.iter().enumerate() {
            let psot = if last_psot_zero && i + 1 == tps.len() {
                0
            } else {
                len(tp) as u32
            };
            out.extend_from_slice(&[0xff, 0x90, 0, 10]);
            out.extend_from_slice(&tp.tile.to_be_bytes());
            out.extend_from_slice(&psot.to_be_bytes());
            out.extend_from_slice(&[tp.part, tp.nparts]);
            out.extend_from_slice(&tp.header);
            out.extend_from_slice(&[0xff, 0x93]);
            out.extend_from_slice(&tp.data);
        }
        out.extend_from_slice(&[0xff, 0xd9]);
        out
    }

    /// Tile-parts in round-robin order: part 0 of every tile, then part 1...
    fn interleave(mut tps: Vec<TilePart>) -> Vec<TilePart> {
        tps.sort_by_key(|tp| (tp.part, tp.tile));
        tps
    }

    /// Move every packet header (SOP .. EPH) into one PPM marker segment.
    fn to_ppm(main: &[u8], tps: &mut [TilePart]) -> Vec<u8> {
        let mut ppm = vec![0u8]; // Zppm
        for tp in tps.iter_mut() {
            let (mut headers, mut bodies) = (Vec::new(), Vec::new());
            let d = &tp.data;
            let mut i = 0;
            while i < d.len() {
                assert_eq!(&d[i..i + 2], &[0xff, 0x91]);
                let eph = i
                    + 6
                    + d[i + 6..]
                        .windows(2)
                        .position(|w| w == [0xff, 0x92])
                        .unwrap();
                let next = d[eph + 2..]
                    .windows(2)
                    .position(|w| w == [0xff, 0x91])
                    .map_or(d.len(), |k| eph + 2 + k);
                bodies.extend_from_slice(&d[i..i + 6]);
                headers.extend_from_slice(&d[i + 6..eph + 2]);
                bodies.extend_from_slice(&d[eph + 2..next]);
                i = next;
            }
            ppm.extend_from_slice(&(headers.len() as u32).to_be_bytes());
            ppm.extend_from_slice(&headers);
            tp.data = bodies;
        }
        let mut m = main.to_vec();
        m.extend_from_slice(&segment(J2K_MS_PPM as u16, &ppm));
        m
    }

    fn decode(data: &[u8], region: Option<(u32, u32, u32, u32)>) -> Vec<i32> {
        let mut d = Decoder::new().format(Format::J2k);
        if let Some((x, y, w, h)) = region {
            d = d.region(x, y, w, h);
        }
        d.decode(data).unwrap().components.remove(0).data.as_i32().unwrap().to_vec()
    }

    /// SIZ declaring 65535 1x1 tiles of 64 components, then one empty tile.
    fn many_tiles() -> Vec<u8> {
        let mut d = vec![0xff, 0x4f, 0xff, 0x51, 0x00, 0xe6, 0, 0];
        for v in [255u32, 257, 0, 0, 1, 1, 0, 0] {
            d.extend_from_slice(&v.to_be_bytes());
        }
        d.extend_from_slice(&64u16.to_be_bytes());
        for _ in 0..64 {
            d.extend_from_slice(&[7, 1, 1]);
        }
        d.extend_from_slice(&[0xff, 0x52, 0, 12, 0, 0, 0, 1, 0, 0, 4, 4, 0, 1]);
        d.extend_from_slice(&[0xff, 0x5c, 0, 4, 0x40, 0x40]);
        d.extend_from_slice(&[0xff, 0x90, 0, 10, 0, 0, 0, 0, 0, 14, 0, 1, 0xff, 0x93]);
        d.extend_from_slice(&[0xff, 0xd9]);
        d
    }

    #[test]
    fn tile_component_without_samples() {
        // Image x in [36, 111), tiles 45 wide from x = 19: the last tile
        // covers [109, 111), where component 1 (dx = 3) has no sample.
        let comp = |dx: u32, x0: u32, w: u32| openjpeg::opj_image_comptparm {
            dx,
            dy: 1,
            w,
            h: 4,
            x0,
            y0: 0,
            prec: 8,
            bpp: 8,
            sgnd: 0,
        };
        let comps = [comp(1, 36, 75), comp(3, 12, 25)];
        let mut img = image::opj_image_create(&comps, openjpeg::opj_color_space::Gray).unwrap();
        img.x0 = 36;
        img.x1 = 111;
        img.y1 = 4;
        img.comps_storage[0].data_storage = (0..300).map(|i| (i * 37) % 256).collect();
        img.comps_storage[1].data_storage = (0..100).map(|i| (i * 11) % 256).collect();
        let expected: Vec<Vec<i32>> =
            img.comps_storage.iter().map(|c| c.data_storage.clone()).collect();
        let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k).unwrap();
        let mut params = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut params);
        params.numresolution = 3;
        params.tile_size_on = true;
        params.cp_tx0 = 19;
        params.cp_tdx = 45;
        params.cp_tdy = 4;
        openjpeg::opj_setup_encoder(&mut codec, &mut params, &img).unwrap();
        let mut stream = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut stream).unwrap();
        openjpeg::opj_encode(&mut codec, &mut stream).unwrap();
        openjpeg::opj_end_compress(&mut codec, &mut stream).unwrap();
        let data = stream.into_inner();

        let decoded = Decoder::new().format(Format::J2k).decode(&data).unwrap();
        let got: Vec<Vec<i32>> = decoded.components.iter().map(|c| c.data.as_i32().unwrap().to_vec()).collect();
        assert_eq!(got, expected);
        for reduce in 1..3 {
            assert!(Decoder::new().format(Format::J2k).reduce(reduce).decode(&data).is_ok());
        }
        let region = Decoder::new().format(Format::J2k).region(40, 1, 71, 1).decode(&data);
        assert_eq!(region.unwrap().components[0].data.as_i32().unwrap()[..], expected[0][79..150]);
    }

    #[test]
    fn codestream_info_has_all_precinct_sizes() {
        let src = source();
        let mut j2k = opj_j2k::create_decompress().unwrap();
        let mut stream = std::io::Cursor::new(src);
        assert!(j2k.read_header(&mut stream, &mut event::NoopEventReporter).is_some());
        let info = j2k_get_cstr_info(&mut j2k);
        let tccp = &info.m_default_tile_info.tccp_info_storage[0];
        assert_eq!(tccp.numresolutions, 2);
        assert_eq!(tccp.prcw[..2], [15, 15]);
        assert_eq!(tccp.prch[..2], [15, 15]);
    }

    #[test]
    #[cfg_attr(miri, ignore = "allocates 65535 tiles")]
    fn per_tile_parameters_follow_the_tiles_present() {
        let data = many_tiles();
        let info = Decoder::new().format(Format::J2k).inspect(&data).unwrap();
        assert_eq!(info.tiles.columns, 255);

        let mut j2k = opj_j2k::create_decompress().unwrap();
        let mut stream = std::io::Cursor::new(data);
        let mut events = event::NoopEventReporter;
        assert!(j2k.read_header(&mut stream, &mut events).is_some());
        // A header-only read allocates nothing per tile.
        assert!(j2k.m_cp.tcps_storage.is_empty());
        let index = j2k.cstr_index_storage.as_deref().unwrap();
        assert!(index.tile_index_storage.iter().all(|t| t.marker_storage.is_empty()));
        // Reading the tile-part gives parameters to that tile only.
        assert!(j2k.read_tile_header(false, &mut stream, &mut events).is_ok());
        let with_params = j2k.m_cp.tcps_storage.iter().filter(|t| !t.tccps_storage.is_empty());
        assert_eq!(with_params.count(), 1);
        assert_eq!(j2k.m_cp.tcps_storage[0].tccps_storage.len(), 64);
    }

    #[test]
    fn skipped_last_tile_part_with_psot_zero() {
        let src = source();
        let (main, tps) = parse(&src);
        let psot0 = build(&main, &tps, true);
        assert_eq!(decode(&psot0, None), decode(&src, None));
        // Tile 2 (last tile-part, Psot = 0) lies outside the region.
        let left = Some((1, 1, 6, 6));
        assert_eq!(decode(&psot0, left), decode(&src, left));
    }

    #[test]
    fn ppm_headers_follow_the_tile_parts() {
        let src = source();
        let (main, mut tps) = parse(&src);
        let ppm_main = to_ppm(&main, &mut tps);
        let ppm = build(&ppm_main, &tps, false);
        assert_eq!(decode(&ppm, None), decode(&src, None));
        // Tile 0 is skipped: tile 1 must not decode tile 0's headers.
        let mid = Some((9, 1, 6, 6));
        assert_eq!(decode(&ppm, mid), decode(&src, mid));
        // Interleaved tile-parts, tiles in reverse order.
        let (_, rev) = parse(&src);
        let mut rev = interleave(rev);
        rev.reverse();
        rev.sort_by_key(|tp| tp.part);
        let ppm_main = to_ppm(&main, &mut rev);
        assert_eq!(
            decode(&build(&ppm_main, &rev, false), None),
            decode(&src, None)
        );
    }

    #[test]
    fn unknown_tile_part_counts_with_tlm_and_region() {
        let src = source();
        let (main, tps) = parse(&src);
        let mut tps = interleave(tps);
        for tp in &mut tps {
            tp.nparts = 0; // TNsot = 0: count not signalled
        }
        let data = build_with(&main, &tps, false, true);
        // Tiles 0 and 1 (TLM used to seek to their tile-parts).
        let area = Some((3, 2, 12, 5));
        assert_eq!(decode(&data, area), decode(&src, area));
        assert_eq!(decode(&data, None), decode(&src, None));
    }

    #[test]
    fn tile_poc_replaces_main_header_poc() {
        // Two layers; tile 1 has its own POC (RLCP instead of LRCP).
        let src = source_with(|p| {
            p.tcp_numlayers = 2;
            p.tcp_rates[0] = 4.0;
            p.tcp_rates[1] = 1.0;
            p.cp_disto_alloc = true;
            p.numpocs = 1;
            p.poc[0] = openjpeg::opj_poc {
                tile: 2,
                resno0: 0,
                compno0: 0,
                layno1: 2,
                resno1: 2,
                compno1: 1,
                prg1: openjpeg::opj_prog_order::Rlcp,
                ..Default::default()
            };
        });
        let (main, tps) = parse(&src);
        // A main-header POC equivalent to the default LRCP progression.
        let mut with_main_poc = main.clone();
        with_main_poc.extend_from_slice(&segment(J2K_MS_POC as u16, &[0, 0, 0, 2, 2, 1, 0]));
        assert_eq!(
            decode(&build(&with_main_poc, &tps, false), None),
            decode(&src, None)
        );
    }

    /// Main header with the COD / QCD segment replaced by `f(body)`.
    fn replace_segment(main: &[u8], marker: u32, f: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let mut out = Vec::new();
        let mut p = 0;
        while p < main.len() {
            let len = be16(main, p + 2);
            if be16(main, p) == marker as usize {
                out.extend_from_slice(&f(&main[p + 4..p + 2 + len]));
            } else {
                out.extend_from_slice(&main[p..p + 2 + len]);
            }
            p += 2 + len;
        }
        out
    }

    #[test]
    fn coc_and_qcc_before_cod_and_qcd_take_precedence() {
        let src = source();
        let (main, tps) = parse(&src);
        // COC with the real coding style, then a COD with other code-blocks.
        let coc_first = replace_segment(&main, J2K_MS_COD, |cod| {
            let mut coc = vec![0, cod[0] & 1];
            coc.extend_from_slice(&cod[5..]);
            let mut other = cod.to_vec();
            other[6] -= 1;
            let mut v = segment(J2K_MS_COC as u16, &coc);
            v.extend_from_slice(&segment(J2K_MS_COD as u16, &other));
            v
        });
        assert_eq!(
            decode(&build(&coc_first, &tps, false), None),
            decode(&src, None)
        );
        // QCC with the real exponents, then a QCD with other ones.
        let qcc_first = replace_segment(&main, J2K_MS_QCD, |qcd| {
            let mut qcc = vec![0];
            qcc.extend_from_slice(qcd);
            let other: Vec<u8> = qcd
                .iter()
                .enumerate()
                .map(|(i, &b)| if i == 0 { b } else { b + 8 })
                .collect();
            let mut v = segment(J2K_MS_QCC as u16, &qcc);
            v.extend_from_slice(&segment(J2K_MS_QCD as u16, &other));
            v
        });
        assert_eq!(
            decode(&build(&qcc_first, &tps, false), None),
            decode(&src, None)
        );
    }
}

/// Original C function: `opj_j2k_update_image_dimensions` (openjpeg/src/lib/openjp2/j2k.c:10430).
/// T.801 F-1: the reduced size of a component with a DFS decomposition
/// uses its horizontal / vertical depths at the reduction factor instead of
/// the factor itself (`opj_j2k_update_image_dimensions` and the SIZ header
/// update assume dyadic levels). Components without DFS are untouched.
fn opj_j2k_p2_reduced_dims(p_image: &mut openjpeg::opj_image, default_tcp: Option<&opj_tcp>) {
    let Some(tcp) = default_tcp else {
        return;
    };
    let (x0, y0, x1, y1) = (
        u64::from(p_image.x0),
        u64::from(p_image.y0),
        u64::from(p_image.x1),
        u64::from(p_image.y1),
    );
    for (comp, tccp) in p_image.comps_storage.iter_mut().zip(&tcp.tccps_storage) {
        if (tccp.p2.no_hsplit == 0 && tccp.p2.no_vsplit == 0) || comp.dx == 0 || comp.dy == 0 {
            continue;
        }
        let (fx, fy) = tccp.p2.depths(comp.factor);
        let (dx, dy) = (u64::from(comp.dx), u64::from(comp.dy));
        let span = |a: u64, b: u64, d: u64, f: u32| {
            let s = 1u64 << f.min(63);
            b.div_ceil(d)
                .div_ceil(s)
                .saturating_sub(a.div_ceil(d).div_ceil(s)) as u32
        };
        comp.w = span(x0, x1, dx, fx);
        comp.h = span(y0, y1, dy, fy);
    }
}

pub fn opj_j2k_update_image_dimensions(
    p_image: &mut openjpeg::opj_image,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    let (x0, y0, x1, y1) = (p_image.x0, p_image.y0, p_image.x1, p_image.y1);

    for it_comp in 0..p_image.numcomps as usize {
        if x0 > i32::MAX as u32
            || y0 > i32::MAX as u32
            || x1 > i32::MAX as u32
            || y1 > i32::MAX as u32
        {
            p_manager.emit(
                event::EventKind::Error,
                "Image coordinates above INT_MAX are not supported",
            );
            return false;
        }

        let Some(l_img_comp) = p_image.comps_storage.get_mut(it_comp) else {
            return false;
        };
        if l_img_comp.dx == 0 || l_img_comp.dy == 0 || l_img_comp.factor >= OPJ_J2K_MAXRLVLS {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid component sub-sampling or reduction factor",
            );
            return false;
        }
        l_img_comp.x0 = x0.div_ceil(l_img_comp.dx);
        l_img_comp.y0 = y0.div_ceil(l_img_comp.dy);
        let l_comp_x1 =
            ((i64::from(x1) + i64::from(l_img_comp.dx) - 1) / i64::from(l_img_comp.dx)) as i32;
        let l_comp_y1 =
            ((i64::from(y1) + i64::from(l_img_comp.dy) - 1) / i64::from(l_img_comp.dy)) as i32;

        let scale = 1i64 << l_img_comp.factor;
        let l_w = ((i64::from(l_comp_x1) + scale - 1) / scale) as i32
            - ((i64::from(l_img_comp.x0) + scale - 1) / scale) as i32;
        if l_w < 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Size x of the decoded component image is incorrect.",
            );
            return false;
        }
        l_img_comp.w = l_w as u32;

        let l_h = ((i64::from(l_comp_y1) + scale - 1) / scale) as i32
            - ((i64::from(l_img_comp.y0) + scale - 1) / scale) as i32;
        if l_h < 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Size y of the decoded component image is incorrect.",
            );
            return false;
        }
        l_img_comp.h = l_h as u32;
    }

    true
}

impl opj_j2k {
    /// Original C function: `opj_j2k_set_decoded_components` (openjpeg/src/lib/openjp2/j2k.c:10480).
    pub fn set_decoded_components(
        &mut self,
        comps_indices: &[u32],
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        if p_j2k.m_private_image_storage.is_none() {
            p_manager.emit(
                event::EventKind::Error,
                "opj_read_header() should be called before opj_set_decoded_components().",
            );
            return false;
        }

        let private_image = p_j2k.m_private_image_storage.as_deref().unwrap();
        // With a CBD the indices select reconstructed image components.
        let l_numcomps = p_j2k
            .part2_output_numcomps()
            .unwrap_or(private_image.numcomps);
        let mut already_mapped_storage = vec![false; l_numcomps as usize];

        for &comp_index in comps_indices {
            if comp_index >= l_numcomps {
                p_manager.emit(event::EventKind::Error, "Invalid component index");
                return false;
            }
            if already_mapped_storage[comp_index as usize] {
                p_manager.emit(
                    event::EventKind::Error,
                    "Component index used several times",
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
        }
        decoder.m_numcomps_to_decode = comps_indices.len() as u32;

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_set_decode_area` (openjpeg/src/lib/openjp2/j2k.c:10540).
    pub fn set_decode_area(
        &mut self,
        p_image: &mut openjpeg::opj_image,
        p_start_x: i32,
        p_start_y: i32,
        p_end_x: i32,
        p_end_y: i32,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        {
            let l_cp = &p_j2k.m_cp;
            let Some(l_image) = p_j2k.m_private_image_storage.as_deref() else {
                p_manager.emit(
                    event::EventKind::Error,
                    "Need to decode the main header before begin to decode the remaining codestream.",
                );
                return false;
            };

            if l_cp.tw == 1
                && l_cp.th == 1
                && l_cp
                    .tcps_storage
                    .first()
                    .is_some_and(|tcp| !tcp.m_data.is_null())
            {
            } else if p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_TPHSOT {
                p_manager.emit(
            event::EventKind::Error,
            "Need to decode the main header before begin to decode the remaining codestream.",
        );
                return false;
            }

            let comps = &mut p_image.comps_storage;
            let mut it_comp = 0;
            while it_comp < comps.len() as u32 {
                comps[it_comp as usize].factor = l_cp.m_specific_param.m_dec.m_reduce;
                it_comp += 1;
            }

            let decoder = &mut p_j2k.m_specific_param.m_decoder;

            if p_start_x == 0 && p_start_y == 0 && p_end_x == 0 && p_end_y == 0 {
                p_manager.emit(
                    event::EventKind::Info,
                    "No decoded area parameters, set the decoded area to the whole image",
                );

                decoder.m_start_tile_x = 0;
                decoder.m_start_tile_y = 0;
                decoder.m_end_tile_x = l_cp.tw;
                decoder.m_end_tile_y = l_cp.th;

                p_image.x0 = l_image.x0;
                p_image.y0 = l_image.y0;
                p_image.x1 = l_image.x1;
                p_image.y1 = l_image.y1;

                let ret = opj_j2k_update_image_dimensions(p_image, p_manager);
                opj_j2k_p2_reduced_dims(p_image, decoder.m_default_tcp_storage.as_deref());
                return ret;
            }

            if p_start_x < 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Left position of the decoded area should be >= 0.",
                );
                return false;
            } else if p_start_x as u32 > l_image.x1 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Left position of the decoded area is outside the image area.",
                );
                return false;
            } else if (p_start_x as u32) < l_image.x0 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "Left position of the decoded area is outside the image area.",
                );
                decoder.m_start_tile_x = 0;
                p_image.x0 = l_image.x0;
            } else {
                decoder.m_start_tile_x =
                    ((p_start_x as u32).wrapping_sub(l_cp.tx0)) / l_cp.tdx;
                p_image.x0 = p_start_x as u32;
            }

            if p_start_y < 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Up position of the decoded area should be >= 0.",
                );
                return false;
            } else if p_start_y as u32 > l_image.y1 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Up position of the decoded area is outside the image area.",
                );
                return false;
            } else if (p_start_y as u32) < l_image.y0 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "Up position of the decoded area is outside the image area.",
                );
                decoder.m_start_tile_y = 0;
                p_image.y0 = l_image.y0;
            } else {
                decoder.m_start_tile_y =
                    ((p_start_y as u32).wrapping_sub(l_cp.ty0)) / l_cp.tdy;
                p_image.y0 = p_start_y as u32;
            }

            if p_end_x <= 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Right position of the decoded area should be > 0.",
                );
                return false;
            } else if (p_end_x as u32) < l_image.x0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Right position of the decoded area is outside the image area.",
                );
                return false;
            } else if p_end_x as u32 > l_image.x1 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "Right position of the decoded area is outside the image area.",
                );
                decoder.m_end_tile_x = l_cp.tw;
                p_image.x1 = l_image.x1;
            } else {
                decoder.m_end_tile_x = (p_end_x as u32)
                    .wrapping_sub(l_cp.tx0)
                    .div_ceil(l_cp.tdx);
                p_image.x1 = p_end_x as u32;
            }

            if p_end_y <= 0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Bottom position of the decoded area should be > 0.",
                );
                return false;
            } else if (p_end_y as u32) < l_image.y0 {
                p_manager.emit(
                    event::EventKind::Error,
                    "Bottom position of the decoded area is outside the image area.",
                );
                return false;
            }

            if p_end_y as u32 > l_image.y1 {
                p_manager.emit(
                    event::EventKind::Warning,
                    "Bottom position of the decoded area is outside the image area.",
                );
                decoder.m_end_tile_y = l_cp.th;
                p_image.y1 = l_image.y1;
            } else {
                decoder.m_end_tile_y = (p_end_y as u32)
                    .wrapping_sub(l_cp.ty0)
                    .div_ceil(l_cp.tdy);
                p_image.y1 = p_end_y as u32;
            }

            decoder.m_discard_tiles = true;

            let ret = opj_j2k_update_image_dimensions(p_image, p_manager);
            opj_j2k_p2_reduced_dims(p_image, decoder.m_default_tcp_storage.as_deref());
            if ret {
                p_manager.emit(event::EventKind::Info, "Setting decoding area");
            }

            ret
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_create_decompress` (openjpeg/src/lib/openjp2/j2k.c:10695).
    pub fn create_decompress() -> Option<Box<opj_j2k>> {
        let mut j2k = Box::new(opj_j2k::default());

        j2k.m_is_decoder = true;
        j2k.m_cp.m_is_decoder = true;
        j2k.m_cp.allow_different_bit_depth_sign = true;
        j2k.m_cp.strict = true;

        let decoder = &mut j2k.m_specific_param.m_decoder;
        decoder.m_default_tcp_storage = Some(Box::new(opj_tcp::default()));
        decoder
            .m_header_data_storage
            .resize(OPJ_J2K_DEFAULT_HEADER_SIZE, 0);
        decoder.m_header_data_size = OPJ_J2K_DEFAULT_HEADER_SIZE as u32;
        decoder.m_tile_ind_to_dec = -1;
        decoder.m_last_sot_read_pos = 0;

        j2k.cstr_index_storage = Some(opj_j2k_create_cstr_index());

        j2k.m_validation_list = Some(function_list::ProcedureList::default());
        j2k.m_procedure_list = Some(function_list::ProcedureList::default());

        j2k.m_tp = Some(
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

    cstr_index
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_SPCod_SPCoc_size` (openjpeg/src/lib/openjp2/j2k.c:10791).
    pub fn get_sp_cod_sp_coc_size(&self, p_tile_no: u32, p_comp_no: u32) -> u32 {
        let p_j2k = self;
        let l_cp = &p_j2k.m_cp;
        let l_tcp = &l_cp.tcps_storage[p_tile_no as usize];
        let l_tccp = &l_tcp.tccps_storage[p_comp_no as usize];

        if l_tccp.csty & J2K_CCP_CSTY_PRT != 0 {
            5 + l_tccp.numresolutions
        } else {
            5
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_compare_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10817).
    pub fn compare_sp_cod_sp_coc(
        &self,
        p_tile_no: u32,
        p_first_comp_no: u32,
        p_second_comp_no: u32,
    ) -> bool {
        let p_j2k = self;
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10864).
    pub fn write_sp_cod_sp_coc(
        &mut self,
        p_tile_no: u32,
        p_comp_no: u32,
        p_data: &mut [u8],
        p_header_size: &mut u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_tccp = &p_j2k.m_cp.tcps_storage[p_tile_no as usize].tccps_storage[p_comp_no as usize];
        let mut offset = 0usize;

        if *p_header_size < 5 || p_data.len() < 5 {
            p_manager.emit(event::EventKind::Error, "Error writing SPCod SPCoc element");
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
                p_manager.emit(event::EventKind::Error, "Error writing SPCod SPCoc element");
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

impl opj_j2k {
    /// Original C function: `opj_j2k_read_SPCod_SPCoc` (openjpeg/src/lib/openjp2/j2k.c:10933).
    pub fn read_sp_cod_sp_coc(
        &mut self,
        compno: u32,
        p_header_data: &[u8],
        p_header_size: &mut u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> i32 {
        let p_j2k = self;
        let reduce = p_j2k.m_cp.m_specific_param.m_dec.m_reduce;

        if *p_header_size < 5 || p_header_data.len() < 5 {
            p_manager.emit(event::EventKind::Error, "Error reading SPCod SPCoc element");
            return 0;
        }

        // Peek numresolutions from the header (byte 0) before taking the tccp
        // borrow, so the reduce-error path can write m_decoder.m_state without a
        // conflicting borrow held.
        let levels_byte = cio::opj_read_bytes_be_buf(&p_header_data[0..], 1);
        let is_part2 = p_j2k.m_cp.rsiz & OPJ_PROFILE_PART2 != 0
            || p_j2k.m_cp.p2.pcap & p2wave::PCAP_PART2 != 0;
        let p_j2k_rsiz_sso = p_j2k.m_cp.rsiz & 0x0010 != 0;
        let is_tph = p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH;
        // T.801 Table A.9: with Part 2 capabilities, 0x81..0xFF names a DFS
        // marker (main header) or an ADS marker (tile-part header).
        let mut dfs_ref = 0u8;
        let mut nl_from_dfs = 0u8;
        let mut ads_ref = 0u8;
        let numresolutions = if is_part2 && levels_byte & 0x80 != 0 && is_tph {
            // Table A.9, tile-part header: an ADS marker index. NL: the number
            // of precinct sizes when they are signalled, else the tile-
            // component's current NL (from the main header) is kept.
            if levels_byte == 0x80 {
                p_manager.emit(event::EventKind::Error, "Invalid ADS marker index 0");
                return 0;
            }
            ads_ref = levels_byte as u8 & 0x7f;
            let tccp = &p_j2k.m_cp.tcps_storage[p_j2k.m_current_tile_number as usize].tccps_storage
                [compno as usize];
            let sso_len = if p_j2k_rsiz_sso { 2 } else { 0 };
            if tccp.csty & J2K_CCP_CSTY_PRT != 0 {
                match (*p_header_size).checked_sub(5 + sso_len) {
                    Some(n) if (1..=OPJ_J2K_MAXRLVLS).contains(&n) => n,
                    _ => {
                        p_manager.emit(event::EventKind::Error, "Error reading SPCod SPCoc element");
                        return 0;
                    }
                }
            } else {
                tccp.numresolutions
            }
        } else if is_part2 && levels_byte & 0x80 != 0 {
            if levels_byte == 0x80 {
                p_manager.emit(event::EventKind::Error, "Invalid DFS marker index 0");
                return 0;
            }
            dfs_ref = (levels_byte & 0x7f) as u8;
            // Table A.9 does not say where NL comes from when the levels
            // byte names a DFS marker. Chosen here: the number of precinct
            // sizes when they are signalled (one per resolution, Table A.7);
            // otherwise, for a COC, the NL of the COD, and for a COD, the
            // element count Idfs of its DFS marker (resolved at the end of
            // the main header, `nl_from_dfs`).
            let in_coc = p_j2k.m_specific_param.m_decoder.m_p2_in_coc;
            let default_tcp = p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref();
            let prt = default_tcp
                .and_then(|tcp| tcp.tccps_storage.get(compno as usize))
                .is_some_and(|tccp| tccp.csty & J2K_CCP_CSTY_PRT != 0);
            let sso_len = if p_j2k_rsiz_sso { 2 } else { 0 };
            if prt {
                match (*p_header_size).checked_sub(5 + sso_len) {
                    Some(n) if (1..=OPJ_J2K_MAXRLVLS).contains(&n) => n,
                    _ => {
                        p_manager.emit(event::EventKind::Error, "Error reading SPCod SPCoc element");
                        return 0;
                    }
                }
            } else if !in_coc {
                nl_from_dfs = dfs_ref;
                1
            } else {
                let (cod_numres, cod_pending) =
                    default_tcp.map_or((0, 0), |tcp| (tcp.p2.cod_numres, tcp.p2.cod_nl_from_dfs));
                if cod_numres == 0 && cod_pending != 0 {
                    nl_from_dfs = cod_pending;
                    1
                } else if cod_numres == 0 {
                    p_manager.emit(
                        event::EventKind::Error,
                        "A COC marker naming a DFS marker must follow the COD marker",
                    );
                    return 0;
                } else {
                    cod_numres
                }
            }
        } else {
            levels_byte + 1
        };
        if numresolutions > OPJ_J2K_MAXRLVLS {
            p_manager.emit(event::EventKind::Error, "Invalid value for numresolutions");
            return 0;
        }
        if reduce >= numresolutions && nl_from_dfs == 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Error decoding component: reduce is greater or equal than component resolutions",
            );
            p_j2k.m_specific_param.m_decoder.m_state |= J2K_DEC_STATE_ERR;
            return 0;
        }

        let state = p_j2k.m_specific_param.m_decoder.m_state;
        let tile = p_j2k.m_current_tile_number as usize;
        let l_tccp = if state == J2K_STATE_TPH {
            &mut p_j2k.m_cp.tcps_storage[tile].tccps_storage[compno as usize]
        } else {
            &mut p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap()
                .tccps_storage[compno as usize]
        };
        let mut offset = 0usize;

        l_tccp.numresolutions = numresolutions;
        if !is_tph {
            // The DFS of a component is assigned in the main header only; a
            // tile-part COD/COC keeps it (A.3.3).
            l_tccp.p2.dfs_index = dfs_ref;
            l_tccp.p2.nl_from_dfs = nl_from_dfs;
            l_tccp.p2.no_hsplit = 0;
            l_tccp.p2.no_vsplit = 0;
        } else {
            l_tccp.p2.ads_index = ads_ref;
        }
        l_tccp.p2.trees = None;
        offset += 1;

        l_tccp.cblkw = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1) + 2;
        offset += 1;

        l_tccp.cblkh = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1) + 2;
        offset += 1;

        if l_tccp.cblkw > 10 || l_tccp.cblkh > 10 || (l_tccp.cblkw + l_tccp.cblkh) > 12 {
            p_manager.emit(
                event::EventKind::Error,
                "Error reading SPCod SPCoc element, Invalid cblkw/cblkh combination",
            );
            return 0;
        }

        l_tccp.cblksty = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;
        // T.814 A.4: bit 7 (MIXED) is only meaningful together with bit 6
        // (HT); HT|MIXED tile-components may hold HT and Part 1 code-blocks,
        // told apart per code-block by t2 (C rejects every MIXED value).
        if l_tccp.cblksty & J2K_CCP_CBLKSTY_HTMIXED != 0 && l_tccp.cblksty & 0x40 == 0 {
            p_manager.emit(
                event::EventKind::Error,
                "Error reading SPCod SPCoc element. Unsupported Mixed HT code-block style found",
            );
            return 0;
        }

        l_tccp.qmfbid = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;

        l_tccp.p2.atk_index = 0;
        l_tccp.p2.kernel = None;
        if l_tccp.qmfbid > 1 && is_part2 {
            // T.801 Table A.10: an ATK marker index. Its kernel (and so the
            // reversibility) is resolved once the header is complete.
            l_tccp.p2.atk_index = l_tccp.qmfbid as u8;
            l_tccp.qmfbid = 0;
        } else if l_tccp.qmfbid > 1 {
            p_manager.emit(
                event::EventKind::Error,
                "Error reading SPCod SPCoc element, Invalid transformation found",
            );
            return 0;
        }

        *p_header_size -= 5;

        // T.801 Table A.7: with the single sample overlap capability a 16-bit
        // SSO field follows the transformation.
        if is_part2 && p_j2k_rsiz_sso {
            if *p_header_size < 2 || p_header_data.len() < offset + 2 {
                p_manager.emit(event::EventKind::Error, "Error reading SPCod SPCoc element");
                return 0;
            }
            let sso = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 2);
            offset += 2;
            *p_header_size -= 2;
            // Table A.11: bit 15 SSO, bit 14 TSSO (Annex I.3 / I.4), bits
            // 13 / 12 Vovlp / Hovlp, bit 11 TBDWT, bits 0-3 / 4-7 the cell
            // exponents of XC / YC.
            l_tccp.p2.sso = None;
            if sso & 0x0800 != 0 {
                // Only the signalling exists in T.801 (08/2002): Table A.11
                // and O.2 name TBDWT but no clause defines the transform.
                p_manager.emit(
                    event::EventKind::Error,
                    "Tile-based DWT (TBDWT): T.801 (08/2002) defines no procedure for it",
                );
                return 0;
            }
            // TSSO is the same in every COD / COC (Table A.11, I.4.2): taken
            // from the main header COD, checked against the others.
            let tsso = (sso & 0x4000 != 0).then_some((((sso >> 12) & 1) as u8, ((sso >> 13) & 1) as u8));
            let main_cod = !p_j2k.m_specific_param.m_decoder.m_p2_in_coc
                && p_j2k.m_specific_param.m_decoder.m_state != J2K_STATE_TPH;
            if main_cod {
                p_j2k.m_cp.p2.tsso = tsso;
            } else if tsso != p_j2k.m_cp.p2.tsso {
                p_manager.emit(
                    event::EventKind::Error,
                    "TSSO / Hovlp / Vovlp differ between COD and COC marker segments (T.801 Table A.11)",
                );
                return 0;
            }
            if sso & 0x8000 != 0 {
                l_tccp.p2.sso = Some(p2wave::Sso {
                    xc: (sso & 0xf) as u8,
                    yc: ((sso >> 4) & 0xf) as u8,
                });
            }
        }

        if l_tccp.csty & J2K_CCP_CSTY_PRT != 0 {
            if *p_header_size < l_tccp.numresolutions
                || p_header_data[offset..].len() < l_tccp.numresolutions as usize
            {
                p_manager.emit(event::EventKind::Error, "Error reading SPCod SPCoc element");
                return 0;
            }

            for i in 0..l_tccp.numresolutions as usize {
                let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
                offset += 1;
                if i != 0 && ((l_tmp & 0xf) == 0 || (l_tmp >> 4) == 0) {
                    p_manager.emit(event::EventKind::Error, "Invalid precinct size");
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

impl opj_j2k {
    /// Original C function: `opj_j2k_copy_tile_component_parameters` (openjpeg/src/lib/openjp2/j2k.c:11085).
    ///
    /// Components flagged in `keep` (they have their own COC in this header)
    /// are left alone.
    pub fn copy_tile_component_parameters(&mut self, keep: &[bool]) {
        let p_j2k = self;
        let is_tph = p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH;
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        let l_tcp: &mut opj_tcp = if is_tph {
            let tile = p_j2k.m_current_tile_number as usize;
            &mut p_j2k.m_cp.tcps_storage[tile]
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap()
        };
        let l_ref_tccp = l_tcp.tccps_storage[0].clone();

        for compno in 1..l_numcomps as usize {
            if keep.get(compno) == Some(&true) {
                continue;
            }
            let l_copied_tccp = &mut l_tcp.tccps_storage[compno];
            l_copied_tccp.numresolutions = l_ref_tccp.numresolutions;
            l_copied_tccp.cblkw = l_ref_tccp.cblkw;
            l_copied_tccp.cblkh = l_ref_tccp.cblkh;
            l_copied_tccp.cblksty = l_ref_tccp.cblksty;
            l_copied_tccp.qmfbid = l_ref_tccp.qmfbid;
            l_copied_tccp.p2.atk_index = l_ref_tccp.p2.atk_index;
            l_copied_tccp.p2.kernel = l_ref_tccp.p2.kernel.clone();
            l_copied_tccp.p2.ads_index = l_ref_tccp.p2.ads_index;
            l_copied_tccp.p2.sso = l_ref_tccp.p2.sso;
            l_copied_tccp.p2.trees = None;
            if !is_tph {
                l_copied_tccp.p2.dfs_index = l_ref_tccp.p2.dfs_index;
                l_copied_tccp.p2.nl_from_dfs = l_ref_tccp.p2.nl_from_dfs;
                l_copied_tccp.p2.no_hsplit = l_ref_tccp.p2.no_hsplit;
                l_copied_tccp.p2.no_vsplit = l_ref_tccp.p2.no_vsplit;
            }
            let numresolutions = l_ref_tccp.numresolutions as usize;
            l_copied_tccp.prcw_storage[..numresolutions]
                .copy_from_slice(&l_ref_tccp.prcw_storage[..numresolutions]);
            l_copied_tccp.prch_storage[..numresolutions]
                .copy_from_slice(&l_ref_tccp.prch_storage[..numresolutions]);
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_SQcd_SQcc_size` (openjpeg/src/lib/openjp2/j2k.c:11119).
    pub fn get_s_qcd_s_qcc_size(&self, p_tile_no: u32, p_comp_no: u32) -> u32 {
        let p_j2k = self;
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_compare_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11150).
    pub fn compare_s_qcd_s_qcc(
        &self,
        p_tile_no: u32,
        p_first_comp_no: u32,
        p_second_comp_no: u32,
    ) -> bool {
        let p_j2k = self;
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
            if l_tccp0.stepsizes_storage[l_band_no].expn
                != l_tccp1.stepsizes_storage[l_band_no].expn
            {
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11198).
    pub fn write_s_qcd_s_qcc(
        &mut self,
        p_tile_no: u32,
        p_comp_no: u32,
        p_data: &mut [u8],
        p_header_size: &mut u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_tccp = &p_j2k.m_cp.tcps_storage[p_tile_no as usize].tccps_storage[p_comp_no as usize];
        let mut offset = 0usize;
        let l_num_bands = if l_tccp.qntsty == J2K_CCP_QNTSTY_SIQNT {
            1
        } else {
            l_tccp.numresolutions * 3 - 2
        };

        if l_tccp.qntsty == J2K_CCP_QNTSTY_NOQNT {
            let l_header_size = 1 + l_num_bands;
            if *p_header_size < l_header_size || p_data.len() < l_header_size as usize {
                p_manager.emit(event::EventKind::Error, "Error writing SQcd SQcc element");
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
                p_manager.emit(event::EventKind::Error, "Error writing SQcd SQcc element");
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

impl opj_j2k {
    /// Original C function: `opj_j2k_read_SQcd_SQcc` (openjpeg/src/lib/openjp2/j2k.c:11273).
    pub fn read_s_qcd_s_qcc(
        &mut self,
        p_comp_no: u32,
        p_header_data: &[u8],
        p_header_size: &mut u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> i32 {
        let p_j2k = self;
        let state = p_j2k.m_specific_param.m_decoder.m_state;
        let tile = p_j2k.m_current_tile_number as usize;
        let l_tccp = if state == J2K_STATE_TPH {
            &mut p_j2k.m_cp.tcps_storage[tile].tccps_storage[p_comp_no as usize]
        } else {
            &mut p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap()
                .tccps_storage[p_comp_no as usize]
        };
        let mut offset = 0usize;

        if *p_header_size < 1 || p_header_data.is_empty() {
            p_manager.emit(
                event::EventKind::Error,
                "Error reading SQcd or SQcc element",
            );
            return 0;
        }
        *p_header_size -= 1;

        let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
        offset += 1;

        l_tccp.qntsty = l_tmp & 0x1f;
        l_tccp.numgbits = l_tmp >> 5;
        l_tccp.p2q = None;
        if p_j2k.m_cp.rsiz & part2::RSIZ_PART2 != 0 && matches!(l_tccp.qntsty, 3 | 4 | 5 | 9 | 10) {
            return opj_j2k_read_part2_quant(l_tccp, &p_header_data[offset..], p_header_size, p_manager);
        }
        let l_num_band = if l_tccp.qntsty == J2K_CCP_QNTSTY_SIQNT {
            // One 16-bit step size follows; C reads it before checking the
            // remaining size (out-of-bounds read), so check first.
            if *p_header_size < 2 || p_header_data.len() < 3 {
                return 0;
            }
            1
        } else {
            let l_num_band = if l_tccp.qntsty == J2K_CCP_QNTSTY_NOQNT {
                *p_header_size
            } else {
                *p_header_size / 2
            };
            if l_num_band > OPJ_J2K_MAXBANDS && p_j2k.m_cp.rsiz & part2::RSIZ_PART2_ADS == part2::RSIZ_PART2_ADS {
                // T.801 Annex F: an arbitrary decomposition may have more
                // sub-bands than a Part 1 one.
                l_tccp.stepsizes_storage.resize(l_num_band as usize, opj_stepsize::default());
            } else if l_num_band > OPJ_J2K_MAXBANDS {
                p_manager.emit(event::EventKind::Warning, "While reading CCP_QNTSTY element inside QCD or QCC marker segment, number of subbands is greater than OPJ_J2K_MAXBANDS; skipping the rest.");
            }
            l_num_band
        };

        if l_tccp.qntsty == J2K_CCP_QNTSTY_NOQNT {
            for l_band_no in 0..l_num_band {
                let l_tmp = cio::opj_read_bytes_be_buf(&p_header_data[offset..], 1);
                offset += 1;
                if (l_band_no as usize) < l_tccp.stepsizes_storage.len() {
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
                if (l_band_no as usize) < l_tccp.stepsizes_storage.len() {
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

/// Extended quantization styles of a Part 2 codestream (T.801 A.2.4,
/// Tables A.12 to A.15): variable deadzone (Annex C) with derived (3) or
/// expounded (4, 5) step sizes, and trellis coded quantization (Annex D)
/// with derived (9) or expounded (10) step sizes. The step sizes are stored
/// as Part 1 scalar derived / expounded ones; the deadzone adjustments and
/// the TCQ flag go to `tccp.p2q`. `p_data` follows the Sqcx byte;
/// `p_header_size` is the byte count left and is decremented by what is read.
fn opj_j2k_read_part2_quant(
    l_tccp: &mut opj_tccp,
    p_data: &[u8],
    p_header_size: &mut u32,
    p_manager: &mut dyn event::EventReporter,
) -> i32 {
    let size = (*p_header_size as usize).min(p_data.len());
    let style = l_tccp.qntsty;
    let u16_at = |i: usize| u32::from(u16::from_be_bytes([p_data[i], p_data[i + 1]]));
    let nz_at = |i: usize| f32::from(i16::from_be_bytes([p_data[i], p_data[i + 1]])) / 32768.0;
    let (derived, step_pos, step_stride, nbands, nz_stride) = match style {
        // NLLL only: 32 bits, deadzone then step size (Table A.13).
        3 => (true, 2, 4, 1, 4),
        // One deadzone (Table A.14), then 16-bit step sizes (Table A.15).
        4 => (false, 2, 2, size.saturating_sub(2) / 2, 0),
        // 32 bits per sub-band (Table A.13).
        5 => (false, 2, 4, size / 4, 4),
        9 => (true, 0, 2, 1, 0),
        _ => (false, 0, 2, size / 2, 0),
    };
    let used = if style == 4 { 2 + 2 * nbands } else { step_stride * nbands };
    if nbands > l_tccp.stepsizes_storage.len() && nbands <= 0x8000 {
        // T.801 Annex F: arbitrary decompositions may have more sub-bands
        // than OPJ_J2K_MAXBANDS (bounded by the marker length).
        l_tccp.stepsizes_storage.resize(nbands, opj_stepsize::default());
    }
    if nbands == 0 || used > size || nbands > l_tccp.stepsizes_storage.len() {
        p_manager.emit(event::EventKind::Error, "Error reading extended SQcd or SQcc element");
        return 0;
    }
    let mut nz = Vec::new();
    for b in 0..nbands {
        let st = u16_at(step_pos + b * step_stride);
        l_tccp.stepsizes_storage[b].expn = (st >> 11) as i32;
        l_tccp.stepsizes_storage[b].mant = (st & 0x7ff) as i32;
        if nz_stride != 0 {
            nz.push(nz_at(b * nz_stride));
        }
    }
    if style == 4 {
        nz.push(nz_at(0));
    }
    if derived {
        l_tccp.qntsty = J2K_CCP_QNTSTY_SIQNT;
        for l_band_no in 1..OPJ_J2K_MAXBANDS as usize {
            let l_expn = l_tccp.stepsizes_storage[0].expn - ((l_band_no - 1) / 3) as i32;
            l_tccp.stepsizes_storage[l_band_no].expn = l_expn.max(0);
            l_tccp.stepsizes_storage[l_band_no].mant = l_tccp.stepsizes_storage[0].mant;
        }
    } else {
        l_tccp.qntsty = J2K_CCP_QNTSTY_SEQNT;
    }
    // Equation C-2: a single signalled adjustment applies to every band.
    if nz.len() > 1 && nz.iter().all(|&v| v == nz[0]) {
        nz.truncate(1);
    }
    let tcq = style >= 9;
    if tcq || nz.iter().any(|&v| v != 0.0) {
        l_tccp.p2q = Some(Box::new(part2::QuantExt { tcq, nz }));
    }
    *p_header_size -= used as u32;
    1
}

impl opj_j2k {
    /// Original C function: `opj_j2k_copy_tile_quantization_parameters` (openjpeg/src/lib/openjp2/j2k.c:11400).
    ///
    /// Components flagged in `keep` (they have their own QCC in this header)
    /// are left alone.
    pub fn copy_tile_quantization_parameters(&mut self, keep: &[bool]) {
        let p_j2k = self;
        let is_tph = p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_TPH;
        let l_numcomps = p_j2k.m_private_image_storage.as_deref().unwrap().numcomps;
        // The in-use tcp: tile-part header state selects the tile's tcp, otherwise the
        // decoder's default tcp.
        let l_tcp: &mut opj_tcp = if is_tph {
            let tile = p_j2k.m_current_tile_number as usize;
            &mut p_j2k.m_cp.tcps_storage[tile]
        } else {
            p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref_mut()
                .unwrap()
        };
        let l_ref_tccp = l_tcp.tccps_storage[0].clone();

        for compno in 1..l_numcomps as usize {
            if keep.get(compno) == Some(&true) {
                continue;
            }
            let l_copied_tccp = &mut l_tcp.tccps_storage[compno];
            l_copied_tccp.qntsty = l_ref_tccp.qntsty;
            l_copied_tccp.numgbits = l_ref_tccp.numgbits;
            l_copied_tccp.stepsizes_storage[..OPJ_J2K_MAXBANDS as usize]
                .copy_from_slice(&l_ref_tccp.stepsizes_storage[..OPJ_J2K_MAXBANDS as usize]);
            l_copied_tccp.p2q = l_ref_tccp.p2q.clone();
        }
    }
}

/// Original C function: `opj_j2k_dump_tile_info` (openjpeg/src/lib/openjp2/j2k.c:11429).
pub fn opj_j2k_dump_tile_info(l_default_tile: &opj_tcp, numcomps: i32, out_stream: &mut dyn Write) {
    let _ = writeln!(out_stream, "\t default tile {{");
    let _ = writeln!(out_stream, "\t\t csty={:#x}", l_default_tile.csty);
    let _ = writeln!(out_stream, "\t\t prg={:#x}", l_default_tile.prg as u32);
    let _ = writeln!(
        out_stream,
        "\t\t numlayers={}",
        l_default_tile.numlayers as i32
    );
    let _ = writeln!(out_stream, "\t\t mct={:x}", l_default_tile.mct);

    for compno in 0..numcomps {
        let l_tccp = &l_default_tile.tccps_storage[compno as usize];

        let _ = writeln!(out_stream, "\t\t comp {} {{", compno);
        let _ = writeln!(out_stream, "\t\t\t csty={:#x}", l_tccp.csty);
        let _ = writeln!(
            out_stream,
            "\t\t\t numresolutions={}",
            l_tccp.numresolutions as i32
        );
        let _ = writeln!(out_stream, "\t\t\t cblkw=2^{}", l_tccp.cblkw as i32);
        let _ = writeln!(out_stream, "\t\t\t cblkh=2^{}", l_tccp.cblkh as i32);
        let _ = writeln!(out_stream, "\t\t\t cblksty={:#x}", l_tccp.cblksty);
        let _ = writeln!(out_stream, "\t\t\t qmfbid={}", l_tccp.qmfbid as i32);

        let _ = write!(out_stream, "\t\t\t preccintsize (w,h)=");
        for resno in 0..l_tccp.numresolutions as usize {
            let _ = write!(
                out_stream,
                "({},{}) ",
                l_tccp.prcw_storage[resno] as i32, l_tccp.prch_storage[resno] as i32,
            );
        }
        let _ = writeln!(out_stream);

        let _ = writeln!(out_stream, "\t\t\t qntsty={}", l_tccp.qntsty as i32);
        let _ = writeln!(out_stream, "\t\t\t numgbits={}", l_tccp.numgbits as i32);
        let _ = write!(out_stream, "\t\t\t stepsizes (m,e)=");
        let numbands = if l_tccp.qntsty == J2K_CCP_QNTSTY_SIQNT {
            1
        } else {
            l_tccp.numresolutions as i32 * 3 - 2
        };
        for bandno in 0..numbands as usize {
            let l_stepsize = &l_tccp.stepsizes_storage[bandno];
            let _ = write!(out_stream, "({},{}) ", l_stepsize.mant, l_stepsize.expn,);
        }
        let _ = writeln!(out_stream);

        let _ = writeln!(out_stream, "\t\t\t roishift={}", l_tccp.roishift);

        let _ = writeln!(out_stream, "\t\t }}");
    }
    let _ = writeln!(out_stream, "\t }}");
}

/// Original C function: `j2k_dump` (openjpeg/src/lib/openjp2/j2k.c:11482).
pub fn j2k_dump(p_j2k: &mut opj_j2k, flag: i32, out_stream: &mut dyn Write) {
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
        p_j2k.dump_mh_info(out_stream);
    }

    if (flag & OPJ_J2K_TCH_INFO) != 0 {
        let l_nb_tiles = p_j2k.m_cp.th * p_j2k.m_cp.tw;
        if let Some(numcomps) = p_j2k
            .m_private_image_storage
            .as_deref()
            .map(|image| image.numcomps as i32)
        {
            for i in 0..l_nb_tiles as usize {
                // A tile not reached yet still has the default parameters.
                let l_tcp = match p_j2k.m_cp.tcps_storage.get(i) {
                    Some(tcp) if !tcp.tccps_storage.is_empty() => tcp,
                    _ => match p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref() {
                        Some(tcp) => tcp,
                        None => continue,
                    },
                };
                opj_j2k_dump_tile_info(l_tcp, numcomps, out_stream);
            }
        }
    }

    // (OPJ_J2K_TH_INFO branch is a no-op placeholder in the C source.)

    if (flag & OPJ_J2K_MH_IND) != 0 {
        p_j2k.dump_mh_index(out_stream);
    }

    if (flag & OPJ_J2K_TH_IND) != 0 {}
}

impl opj_j2k {
    /// Original C function: `opj_j2k_dump_MH_index` (openjpeg/src/lib/openjp2/j2k.c:11534).
    pub fn dump_mh_index(&self, out_stream: &mut dyn Write) {
        let p_j2k = self;
        let Some(cstr_index) = p_j2k.cstr_index_storage.as_deref() else {
            return;
        };

        let _ = writeln!(out_stream, "Codestream index from main header: {{");

        let _ = writeln!(
            out_stream,
            "Main header start position={}, end position={}",
            cstr_index.main_head_start, cstr_index.main_head_end,
        );

        let _ = writeln!(out_stream, "\t Marker list: {{");

        if !cstr_index.marker_storage.is_empty() {
            for it_marker in 0..cstr_index.marknum as usize {
                let marker = &cstr_index.marker_storage[it_marker];
                let _ = writeln!(
                    out_stream,
                    "\t\t type={:#x}, pos={}, len={}",
                    marker.type_ as u32, marker.pos, marker.len,
                );
            }
        }

        let _ = writeln!(out_stream, "\t }}");

        if !cstr_index.tile_index_storage.is_empty() {
            let mut l_acc_nb_of_tile_part = 0u32;
            for it_tile in 0..cstr_index.nb_of_tiles as usize {
                let tile_index = &cstr_index.tile_index_storage[it_tile];
                l_acc_nb_of_tile_part = l_acc_nb_of_tile_part.wrapping_add(tile_index.nb_tps);
                if tile_index.nb_tps != 0
                    && !tile_index.tp_index_storage.is_empty()
                    && tile_index.tp_index_storage[0].start_pos > 0
                    && tile_index.tp_index_storage[0].end_header == 0
                    && std::env::var_os("OJP_DO_NOT_DISPLAY_TILE_INDEX_IF_TLM").is_some()
                {
                    l_acc_nb_of_tile_part = 0;
                    break;
                }
            }

            if l_acc_nb_of_tile_part != 0 {
                let _ = writeln!(out_stream, "\t Tile index: {{");

                for it_tile in 0..cstr_index.nb_of_tiles as usize {
                    let tile_index = &cstr_index.tile_index_storage[it_tile];
                    let nb_of_tile_part = tile_index.nb_tps;

                    let _ = writeln!(
                        out_stream,
                        "\t\t nb of tile-part in tile [{}]={}",
                        it_tile as i32, nb_of_tile_part as i32,
                    );

                    if !tile_index.tp_index_storage.is_empty() {
                        for it_tile_part in 0..nb_of_tile_part as usize {
                            let tp_index = &tile_index.tp_index_storage[it_tile_part];
                            let _ = writeln!(
                                out_stream,
                                "\t\t\t tile-part[{}]: star_pos={}, end_header={}, end_pos={}.",
                                it_tile_part as i32,
                                tp_index.start_pos,
                                tp_index.end_header,
                                tp_index.end_pos,
                            );
                        }
                    }

                    if !tile_index.marker_storage.is_empty() {
                        for it_marker in 0..tile_index.marknum as usize {
                            let marker = &tile_index.marker_storage[it_marker];
                            let _ = writeln!(
                                out_stream,
                                "\t\t type={:#x}, pos={}, len={}",
                                marker.type_ as u32, marker.pos, marker.len,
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

impl opj_j2k {
    /// Original C function: `opj_j2k_dump_MH_info` (openjpeg/src/lib/openjp2/j2k.c:11616).
    pub fn dump_mh_info(&self, out_stream: &mut dyn Write) {
        let p_j2k = self;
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
                .unwrap(),
            p_j2k.m_private_image_storage.as_deref().unwrap().numcomps as i32,
            out_stream,
        );
        let _ = writeln!(out_stream, "}}");
    }
}

/// Original C function: `j2k_dump_image_header` (openjpeg/src/lib/openjp2/j2k.c:11632).
pub fn j2k_dump_image_header(
    img_header: &openjpeg::opj_image,
    dev_dump_flag: i32,
    out_stream: &mut dyn Write,
) {
    {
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
pub fn j2k_dump_image_comp_header(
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
pub fn j2k_get_cstr_info(p_j2k: &mut opj_j2k) -> Box<openjpeg::opj_codestream_info_v2> {
    let mut cstr_info = Box::new(openjpeg::opj_codestream_info_v2::default());
    // Before the main header has been read there is nothing to report.
    let (Some(image), Some(l_default_tile)) = (
        p_j2k.m_private_image_storage.as_deref(),
        p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref(),
    ) else {
        return cstr_info;
    };
    let numcomps = image.numcomps;

    cstr_info.nbcomps = numcomps;
    cstr_info.tx0 = p_j2k.m_cp.tx0;
    cstr_info.ty0 = p_j2k.m_cp.ty0;
    cstr_info.tdx = p_j2k.m_cp.tdx;
    cstr_info.tdy = p_j2k.m_cp.tdy;
    cstr_info.tw = p_j2k.m_cp.tw;
    cstr_info.th = p_j2k.m_cp.th;

    cstr_info.m_default_tile_info.csty = l_default_tile.csty;
    cstr_info.m_default_tile_info.prg = l_default_tile.prg;
    cstr_info.m_default_tile_info.numlayers = l_default_tile.numlayers;
    cstr_info.m_default_tile_info.mct = l_default_tile.mct;

    cstr_info
        .m_default_tile_info
        .tccp_info_storage
        .resize(numcomps as usize, openjpeg::opj_tccp_info::default());
    for (l_tccp_info, l_tccp) in cstr_info
        .m_default_tile_info
        .tccp_info_storage
        .iter_mut()
        .zip(&l_default_tile.tccps_storage)
    {
        l_tccp_info.csty = l_tccp.csty;
        l_tccp_info.numresolutions = l_tccp.numresolutions;
        l_tccp_info.cblkw = l_tccp.cblkw;
        l_tccp_info.cblkh = l_tccp.cblkh;
        l_tccp_info.cblksty = l_tccp.cblksty;
        l_tccp_info.qmfbid = l_tccp.qmfbid;
        if l_tccp.numresolutions < OPJ_J2K_MAXRLVLS {
            // C memcpy()s only `numresolutions` *bytes* of the u32 precinct
            // arrays; copy all `numresolutions` entries.
            let n = l_tccp.numresolutions as usize;
            for (dst, src) in [
                (&mut l_tccp_info.prch, &l_tccp.prch_storage),
                (&mut l_tccp_info.prcw, &l_tccp.prcw_storage),
            ] {
                let n = n.min(dst.len()).min(src.len());
                dst[..n].copy_from_slice(&src[..n]);
            }
        }

        l_tccp_info.qntsty = l_tccp.qntsty;
        l_tccp_info.numgbits = l_tccp.numgbits;

        let numbands = if l_tccp.qntsty == J2K_CCP_QNTSTY_SIQNT {
            1
        } else {
            l_tccp.numresolutions as i32 * 3 - 2
        };
        if numbands > 0 && numbands < OPJ_J2K_MAXBANDS as i32 {
            for (bandno, l_stepsize) in l_tccp
                .stepsizes_storage
                .iter()
                .take(numbands as usize)
                .enumerate()
            {
                l_tccp_info.stepsizes_mant[bandno] = l_stepsize.mant as u32;
                l_tccp_info.stepsizes_expn[bandno] = l_stepsize.expn as u32;
            }
        }

        l_tccp_info.roishift = l_tccp.roishift;
    }

    cstr_info
}

/// Original C function: `j2k_get_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:11763).
pub fn j2k_get_cstr_index(p_j2k: &mut opj_j2k) -> Box<openjpeg::opj_codestream_index> {
    // Encoders (and decoders before creation) have no codestream index.
    let Some(src) = p_j2k.cstr_index_storage.as_deref() else {
        return Box::new(openjpeg::opj_codestream_index::default());
    };
    let mut dst = Box::new(openjpeg::opj_codestream_index {
        main_head_start: src.main_head_start,
        main_head_end: src.main_head_end,
        codestream_size: src.codestream_size,
        marknum: src.marknum,
        maxmarknum: src.maxmarknum,
        nb_of_tiles: src.nb_of_tiles,
        ..openjpeg::opj_codestream_index::default()
    });

    if !src.marker_storage.is_empty() {
        dst.marker_storage = src.marker_storage[..(src.marknum as usize).min(src.marker_storage.len())].to_vec();
    }

    if !src.tile_index_storage.is_empty() {
        dst.tile_index_storage =
            vec![openjpeg::opj_tile_index::default(); src.nb_of_tiles as usize];
        for it_tile in 0..(src.nb_of_tiles as usize).min(src.tile_index_storage.len()) {
            let src_tile = &src.tile_index_storage[it_tile];
            let dst_tile = &mut dst.tile_index_storage[it_tile];

            dst_tile.marknum = src_tile.marknum;
            if !src_tile.marker_storage.is_empty() {
                dst_tile.marker_storage =
                    src_tile.marker_storage
                        [..(src_tile.marknum as usize).min(src_tile.marker_storage.len())]
                        .to_vec();
            }

            dst_tile.nb_tps = src_tile.nb_tps;
            if !src_tile.tp_index_storage.is_empty() {
                dst_tile.tp_index_storage =
                    src_tile.tp_index_storage
                        [..(src_tile.nb_tps as usize).min(src_tile.tp_index_storage.len())]
                        .to_vec();
            }
        }
    }

    dst
}

impl opj_j2k {
    /// Original C function: `opj_j2k_allocate_tile_element_cstr_index` (openjpeg/src/lib/openjp2/j2k.c:11878).
    pub fn allocate_tile_element_cstr_index(&mut self) {
        let p_j2k = self;
        let nb_of_tiles = p_j2k.m_cp.tw * p_j2k.m_cp.th;
        let cstr_index = p_j2k.cstr_index_storage.as_deref_mut().unwrap();

        cstr_index.nb_of_tiles = nb_of_tiles;
        cstr_index
            .tile_index_storage
            .resize(nb_of_tiles as usize, openjpeg::opj_tile_index::default());

        // The per-tile marker lists start empty and grow by 100 entries in
        // opj_j2k_add_tlmarker (C preallocates 100 for every tile).
        for tile_index in cstr_index.tile_index_storage.iter_mut() {
            tile_index.maxmarknum = 0;
            tile_index.marknum = 0;
            tile_index.marker_storage = Vec::new();
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_are_all_used_components_decoded` (openjpeg/src/lib/openjp2/j2k.c:11903).
    pub fn are_all_used_components_decoded(
        &mut self,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let mut decoded_all_used_components = true;

        let output_image = p_j2k.m_output_image_storage.as_deref().unwrap();
        if p_j2k.m_specific_param.m_decoder.m_numcomps_to_decode != 0 {
            let comps_indices = &p_j2k
                .m_specific_param
                .m_decoder
                .m_comps_indices_to_decode_storage;
            for compno in 0..p_j2k.m_specific_param.m_decoder.m_numcomps_to_decode as usize {
                let dec_compno = comps_indices[compno] as usize;
                if !output_image.comps_storage[dec_compno].has_data() {
                    p_manager.emit(event::EventKind::Warning, "Failed to decode component");
                    decoded_all_used_components = false;
                }
            }
        } else {
            for compno in 0..output_image.numcomps as usize {
                if !output_image.comps_storage[compno].has_data() {
                    p_manager.emit(event::EventKind::Warning, "Failed to decode component");
                    decoded_all_used_components = false;
                }
            }
        }

        if !decoded_all_used_components {
            p_manager.emit(
                event::EventKind::Error,
                "Failed to decode all used components",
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

impl opj_j2k {
    /// Original C function: `opj_j2k_decode_tiles` (openjpeg/src/lib/openjp2/j2k.c:11951).
    pub fn decode_tiles(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let mut nr_tiles = 0u32;
        let mut end_pos = 0i64;
        let mut l_draining = false;
        let l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);

        let Some(l_output_image) = p_j2k.m_output_image_storage.as_deref() else {
            return false;
        };
        if p_j2k.m_cp.tw == 1
            && p_j2k.m_cp.th == 1
            && p_j2k.m_cp.tx0 == 0
            && p_j2k.m_cp.ty0 == 0
            && l_output_image.x0 == 0
            && l_output_image.y0 == 0
            && l_output_image.x1 == p_j2k.m_cp.tdx
            && l_output_image.y1 == p_j2k.m_cp.tdy
        {
            let tile_header = match p_j2k.read_tile_header(false, p_stream, p_manager) {
                Ok(tile_header) => tile_header,
                Err(()) => return false,
            };
            let l_current_tile_no = tile_header.tile_index;

            if !tile_header.should_go_on
                || !p_j2k.decode_tile(l_current_tile_no, None, p_stream, p_manager)
            {
                p_manager.emit(event::EventKind::Error, "Failed to decode tile 1/1");
                return false;
            }

            let (Some(l_tcd), Some(l_output_image)) = (
                p_j2k.m_tcd_storage.as_deref_mut(),
                p_j2k.m_output_image_storage.as_deref_mut(),
            ) else {
                return false;
            };
            // The tcd's image is the codec's private image; read it directly
            // rather than through the (possibly stale) raw `l_tcd.image` view.
            let Some(l_tcd_image) = p_j2k.m_private_image_storage.as_deref() else {
                return false;
            };
            let Some(l_tile) = l_tcd
                .tcd_image_storage
                .as_deref_mut()
                .and_then(|tcd_image| tcd_image.tile_storage.as_deref_mut())
            else {
                return false;
            };
            if !l_tcd.wide_out.is_empty() {
                return crate::tcd_wide::update_image_data_wide(l_tcd, l_output_image);
            }
            if !l_tcd.part2_out.is_empty() {
                return opj_j2k_update_image_data_part2(l_tcd, l_output_image);
            }
            let numcomps = l_output_image.numcomps as usize;
            for ((l_output_comp, l_tile_comp), l_tcd_comp) in l_output_image
                .comps_storage
                .iter_mut()
                .zip(l_tile.comps.iter_mut())
                .zip(l_tcd_image.comps_storage.iter())
                .take(numcomps)
            {
                // Move the decoded tile buffer into the output component.
                l_output_comp.data_storage = core::mem::take(&mut l_tile_comp.data_storage);
                l_output_comp.resno_decoded = l_tcd_comp.resno_decoded;
                l_tile_comp.data = core::ptr::null_mut();
                l_tile_comp.owns_data = false;
                l_tile_comp.data_size = 0;
                l_tile_comp.data_size_needed = 0;
            }

            return true;
        }

        let decoder = &mut p_j2k.m_specific_param.m_decoder;
        decoder.m_num_intersecting_tile_parts = 0;
        decoder.m_idx_intersecting_tile_parts = 0;
        decoder.m_intersecting_tile_parts_offset_storage.clear();

        if !(decoder.m_start_tile_x == 0
            && decoder.m_start_tile_y == 0
            && decoder.m_end_tile_x == p_j2k.m_cp.tw
            && decoder.m_end_tile_y == p_j2k.m_cp.th)
            && !decoder.m_tlm.m_is_invalid
        {
            let Some(cstr_index) = p_j2k.cstr_index_storage.as_deref() else {
                return false;
            };
            let tile_indexes = &cstr_index.tile_index_storage;

            for tile_index in tile_indexes.iter().take(l_nb_tiles as usize) {
                if tile_index.nb_tps > 0 {
                    if let Some(last_tp) = tile_index
                        .tp_index_storage
                        .get(tile_index.nb_tps as usize - 1)
                    {
                        if last_tp.end_pos > end_pos {
                            end_pos = last_tp.end_pos;
                        }
                    }
                }
            }

            let start_x = decoder.m_start_tile_x;
            let end_x = decoder.m_end_tile_x.min(p_j2k.m_cp.tw);
            let start_y = decoder.m_start_tile_y;
            let end_y = decoder.m_end_tile_y.min(p_j2k.m_cp.th);
            let offsets = &mut decoder.m_intersecting_tile_parts_offset_storage;
            for j in start_y..end_y {
                for i in start_x..end_x {
                    let tile_number = (j as usize) * (p_j2k.m_cp.tw as usize) + i as usize;
                    if let Some(tile_index) = tile_indexes.get(tile_number) {
                        let nb_tps = (tile_index.nb_tps as usize)
                            .min(tile_index.tp_index_storage.len());
                        offsets.extend(
                            tile_index.tp_index_storage[..nb_tps]
                                .iter()
                                .map(|tp| tp.start_pos),
                        );
                    }
                }
            }

            if !offsets.is_empty() {
                if offsets.len() > u32::MAX as usize {
                    return false;
                }
                decoder.m_num_intersecting_tile_parts = offsets.len() as u32;
                offsets.sort_by(|a, b| match compare_off_t(a, b) {
                    x if x < 0 => core::cmp::Ordering::Less,
                    0 => core::cmp::Ordering::Equal,
                    _ => core::cmp::Ordering::Greater,
                });
            }
        }

        loop {
            let l_current_tile_no = if p_j2k.m_cp.tw == 1
                && p_j2k.m_cp.th == 1
                && p_j2k
                    .m_cp
                    .tcps_storage
                    .first()
                    .is_some_and(|tcp| !tcp.m_data.is_null())
            {
                p_j2k.m_current_tile_number = 0;
                p_j2k.m_specific_param.m_decoder.m_state |= J2K_STATE_DATA;
                0
            } else {
                let tile_header = match p_j2k.read_tile_header(false, p_stream, p_manager) {
                    Ok(tile_header) => tile_header,
                    Err(()) => return false,
                };

                if !tile_header.should_go_on {
                    break;
                }
                tile_header.tile_index
            };

            if !p_j2k.decode_tile(l_current_tile_no, None, p_stream, p_manager) {
                p_manager.emit(event::EventKind::Error, "Failed to decode tile");
                return false;
            }

            p_manager.emit(event::EventKind::Info, "Tile has been decoded.");

            let (Some(l_tcd), Some(l_output_image)) = (
                p_j2k.m_tcd_storage.as_deref_mut(),
                p_j2k.m_output_image_storage.as_deref_mut(),
            ) else {
                return false;
            };
            opj_j2k_refresh_tcd_views(
                l_tcd,
                &raw mut p_j2k.m_cp,
                &mut p_j2k.m_private_image_storage,
                &mut p_j2k.m_tp,
            );
            let l_updated = if !l_tcd.wide_out.is_empty() {
                crate::tcd_wide::update_image_data_wide(l_tcd, l_output_image)
            } else if l_tcd.part2_out.is_empty() {
                opj_j2k_update_image_data(l_tcd, l_output_image)
            } else {
                opj_j2k_update_image_data_part2(l_tcd, l_output_image)
            };
            if !l_updated {
                return false;
            }

            let (Some(l_output_image), Some(l_private_image)) = (
                p_j2k.m_output_image_storage.as_deref(),
                p_j2k.m_private_image_storage.as_deref(),
            ) else {
                return false;
            };
            if !(p_j2k.m_cp.tw == 1
                && p_j2k.m_cp.th == 1
                && !(l_output_image.x0 == l_private_image.x0
                    && l_output_image.y0 == l_private_image.y0
                    && l_output_image.x1 == l_private_image.x1
                    && l_output_image.y1 == l_private_image.y1))
            {
                p_j2k.release_tile_data(l_current_tile_no);
            }

            p_manager.emit(
                event::EventKind::Info,
                "Image data has been updated with tile.",
            );

            if opj_j2k_stream_remaining(p_stream) == 0
                && p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_NEOC
            {
                break;
            }
            nr_tiles += 1;
            if nr_tiles == l_nb_tiles {
                break;
            }
            let decoder = &p_j2k.m_specific_param.m_decoder;
            if decoder.m_num_intersecting_tile_parts > 0
                && decoder.m_idx_intersecting_tile_parts == decoder.m_num_intersecting_tile_parts
                && !l_draining
            {
                let _ = p_stream.seek(SeekFrom::Start(end_pos.wrapping_add(2) as u64));
                // Tiles that declare no tile-part count (TNsot = 0) are only
                // decoded at EOC, from the data read for them. C stops here
                // and leaves them undecoded; decode them as at EOC instead.
                let l_pending = p_j2k
                    .m_cp
                    .tcps_storage
                    .iter()
                    .take(l_nb_tiles as usize)
                    .any(|tcp| !tcp.m_data.is_null());
                if !l_pending {
                    break;
                }
                l_draining = true;
                p_j2k.m_current_tile_number = 0;
                p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_EOC;
            }
        }

        if !p_j2k.are_all_used_components_decoded(p_manager) {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_decoding` (openjpeg/src/lib/openjp2/j2k.c:12151).
    pub fn setup_decoding(&mut self) {
        let p_j2k = self;
        p_j2k.m_procedure_list.as_mut().unwrap().add(J2kDecodeTiles);
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_decode_one_tile` (openjpeg/src/lib/openjp2/j2k.c:12170).
    pub fn decode_one_tile(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let mut l_marker_buf = [0u8; 2];
        let l_tile_no_to_dec = p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec as u32;
        let Some(main_head_end) = p_j2k
            .cstr_index_storage
            .as_deref()
            .map(|cstr_index| cstr_index.main_head_end)
        else {
            return false;
        };
        let main_head_seek = main_head_end.wrapping_add(2);

        let tile_seek = p_j2k.cstr_index_storage.as_deref().and_then(|cstr_index| {
            let first = cstr_index.tile_index_storage.first()?;
            if first.tp_index_storage.is_empty() {
                return None;
            }
            // Some(None): seek to the end of the main header; Some(Some(pos)):
            // seek to the first tile-part of the requested tile.
            Some(
                cstr_index
                    .tile_index_storage
                    .get(l_tile_no_to_dec as usize)
                    .map(|tile_index| {
                        if tile_index.nb_tps == 0 {
                            None
                        } else {
                            tile_index.tp_index_storage.first().map(|tp| tp.start_pos)
                        }
                    }),
            )
        });

        if let Some(tile_seek) = tile_seek {
            let Some(tile_seek) = tile_seek else {
                p_manager.emit(event::EventKind::Error, "Invalid tile index");
                return false;
            };
            match tile_seek {
                None => {
                    if main_head_seek < 0
                        || p_stream
                            .seek(SeekFrom::Start(main_head_seek as u64))
                            .is_err()
                    {
                        p_manager.emit(event::EventKind::Error, "Problem with seek function");
                        return false;
                    }
                }
                Some(sot_pos) => {
                    if sot_pos < 0 || p_stream.seek(SeekFrom::Start(sot_pos as u64)).is_err() {
                        p_manager.emit(event::EventKind::Error, "Problem with seek function");
                        return false;
                    }
                    if p_stream.read_exact(&mut l_marker_buf).is_err() {
                        p_manager.emit(event::EventKind::Error, "Stream too short");
                        return false;
                    }
                    let l_marker = cio::opj_read_bytes_be_buf(&l_marker_buf, 2);
                    if l_marker != J2K_MS_SOT {
                        p_manager.emit(event::EventKind::Error, "Did not get expected SOT marker");
                        return false;
                    }
                }
            }

            if p_j2k.m_specific_param.m_decoder.m_state == J2K_STATE_EOC {
                p_j2k.m_specific_param.m_decoder.m_state = J2K_STATE_TPHSOT;
            }
        }

        let l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);
        for tcp in p_j2k
            .m_cp
            .tcps_storage
            .iter_mut()
            .take(l_nb_tiles as usize)
        {
            tcp.m_current_tile_part_number = -1;
        }

        loop {
            let tile_header = match p_j2k.read_tile_header(false, p_stream, p_manager) {
                Ok(tile_header) => tile_header,
                Err(()) => return false,
            };
            let l_current_tile_no = tile_header.tile_index;

            if !tile_header.should_go_on {
                break;
            }

            if !p_j2k.decode_tile(l_current_tile_no, None, p_stream, p_manager) {
                return false;
            }
            p_manager.emit(event::EventKind::Info, "Tile has been decoded.");

            let (Some(l_tcd), Some(l_output_image)) = (
                p_j2k.m_tcd_storage.as_deref_mut(),
                p_j2k.m_output_image_storage.as_deref_mut(),
            ) else {
                return false;
            };
            opj_j2k_refresh_tcd_views(
                l_tcd,
                &raw mut p_j2k.m_cp,
                &mut p_j2k.m_private_image_storage,
                &mut p_j2k.m_tp,
            );
            let l_updated = if !l_tcd.wide_out.is_empty() {
                crate::tcd_wide::update_image_data_wide(l_tcd, l_output_image)
            } else if l_tcd.part2_out.is_empty() {
                opj_j2k_update_image_data(l_tcd, l_output_image)
            } else {
                opj_j2k_update_image_data_part2(l_tcd, l_output_image)
            };
            if !l_updated {
                return false;
            }
            p_j2k.release_tile_data(l_current_tile_no);

            p_manager.emit(
                event::EventKind::Info,
                "Image data has been updated with tile.",
            );

            if l_current_tile_no == l_tile_no_to_dec {
                if main_head_seek < 0
                    || p_stream
                        .seek(SeekFrom::Start(main_head_seek as u64))
                        .is_err()
                {
                    p_manager.emit(event::EventKind::Error, "Problem with seek function");
                    return false;
                }
                break;
            } else {
                p_manager.emit(
                    event::EventKind::Warning,
                    "Tile read, decoded and updated is not the desired one.",
                );
            }
        }

        if !p_j2k.are_all_used_components_decoded(p_manager) {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_decoding_tile` (openjpeg/src/lib/openjp2/j2k.c:12310).
    pub fn setup_decoding_tile(&mut self) {
        let p_j2k = self;
        p_j2k
            .m_procedure_list
            .as_mut()
            .unwrap()
            .add(J2kDecodeOneTile);
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_move_data_from_codec_to_output_image` (openjpeg/src/lib/openjp2/j2k.c:12326).
    pub fn move_data_from_codec_to_output_image(
        &mut self,
        p_image: &mut openjpeg::opj_image,
    ) -> bool {
        let p_j2k = self;
        let numcomps_to_decode = p_j2k.m_specific_param.m_decoder.m_numcomps_to_decode as usize;
        let orig_numcomps = p_image.numcomps as usize;
        let Some(output) = p_j2k.m_output_image_storage.as_deref_mut() else {
            return false;
        };
        if output.comps_storage.len() < orig_numcomps || p_image.comps_storage.len() < orig_numcomps
        {
            return false;
        }

        if numcomps_to_decode > 0 {
            for comp in &mut p_image.comps_storage {
                comp.clear_data();
            }

            let Some(indices) = p_j2k
                .m_specific_param
                .m_decoder
                .m_comps_indices_to_decode_storage
                .get(..numcomps_to_decode)
            else {
                return false;
            };

            let mut new_components = Vec::with_capacity(numcomps_to_decode);
            for &src_compno in indices {
                let Some(src_comp) = output.comps_storage.get_mut(src_compno as usize) else {
                    return false;
                };
                let mut dst_comp = src_comp.clone();
                dst_comp.resno_decoded = src_comp.resno_decoded;
                // Move the decoded sample buffer out of the codec's output image
                // into the caller's component (was: transfer of the raw `data` ptr).
                dst_comp.take_data_from(src_comp);
                new_components.push(dst_comp);
            }

            for comp in output.comps_storage[..orig_numcomps].iter_mut() {
                comp.clear_data();
            }

            p_image.numcomps = numcomps_to_decode as u32;
            p_image.comps_storage = new_components;
        } else {
            for (src_comp, dst_comp) in output.comps_storage[..orig_numcomps]
                .iter_mut()
                .zip(p_image.comps_storage[..orig_numcomps].iter_mut())
            {
                dst_comp.resno_decoded = src_comp.resno_decoded;
                // Move the decoded sample buffer from codec output to caller image.
                dst_comp.take_data_from(src_comp);
            }
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_decode` (openjpeg/src/lib/openjp2/j2k.c:12386).
    pub fn decode(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let reduce = p_j2k.m_cp.m_specific_param.m_dec.m_reduce;

        let private_factor_matches = p_j2k.m_private_image_storage.as_deref().is_some_and(|img| {
            img.numcomps > 0 && img.comps_storage.first().is_some_and(|c| c.factor == reduce)
        });
        if reduce > 0
            && private_factor_matches
            && p_image.numcomps > 0
            && p_image
                .comps_storage
                .first()
                .is_some_and(|c| c.factor == 0 && !c.has_data())
        {
            for comp in p_image.comps_storage.iter_mut() {
                comp.factor = reduce;
            }
            if !opj_j2k_update_image_dimensions(p_image, p_manager) {
                return false;
            }
            opj_j2k_p2_reduced_dims(
                p_image,
                p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref(),
            );
        }

        let output = p_j2k
            .m_output_image_storage
            .get_or_insert_with(image::opj_image_create0);
        image::opj_copy_image_header(p_image, output);

        p_j2k.setup_decoding();

        let Some(mut procedure_list) = p_j2k.m_procedure_list.take() else {
            return false;
        };
        let procedure_result = p_j2k.exec(&mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        p_j2k.move_data_from_codec_to_output_image(p_image)
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_get_tile` (openjpeg/src/lib/openjp2/j2k.c:12444).
    pub fn get_tile(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
        tile_index: u32,
    ) -> bool {
        let p_j2k = self;
        let Some(private_image) = p_j2k.m_private_image_storage.as_deref() else {
            p_manager.emit(
                event::EventKind::Error,
                "opj_read_header() should be called before opj_get_decoded_tile().",
            );
            return false;
        };

        if p_j2k.part2_output_numcomps().is_some() {
            p_manager.emit(
                event::EventKind::Error,
                "Decoding single tiles of a codestream with a Part 2 multiple component transform is not supported",
            );
            return false;
        }
        if p_image.numcomps < private_image.numcomps
            || (p_image.comps_storage.len() as u64) < u64::from(private_image.numcomps)
            || private_image.comps_storage.len() < private_image.numcomps as usize
        {
            p_manager.emit(
                event::EventKind::Error,
                "Image has less components than codestream.",
            );
            return false;
        }

        if tile_index >= p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th) {
            p_manager.emit(
                event::EventKind::Error,
                "Tile index provided by the user is incorrect.",
            );
            return false;
        }

        let l_tile_x = tile_index % p_j2k.m_cp.tw;
        let l_tile_y = tile_index / p_j2k.m_cp.tw;
        let cp = &p_j2k.m_cp;

        // Tile bounds on the reference grid, computed in 64 bits (C relies on
        // unsigned wraparound) and clamped to the image area.
        let tx0 = u64::from(cp.tx0) + u64::from(l_tile_x) * u64::from(cp.tdx);
        let ty0 = u64::from(cp.ty0) + u64::from(l_tile_y) * u64::from(cp.tdy);
        p_image.x0 = tx0.max(u64::from(private_image.x0)) as u32;
        p_image.x1 = (tx0 + u64::from(cp.tdx)).min(u64::from(private_image.x1)) as u32;
        p_image.y0 = ty0.max(u64::from(private_image.y0)) as u32;
        p_image.y1 = (ty0 + u64::from(cp.tdy)).min(u64::from(private_image.y1)) as u32;

        let numcomps = private_image.numcomps as usize;
        for (l_img_comp, private_comp) in p_image.comps_storage[..numcomps]
            .iter_mut()
            .zip(&private_image.comps_storage[..numcomps])
        {
            l_img_comp.factor = private_comp.factor;
            if l_img_comp.dx == 0 || l_img_comp.dy == 0 || l_img_comp.factor >= OPJ_J2K_MAXRLVLS {
                p_manager.emit(event::EventKind::Error, "Invalid image component parameters");
                return false;
            }

            l_img_comp.x0 = p_image.x0.div_ceil(l_img_comp.dx);
            l_img_comp.y0 = p_image.y0.div_ceil(l_img_comp.dy);
            let l_comp_x1 = ((i64::from(p_image.x1) + i64::from(l_img_comp.dx) - 1)
                / i64::from(l_img_comp.dx)) as i32;
            let l_comp_y1 = ((i64::from(p_image.y1) + i64::from(l_img_comp.dy) - 1)
                / i64::from(l_img_comp.dy)) as i32;

            let scale = 1i64 << l_img_comp.factor;
            l_img_comp.w = (((i64::from(l_comp_x1) + scale - 1) / scale) as i32).wrapping_sub(
                ((i64::from(l_img_comp.x0) + scale - 1) / scale) as i32,
            ) as u32;
            l_img_comp.h = (((i64::from(l_comp_y1) + scale - 1) / scale) as i32).wrapping_sub(
                ((i64::from(l_img_comp.y0) + scale - 1) / scale) as i32,
            ) as u32;
        }

        opj_j2k_p2_reduced_dims(
            p_image,
            p_j2k.m_specific_param.m_decoder.m_default_tcp_storage.as_deref(),
        );
        if p_image.numcomps > private_image.numcomps {
            for comp in p_image.comps_storage.iter_mut().skip(numcomps) {
                comp.clear_data();
            }
            p_image.numcomps = private_image.numcomps;
        }

        let mut output = image::opj_image_create0();
        image::opj_copy_image_header(p_image, &mut output);
        p_j2k.m_output_image_storage = Some(output);

        p_j2k.m_specific_param.m_decoder.m_tile_ind_to_dec = tile_index as i32;

        p_j2k.setup_decoding_tile();

        let Some(mut procedure_list) = p_j2k.m_procedure_list.take() else {
            return false;
        };
        let procedure_result = p_j2k.exec(&mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        p_j2k.move_data_from_codec_to_output_image(p_image)
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_set_decoded_resolution_factor` (openjpeg/src/lib/openjp2/j2k.c:12557).
    pub fn set_decoded_resolution_factor(
        &mut self,
        res_factor: u32,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;

        let has_comps = p_j2k
            .m_private_image_storage
            .as_deref()
            .is_some_and(|image| !image.comps_storage.is_empty());
        let has_tccps = p_j2k
            .m_specific_param
            .m_decoder
            .m_default_tcp_storage
            .as_deref()
            .is_some_and(|tcp| !tcp.tccps.is_null());

        if has_comps && has_tccps {
            let l_default_tcp = p_j2k
                .m_specific_param
                .m_decoder
                .m_default_tcp_storage
                .as_deref()
                .unwrap();
            let l_image = p_j2k.m_private_image_storage.as_deref_mut().unwrap();

            let numcomps = l_image.numcomps as usize;
            if l_default_tcp.tccps_storage.len() < numcomps || l_image.comps_storage.len() < numcomps
            {
                p_manager.emit(event::EventKind::Error, "Inconsistent component count.");
                return false;
            }
            // Validate every component before committing anything, so a
            // rejected factor leaves the codec state unchanged (C commits
            // m_reduce and earlier components' factors before failing).
            if l_default_tcp.tccps_storage[..numcomps]
                .iter()
                .any(|tccp| res_factor >= tccp.numresolutions)
            {
                p_manager.emit(
                    event::EventKind::Error,
                    "Resolution factor is greater than the maximum resolution in the component.",
                );
                return false;
            }
            for comp in &mut l_image.comps_storage[..numcomps] {
                comp.factor = res_factor;
            }
            p_j2k.m_cp.m_specific_param.m_dec.m_reduce = res_factor;
            return true;
        }

        // No header yet: like C, remember the factor but report failure.
        p_j2k.m_cp.m_specific_param.m_dec.m_reduce = res_factor;
        false
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_encoder_set_extra_options` (openjpeg/src/lib/openjp2/j2k.c:12590).
    pub fn encoder_set_extra_options(
        &mut self,
        p_options: &[&str],
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        {
            if p_options.is_empty() {
                return true;
            }

            for option in p_options {
                let option_bytes = option.as_bytes();

                if option_bytes.starts_with(b"PLT=") {
                    if option_bytes == b"PLT=YES" {
                        p_j2k.m_specific_param.m_encoder.m_plt = true;
                    } else if option_bytes == b"PLT=NO" {
                        p_j2k.m_specific_param.m_encoder.m_plt = false;
                    } else {
                        p_manager.emit(event::EventKind::Error, "Invalid value for option.");
                        return false;
                    }
                } else if option_bytes.starts_with(b"TLM=") {
                    if option_bytes == b"TLM=YES" {
                        p_j2k.m_specific_param.m_encoder.m_tlm = true;
                    } else if option_bytes == b"TLM=NO" {
                        p_j2k.m_specific_param.m_encoder.m_tlm = false;
                    } else {
                        p_manager.emit(event::EventKind::Error, "Invalid value for option.");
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
                            "Invalid value for option. Should be in [0,7]",
                        );
                        return false;
                    }

                    let nb_tiles = (p_j2k.m_cp.tw as usize).saturating_mul(p_j2k.m_cp.th as usize);
                    let nb_comps = p_j2k.m_specific_param.m_encoder.m_nb_comps as usize;
                    for tcp in p_j2k.m_cp.tcps_storage.iter_mut().take(nb_tiles) {
                        for tccp in tcp.tccps_storage.iter_mut().take(nb_comps) {
                            tccp.numgbits = numgbits as u32;
                        }
                    }
                } else {
                    p_manager.emit(event::EventKind::Error, "Invalid option.");
                    return false;
                }
            }

            true
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_encode` (openjpeg/src/lib/openjp2/j2k.c:12653).
    pub fn encode(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        if !self.enter_encoder_phase(&[EncoderPhase::Started], "opj_encode()", p_manager) {
            return false;
        }
        let ok = self.encode_impl(p_stream, p_manager);
        if ok {
            self.m_specific_param.m_encoder.m_phase = EncoderPhase::Encoded;
        }
        ok
    }

    fn encode_impl(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        {
            let mut l_max_tile_size = 0usize;
            let mut l_current_data_storage = Vec::<u8>::new();
            let mut l_reuse_data = 0;

            let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
            if l_nb_tiles == 1 {
                l_reuse_data = 1;
            }

            let mut i = 0;
            while i < l_nb_tiles {
                if !p_j2k.pre_write_tile(i, p_stream, p_manager) {
                    return false;
                }

                {
                    let Some(p_tcd) = p_j2k.m_tcd_storage.as_deref_mut() else {
                        return false;
                    };
                    opj_j2k_refresh_tcd_views(
                        p_tcd,
                        &raw mut p_j2k.m_cp,
                        &mut p_j2k.m_private_image_storage,
                        &mut p_j2k.m_tp,
                    );
                    if p_tcd.wide_encode_needed() {
                        // Samples beyond 24 bits: read straight from the
                        // image into the wide pipeline's buffers.
                        if p_tcd.load_wide_input().is_err() {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Size mismatch between tile data and image component data.",
                            );
                            return false;
                        }
                        if !p_j2k.post_write_tile(p_stream, p_manager) {
                            return false;
                        }
                        i += 1;
                        continue;
                    }
                    if !opj_j2k_prepare_tile_component_data(p_tcd, l_reuse_data != 0, p_manager) {
                        return false;
                    }

                    let l_current_tile_size = p_tcd.get_encoder_input_buffer_size();
                    if l_reuse_data == 0 {
                        if l_current_tile_size > l_max_tile_size {
                            // usize::MAX signals an inconsistent image; any
                            // size may also simply not be allocatable.
                            if l_current_data_storage
                                .try_reserve_exact(
                                    l_current_tile_size - l_current_data_storage.len(),
                                )
                                .is_err()
                            {
                                p_manager.emit(
                                    event::EventKind::Error,
                                    "Not enough memory to encode tile",
                                );
                                return false;
                            }
                            l_current_data_storage.resize(l_current_tile_size, 0);
                            l_max_tile_size = l_current_tile_size;
                        }
                        if l_current_data_storage.is_empty() && l_current_tile_size != 0 {
                            debug_assert!(false);
                            return false;
                        }

                        if !opj_j2k_get_tile_data(
                            p_tcd,
                            &mut l_current_data_storage[..l_current_tile_size],
                        ) {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Size mismatch between tile data and image component data.",
                            );
                            return false;
                        }

                        if p_tcd
                            .copy_tile_data(&l_current_data_storage[..l_current_tile_size])
                            .is_err()
                        {
                            p_manager.emit(
                                event::EventKind::Error,
                                "Size mismatch between tile data and sent data.",
                            );
                            return false;
                        }
                    }
                }

                if !p_j2k.post_write_tile(p_stream, p_manager) {
                    return false;
                }
                i += 1;
            }

            true
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_end_compress` (openjpeg/src/lib/openjp2/j2k.c:12761).
    pub fn end_compress(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        if !self.enter_encoder_phase(&[EncoderPhase::Encoded, EncoderPhase::TilesWritten], "opj_end_compress()", p_manager) {
            return false;
        }
        let ok = self.end_compress_impl(p_stream, p_manager);
        if ok {
            self.m_specific_param.m_encoder.m_phase = EncoderPhase::Ended;
        }
        ok
    }

    fn end_compress_impl(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        p_j2k.setup_end_compress();

        let mut procedure_list = p_j2k.m_procedure_list.take().unwrap();
        let procedure_result = p_j2k.exec(&mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_start_compress` (openjpeg/src/lib/openjp2/j2k.c:12777).
    pub fn start_compress(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        if !self.enter_encoder_phase(&[EncoderPhase::Setup], "opj_start_compress()", p_manager) {
            return false;
        }
        let ok = self.start_compress_impl(p_stream, p_image, p_manager);
        if ok {
            self.m_specific_param.m_encoder.m_phase = EncoderPhase::Started;
        }
        ok
    }

    fn start_compress_impl(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_image: &mut openjpeg::opj_image,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        // The coding parameters (tile grid, per-tile/per-component arrays,
        // step sizes) were derived from the image given to setup_encoder; an
        // image with different geometry would index past them.
        let Some(setup_geometry) = p_j2k.m_specific_param.m_encoder.m_setup_geometry.as_ref()
        else {
            p_manager.emit(
                event::EventKind::Error,
                "opj_setup_encoder() must succeed before opj_start_compress()",
            );
            return false;
        };
        if EncoderImageGeometry::of(p_image).as_ref() != Some(setup_geometry) {
            p_manager.emit(
                event::EventKind::Error,
                "Image passed to opj_start_compress() does not match the one given to opj_setup_encoder()",
            );
            return false;
        }
        let mut private_image = image::opj_image_create0();
        image::opj_copy_image_header(p_image, &mut private_image);
        let numcomps = p_image.numcomps as usize;
        for (image_comp, private_comp) in p_image
            .comps_storage
            .iter_mut()
            .zip(private_image.comps_storage.iter_mut())
            .take(numcomps)
        {
            if image_comp.has_data() {
                // Move the caller's sample buffer into the codec's private image
                // (was: transfer of the raw `data` pointer between components).
                private_comp.take_data_from(image_comp);
            }
        }
        p_j2k.m_private_image_storage = Some(private_image);

        p_j2k.setup_encoding_validation();

        // Leave an empty placeholder (not None) so validators that inspect the list
        // fields during execution still see `Some` (see opj_j2k_read_header).
        let mut validation_list = p_j2k
            .m_validation_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let validation_result = p_j2k.exec(&mut validation_list, p_stream, p_manager);
        p_j2k.m_validation_list = Some(validation_list);
        if validation_result.is_err() {
            return false;
        }

        p_j2k.setup_header_writing();

        let mut procedure_list = p_j2k
            .m_procedure_list
            .replace(function_list::ProcedureList::default())
            .unwrap();
        let procedure_result = p_j2k.exec(&mut procedure_list, p_stream, p_manager);
        p_j2k.m_procedure_list = Some(procedure_list);
        if procedure_result.is_err() {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_pre_write_tile` (openjpeg/src/lib/openjp2/j2k.c:12829).
    pub fn pre_write_tile(
        &mut self,
        p_tile_index: u32,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        {
            let _ = p_stream;

            if p_tile_index != p_j2k.m_current_tile_number {
                p_manager.emit(
                    event::EventKind::Error,
                    "The given tile index does not match.",
                );
                return false;
            }

            p_manager.emit(event::EventKind::Info, "tile number");

            p_j2k.m_specific_param.m_encoder.m_current_tile_part_number = 0;
            let Some(l_nb_tile_parts) = p_j2k
                .m_cp
                .tcps_storage
                .get(p_tile_index as usize)
                .map(|tcp| tcp.m_nb_tile_parts)
            else {
                p_manager.emit(event::EventKind::Error, "Tile index out of range.");
                return false;
            };
            p_j2k
                .m_specific_param
                .m_encoder
                .m_current_poc_tile_part_number = 0;
            let current_tile_number = p_j2k.m_current_tile_number;
            let Some(p_tcd) = p_j2k.m_tcd_storage.as_deref_mut() else {
                p_manager.emit(
                    event::EventKind::Error,
                    "opj_start_compress() must succeed before writing tiles",
                );
                return false;
            };
            p_tcd.cur_totnum_tp = l_nb_tile_parts;
            opj_j2k_refresh_tcd_views(
                p_tcd,
                &raw mut p_j2k.m_cp,
                &mut p_j2k.m_private_image_storage,
                &mut p_j2k.m_tp,
            );

            if !p_tcd.init_encode_tile(current_tile_number, p_manager) {
                return false;
            }

            true
        }
    }
}

/// Give every component of the current encoder tile its sample buffer: either
/// the image component's own buffer (`reuse`, single-tile images, as in C) or
/// a freshly allocated one.
fn opj_j2k_prepare_tile_component_data(
    p_tcd: &mut tcd::opj_tcd,
    reuse: bool,
    p_manager: &mut dyn event::EventReporter,
) -> bool {
    // SAFETY: `p_tcd.image` is set by `opj_tcd::init` to the encoder's private
    // image (a separate Box owned by the codec), which outlives the tcd and is
    // not otherwise borrowed while this function runs.
    let Some(l_image) = (unsafe { p_tcd.image.as_mut() }) else {
        return false;
    };
    let Some(l_tile) = p_tcd
        .tcd_image_storage
        .as_deref_mut()
        .and_then(|tcd_image| tcd_image.tile_storage.as_deref_mut())
    else {
        return false;
    };
    let numcomps = l_image.numcomps as usize;
    if l_image.comps_storage.len() < numcomps || l_tile.comps.len() < numcomps {
        return false;
    }
    for (l_img_comp, l_tilec) in l_image.comps_storage[..numcomps]
        .iter_mut()
        .zip(&mut l_tile.comps[..numcomps])
    {
        if reuse {
            // The tile component works in place on the image component's
            // buffer through its raw `data` pointer, using the tile component
            // geometry, so the buffer must cover that whole area (and the
            // image component's declared w x h).
            let tile_area = (i64::from(l_tilec.x1) - i64::from(l_tilec.x0)).max(0) as u64
                * (i64::from(l_tilec.y1) - i64::from(l_tilec.y0)).max(0) as u64;
            let comp_area = u64::from(l_img_comp.w) * u64::from(l_img_comp.h);
            if (l_img_comp.data_storage.len() as u64) < tile_area.max(comp_area) {
                p_manager.emit(
                    event::EventKind::Error,
                    "Image component data is smaller than its dimensions.",
                );
                return false;
            }
            l_tilec.data = l_img_comp.data_storage.as_mut_ptr();
            l_tilec.owns_data = false;
        } else if !tcd::opj_alloc_tile_component_data(l_tilec) {
            p_manager.emit(
                event::EventKind::Error,
                "Error allocating tile component data.",
            );
            return false;
        }
    }
    true
}

/// Keep the quantization exponents within the 5 bits of Sqcd / SPqcd
/// (T.800 A.6.4, Table A.30: εb <= 31). Only components above 25 bits reach
/// beyond (εb = precision + gain for reversible coding). Reversible: the
/// excess goes into guard bits (Mb = G + εb - 1, Equation E-2, unchanged)
/// up to the 3-bit maximum of 7; streams whose coefficients still exceed Mb
/// are refused after tier-1 ("Not enough guard bits"). Irreversible: the
/// step size grows instead (Equation E-3), coarser quantization.
fn opj_j2k_fit_exponents(tccp: &mut opj_tccp) {
    let excess = tccp
        .stepsizes_storage
        .iter()
        .map(|s| s.expn - 31)
        .max()
        .unwrap_or(0);
    if excess <= 0 {
        return;
    }
    for s in tccp.stepsizes_storage.iter_mut() {
        s.expn = s.expn.min(31);
    }
    if tccp.qmfbid == 1 {
        tccp.numgbits = (tccp.numgbits + excess as u32).min(7);
    }
}

/// Original C function: `opj_get_tile_dimensions` (openjpeg/src/lib/openjp2/j2k.c:12856).
pub fn opj_get_tile_dimensions(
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
    // Width of the component on its own grid (the row pitch of its sample
    // buffer). C uses ceil((x1 - x0) / dx), which is one short when x0 is not
    // a multiple of dx, and then reads past the component buffer.
    let image_width = l_image.x1.div_ceil(l_img_comp.dx).wrapping_sub(offset_x);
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
///
/// Packs the current tile's samples from the encoder image into `p_data`
/// (native-endian 1/2/4-byte samples, component after component). Returns
/// false if the image component buffers or `p_data` are too small.
pub fn opj_j2k_get_tile_data(p_tcd: &mut tcd::opj_tcd, p_data: &mut [u8]) -> bool {
    // SAFETY: `p_tcd.image` is set by `opj_tcd::init` to the encoder's private
    // image, which outlives the tcd and is only read here.
    let Some(l_image) = (unsafe { p_tcd.image.as_ref() }) else {
        return false;
    };
    let Some(l_tile) = p_tcd
        .tcd_image_storage
        .as_deref()
        .and_then(|tcd_image| tcd_image.tile_storage.as_deref())
    else {
        return false;
    };
    let numcomps = l_image.numcomps as usize;
    if l_image.comps_storage.len() < numcomps || l_tile.comps.len() < numcomps {
        return false;
    }

    let mut out = 0usize;
    for (l_img_comp, l_tilec) in l_image.comps_storage[..numcomps]
        .iter()
        .zip(&l_tile.comps[..numcomps])
    {
        if l_img_comp.dx == 0 || l_img_comp.dy == 0 {
            return false;
        }
        let dimensions = opj_get_tile_dimensions(l_image, l_tilec, l_img_comp);
        let size_comp = dimensions.size_comp as usize;
        if !matches!(size_comp, 1 | 2 | 4) {
            continue;
        }
        let width = dimensions.width as usize;
        let height = dimensions.height as usize;
        if width == 0 || height == 0 {
            continue;
        }
        // Row pitch in the source image (`width + stride` in C).
        let pitch = dimensions.image_width as usize;
        let start = dimensions.tile_offset as usize;
        let src = &l_img_comp.data_storage;
        let src_end = (height - 1)
            .checked_mul(pitch)
            .and_then(|v| v.checked_add(start))
            .and_then(|v| v.checked_add(width));
        let dst_end = width
            .checked_mul(height)
            .and_then(|v| v.checked_mul(size_comp))
            .and_then(|v| v.checked_add(out));
        let (Some(src_end), Some(dst_end)) = (src_end, dst_end) else {
            return false;
        };
        if width > pitch || src_end > src.len() || dst_end > p_data.len() {
            return false;
        }

        let dst = &mut p_data[out..dst_end];
        let mut d = 0usize;
        for row in 0..height {
            let s = start + row * pitch;
            for &v in &src[s..s + width] {
                match size_comp {
                    1 => dst[d] = v as u8,
                    2 => dst[d..d + 2].copy_from_slice(&(v as i16).to_ne_bytes()),
                    _ => dst[d..d + 4].copy_from_slice(&v.to_ne_bytes()),
                }
                d += size_comp;
            }
        }
        out = dst_end;
    }
    true
}

/// Event sink for one attempt at writing a tile: kept so that the errors of an
/// attempt that is retried with a larger buffer are not reported.
#[derive(Default)]
struct TileAttemptEvents(Vec<(event::EventKind, String)>);

impl event::EventReporter for TileAttemptEvents {
    fn emit(&mut self, event_type: event::EventKind, msg: &str) {
        self.0.push((event_type, msg.to_owned()));
    }
}

impl TileAttemptEvents {
    fn forward(self, to: &mut dyn event::EventReporter, errors: bool) {
        for (kind, msg) in self.0 {
            if errors || kind != event::EventKind::Error {
                to.emit(kind, &msg);
            }
        }
    }
}

impl opj_j2k {
    /// Record that writing the current tile ran out of output buffer, when
    /// the tile has already been transformed and coded (a later tile-part,
    /// or a re-write), so that `post_write_tile` may retry with more room.
    fn note_out_of_space(&mut self) {
        let enc = &mut self.m_specific_param.m_encoder;
        if enc.m_current_tile_part_number > 0 || enc.m_tile_t2_only {
            enc.m_tile_out_of_space = true;
        }
    }

    /// Original C function: `opj_j2k_post_write_tile` (openjpeg/src/lib/openjp2/j2k.c:12978).
    ///
    /// The output buffer is sized as in C (`update_rates`), but that estimate
    /// is not an upper bound (low-precision noise, TERMALL, ROI): where C
    /// fails with "insufficient output buffer", the tile's packets are
    /// re-written into a buffer of twice the size, up to 64 times the
    /// estimate. Output where C succeeds is unchanged (same first attempt).
    pub fn post_write_tile(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_tile_size = p_j2k.m_specific_param.m_encoder.m_encoded_tile_size as usize;
        debug_assert!(
            p_j2k
                .m_specific_param
                .m_encoder
                .m_encoded_tile_data_storage
                .len()
                >= l_tile_size
        );
        let max_size = l_tile_size.saturating_mul(64).min(u32::MAX as usize);
        let tlm_offset = p_j2k.m_specific_param.m_encoder.m_tlm_sot_offsets_current;
        // Move the encoded-tile scratch buffer out of `p_j2k` so it can be passed
        // as a slice alongside `&mut p_j2k` to the tile-part writers without a
        // borrow conflict, then move it back. (This is why the C kept a raw pointer
        // aliasing the owned Vec; `mem::take` expresses the same thing safely.)
        let mut encoded_tile =
            std::mem::take(&mut p_j2k.m_specific_param.m_encoder.m_encoded_tile_data_storage);
        let mut size = l_tile_size;
        let ok = loop {
            p_j2k.m_specific_param.m_encoder.m_tile_out_of_space = false;
            let mut events = TileAttemptEvents::default();
            let ok = p_j2k.post_write_tile_body(&mut encoded_tile[..size], p_stream, &mut events);
            let retry =
                !ok && p_j2k.m_specific_param.m_encoder.m_tile_out_of_space && size < max_size;
            let new_size = size.saturating_mul(2).min(max_size);
            if retry
                && (encoded_tile.len() >= new_size
                    || encoded_tile
                        .try_reserve_exact(new_size - encoded_tile.len())
                        .is_ok())
            {
                events.forward(p_manager, false);
                if encoded_tile.len() < new_size {
                    encoded_tile.resize(new_size, 0);
                }
                size = new_size;
                // Undo the partial attempt (nothing reached the stream).
                let enc = &mut p_j2k.m_specific_param.m_encoder;
                enc.m_current_tile_part_number = 0;
                enc.m_current_poc_tile_part_number = 0;
                enc.m_tlm_sot_offsets_current = tlm_offset;
                enc.m_tile_t2_only = true;
                continue;
            }
            events.forward(p_manager, true);
            break ok;
        };
        p_j2k.m_specific_param.m_encoder.m_tile_t2_only = false;
        p_j2k.m_specific_param.m_encoder.m_tile_out_of_space = false;
        p_j2k.m_specific_param.m_encoder.m_encoded_tile_data_storage = encoded_tile;
        ok
    }
}

impl opj_j2k {
    /// Body of [`opj_j2k_post_write_tile`], with the encoded-tile buffer passed
    /// explicitly so it no longer has to alias `p_j2k` through a raw pointer.
    fn post_write_tile_body(
        &mut self,
        encoded_tile: &mut [u8],
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let l_tile_size = encoded_tile.len();
        let mut l_available_data = l_tile_size;

        let mut l_nb_bytes_written =
            match p_j2k.write_first_tile_part(encoded_tile, p_stream, p_manager) {
                Ok(bytes_written) => bytes_written,
                Err(_) => return false,
            } as usize;
        l_available_data = l_available_data.wrapping_sub(l_nb_bytes_written);

        l_nb_bytes_written = match p_j2k.write_all_tile_parts(
            &mut encoded_tile[l_nb_bytes_written..],
            p_stream,
            p_manager,
        ) {
            Ok(bytes_written) => bytes_written,
            Err(_) => return false,
        } as usize;

        l_available_data = l_available_data.wrapping_sub(l_nb_bytes_written);
        l_nb_bytes_written = l_tile_size - l_available_data;

        // Some POC / tile-part combinations make the packet iterator emit a
        // packet more than once (C writes such streams, or overflows its
        // buffer); a conformant stream holds each packet at most once.
        let written = p_j2k
            .m_tcd_storage
            .as_deref()
            .and_then(|tcd| tcd.tcd_image_storage.as_deref())
            .and_then(|img| img.tile_storage.as_deref())
            .map_or(0, |tile| tile.packno);
        if let Some(image) = p_j2k.m_private_image_storage.as_deref() {
            let expected =
                pi::opj_get_encoding_packet_count(image, &p_j2k.m_cp, p_j2k.m_current_tile_number);
            if written > expected {
                p_manager.emit(
                    event::EventKind::Error,
                    "Packets written more than once; unsupported POC / tile-part combination",
                );
                return false;
            }
        }

        if p_stream
            .write_all(&encoded_tile[..l_nb_bytes_written])
            .is_err()
        {
            return false;
        }

        p_j2k.m_current_tile_number = p_j2k.m_current_tile_number.wrapping_add(1);

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_end_compress` (openjpeg/src/lib/openjp2/j2k.c:13022).
    pub fn setup_end_compress(&mut self) {
        let p_j2k = self;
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_encoding_validation` (openjpeg/src/lib/openjp2/j2k.c:13057).
    pub fn setup_encoding_validation(&mut self) {
        let p_j2k = self;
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_setup_header_writing` (openjpeg/src/lib/openjp2/j2k.c:13082).
    pub fn setup_header_writing(&mut self) {
        let p_j2k = self;
        p_j2k.m_procedure_list.as_mut().unwrap().add(J2kInitInfo);
        p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteSoc);
        p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteSiz);
        // HTJ2K codestreams carry a CAP marker right after SIZ (T.814 A.3).
        if (p_j2k.m_cp.rsiz & OPJ_PROFILE_PART15) != 0 {
            p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteCap);
        }
        if p_j2k.m_cp.p2enc.is_some() {
            // T.801: COD / COC / QCD / QCC with Part 2 fields, ATK, DFS, ADS.
            p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWritePart2Main);
        } else {
            p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteCod);
            p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteQcd);
            p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteAllCoc);
            p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteAllQcc);
        }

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

        if !p_j2k.m_cp.comment_storage.is_empty() {
            p_j2k.m_procedure_list.as_mut().unwrap().add(J2kWriteCom);
        }

        if (p_j2k.m_cp.rsiz & (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT))
            == (OPJ_PROFILE_PART2 | OPJ_EXTENSION_MCT)
            && p_j2k.m_cp.p2enc.is_none()
        {
            p_j2k
                .m_procedure_list
                .as_mut()
                .unwrap()
                .add(J2kWriteMctDataGroup);
        }

        if p_j2k.cstr_index_storage.is_some() {
            p_j2k
                .m_procedure_list
                .as_mut()
                .unwrap()
                .add(J2kGetEndHeader);
        }

        p_j2k.m_procedure_list.as_mut().unwrap().add(J2kCreateTcd);
        p_j2k.m_procedure_list.as_mut().unwrap().add(J2kUpdateRates);
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_first_tile_part` (openjpeg/src/lib/openjp2/j2k.c:13173).
    pub fn write_first_tile_part(
        &mut self,
        p_data: &mut [u8],
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, J2kTilePartError> {
        let p_j2k = self;
        {
            let mut l_nb_bytes_written = 0u32;
            let mut data_offset = 0usize;

            p_j2k.m_tcd_storage.as_deref_mut().unwrap().cur_pino = 0;
            p_j2k
                .m_specific_param
                .m_encoder
                .m_current_poc_tile_part_number = 0;

            let mut l_current_nb_bytes_written = 0u32;
            if !p_j2k.write_sot(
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
                let Some(l_tcp) = p_j2k
                    .m_cp
                    .tcps_storage
                    .get(p_j2k.m_current_tile_number as usize)
                else {
                    return Err(J2kTilePartError::SotWriteFailed);
                };
                if l_tcp.poc {
                    l_current_nb_bytes_written =
                        p_j2k.write_poc_in_memory(&mut p_data[data_offset..]);
                    l_nb_bytes_written =
                        l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
                    data_offset += l_current_nb_bytes_written as usize;
                }
            }
            if p_j2k.m_cp.p2enc.is_some() {
                // T.801: tile-part COC markers naming the ADS marker.
                let numcomps = p_j2k.m_private_image_storage.as_deref().map_or(0, |i| i.numcomps as usize);
                let bytes = crate::p2enc::tile_header(&p_j2k.m_cp, p_j2k.m_current_tile_number as usize, numcomps)
                    .map_err(|_| J2kTilePartError::SotWriteFailed)?;
                let dst = p_data
                    .get_mut(data_offset..data_offset + bytes.len())
                    .ok_or(J2kTilePartError::SotWriteFailed)?;
                dst.copy_from_slice(&bytes);
                l_nb_bytes_written = l_nb_bytes_written.wrapping_add(bytes.len() as u32);
                data_offset += bytes.len();
            }

            let mut tcd_storage = p_j2k.m_tcd_storage.take().unwrap();
            let write_sod_result = p_j2k.write_sod(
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
                p_j2k.update_tlm(l_nb_bytes_written);
            }

            Ok(l_nb_bytes_written)
        }
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_all_tile_parts` (openjpeg/src/lib/openjp2/j2k.c:13258).
    pub fn write_all_tile_parts(
        &mut self,
        p_data: &mut [u8],
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, J2kTilePartError> {
        let p_j2k = self;
        {
            let Some(l_numpocs) = p_j2k
                .m_cp
                .tcps_storage
                .get(p_j2k.m_current_tile_number as usize)
                .map(|tcp| tcp.numpocs)
            else {
                return Err(J2kTilePartError::SotWriteFailed);
            };
            let mut l_nb_bytes_written = 0u32;
            let mut data_offset = 0usize;

            let mut tot_num_tp =
                opj_j2k_get_num_tp(&mut p_j2k.m_cp, 0, p_j2k.m_current_tile_number);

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

                if !p_j2k.write_sot(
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
                let write_sod_result = p_j2k.write_sod(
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
                    p_j2k.update_tlm(l_part_tile_size);
                }

                p_j2k.m_specific_param.m_encoder.m_current_tile_part_number = p_j2k
                    .m_specific_param
                    .m_encoder
                    .m_current_tile_part_number
                    .wrapping_add(1);
                tilepartno = tilepartno.wrapping_add(1);
            }

            let mut pino = 1u32;
            while pino <= l_numpocs {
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

                    if !p_j2k.write_sot(
                        &mut p_data[data_offset..],
                        &mut l_current_nb_bytes_written,
                        p_stream,
                        p_manager,
                    ) {
                        return Err(J2kTilePartError::SotWriteFailed);
                    }

                    l_nb_bytes_written =
                        l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
                    data_offset += l_current_nb_bytes_written as usize;
                    l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

                    let mut tcd_storage = p_j2k.m_tcd_storage.take().unwrap();
                    let write_sod_result = p_j2k.write_sod(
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

                    l_nb_bytes_written =
                        l_nb_bytes_written.wrapping_add(l_current_nb_bytes_written);
                    data_offset += l_current_nb_bytes_written as usize;
                    l_part_tile_size = l_part_tile_size.wrapping_add(l_current_nb_bytes_written);

                    cio::opj_write_bytes_be_buf(
                        &mut p_data[l_begin_data + 6..],
                        l_part_tile_size,
                        4,
                    );

                    if p_j2k.m_specific_param.m_encoder.m_tlm {
                        p_j2k.update_tlm(l_part_tile_size);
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
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_updated_tlm` (openjpeg/src/lib/openjp2/j2k.c:13380).
    pub fn write_updated_tlm(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let size_per_tile_part = if p_j2k.m_specific_param.m_encoder.m_ttlmi_is_byte {
            5usize
        } else {
            6usize
        };
        let l_tlm_size =
            size_per_tile_part * p_j2k.m_specific_param.m_encoder.m_total_tile_parts as usize;
        let l_tlm_position = 6 + p_j2k.m_specific_param.m_encoder.m_tlm_start;
        let l_current_position = p_stream.stream_position().unwrap_or(0) as i64;

        if p_stream
            .seek(SeekFrom::Start((l_tlm_position) as u64))
            .is_err()
        {
            return false;
        }

        if p_stream
            .write_all(&p_j2k.m_specific_param.m_encoder.m_tlm_sot_offsets_storage[..l_tlm_size])
            .is_err()
        {
            return false;
        }

        if p_stream
            .seek(SeekFrom::Start((l_current_position) as u64))
            .is_err()
        {
            return false;
        }

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_init_info` (openjpeg/src/lib/openjp2/j2k.c:13473).
    pub fn init_info(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let _ = p_stream;

        let Some(image) = p_j2k.m_private_image_storage.as_deref() else {
            return false;
        };
        if !opj_j2k_calculate_tp(
            &mut p_j2k.m_cp,
            &mut p_j2k.m_specific_param.m_encoder.m_total_tile_parts,
            image,
        ) {
            p_manager.emit(
                event::EventKind::Error,
                "Invalid number of tile-parts per tile (must be in [1, 255]); check POC and tile-part settings",
            );
            return false;
        }
        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_create_tcd` (openjpeg/src/lib/openjp2/j2k.c:13538).
    pub fn create_tcd(
        &mut self,
        p_stream: &mut dyn cio::CodecStream,
        _p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        let _ = p_stream;
        let opj_j2k {
            m_tcd_storage,
            m_private_image_storage,
            m_cp,
            m_tp,
            ..
        } = p_j2k;

        *m_tcd_storage = Some(tcd::opj_tcd::create(false));

        m_tcd_storage.as_deref_mut().unwrap().init(
            m_private_image_storage.as_deref_mut().unwrap(),
            m_cp,
            m_tp.as_deref_mut(),
        );

        true
    }
}

impl opj_j2k {
    /// Original C function: `opj_j2k_write_tile` (openjpeg/src/lib/openjp2/j2k.c:13567).
    pub fn write_tile(
        &mut self,
        p_tile_index: u32,
        p_data: &[u8],
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        if !self.enter_encoder_phase(&[EncoderPhase::Started, EncoderPhase::TilesWritten], "opj_write_tile()", p_manager) {
            return false;
        }
        let ok = self.write_tile_impl(p_tile_index, p_data, p_stream, p_manager);
        if ok {
            self.m_specific_param.m_encoder.m_phase = EncoderPhase::TilesWritten;
        }
        ok
    }

    fn write_tile_impl(
        &mut self,
        p_tile_index: u32,
        p_data: &[u8],
        p_stream: &mut dyn cio::CodecStream,
        p_manager: &mut dyn event::EventReporter,
    ) -> bool {
        let p_j2k = self;
        {
            if !p_j2k.pre_write_tile(p_tile_index, p_stream, p_manager) {
                p_manager.emit(
                    event::EventKind::Error,
                    "Error while opj_j2k_pre_write_tile with tile index",
                );
                return false;
            }

            let Some(p_tcd) = p_j2k.m_tcd_storage.as_deref_mut() else {
                return false;
            };
            opj_j2k_refresh_tcd_views(
                p_tcd,
                &raw mut p_j2k.m_cp,
                &mut p_j2k.m_private_image_storage,
                &mut p_j2k.m_tp,
            );
            if p_tcd.wide_encode_needed() {
                p_manager.emit(
                    event::EventKind::Error,
                    "Tile-by-tile encoding is not supported for components wider than the 32-bit pipeline holds",
                );
                return false;
            }
            if !opj_j2k_prepare_tile_component_data(p_tcd, false, p_manager) {
                return false;
            }

            if p_tcd.copy_tile_data(p_data).is_err() {
                p_manager.emit(
                    event::EventKind::Error,
                    "Size mismatch between tile data and sent data.",
                );
                return false;
            }

            if !p_j2k.post_write_tile(p_stream, p_manager) {
                p_manager.emit(
                    event::EventKind::Error,
                    "Error while opj_j2k_post_write_tile with tile index",
                );
                return false;
            }

            true
        }
    }
}

#[cfg(test)]
mod hardening_tests {
    //! Small regression tests for malformed-input and bad-parameter handling.
    //! Inputs are tiny so the module also runs quickly under Miri.
    use super::*;
    use crate::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent};

    fn gray_image(w: u32, h: u32) -> Image {
        let data = (0..w * h).map(|i| ((i * 37) % 256) as i32).collect();
        let comp = ImageComponent::new(w, h, 8, false, data).unwrap();
        Image::new(w, h, ColorSpace::Greyscale, vec![comp]).unwrap()
    }

    fn small_codestream() -> Vec<u8> {
        Encoder::new()
            .resolutions(2)
            .encode(&gray_image(8, 8))
            .unwrap()
    }

    fn decode(data: &[u8]) -> Result<Image, crate::Error> {
        Decoder::new().format(Format::J2k).decode(data)
    }

    /// Byte offset of the first occurrence of a 2-byte marker.
    fn find_marker(data: &[u8], marker: u16) -> usize {
        let m = marker.to_be_bytes();
        data.windows(2).position(|w| w == m).unwrap()
    }

    fn segment(marker: u16, body: &[u8]) -> Vec<u8> {
        let mut v = marker.to_be_bytes().to_vec();
        v.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn truncated_codestreams_do_not_panic() {
        let data = small_codestream();
        assert!(decode(&data).is_ok());
        for len in (0..data.len()).step_by(5) {
            let _ = decode(&data[..len]);
        }
    }

    #[test]
    fn siz_with_zero_components_is_rejected() {
        let mut data = small_codestream();
        let siz = find_marker(&data, 0xff51);
        // Lsiz = 38 + 3 * Csiz; rewrite to Csiz = 0 and drop the component.
        data[siz + 2..siz + 4].copy_from_slice(&38u16.to_be_bytes());
        data[siz + 38..siz + 40].copy_from_slice(&0u16.to_be_bytes());
        data.drain(siz + 40..siz + 43);
        assert!(decode(&data).is_err());
    }

    #[test]
    fn huge_tile_grid_is_rejected_without_allocating() {
        let mut data = small_codestream();
        let siz = find_marker(&data, 0xff51);
        // Xsiz = Ysiz = 0x7fffffff with 1x1 tiles: 2^62 tiles.
        data[siz + 6..siz + 10].copy_from_slice(&0x7fff_ffffu32.to_be_bytes());
        data[siz + 10..siz + 14].copy_from_slice(&0x7fff_ffffu32.to_be_bytes());
        data[siz + 22..siz + 26].copy_from_slice(&1u32.to_be_bytes());
        data[siz + 26..siz + 30].copy_from_slice(&1u32.to_be_bytes());
        assert!(decode(&data).is_err());
    }

    #[test]
    fn short_scalar_qcd_is_rejected() {
        let data = small_codestream();
        let qcd = find_marker(&data, 0xff5c);
        let qcd_len = u16::from_be_bytes([data[qcd + 2], data[qcd + 3]]) as usize;
        // Replace QCD with a scalar-derived QCD that lacks its step size.
        let mut bad = data[..qcd].to_vec();
        bad.extend_from_slice(&segment(0xff5c, &[0x41]));
        bad.extend_from_slice(&data[qcd + 2 + qcd_len..]);
        assert!(decode(&bad).is_err());
    }

    #[test]
    fn mct_markers_are_validated() {
        let data = small_codestream();
        let sot = find_marker(&data, 0xff90);
        // Offset array (index 2, type offset, int32) for the single component.
        let mut mct = vec![0, 0];
        mct.extend_from_slice(&(2u16 | (2 << 8) | (1 << 10)).to_be_bytes());
        mct.extend_from_slice(&[0, 0]);
        mct.extend_from_slice(&128i32.to_be_bytes());
        let mct = segment(0xff74, &mct);
        let mcc = |offset_index: u8| {
            let mut body = vec![0, 0, 1, 0, 0, 0, 1, 1, 0, 1, 0, 0, 1, 0];
            body.extend_from_slice(&[0x01, offset_index, 0]);
            segment(0xff75, &body)
        };
        let mco = segment(0xff77, &[1, 1]);

        // A Part 2 codestream with the MCT capability, array-based MCT in
        // COD and a CBD for the single output component (T.801 A.2, A.3.6).
        let cod = find_marker(&data, 0xff52);
        let cbd = segment(0xff78, &[0, 1, 7]);
        let build = |mcc_seg: Vec<u8>| {
            let mut v = data[..sot].to_vec();
            v[6..8].copy_from_slice(&0x8100u16.to_be_bytes());
            v[cod + 8] = 2;
            v.extend_from_slice(&cbd);
            v.extend_from_slice(&mct);
            v.extend_from_slice(&mcc_seg);
            v.extend_from_slice(&mco);
            v.extend_from_slice(&data[sot..]);
            v
        };
        // Valid records: same output as without them (offset == DC shift).
        let good = decode(&build(mcc(2))).unwrap();
        assert_eq!(good.components[0].data, decode(&data).unwrap().components[0].data);
        // MCC referencing a non-existent MCT record.
        assert!(decode(&build(mcc(9))).is_err());
        // Truncated MCC.
        assert!(decode(&build(segment(0xff75, &[0, 0, 1, 0, 0, 0, 1]))).is_err());
    }

    #[test]
    fn oversized_psot_does_not_drive_allocation() {
        let mut data = small_codestream();
        let sot = find_marker(&data, 0xff90);
        data[sot + 6..sot + 10].copy_from_slice(&0xffff_fff0u32.to_be_bytes());
        // Strict mode (the default) rejects the inconsistent Psot.
        assert!(decode(&data).is_err());
    }

    #[test]
    fn index_queries_on_fresh_codecs_do_not_panic() {
        let mut enc = opj_j2k::create_compress();
        let index = j2k_get_cstr_index(&mut enc);
        assert_eq!(index.nb_of_tiles, 0);
        let mut dec = opj_j2k::create_decompress().unwrap();
        let info = j2k_get_cstr_info(&mut dec);
        assert_eq!(info.nbcomps, 0);
    }

    fn encode_raw(
        w: u32,
        h: u32,
        tweak: impl FnOnce(&mut openjpeg::opj_cparameters),
    ) -> Result<Vec<u8>, openjpeg::OpenJpegError> {
        let parm = openjpeg::opj_image_comptparm {
            dx: 1,
            dy: 1,
            w,
            h,
            x0: 0,
            y0: 0,
            prec: 8,
            bpp: 8,
            sgnd: 0,
        };
        let mut img = image::opj_image_create(&[parm], openjpeg::opj_color_space::Gray).unwrap();
        img.x1 = w;
        img.y1 = h;
        img.comps_storage[0].data_storage = (0..w * h).map(|i| ((i * 37) % 256) as i32).collect();
        let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k)?;
        let mut params = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut params);
        params.numresolution = 2;
        tweak(&mut params);
        openjpeg::opj_setup_encoder(&mut codec, &mut params, &img)?;
        let mut stream = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut stream)?;
        openjpeg::opj_encode(&mut codec, &mut stream)?;
        openjpeg::opj_end_compress(&mut codec, &mut stream)?;
        Ok(stream.into_inner())
    }

    #[test]
    fn tiled_encode_roundtrips() {
        let data = encode_raw(12, 10, |p| {
            p.tile_size_on = true;
            p.cp_tdx = 8;
            p.cp_tdy = 8;
        })
        .unwrap();
        let decoded = decode(&data).unwrap();
        let expected: Vec<i32> = (0..120u32).map(|i| ((i * 37) % 256) as i32).collect();
        assert_eq!(decoded.components[0].data, expected);
    }

    #[test]
    fn invalid_encoder_parameters_are_rejected() {
        assert!(encode_raw(8, 8, |p| p.tcp_numlayers = 101).is_err());
        assert!(encode_raw(8, 8, |p| p.tcp_numlayers = -1).is_err());
        assert!(encode_raw(8, 8, |p| p.numpocs = 33).is_err());
        assert!(encode_raw(8, 8, |p| {
            p.csty = 1;
            p.res_spec = 0;
        })
        .is_err());
        assert!(encode_raw(8, 8, |p| p.mct_data_storage = vec![0; 3]).is_err());
        assert!(encode_raw(8, 8, |p| {
            p.tile_size_on = true;
            p.cp_tdx = 0;
            p.cp_tdy = 4;
        })
        .is_err());
    }

    fn raw_gray(w: u32, h: u32, prec: u32, ncomp: usize) -> Box<openjpeg::opj_image> {
        let parm = openjpeg::opj_image_comptparm {
            dx: 1,
            dy: 1,
            w,
            h,
            x0: 0,
            y0: 0,
            prec,
            bpp: prec,
            sgnd: 0,
        };
        let parms = vec![parm; ncomp];
        let mut img = image::opj_image_create(&parms, openjpeg::opj_color_space::Gray).unwrap();
        img.x1 = w;
        img.y1 = h;
        for c in &mut img.comps_storage {
            c.data_storage = vec![1; (w * h) as usize];
        }
        img
    }

    fn setup(img: &openjpeg::opj_image) -> Box<openjpeg::opj_codec_private> {
        let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k).unwrap();
        let mut p = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut p);
        p.numresolution = 2;
        openjpeg::opj_setup_encoder(&mut codec, &mut p, img).unwrap();
        codec
    }

    #[test]
    fn encoder_api_misuse_is_rejected() {
        let mut s = std::io::Cursor::new(Vec::<u8>::new());
        // start_compress / write_tile without a successful setup_encoder.
        let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k).unwrap();
        let mut img = raw_gray(8, 8, 8, 1);
        assert!(openjpeg::opj_start_compress(&mut codec, &mut img, &mut s).is_err());
        assert!(openjpeg::opj_write_tile(&mut codec, 0, &[0; 64], &mut s).is_err());

        // start_compress with an image other than the one given to setup.
        let mut codec = setup(&raw_gray(8, 8, 8, 1));
        let mut other = raw_gray(16, 16, 16, 3);
        assert!(openjpeg::opj_start_compress(&mut codec, &mut other, &mut s).is_err());

        // write_tile past the last tile.
        let mut img = raw_gray(8, 8, 8, 1);
        let mut codec = setup(&img);
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut s).unwrap();
        openjpeg::opj_write_tile(&mut codec, 0, &[0; 64], &mut s).unwrap();
        assert!(openjpeg::opj_write_tile(&mut codec, 1, &[0; 64], &mut s).is_err());

        // Single-tile encode reuses the component buffer in place: it must
        // cover the tile even when the component's w/h understate it.
        let mut img = raw_gray(4, 4, 8, 1);
        img.x1 = 16;
        img.y1 = 16;
        let mut codec = setup(&img);
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut s).unwrap();
        assert!(openjpeg::opj_encode(&mut codec, &mut s).is_err());
    }

    #[test]
    fn encoder_phase_order_is_enforced() {
        let reference = encode_raw(8, 8, |_| {}).unwrap();
        let fresh = || {
            let img = raw_gray(8, 8, 8, 1);
            let codec = setup(&img);
            (img, codec, std::io::Cursor::new(Vec::<u8>::new()))
        };

        // start_compress twice.
        let (mut img, mut codec, mut s) = fresh();
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut s).unwrap();
        assert!(openjpeg::opj_start_compress(&mut codec, &mut img, &mut s).is_err());

        // encode / end_compress before start_compress.
        let (_img, mut codec, mut s) = fresh();
        assert!(openjpeg::opj_encode(&mut codec, &mut s).is_err());
        assert!(openjpeg::opj_end_compress(&mut codec, &mut s).is_err());

        // end_compress without an encode.
        let (mut img, mut codec, mut s) = fresh();
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut s).unwrap();
        assert!(openjpeg::opj_end_compress(&mut codec, &mut s).is_err());

        // A second encode is rejected without disturbing the first one; a
        // second end_compress is rejected too.
        let (_, mut codec, mut s) = fresh();
        let mut img = raw_gray(8, 8, 8, 1);
        img.comps_storage[0].data_storage = (0..64u32).map(|i| ((i * 37) % 256) as i32).collect();
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut s).unwrap();
        openjpeg::opj_encode(&mut codec, &mut s).unwrap();
        assert!(openjpeg::opj_encode(&mut codec, &mut s).is_err());
        assert!(openjpeg::opj_write_tile(&mut codec, 0, &[0; 64], &mut s).is_err());
        openjpeg::opj_end_compress(&mut codec, &mut s).unwrap();
        assert!(openjpeg::opj_end_compress(&mut codec, &mut s).is_err());
        assert_eq!(s.into_inner(), reference);

        // A failed step leaves the codec unusable until a new setup.
        let mut img = raw_gray(4, 4, 8, 1);
        img.x1 = 16;
        img.y1 = 16;
        let mut codec = setup(&img);
        let mut s = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut s).unwrap();
        assert!(openjpeg::opj_encode(&mut codec, &mut s).is_err());
        assert!(openjpeg::opj_end_compress(&mut codec, &mut s).is_err());
    }

    #[test]
    fn empty_poc_tile_part_count_is_rejected() {
        // A POC whose component range is empty yields zero tile-parts when
        // splitting on components.
        assert!(encode_raw(8, 8, |p| {
            p.numpocs = 1;
            p.poc[0].tile = 1;
            p.poc[0].resno1 = 2;
            p.poc[0].compno0 = 0;
            p.poc[0].compno1 = 0;
            p.poc[0].layno1 = 1;
            p.poc[0].prg1 = openjpeg::opj_prog_order::Cprl;
            p.prog_order = openjpeg::opj_prog_order::Cprl;
            p.tp_on = 1;
            p.tp_flag = b'C' as i8;
        })
        .is_err());
    }

    #[test]
    fn huge_nominal_tile_does_not_size_scratch_from_tile() {
        // One 2^30 x 2^30 tile around an 8x8 image: the encoded-tile scratch
        // must follow the image, not the nominal tile (was a 4 GiB buffer).
        let data = encode_raw(8, 8, |p| {
            p.tile_size_on = true;
            p.cp_tdx = 1 << 30;
            p.cp_tdy = 1 << 30;
        })
        .unwrap();
        assert_eq!(decode(&data).unwrap().components[0].data.len(), 64);
    }

    #[test]
    fn roi_with_code_block_styles_roundtrips() {
        // T.800 D.6: the bypass starts with the fifth bit-plane coded in the
        // code-block, i.e. at `roishift + numbps - 4` in the decoder (C uses
        // `numbps - 4` and misdecodes these streams). Also through the deep
        // (i64) tier-1 decoder (shifts of 23 and more).
        let expect: Vec<i32> = (0..64 * 64).map(|i| (i * 37) % 256).collect();
        for shift in [10, 23, 50] {
            for mode in [0, 1, 1 | 4, 1 | 16, 2, 4, 8, 32, 63] {
                let data = encode_raw(64, 64, |p| {
                    p.roi_compno = 0;
                    p.roi_shift = shift;
                    p.mode = mode;
                })
                .unwrap();
                assert_eq!(
                    decode(&data).unwrap().components[0].data,
                    expect,
                    "shift {shift} mode {mode}"
                );
            }
        }
    }

    #[test]
    fn roi_shift_beyond_32_bit_planes_roundtrips() {
        // 8-bit samples code into at least 8 bit-planes: a shift of 23 needs
        // 31 or more, which C (and the 32-bit tier-1 decoder) cannot decode;
        // the deep decoder does, as for shifts beyond 62 planes (the whole
        // component is ROI here, so it stays exact).
        for shift in [23, 40, 54, 60, 100, 255] {
            let data = encode_raw(16, 16, |p| {
                p.roi_compno = 0;
                p.roi_shift = shift;
            })
            .unwrap();
            let expect: Vec<i32> = (0..16 * 16).map(|i| (i * 37) % 256).collect();
            assert_eq!(decode(&data).unwrap().components[0].data, expect, "shift {shift}");
        }
        let data = encode_raw(16, 16, |p| {
            p.roi_compno = 0;
            p.roi_shift = 10;
        })
        .unwrap();
        let expect: Vec<i32> = (0..16 * 16).map(|i| (i * 37) % 256).collect();
        assert_eq!(decode(&data).unwrap().components[0].data, expect);
    }

    #[test]
    fn poc_with_tile_parts_leaves_spare_tile_parts_empty() {
        // Second POC starts at resolution 1: C counts resE (3) tile-parts for
        // it, one more than it steps through, and writes packets twice in the
        // spare one (buffer overflow in C).
        let data = encode_raw(32, 32, |p| {
            p.numresolution = 3;
            p.tp_on = 1;
            p.tp_flag = b'R' as i8;
            p.numpocs = 2;
            for (poc, (r0, r1, prg)) in p.poc.iter_mut().zip([
                (0, 1, openjpeg::opj_prog_order::Rpcl),
                (1, 3, openjpeg::opj_prog_order::Lrcp),
            ]) {
                poc.tile = 1;
                poc.resno0 = r0;
                poc.resno1 = r1;
                poc.compno0 = 0;
                poc.compno1 = 1;
                poc.layno1 = 1;
                poc.prg1 = prg;
            }
        })
        .unwrap();
        let expect: Vec<i32> = (0..32 * 32).map(|i| (i * 37) % 256).collect();
        assert_eq!(decode(&data).unwrap().components[0].data, expect);
    }

    #[test]
    fn exhausted_position_split_writes_no_packet_twice() {
        // RPCL POC split per component: its position windows end past the
        // tile, and the spare tile-parts C counts restarted the component
        // level and repeated the last packets.
        let (w, h) = (35u32, 35u32);
        let parm = openjpeg::opj_image_comptparm {
            dx: 1,
            dy: 1,
            w,
            h,
            prec: 8,
            ..Default::default()
        };
        let mut img =
            image::opj_image_create(&[parm, parm], openjpeg::opj_color_space::Gray).unwrap();
        img.x1 = w;
        img.y1 = h;
        for (c, comp) in img.comps_storage.iter_mut().enumerate() {
            comp.data_storage = (0..w * h).map(|i| ((i * 37 + c as u32) % 256) as i32).collect();
        }
        let expect: Vec<Vec<i32>> =
            img.comps_storage.iter().map(|c| c.data_storage.to_vec()).collect();
        let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k).unwrap();
        let mut p = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut p);
        p.numresolution = 5;
        p.tp_on = 1;
        p.tp_flag = b'C' as i8;
        p.numpocs = 2;
        for (poc, (r0, r1, prg)) in p.poc.iter_mut().zip([
            (0, 1, openjpeg::opj_prog_order::Rlcp),
            (1, 5, openjpeg::opj_prog_order::Rpcl),
        ]) {
            poc.tile = 1;
            poc.resno0 = r0;
            poc.resno1 = r1;
            poc.compno1 = 2;
            poc.layno1 = 1;
            poc.prg1 = prg;
        }
        openjpeg::opj_setup_encoder(&mut codec, &mut p, &img).unwrap();
        let mut stream = std::io::Cursor::new(Vec::<u8>::new());
        openjpeg::opj_start_compress(&mut codec, &mut img, &mut stream).unwrap();
        openjpeg::opj_encode(&mut codec, &mut stream).unwrap();
        openjpeg::opj_end_compress(&mut codec, &mut stream).unwrap();
        let out = decode(&stream.into_inner()).unwrap();
        for (c, e) in out.components.iter().zip(&expect) {
            assert_eq!(&c.data.as_i32().unwrap()[..], &e[..]);
        }
    }

    #[test]
    fn precision_up_to_38_bits_is_accepted() {
        let setup = |prec: u32, numres: i32| {
            let parm = openjpeg::opj_image_comptparm {
                dx: 1,
                dy: 1,
                w: 8,
                h: 8,
                prec,
                ..Default::default()
            };
            let mut img =
                image::opj_image_create(&[parm], openjpeg::opj_color_space::Gray).unwrap();
            img.x1 = 8;
            img.y1 = 8;
            let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k).unwrap();
            let mut params = openjpeg::opj_cparameters::default();
            openjpeg::opj_set_default_encoder_parameters(&mut params);
            params.numresolution = numres;
            openjpeg::opj_setup_encoder(&mut codec, &mut params, &img).is_ok()
        };
        // Beyond 24 bits the wide pipeline encodes (T.800 Table A.11: up
        // to 38 bits).
        assert!(setup(24, 2));
        assert!(setup(25, 1));
        assert!(setup(25, 2));
        assert!(setup(38, 6));
        assert!(!setup(39, 1));
    }

    #[test]
    fn pocs_listed_for_another_tile_first_go_to_their_own_tile() {
        // C gives tile 1 the first two POCs of the list (one belongs to tile
        // 2), so tile 1 repeats resolution 0 and misses resolution 1.
        let data = encode_raw(32, 16, |p| {
            p.tile_size_on = true;
            p.cp_tdx = 16;
            p.cp_tdy = 16;
            p.numpocs = 3;
            for (poc, (tile, r0, r1)) in p.poc.iter_mut().zip([(2, 0, 2), (1, 0, 1), (1, 1, 2)]) {
                poc.tile = tile;
                poc.resno0 = r0;
                poc.resno1 = r1;
                poc.compno1 = 1;
                poc.layno1 = 1;
                poc.prg1 = openjpeg::opj_prog_order::Rlcp;
            }
        })
        .unwrap();
        let expect: Vec<i32> = (0..32 * 16).map(|i| (i * 37) % 256).collect();
        assert_eq!(decode(&data).unwrap().components[0].data, expect);
    }

    #[test]
    fn too_few_guard_bits_is_an_error() {
        let noise = || {
            let mut st = 2_654_435_762u32;
            (0..256u32)
                .map(|i| {
                    st ^= st << 13;
                    st ^= st >> 17;
                    st ^= st << 5;
                    let (x, y) = (i % 16, i / 16);
                    ((x * x + 3 * y * y + x * y + (st & 255)) & 255) as i32
                })
                .collect::<Vec<i32>>()
        };
        // Noisy 8-bit data: the 5/3 high-pass bands need more bit-planes than
        // Mb with zero guard bits; the zero bit-plane count would be negative
        // (C writes a stream that does not decode to the input).
        let encode = |guard: &str| {
            let parm = openjpeg::opj_image_comptparm {
                dx: 1,
                dy: 1,
                w: 16,
                h: 16,
                prec: 8,
                ..Default::default()
            };
            let mut img =
                image::opj_image_create(&[parm], openjpeg::opj_color_space::Gray).unwrap();
            img.x1 = 16;
            img.y1 = 16;
            img.comps_storage[0].data_storage = noise();
            let mut codec = openjpeg::opj_create_compress(openjpeg::CodecFormat::J2k)?;
            let mut params = openjpeg::opj_cparameters::default();
            openjpeg::opj_set_default_encoder_parameters(&mut params);
            params.numresolution = 3;
            openjpeg::opj_setup_encoder(&mut codec, &mut params, &img)?;
            openjpeg::opj_encoder_set_extra_options(&mut codec, &[guard])?;
            let mut stream = std::io::Cursor::new(Vec::<u8>::new());
            openjpeg::opj_start_compress(&mut codec, &mut img, &mut stream)?;
            openjpeg::opj_encode(&mut codec, &mut stream)?;
            openjpeg::opj_end_compress(&mut codec, &mut stream)?;
            Ok::<_, openjpeg::OpenJpegError>(stream.into_inner())
        };
        assert!(encode("GUARD_BITS=0").is_err());
        let data = encode("GUARD_BITS=2").unwrap();
        let expect = noise();
        assert_eq!(decode(&data).unwrap().components[0].data, expect);
    }

    #[test]
    fn cinema_4k_pocs_cover_every_component() {
        let mut poc = [openjpeg::opj_poc::default(); 2];
        assert_eq!(opj_j2k_initialise_4_k_poc(&mut poc, 7, 4), 2);
        assert!(poc.iter().all(|p| p.compno0 == 0 && p.compno1 == 4));
    }

    #[test]
    fn noisy_one_bit_image_grows_tile_buffer() {
        // C's tile buffer estimate (1.4 bits per sample + 500 bytes) is too
        // small for 1-bit noise; C fails with "insufficient output buffer".
        let (w, h) = (128u32, 128u32);
        let data: Vec<i32> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                (((x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663)).wrapping_mul(0x9E37_79B1))
                    >> 31) as i32
            })
            .collect();
        let comp = ImageComponent::new(w, h, 1, false, data.clone()).unwrap();
        let image = Image::new(w, h, ColorSpace::Greyscale, vec![comp]).unwrap();
        let out = Encoder::new().encode(&image).unwrap();
        assert_eq!(decode(&out).unwrap().components[0].data, data);
    }

    #[test]
    fn halved_precincts_never_signal_exponent_zero_above_resolution_0() {
        // [64,64],[32,32] halved down 8 resolutions reaches a 1x1 precinct
        // at resolution 1; C writes PPx = 0 there (undecodable).
        let data = encode_raw(50, 40, |p| {
            p.tile_size_on = true;
            p.cp_tdx = 128;
            p.cp_tdy = 128;
            p.numresolution = 8;
            p.csty |= J2K_CP_CSTY_PRT as i32;
            p.res_spec = 2;
            p.prcw_init[..2].copy_from_slice(&[64, 32]);
            p.prch_init[..2].copy_from_slice(&[64, 32]);
        })
        .unwrap();
        let expect: Vec<i32> = (0..50 * 40).map(|i| (i * 37) % 256).collect();
        assert_eq!(decode(&data).unwrap().components[0].data, expect);
    }

    #[test]
    fn tile_larger_than_image_keeps_c_tile_budget() {
        // TERMALL on 4x4 code-blocks needs more than the tile∩image budget;
        // C budgets the nominal 128x128 tile and succeeds, so must we.
        let data = encode_raw(32, 32, |p| {
            p.tile_size_on = true;
            p.cp_tdx = 128;
            p.cp_tdy = 128;
            p.mode = 4;
            p.cblockw_init = 4;
            p.cblockh_init = 4;
        })
        .unwrap();
        let expect: Vec<i32> = (0..32 * 32).map(|i| (i * 37) % 256).collect();
        assert_eq!(decode(&data).unwrap().components[0].data, expect);
    }

    #[test]
    fn tiled_encode_with_unaligned_origin_and_subsampling() {
        // Component pitch is ceil(x1/dx) - ceil(x0/dx), not ceil((x1-x0)/dx).
        let (w, h) = (37u32, 29u32);
        let (cw, ch) = ((3 + w).div_ceil(2) - 2, (5 + h).div_ceil(2) - 3);
        let d0 = (0..w * h).map(|i| (i % 251) as i32).collect();
        let d1 = (0..cw * ch).map(|i| (i % 7) as i32).collect();
        let c0 = ImageComponent::new(w, h, 8, false, d0).unwrap();
        let c1 = ImageComponent::new(cw, ch, 8, false, d1)
            .unwrap()
            .with_subsampling(2, 2);
        let image = Image::new(w, h, ColorSpace::Unknown, vec![c0, c1])
            .unwrap()
            .with_origin(3, 5);
        let data = Encoder::new().tile_size(16, 16).encode(&image).unwrap();
        let out = Decoder::new().decode(&data).unwrap();
        assert_eq!(out.components[0].data, image.components[0].data);
        assert_eq!(out.components[1].data, image.components[1].data);
    }

    #[test]
    fn cinema_rate_rounds_like_c() {
        // C evaluates numcomps * w * h * prec in OPJ_UINT32 and rounds to
        // float once; a float product chain rounds twice and differs here.
        let mut image = openjpeg::opj_image::default();
        image.numcomps = 3;
        image.comps_storage = (0..3)
            .map(|_| openjpeg::opj_image_comp {
                w: 4095,
                h: 2159,
                dx: 1,
                dy: 1,
                prec: 12,
                ..Default::default()
            })
            .collect();
        let mut p = openjpeg::opj_cparameters::default();
        openjpeg::opj_set_default_encoder_parameters(&mut p);
        p.rsiz = OPJ_PROFILE_CINEMA_4K;
        opj_j2k_set_cinema_parameters(&mut p, &image, &mut event::NoopEventReporter);
        let expected = (3u32 * 4095 * 2159 * 12) as f32 / (OPJ_CINEMA_24_CS as u32 * 8) as f32;
        assert_eq!(p.tcp_rates[0].to_bits(), expected.to_bits());
    }
}
